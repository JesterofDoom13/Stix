//! Playback is delegated to mpv (which uses yt-dlp for YouTube URLs). We talk
//! to it over its JSON IPC socket, so the app never touches audio itself.

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::process::{Child, Command};
#[cfg(test)]
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::msg::Msg;

#[derive(Debug, Clone, PartialEq)]
pub enum PlayerCmd {
    Load(String),
    TogglePause,
    SetPause(bool),
    SeekRel(f64),
    SeekAbs(f64),
    SetVolume(f64),
    Stop,
    Quit,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MpvEvent {
    Time(f64),
    Duration(Option<f64>),
    Pause(bool),
    Volume(f64),
    Buffering(bool),
    FileLoaded,
    EndFile { reason: String, error: Option<String> },
    Log { prefix: String, text: String },
    Died,
}

/// A cheap handle for sending commands to the player task.
#[derive(Clone)]
pub struct Player {
    tx: UnboundedSender<PlayerCmd>,
}

impl Player {
    pub fn send(&self, cmd: PlayerCmd) {
        let _ = self.tx.send(cmd);
    }

    /// A handle not connected to mpv; commands arrive on the returned
    /// receiver. Used by tests.
    #[cfg(test)]
    pub fn detached() -> (Player, UnboundedReceiver<PlayerCmd>) {
        let (tx, rx) = unbounded_channel();
        (Player { tx }, rx)
    }
}

fn socket_path() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    dir.join(format!("lyre-mpv-{}.sock", std::process::id()))
}

/// Start mpv idle and connect to it. The returned [`Child`] must be kept alive;
/// mpv is killed when it is dropped.
pub async fn spawn(
    mpv_bin: &str,
    extra_args: &[String],
    volume: u8,
    events: UnboundedSender<Msg>,
) -> Result<(Player, Child)> {
    let sock = socket_path();
    let _ = std::fs::remove_file(&sock);

    let mut child = Command::new(mpv_bin)
        .args([
            "--idle=yes",
            "--no-video",
            "--no-terminal",
            "--force-window=no",
            "--audio-display=no",
            "--ytdl-format=bestaudio/best",
            "--ytdl=yes",
            "--cache=yes",
        ])
        .arg(format!("--volume={volume}"))
        .arg(format!("--input-ipc-server={}", sock.display()))
        .args(extra_args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                anyhow::anyhow!("`{mpv_bin}` not found in PATH (lyre needs mpv and yt-dlp)")
            } else {
                anyhow::Error::new(e).context(format!("starting {mpv_bin}"))
            }
        })?;

    // wait for the socket to appear
    let stream = {
        let mut stream = None;
        for _ in 0..100 {
            if let Ok(Some(status)) = child.try_wait() {
                bail!("mpv exited immediately ({status}); try running `{mpv_bin} --idle` yourself");
            }
            if let Ok(s) = UnixStream::connect(&sock).await {
                stream = Some(s);
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        stream.context("timed out waiting for mpv's IPC socket")?
    };
    let (read, mut write) = stream.into_split();

    // subscribe to what we need
    let setup = [
        r#"{"command":["observe_property",1,"time-pos"]}"#,
        r#"{"command":["observe_property",2,"duration"]}"#,
        r#"{"command":["observe_property",3,"pause"]}"#,
        r#"{"command":["observe_property",4,"volume"]}"#,
        r#"{"command":["observe_property",5,"paused-for-cache"]}"#,
        r#"{"command":["request_log_messages","error"]}"#,
    ];
    for line in setup {
        write.write_all(line.as_bytes()).await?;
        write.write_all(b"\n").await?;
    }

    // commands -> mpv
    let (tx, mut rx) = unbounded_channel::<PlayerCmd>();
    tokio::spawn(async move {
        while let Some(cmd) = rx.recv().await {
            let quit = cmd == PlayerCmd::Quit;
            let line = encode(&cmd);
            if write.write_all(line.as_bytes()).await.is_err() || write.write_all(b"\n").await.is_err() {
                break;
            }
            if quit {
                break;
            }
        }
    });

    // mpv -> events
    let sock_for_cleanup = sock.clone();
    tokio::spawn(async move {
        let mut lines = BufReader::new(read).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if let Some(ev) = parse_event(&line) {
                if events.send(Msg::Mpv(ev)).is_err() {
                    return;
                }
            }
        }
        let _ = std::fs::remove_file(&sock_for_cleanup);
        let _ = events.send(Msg::Mpv(MpvEvent::Died));
    });

    Ok((Player { tx }, child))
}

fn encode(cmd: &PlayerCmd) -> String {
    use serde_json::json;
    let command = match cmd {
        PlayerCmd::Load(url) => json!(["loadfile", url, "replace"]),
        PlayerCmd::TogglePause => json!(["cycle", "pause"]),
        PlayerCmd::SetPause(p) => json!(["set_property", "pause", p]),
        PlayerCmd::SeekRel(s) => json!(["seek", s, "relative"]),
        PlayerCmd::SeekAbs(s) => json!(["seek", s, "absolute"]),
        PlayerCmd::SetVolume(v) => json!(["set_property", "volume", v]),
        PlayerCmd::Stop => json!(["stop"]),
        PlayerCmd::Quit => json!(["quit"]),
    };
    json!({ "command": command }).to_string()
}

pub fn parse_event(line: &str) -> Option<MpvEvent> {
    let v: serde_json::Value = serde_json::from_str(line).ok()?;
    match v.get("event")?.as_str()? {
        "property-change" => {
            let data = &v["data"];
            match v["name"].as_str()? {
                "time-pos" => Some(MpvEvent::Time(data.as_f64().unwrap_or(0.0))),
                "duration" => Some(MpvEvent::Duration(data.as_f64())),
                "pause" => Some(MpvEvent::Pause(data.as_bool().unwrap_or(false))),
                "volume" => Some(MpvEvent::Volume(data.as_f64().unwrap_or(0.0))),
                "paused-for-cache" => Some(MpvEvent::Buffering(data.as_bool().unwrap_or(false))),
                _ => None,
            }
        }
        "file-loaded" => Some(MpvEvent::FileLoaded),
        "end-file" => Some(MpvEvent::EndFile {
            reason: v["reason"].as_str().unwrap_or("").to_string(),
            error: v["file_error"].as_str().map(str::to_string),
        }),
        "log-message" => Some(MpvEvent::Log {
            prefix: v["prefix"].as_str().unwrap_or("").to_string(),
            text: v["text"].as_str().unwrap_or("").trim().to_string(),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_property_changes() {
        let e = parse_event(r#"{"event":"property-change","id":1,"name":"time-pos","data":12.5}"#);
        assert_eq!(e, Some(MpvEvent::Time(12.5)));
        // mpv sends data-less changes when nothing is loaded
        let e = parse_event(r#"{"event":"property-change","id":1,"name":"time-pos"}"#);
        assert_eq!(e, Some(MpvEvent::Time(0.0)));
        let e = parse_event(r#"{"event":"property-change","id":2,"name":"duration"}"#);
        assert_eq!(e, Some(MpvEvent::Duration(None)));
        let e = parse_event(r#"{"event":"property-change","id":3,"name":"pause","data":true}"#);
        assert_eq!(e, Some(MpvEvent::Pause(true)));
    }

    #[test]
    fn parses_end_file_and_logs() {
        let e = parse_event(r#"{"event":"end-file","reason":"eof"}"#);
        assert_eq!(
            e,
            Some(MpvEvent::EndFile { reason: "eof".into(), error: None })
        );
        let e = parse_event(r#"{"event":"end-file","reason":"error","file_error":"loading failed"}"#);
        assert_eq!(
            e,
            Some(MpvEvent::EndFile { reason: "error".into(), error: Some("loading failed".into()) })
        );
        let e = parse_event(
            r#"{"event":"log-message","prefix":"ytdl_hook","level":"error","text":"boom\n"}"#,
        );
        assert_eq!(
            e,
            Some(MpvEvent::Log { prefix: "ytdl_hook".into(), text: "boom".into() })
        );
        assert_eq!(parse_event("not json"), None);
        assert_eq!(parse_event(r#"{"error":"success","request_id":0}"#), None);
    }

    /// A tiny mono 8 kHz PCM WAV of silence.
    fn silent_wav(secs: u32) -> Vec<u8> {
        let data_len = 8000 * 2 * secs;
        let mut v = Vec::new();
        v.extend(b"RIFF");
        v.extend((36 + data_len).to_le_bytes());
        v.extend(b"WAVEfmt ");
        v.extend(16u32.to_le_bytes());
        v.extend(1u16.to_le_bytes()); // PCM
        v.extend(1u16.to_le_bytes()); // mono
        v.extend(8000u32.to_le_bytes());
        v.extend(16000u32.to_le_bytes());
        v.extend(2u16.to_le_bytes());
        v.extend(16u16.to_le_bytes());
        v.extend(b"data");
        v.extend(data_len.to_le_bytes());
        v.extend(std::iter::repeat(0u8).take(data_len as usize));
        v
    }

    async fn next_event(
        rx: &mut UnboundedReceiver<Msg>,
        pred: impl Fn(&MpvEvent) -> bool,
    ) -> MpvEvent {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
        loop {
            let m = tokio::time::timeout_at(deadline, rx.recv())
                .await
                .expect("timed out waiting for an mpv event")
                .expect("channel closed");
            if let Msg::Mpv(ev) = m {
                if pred(&ev) {
                    return ev;
                }
            }
        }
    }

    /// Needs a real `mpv`: `cargo test -- --ignored`
    #[tokio::test]
    #[ignore]
    async fn real_mpv_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("t.wav");
        std::fs::write(&wav, silent_wav(4)).unwrap();

        let (tx, mut rx) = unbounded_channel();
        let (player, _child) = spawn("mpv", &["--ao=null".to_string()], 50, tx).await.unwrap();

        player.send(PlayerCmd::Load(wav.display().to_string()));
        next_event(&mut rx, |e| *e == MpvEvent::FileLoaded).await;
        let d = next_event(&mut rx, |e| matches!(e, MpvEvent::Duration(Some(_)))).await;
        assert!(matches!(d, MpvEvent::Duration(Some(x)) if (x - 4.0).abs() < 0.2), "{d:?}");
        next_event(&mut rx, |e| matches!(e, MpvEvent::Time(t) if *t > 0.0)).await;

        player.send(PlayerCmd::SetPause(true));
        next_event(&mut rx, |e| *e == MpvEvent::Pause(true)).await;
        player.send(PlayerCmd::TogglePause);
        next_event(&mut rx, |e| *e == MpvEvent::Pause(false)).await;

        player.send(PlayerCmd::SetVolume(30.0));
        next_event(&mut rx, |e| *e == MpvEvent::Volume(30.0)).await;

        // jump near the end and let it finish naturally
        player.send(PlayerCmd::SeekAbs(3.5));
        let end = next_event(&mut rx, |e| matches!(e, MpvEvent::EndFile { .. })).await;
        assert_eq!(end, MpvEvent::EndFile { reason: "eof".into(), error: None });

        // replacing a file reports "stop" for the old one, and a bad file reports "error"
        player.send(PlayerCmd::Load(wav.display().to_string()));
        next_event(&mut rx, |e| *e == MpvEvent::FileLoaded).await;
        player.send(PlayerCmd::Load("/definitely/not/here.mp3".into()));
        let ev = next_event(&mut rx, |e| matches!(e, MpvEvent::EndFile { reason, .. } if reason == "error")).await;
        assert!(matches!(ev, MpvEvent::EndFile { .. }));

        player.send(PlayerCmd::Quit);
        next_event(&mut rx, |e| *e == MpvEvent::Died).await;
    }

    #[test]
    fn encodes_commands() {
        assert_eq!(
            encode(&PlayerCmd::Load("http://x/y?a=\"b\"".into())),
            r#"{"command":["loadfile","http://x/y?a=\"b\"","replace"]}"#
        );
        assert_eq!(encode(&PlayerCmd::SeekRel(-5.0)), r#"{"command":["seek",-5.0,"relative"]}"#);
        assert_eq!(encode(&PlayerCmd::TogglePause), r#"{"command":["cycle","pause"]}"#);
    }
}
