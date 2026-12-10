mod api;
mod app;
mod mpris;
mod msg;
mod player;
mod theme;
mod ui;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result};
use clap::Parser;
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event};
use ratatui::crossterm::{execute, terminal::SetTitle};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::app::{App, Options, Track};
use crate::mpris::Mpris;
use crate::msg::Msg;
use crate::player::PlayerCmd;
use crate::theme::Theme;

#[derive(Parser)]
#[command(version, about = "YouTube Music in the terminal: vim keys, and colours that follow a file")]
struct Cli {
    /// Theme file to load and watch for changes
    /// [default: $XDG_CONFIG_HOME/noctalia/generated/lyre.toml]
    #[arg(long, env = "LYRE_THEME", value_name = "FILE")]
    theme: Option<PathBuf>,

    /// mpv executable
    #[arg(long, default_value = "mpv", value_name = "PATH")]
    mpv: String,

    /// Extra argument passed to mpv (repeatable), e.g. --mpv-arg=--audio-device=pipewire
    #[arg(long = "mpv-arg", value_name = "ARG", allow_hyphen_values = true)]
    mpv_args: Vec<String>,

    /// Starting volume, percent
    #[arg(long, default_value_t = 70)]
    volume: u8,

    /// Don't keep playing similar tracks when the queue runs out
    #[arg(long)]
    no_radio: bool,

    /// Print the built-in theme as TOML (the format Noctalia should generate) and exit
    #[arg(long)]
    print_theme: bool,

    /// Play this file or URL straight away (repeatable); mpv plays anything it can open
    #[arg(long, value_name = "FILE|URL")]
    play: Vec<String>,

    /// Don't register with the desktop's media controls (MPRIS)
    #[arg(long)]
    no_mpris: bool,

    /// Search for this on startup
    query: Vec<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    if cli.print_theme {
        print!("{}", Theme::default().to_toml());
        return Ok(());
    }

    let theme_path = cli.theme.unwrap_or_else(theme::default_path);
    let theme = match theme::load(&theme_path) {
        Ok(Some(t)) => t,
        Ok(None) => Theme::default(),
        Err(e) => {
            eprintln!("lyre: ignoring theme file: {e:#}");
            Theme::default()
        }
    };

    let (tx, mut rx) = unbounded_channel::<Msg>();
    // start mpv before touching the terminal so failures print normally
    let (player, _mpv) = player::spawn(&cli.mpv, &cli.mpv_args, cli.volume, tx.clone())
        .await
        .context("starting mpv")?;
    let _watcher = theme::watch(theme_path.clone(), tx.clone())
        .with_context(|| format!("watching {}", theme_path.display()))?;

    let mut app = App::new(
        theme,
        player.clone(),
        tx.clone(),
        Arc::new(api::Api::new()),
        Options { radio: !cli.no_radio, volume: f64::from(cli.volume), theme_path },
    );
    if !cli.query.is_empty() {
        app.update(Msg::Key(key('/')));
        for c in cli.query.join(" ").chars() {
            app.update(Msg::Key(key(c)));
        }
        app.update(Msg::Key(ratatui::crossterm::event::KeyEvent::from(
            ratatui::crossterm::event::KeyCode::Enter,
        )));
    }

    if !cli.play.is_empty() {
        app.play_now(cli.play.iter().map(|p| Track::direct(p)).collect());
    }

    let mut mpris = if cli.no_mpris {
        None
    } else {
        match Mpris::new(tx.clone()) {
            Ok(m) => Some(m),
            Err(e) => {
                app.error(format!("media controls unavailable: {e}"));
                None
            }
        }
    };

    spawn_input_thread(tx);

    let mut terminal = ratatui::init();
    let _ = execute!(std::io::stdout(), SetTitle("lyre"));
    let result = run(&mut terminal, &mut app, &mut rx, &mut mpris).await;
    ratatui::restore();

    player.send(PlayerCmd::Quit);
    tokio::time::sleep(Duration::from_millis(50)).await; // let the quit reach mpv
    result
}

fn key(c: char) -> ratatui::crossterm::event::KeyEvent {
    ratatui::crossterm::event::KeyEvent::from(ratatui::crossterm::event::KeyCode::Char(c))
}

async fn run(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    rx: &mut UnboundedReceiver<Msg>,
    mpris: &mut Option<Mpris>,
) -> Result<()> {
    let mut tick = tokio::time::interval(Duration::from_millis(250));
    loop {
        terminal.draw(|f| ui::draw(f, app))?;
        if let Some(m) = mpris {
            m.sync(app);
        }
        tokio::select! {
            Some(msg) = rx.recv() => {
                app.update(msg);
                // drain whatever else is waiting so a burst costs one redraw
                while let Ok(m) = rx.try_recv() {
                    app.update(m);
                }
            }
            _ = tick.tick() => app.tick(),
        }
        if app.quit {
            return Ok(());
        }
    }
}

/// crossterm's reads block, so they get their own thread.
fn spawn_input_thread(tx: UnboundedSender<Msg>) {
    std::thread::spawn(move || {
        loop {
            match event::poll(Duration::from_millis(200)) {
                Ok(true) => match event::read() {
                    Ok(Event::Key(k)) => {
                        if tx.send(Msg::Key(k)).is_err() {
                            return;
                        }
                    }
                    Ok(Event::Resize(..)) => {
                        let _ = tx.send(Msg::Resize);
                    }
                    Ok(_) => {}
                    Err(_) => return,
                },
                Ok(false) => {
                    if tx.is_closed() {
                        return;
                    }
                }
                Err(_) => return,
            }
        }
    });
}
