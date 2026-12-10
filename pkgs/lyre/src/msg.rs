use ratatui::crossterm::event::KeyEvent;

use crate::app::Track;
use crate::player::MpvEvent;
use crate::theme::Theme;

/// Everything the main loop reacts to arrives as one of these.
#[derive(Debug)]
pub enum Msg {
    Key(KeyEvent),
    Resize,
    /// The theme file changed and parsed cleanly.
    Theme(Theme),
    /// The theme file changed but could not be used; the old theme stays.
    ThemeError(String),
    Mpv(MpvEvent),
    SearchDone {
        seq: u64,
        query: String,
        result: Result<Vec<Track>, String>,
    },
    RadioDone {
        purpose: RadioPurpose,
        result: Result<Vec<Track>, String>,
    },
    /// Media keys, `playerctl`, and the desktop's media widgets (MPRIS).
    Remote(Remote),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioPurpose {
    /// The queue ran out: append similar tracks and keep going.
    Autoplay,
    /// The user asked for a radio: replace the queue with it.
    ReplaceQueue,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Remote {
    Play,
    Pause,
    PlayPause,
    Stop,
    Next,
    Previous,
    /// Relative seek, seconds.
    Seek(f64),
    /// Absolute position, seconds.
    SetPosition(f64),
    /// 0.0 ..= 1.0
    SetVolume(f64),
    Quit,
}
