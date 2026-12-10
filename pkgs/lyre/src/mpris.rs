//! Publishes the player on the session bus as an MPRIS player, so media keys,
//! `playerctl` and desktop media widgets (Noctalia's included) can see and
//! control it.

use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};
use tokio::sync::mpsc::UnboundedSender;

use crate::app::App;
use crate::msg::{Msg, Remote};

pub struct Mpris {
    controls: MediaControls,
    shown: Shown,
    /// Where we told the bus the position was, and when; used to spot seeks.
    anchor: Option<(f64, Instant)>,
}

#[derive(Default, PartialEq)]
struct Shown {
    track_id: Option<String>,
    duration_secs: Option<u64>,
    paused: bool,
    volume: u32,
}

impl Mpris {
    pub fn new(tx: UnboundedSender<Msg>) -> Result<Self> {
        // The service thread panics if it can't reach the bus, which would
        // tear the terminal UI down; refuse up front instead.
        if !session_bus_reachable() {
            return Err(anyhow!("no D-Bus session bus"));
        }
        let mut controls = MediaControls::new(PlatformConfig {
            display_name: "lyre",
            // MPRIS convention for several instances: a unique suffix
            dbus_name: &format!("lyre.instance{}", std::process::id()),
            hwnd: None,
        })
        .map_err(|e| anyhow!("{e:?}"))?;
        controls
            .attach(move |event| {
                let remote = match event {
                    MediaControlEvent::Play => Remote::Play,
                    MediaControlEvent::Pause => Remote::Pause,
                    MediaControlEvent::Toggle => Remote::PlayPause,
                    MediaControlEvent::Next => Remote::Next,
                    MediaControlEvent::Previous => Remote::Previous,
                    MediaControlEvent::Stop => Remote::Stop,
                    MediaControlEvent::Seek(SeekDirection::Forward) => Remote::Seek(5.0),
                    MediaControlEvent::Seek(SeekDirection::Backward) => Remote::Seek(-5.0),
                    MediaControlEvent::SeekBy(SeekDirection::Forward, d) => Remote::Seek(d.as_secs_f64()),
                    MediaControlEvent::SeekBy(SeekDirection::Backward, d) => Remote::Seek(-d.as_secs_f64()),
                    MediaControlEvent::SetPosition(MediaPosition(d)) => Remote::SetPosition(d.as_secs_f64()),
                    MediaControlEvent::SetVolume(v) => Remote::SetVolume(v),
                    MediaControlEvent::Quit => Remote::Quit,
                    _ => return,
                };
                let _ = tx.send(Msg::Remote(remote));
            })
            .map_err(|e| anyhow!("{e:?}"))?;
        Ok(Self { controls, shown: Shown::default(), anchor: None })
    }

    /// Push whatever changed since last time. Cheap to call often.
    pub fn sync(&mut self, app: &App) {
        let now = Shown {
            track_id: app.playing.as_ref().map(|t| t.id.clone()),
            duration_secs: app.duration.map(|d| d as u64),
            paused: app.paused,
            volume: app.volume.round() as u32,
        };

        let metadata_changed =
            now.track_id != self.shown.track_id || now.duration_secs != self.shown.duration_secs;
        if metadata_changed {
            match &app.playing {
                Some(t) => {
                    let url = t.cover.clone().or_else(|| {
                        (!t.id.contains('/')).then(|| format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", t.id))
                    });
                    let _ = self.controls.set_metadata(MediaMetadata {
                        title: Some(&t.title),
                        artist: Some(&t.artist),
                        album: t.album.as_deref(),
                        cover_url: url.as_deref(),
                        duration: app.duration.map(Duration::from_secs_f64),
                    });
                }
                None => {
                    let _ = self.controls.set_metadata(MediaMetadata::default());
                }
            }
        }
        if now.volume != self.shown.volume {
            let _ = self.controls.set_volume(f64::from(now.volume) / 100.0);
        }

        // Position drifts naturally while playing; only a jump (a seek) or a
        // state change needs telling.
        let seeked = match self.anchor {
            Some((pos, at)) if !app.paused => {
                (app.time - (pos + at.elapsed().as_secs_f64())).abs() > 1.5
            }
            Some((pos, _)) => (app.time - pos).abs() > 0.5,
            None => true,
        };
        let status_changed = metadata_changed || now.paused != self.shown.paused;
        if status_changed || seeked {
            let progress = Some(MediaPosition(Duration::from_secs_f64(app.time.max(0.0))));
            let playback = match (&app.playing, app.paused) {
                (None, _) => MediaPlayback::Stopped,
                (Some(_), true) => MediaPlayback::Paused { progress },
                (Some(_), false) => MediaPlayback::Playing { progress },
            };
            let _ = self.controls.set_playback(playback);
            self.anchor = Some((app.time, Instant::now()));
        }
        self.shown = now;
    }
}

fn session_bus_reachable() -> bool {
    use std::os::unix::net::UnixStream;
    if let Ok(addr) = std::env::var("DBUS_SESSION_BUS_ADDRESS") {
        for part in addr.split(';') {
            if let Some(rest) = part.strip_prefix("unix:") {
                for kv in rest.split(',') {
                    if let Some(path) = kv.strip_prefix("path=") {
                        return UnixStream::connect(path).is_ok();
                    }
                    if kv.starts_with("abstract=") {
                        return true; // can't cheaply probe; assume it's there
                    }
                }
            }
        }
        return false;
    }
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(|d| std::path::Path::new(&d).join("bus"))
        .is_some_and(|p| UnixStream::connect(p).is_ok())
}
