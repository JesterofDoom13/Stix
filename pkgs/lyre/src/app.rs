//! All state and behaviour. Nothing here draws or touches the terminal, which
//! keeps it testable: tests feed keys and messages in and inspect the player
//! commands that come out.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::widgets::TableState;
use tokio::sync::mpsc::UnboundedSender;

use crate::api::Api;
use crate::msg::{Msg, RadioPurpose, Remote};
use crate::player::{MpvEvent, Player, PlayerCmd};
use crate::theme::Theme;

#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    /// As YouTube Music shows it, e.g. `3:45`.
    pub duration: String,
    /// Album art URL, for desktop media widgets.
    pub cover: Option<String>,
}

impl Track {
    /// YouTube video ids never contain `/`, so an id that does is a local
    /// path or URL given with `--play`, and goes to mpv as it is.
    fn is_direct(&self) -> bool {
        self.id.contains('/')
    }

    /// What we hand to mpv.
    pub fn url(&self) -> String {
        if self.is_direct() {
            self.id.clone()
        } else {
            format!("https://www.youtube.com/watch?v={}", self.id)
        }
    }

    /// The link worth sharing.
    pub fn music_url(&self) -> String {
        if self.is_direct() {
            self.id.clone()
        } else {
            format!("https://music.youtube.com/watch?v={}", self.id)
        }
    }

    /// A file path or URL for mpv to play.
    pub fn direct(source: &str) -> Track {
        let name = source.rsplit('/').find(|p| !p.is_empty()).unwrap_or(source);
        let title = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        Track {
            id: if source.contains('/') { source.to_string() } else { format!("./{source}") },
            title: title.to_string(),
            artist: "local".into(),
            album: None,
            duration: "--:--".into(),
            cover: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pane {
    Results,
    Queue,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Repeat {
    Off,
    All,
    One,
}

impl Repeat {
    pub fn label(self) -> &'static str {
        match self {
            Repeat::Off => "off",
            Repeat::All => "all",
            Repeat::One => "one",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Normal,
    Search,
    Command,
}

pub struct Status {
    pub text: String,
    pub error: bool,
    pub at: Instant,
}

pub struct Options {
    pub radio: bool,
    pub volume: f64,
    pub theme_path: PathBuf,
}

pub struct App {
    pub theme: Theme,
    pub theme_path: PathBuf,
    pub mode: Mode,
    /// Text being typed in search / command mode.
    pub input: String,
    pub pane: Pane,
    pub results: Vec<Track>,
    pub queue: Vec<Track>,
    pub results_state: TableState,
    pub queue_state: TableState,
    /// Index into `queue` of the track that is playing, if it is still there.
    pub current: Option<usize>,
    /// Where "next" goes when `current` is `None` (the playing track was
    /// deleted from the queue).
    pub resume_at: usize,
    pub playing: Option<Track>,
    pub paused: bool,
    pub buffering: bool,
    pub loading: bool,
    pub time: f64,
    pub duration: Option<f64>,
    pub volume: f64,
    pub repeat: Repeat,
    pub radio: bool,
    pub searching: bool,
    pub last_query: String,
    pub status: Option<Status>,
    pub show_help: bool,
    pub quit: bool,
    /// Rows visible in the focused list; set by the UI for page motions.
    pub page: usize,
    /// Count prefix being typed (`5j`).
    pub count: Option<usize>,
    /// First half of a two-key command (`g`, `d`, `y`).
    pub pending: Option<char>,

    search_seq: u64,
    radio_pending: bool,
    errors: u8,
    last_error: Option<String>,
    player: Player,
    tx: UnboundedSender<Msg>,
    api: Arc<Api>,
}

impl App {
    pub fn new(
        theme: Theme,
        player: Player,
        tx: UnboundedSender<Msg>,
        api: Arc<Api>,
        opts: Options,
    ) -> Self {
        Self {
            theme,
            theme_path: opts.theme_path,
            mode: Mode::Normal,
            input: String::new(),
            pane: Pane::Results,
            results: Vec::new(),
            queue: Vec::new(),
            results_state: TableState::default(),
            queue_state: TableState::default(),
            current: None,
            resume_at: 0,
            playing: None,
            paused: false,
            buffering: false,
            loading: false,
            time: 0.0,
            duration: None,
            volume: opts.volume,
            repeat: Repeat::Off,
            radio: opts.radio,
            searching: false,
            last_query: String::new(),
            status: None,
            show_help: false,
            quit: false,
            page: 10,
            count: None,
            pending: None,
            search_seq: 0,
            radio_pending: false,
            errors: 0,
            last_error: None,
            player,
            tx,
            api,
        }
    }

    // ---------------------------------------------------------------- status

    pub fn info(&mut self, text: impl Into<String>) {
        self.status = Some(Status { text: text.into(), error: false, at: Instant::now() });
    }

    pub fn error(&mut self, text: impl Into<String>) {
        self.status = Some(Status { text: text.into(), error: true, at: Instant::now() });
    }

    pub fn tick(&mut self) {
        if let Some(s) = &self.status {
            let ttl = if s.error { 8 } else { 4 };
            if s.at.elapsed() > Duration::from_secs(ttl) {
                self.status = None;
            }
        }
    }

    /// Queue these and start playing the first (used for `--play`).
    pub fn play_now(&mut self, tracks: Vec<Track>) {
        if tracks.is_empty() {
            return;
        }
        let first = self.queue.len();
        self.queue.extend(tracks);
        self.queue_state.select(Some(first));
        self.play_index(first);
    }

    // --------------------------------------------------------------- dispatch

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::Key(k) => self.handle_key(k),
            Msg::Resize => {}
            Msg::Theme(t) => {
                self.theme = t;
                self.info("theme reloaded");
            }
            Msg::ThemeError(e) => self.error(format!("theme: {e}")),
            Msg::Mpv(ev) => self.on_mpv(ev),
            Msg::SearchDone { seq, query, result } => {
                if seq != self.search_seq {
                    return; // an older search finishing late
                }
                self.searching = false;
                match result {
                    Ok(tracks) => {
                        let n = tracks.len();
                        self.results = tracks;
                        self.last_query = query.clone();
                        self.pane = Pane::Results;
                        self.results_state.select(if n > 0 { Some(0) } else { None });
                        if n == 0 {
                            self.info(format!("no results for “{query}”"));
                        } else {
                            self.status = None;
                        }
                    }
                    Err(e) => self.error(format!("search failed: {e}")),
                }
            }
            Msg::RadioDone { purpose, result } => self.on_radio(purpose, result),
            Msg::Remote(r) => self.on_remote(r),
        }
    }

    fn on_radio(&mut self, purpose: RadioPurpose, result: Result<Vec<Track>, String>) {
        self.radio_pending = false;
        let tracks = match result {
            Ok(t) => t,
            Err(e) => {
                self.error(format!("radio failed: {e}"));
                if purpose == RadioPurpose::Autoplay {
                    self.stop_playback();
                }
                return;
            }
        };
        match purpose {
            RadioPurpose::Autoplay => {
                let fresh: Vec<Track> = tracks
                    .into_iter()
                    .filter(|t| !self.queue.iter().any(|q| q.id == t.id))
                    .collect();
                if fresh.is_empty() {
                    self.info("radio had nothing new");
                    self.stop_playback();
                } else {
                    let first = self.queue.len();
                    self.queue.extend(fresh);
                    self.play_index(first);
                }
            }
            RadioPurpose::ReplaceQueue => {
                if tracks.is_empty() {
                    self.info("radio had nothing");
                } else {
                    self.queue = tracks;
                    self.current = None;
                    self.resume_at = 0;
                    self.pane = Pane::Queue;
                    self.play_index(0);
                    self.queue_state.select(Some(0));
                }
            }
        }
    }

    fn on_remote(&mut self, r: Remote) {
        match r {
            Remote::Play => {
                if self.playing.is_none() {
                    self.toggle_pause();
                } else if self.paused {
                    self.player.send(PlayerCmd::SetPause(false));
                }
            }
            Remote::Pause => self.player.send(PlayerCmd::SetPause(true)),
            Remote::PlayPause => self.toggle_pause(),
            Remote::Stop => {
                self.player.send(PlayerCmd::Stop);
                self.stop_playback();
            }
            Remote::Next => self.next(false),
            Remote::Previous => self.prev(),
            Remote::Seek(s) => self.player.send(PlayerCmd::SeekRel(s)),
            Remote::SetPosition(s) => self.player.send(PlayerCmd::SeekAbs(s)),
            Remote::SetVolume(v) => self.set_volume(v * 100.0),
            Remote::Quit => self.quit = true,
        }
    }

    fn on_mpv(&mut self, ev: MpvEvent) {
        match ev {
            MpvEvent::Time(t) => self.time = t,
            MpvEvent::Duration(d) => self.duration = d,
            MpvEvent::Pause(p) => self.paused = p,
            MpvEvent::Volume(v) => self.volume = v,
            MpvEvent::Buffering(b) => self.buffering = b,
            MpvEvent::FileLoaded => {
                self.loading = false;
                self.errors = 0;
                self.last_error = None;
            }
            MpvEvent::EndFile { reason, error } => match reason.as_str() {
                "eof" => self.on_track_end(),
                "error" => self.on_track_error(error),
                // "stop" / "redirect" / "quit": we caused it, or not the end
                _ => {}
            },
            MpvEvent::Log { prefix, text } => {
                if prefix.starts_with("ytdl") && !text.is_empty() {
                    self.error(text.clone());
                    self.last_error = Some(text);
                }
            }
            MpvEvent::Died => self.error("mpv exited; restart lyre"),
        }
    }

    fn on_track_end(&mut self) {
        if self.repeat == Repeat::One {
            if let Some(t) = self.playing.clone() {
                self.start(t);
                return;
            }
        }
        self.next(true);
    }

    fn on_track_error(&mut self, error: Option<String>) {
        self.loading = false;
        self.errors += 1;
        let why = self
            .last_error
            .take()
            .or(error)
            .unwrap_or_else(|| "playback failed".into());
        if self.errors < 3 {
            self.next(false);
        } else {
            self.stop_playback();
            self.errors = 0;
        }
        self.error(why);
    }

    // ------------------------------------------------------------ transport

    fn start(&mut self, t: Track) {
        self.player.send(PlayerCmd::SetPause(false));
        self.player.send(PlayerCmd::Load(t.url()));
        self.playing = Some(t);
        self.loading = true;
        self.paused = false;
        self.time = 0.0;
        self.duration = None;
        self.status = None;
    }

    fn play_index(&mut self, i: usize) {
        if let Some(t) = self.queue.get(i).cloned() {
            self.current = Some(i);
            self.start(t);
        }
    }

    fn stop_playback(&mut self) {
        self.resume_at = self.current.take().unwrap_or(self.resume_at);
        self.playing = None;
        self.loading = false;
        self.paused = false;
        self.time = 0.0;
        self.duration = None;
    }

    fn toggle_pause(&mut self) {
        if self.playing.is_some() {
            self.player.send(PlayerCmd::TogglePause);
            return;
        }
        if self.queue.is_empty() {
            self.info("nothing to play: / to search, Enter to play a result");
            return;
        }
        let i = match self.pane {
            Pane::Queue => self.queue_state.selected(),
            Pane::Results => None,
        }
        .unwrap_or(self.resume_at);
        self.play_index(i.min(self.queue.len() - 1));
    }

    fn next(&mut self, auto: bool) {
        let idx = match self.current {
            Some(i) => i + 1,
            None => self.resume_at,
        };
        if idx < self.queue.len() {
            self.play_index(idx);
            return;
        }
        if self.repeat == Repeat::All && !self.queue.is_empty() {
            self.play_index(0);
            return;
        }
        if auto && self.radio {
            let seed = self
                .playing
                .as_ref()
                .or(self.queue.last())
                .map(|t| t.id.clone());
            if let Some(seed) = seed {
                self.info("queue ended, starting radio…");
                self.fetch_radio(seed, RadioPurpose::Autoplay);
                return;
            }
        }
        if auto {
            self.stop_playback();
        }
        self.info("end of queue");
    }

    fn prev(&mut self) {
        if self.playing.is_none() {
            return;
        }
        match self.current {
            Some(i) if i > 0 && self.time <= 3.0 => self.play_index(i - 1),
            _ => {
                self.player.send(PlayerCmd::SeekAbs(0.0));
                self.time = 0.0;
            }
        }
    }

    fn set_volume(&mut self, v: f64) {
        let v = v.clamp(0.0, 130.0).round();
        self.volume = v;
        self.player.send(PlayerCmd::SetVolume(v));
    }

    fn seek_by(&mut self, secs: f64) {
        if self.playing.is_some() {
            self.player.send(PlayerCmd::SeekRel(secs));
        }
    }

    // ----------------------------------------------------------- network ops

    fn search(&mut self, query: &str) {
        self.search_seq += 1;
        self.searching = true;
        let (seq, query) = (self.search_seq, query.to_string());
        let (api, tx) = (self.api.clone(), self.tx.clone());
        tokio::spawn(async move {
            let result = api.search(&query).await.map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::SearchDone { seq, query, result });
        });
    }

    fn fetch_radio(&mut self, seed: String, purpose: RadioPurpose) {
        if self.radio_pending {
            return;
        }
        self.radio_pending = true;
        let (api, tx) = (self.api.clone(), self.tx.clone());
        tokio::spawn(async move {
            let result = api.radio(&seed).await.map_err(|e| format!("{e:#}"));
            let _ = tx.send(Msg::RadioDone { purpose, result });
        });
    }

    // ------------------------------------------------------------- selection

    pub fn selected_in(&self, pane: Pane) -> Option<usize> {
        match pane {
            Pane::Results => self.results_state.selected(),
            Pane::Queue => self.queue_state.selected(),
        }
    }

    fn len(&self) -> usize {
        match self.pane {
            Pane::Results => self.results.len(),
            Pane::Queue => self.queue.len(),
        }
    }

    fn selected(&self) -> Option<usize> {
        self.selected_in(self.pane)
    }

    fn select(&mut self, i: usize) {
        let n = self.len();
        let sel = if n == 0 { None } else { Some(i.min(n - 1)) };
        match self.pane {
            Pane::Results => self.results_state.select(sel),
            Pane::Queue => self.queue_state.select(sel),
        }
    }

    fn move_by(&mut self, delta: isize) {
        let n = self.len();
        if n == 0 {
            return;
        }
        let cur = self.selected().unwrap_or(0) as isize;
        self.select((cur + delta).clamp(0, n as isize - 1) as usize);
    }

    fn selected_track(&self) -> Option<&Track> {
        let i = self.selected()?;
        match self.pane {
            Pane::Results => self.results.get(i),
            Pane::Queue => self.queue.get(i),
        }
    }

    fn goto_playing(&mut self) {
        if let Some(i) = self.current {
            self.pane = Pane::Queue;
            self.select(i);
        }
    }

    // ----------------------------------------------------------- queue edits

    fn activate(&mut self) {
        let Some(i) = self.selected() else { return };
        match self.pane {
            Pane::Results => {
                // play from here; the rest of the results follow
                self.queue = self.results[i..].to_vec();
                self.current = None;
                self.resume_at = 0;
                self.queue_state.select(Some(0));
                self.play_index(0);
            }
            Pane::Queue => self.play_index(i),
        }
    }

    fn append(&mut self, count: usize, all: bool) {
        if self.pane != Pane::Results {
            return;
        }
        let Some(i) = self.selected() else { return };
        let end = if all { self.results.len() } else { (i + count).min(self.results.len()) };
        let start = if all { 0 } else { i };
        let added: Vec<Track> = self.results[start..end].to_vec();
        let n = added.len();
        self.queue.extend(added);
        if self.queue_state.selected().is_none() && !self.queue.is_empty() {
            self.queue_state.select(Some(0));
        }
        self.info(format!("queued {n} track{}", if n == 1 { "" } else { "s" }));
        if !all {
            self.move_by(count.max(1) as isize); // step past what was added, like `dd` would
        }
    }

    fn delete_queue(&mut self, count: usize) {
        if self.pane != Pane::Queue {
            self.info("dd removes from the queue (Tab to switch)");
            return;
        }
        let Some(start) = self.selected() else { return };
        let end = (start + count).min(self.queue.len());
        let n = end - start;
        self.queue.drain(start..end);
        match self.current {
            Some(c) if (start..end).contains(&c) => {
                // the playing track left the queue; carry on from the same spot
                self.current = None;
                self.resume_at = start;
            }
            Some(c) if c >= end => self.current = Some(c - n),
            _ => {}
        }
        if self.current.is_none() && self.resume_at > end {
            self.resume_at -= n;
        }
        self.select(start);
    }

    fn clear_queue(&mut self) {
        self.queue.clear();
        self.current = None;
        self.resume_at = 0;
        self.queue_state.select(None);
    }

    fn move_item(&mut self, down: bool) {
        if self.pane != Pane::Queue {
            return;
        }
        let Some(i) = self.selected() else { return };
        let j = if down { i + 1 } else { i.wrapping_sub(1) };
        if j >= self.queue.len() {
            return;
        }
        self.queue.swap(i, j);
        self.current = match self.current {
            Some(c) if c == i => Some(j),
            Some(c) if c == j => Some(i),
            other => other,
        };
        self.select(j);
    }

    /// Shuffle what is still to come, leaving history and the playing track.
    fn shuffle(&mut self) {
        let start = self.current.map(|i| i + 1).unwrap_or(self.resume_at);
        if start >= self.queue.len() {
            return;
        }
        let mut seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e3779b97f4a7c15)
            | 1;
        let mut rand = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let tail = &mut self.queue[start..];
        for i in (1..tail.len()).rev() {
            tail.swap(i, (rand() % (i as u64 + 1)) as usize);
        }
        self.info("shuffled the rest of the queue");
    }

    fn yank(&mut self) {
        let Some(t) = self.selected_track() else { return };
        let url = t.music_url();
        if copy_to_clipboard(&url) {
            self.info(format!("yanked {url}"));
        } else {
            self.error("no clipboard tool found (install wl-clipboard)");
        }
    }

    // ----------------------------------------------------------------- input

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind == KeyEventKind::Release {
            return;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        if self.show_help {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('?')) {
                self.show_help = false;
            }
            return;
        }
        match self.mode {
            Mode::Normal => self.normal_key(key.code, ctrl),
            Mode::Search | Mode::Command => self.input_key(key.code, ctrl),
        }
    }

    fn normal_key(&mut self, code: KeyCode, ctrl: bool) {
        // second key of gg / gp / dd / yy
        if let Some(first) = self.pending.take() {
            let count = self.count.take();
            match (first, code) {
                ('g', KeyCode::Char('g')) => self.select(count.map_or(0, |n| n.saturating_sub(1))),
                ('g', KeyCode::Char('p')) => self.goto_playing(),
                ('d', KeyCode::Char('d')) => self.delete_queue(count.unwrap_or(1)),
                ('y', KeyCode::Char('y')) => self.yank(),
                _ => {}
            }
            return;
        }
        // count prefix (a leading 0 is not a count)
        if let KeyCode::Char(c @ '0'..='9') = code {
            if !ctrl && (c != '0' || self.count.is_some()) {
                let digit = c as usize - '0' as usize;
                self.count = Some((self.count.unwrap_or(0) * 10 + digit).min(9999));
                return;
            }
        }
        let count = self.count.take();
        let n = count.unwrap_or(1);
        let half = (self.page / 2).max(1) as isize;
        let full = self.page.saturating_sub(1).max(1) as isize;

        match (code, ctrl) {
            (KeyCode::Char('q'), false) => self.quit = true,
            (KeyCode::Char('?'), _) => self.show_help = true,
            (KeyCode::Esc, _) => {}

            // motion
            (KeyCode::Char('j') | KeyCode::Down, false) | (KeyCode::Char('n'), true) => {
                self.move_by(n as isize)
            }
            (KeyCode::Char('k') | KeyCode::Up, false) | (KeyCode::Char('p'), true) => {
                self.move_by(-(n as isize))
            }
            (KeyCode::Char('G'), _) => match count {
                Some(c) => self.select(c.saturating_sub(1)),
                None => self.select(self.len().saturating_sub(1)),
            },
            (KeyCode::Char('d'), true) => self.move_by(half),
            (KeyCode::Char('u'), true) => self.move_by(-half),
            (KeyCode::Char('f'), true) | (KeyCode::PageDown, _) => self.move_by(full),
            (KeyCode::Char('b'), true) | (KeyCode::PageUp, _) => self.move_by(-full),
            (KeyCode::Home, _) => self.select(0),
            (KeyCode::End, _) => self.select(self.len().saturating_sub(1)),
            (KeyCode::Char(c @ ('g' | 'd' | 'y')), false) => {
                self.pending = Some(c);
                self.count = count;
            }

            // panes
            (KeyCode::Tab | KeyCode::BackTab, _) => {
                self.pane = match self.pane {
                    Pane::Results => Pane::Queue,
                    Pane::Queue => Pane::Results,
                };
            }
            (KeyCode::Enter, _) => self.activate(),

            // transport
            (KeyCode::Char(' '), false) => self.toggle_pause(),
            (KeyCode::Char('h') | KeyCode::Left, false) => self.seek_by(-5.0 * n as f64),
            (KeyCode::Char('l') | KeyCode::Right, false) => self.seek_by(5.0 * n as f64),
            (KeyCode::Char('H') | KeyCode::Char('<'), _) => self.prev(),
            (KeyCode::Char('L') | KeyCode::Char('>'), _) => self.next(false),
            (KeyCode::Char('-'), false) => self.set_volume(self.volume - 5.0 * n as f64),
            (KeyCode::Char('+') | KeyCode::Char('='), false) => {
                self.set_volume(self.volume + 5.0 * n as f64)
            }
            (KeyCode::Char('r'), false) => {
                self.repeat = match self.repeat {
                    Repeat::Off => Repeat::All,
                    Repeat::All => Repeat::One,
                    Repeat::One => Repeat::Off,
                };
                self.info(format!("repeat: {}", self.repeat.label()));
            }
            (KeyCode::Char('s'), false) => self.shuffle(),

            // search & commands
            (KeyCode::Char('/'), false) => {
                self.mode = Mode::Search;
                self.input.clear();
            }
            (KeyCode::Char(':'), false) => {
                self.mode = Mode::Command;
                self.input.clear();
            }

            // queue
            (KeyCode::Char('a'), false) => self.append(n, false),
            (KeyCode::Char('A'), _) => self.append(0, true),
            (KeyCode::Char('D'), _) => self.clear_queue(),
            (KeyCode::Char('J'), _) => self.move_item(true),
            (KeyCode::Char('K'), _) => self.move_item(false),
            (KeyCode::Char('R'), _) => {
                if let Some(t) = self.selected_track() {
                    let seed = t.id.clone();
                    self.info("starting radio…");
                    self.fetch_radio(seed, RadioPurpose::ReplaceQueue);
                }
            }
            _ => {}
        }
    }

    fn input_key(&mut self, code: KeyCode, ctrl: bool) {
        match code {
            KeyCode::Esc => {
                self.mode = Mode::Normal;
                self.input.clear();
            }
            KeyCode::Enter => {
                let text = std::mem::take(&mut self.input);
                let mode = std::mem::replace(&mut self.mode, Mode::Normal);
                let text = text.trim();
                if text.is_empty() {
                    return;
                }
                match mode {
                    Mode::Search => self.search(text),
                    Mode::Command => self.run_command(text),
                    Mode::Normal => {}
                }
            }
            // like vim: backspacing past the start leaves the prompt
            KeyCode::Backspace => {
                if self.input.pop().is_none() {
                    self.mode = Mode::Normal;
                }
            }
            KeyCode::Char('u') if ctrl => self.input.clear(),
            KeyCode::Char('w') if ctrl => {
                let trimmed = self.input.trim_end().len();
                let cut = self.input[..trimmed].rfind(' ').map_or(0, |i| i + 1);
                self.input.truncate(cut);
            }
            KeyCode::Char(c) if !ctrl => self.input.push(c),
            _ => {}
        }
    }

    fn run_command(&mut self, line: &str) {
        let (cmd, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let rest = rest.trim();
        match cmd {
            "q" | "quit" | "exit" => self.quit = true,
            "search" | "s" if !rest.is_empty() => self.search(rest),
            "vol" | "volume" => match rest.parse::<f64>() {
                Ok(v) => self.set_volume(v),
                Err(_) => self.error("usage: :vol 0-130"),
            },
            "seek" => match parse_seek(rest) {
                Some((v, true)) => self.seek_by(v),
                Some((v, false)) => self.player.send(PlayerCmd::SeekAbs(v)),
                None => self.error("usage: :seek 90 | 1:30 | +10 | -10"),
            },
            "clear" => self.clear_queue(),
            "shuffle" => self.shuffle(),
            "next" => self.next(false),
            "prev" | "previous" => self.prev(),
            "pause" => self.player.send(PlayerCmd::SetPause(true)),
            "play" => self.on_remote(Remote::Play),
            "repeat" => {
                self.repeat = match rest {
                    "off" => Repeat::Off,
                    "all" => Repeat::All,
                    "one" => Repeat::One,
                    _ => return self.error("usage: :repeat off|all|one"),
                };
                self.info(format!("repeat: {}", self.repeat.label()));
            }
            "radio" => match rest {
                "on" => self.radio = true,
                "off" => self.radio = false,
                _ => {
                    let seed = self
                        .selected_track()
                        .or(self.playing.as_ref())
                        .map(|t| t.id.clone());
                    if let Some(seed) = seed {
                        self.info("starting radio…");
                        self.fetch_radio(seed, RadioPurpose::ReplaceQueue);
                    }
                }
            },
            "theme" => {
                let p = self.theme_path.display().to_string();
                self.info(format!("theme file: {p}"));
            }
            "help" | "h" => self.show_help = true,
            other => self.error(format!("unknown command: {other}")),
        }
    }
}

/// `90`, `1:30`, `1:02:03` are absolute; `+10` and `-10` are relative.
fn parse_seek(s: &str) -> Option<(f64, bool)> {
    let relative = s.starts_with(['+', '-']);
    let body = s.trim_start_matches('+');
    let (neg, body) = match body.strip_prefix('-') {
        Some(b) => (true, b),
        None => (false, body),
    };
    let mut secs = 0.0;
    for part in body.split(':') {
        secs = secs * 60.0 + part.parse::<f64>().ok()?;
    }
    Some((if neg { -secs } else { secs }, relative))
}

/// Try the Wayland clipboard first, then X11.
fn copy_to_clipboard(text: &str) -> bool {
    let tools: [(&str, &[&str]); 2] = [("wl-copy", &[]), ("xclip", &["-selection", "clipboard"])];
    for (bin, args) in tools {
        let Ok(mut child) = Command::new(bin)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        // reap it in the background; wl-copy lingers to serve the selection
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

    fn track(n: usize) -> Track {
        Track {
            id: format!("id{n}"),
            title: format!("Song {n}"),
            artist: "Artist".into(),
            album: None,
            duration: "3:00".into(),
            cover: None,
        }
    }

    fn app(n: usize) -> (App, UnboundedReceiver<PlayerCmd>) {
        let (player, rx) = Player::detached();
        let (tx, _msgs) = unbounded_channel();
        let mut app = App::new(
            Theme::default(),
            player,
            tx,
            Arc::new(Api::new()),
            Options { radio: false, volume: 70.0, theme_path: "/tmp/x.toml".into() },
        );
        app.results = (0..n).map(track).collect();
        app.results_state.select(Some(0));
        (app, rx)
    }

    fn keys(app: &mut App, s: &str) {
        for c in s.chars() {
            app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
        }
    }

    fn key(app: &mut App, code: KeyCode) {
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    fn ctrl(app: &mut App, c: char) {
        app.handle_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::CONTROL));
    }

    fn drain(rx: &mut UnboundedReceiver<PlayerCmd>) -> Vec<PlayerCmd> {
        let mut v = vec![];
        while let Ok(c) = rx.try_recv() {
            v.push(c);
        }
        v
    }

    fn eof(app: &mut App) {
        app.update(Msg::Mpv(MpvEvent::EndFile { reason: "eof".into(), error: None }));
    }

    #[test]
    fn motions_and_counts() {
        let (mut a, _rx) = app(20);
        keys(&mut a, "5j");
        assert_eq!(a.selected(), Some(5));
        keys(&mut a, "gg");
        assert_eq!(a.selected(), Some(0));
        keys(&mut a, "G");
        assert_eq!(a.selected(), Some(19));
        keys(&mut a, "3G");
        assert_eq!(a.selected(), Some(2));
        keys(&mut a, "12j");
        assert_eq!(a.selected(), Some(14));
        keys(&mut a, "100k");
        assert_eq!(a.selected(), Some(0));
        keys(&mut a, "7gg");
        assert_eq!(a.selected(), Some(6));
        a.page = 10;
        ctrl(&mut a, 'd');
        assert_eq!(a.selected(), Some(11));
        ctrl(&mut a, 'u');
        assert_eq!(a.selected(), Some(6));
        // a stray `g` then something else cancels, and counts reset
        keys(&mut a, "gx");
        keys(&mut a, "j");
        assert_eq!(a.selected(), Some(7));
    }

    #[test]
    fn enter_plays_from_here_and_queues_the_rest() {
        let (mut a, mut rx) = app(5);
        keys(&mut a, "2j");
        key(&mut a, KeyCode::Enter);
        assert_eq!(a.queue.len(), 3);
        assert_eq!(a.queue[0].id, "id2");
        assert_eq!(a.current, Some(0));
        assert_eq!(
            drain(&mut rx),
            vec![
                PlayerCmd::SetPause(false),
                PlayerCmd::Load("https://www.youtube.com/watch?v=id2".into())
            ]
        );
        // natural end advances
        eof(&mut a);
        assert_eq!(a.current, Some(1));
        assert!(matches!(drain(&mut rx).last(), Some(PlayerCmd::Load(u)) if u.ends_with("id3")));
        // "stop" end-files (from replacing a file) must not advance
        a.update(Msg::Mpv(MpvEvent::EndFile { reason: "stop".into(), error: None }));
        assert_eq!(a.current, Some(1));
        eof(&mut a);
        eof(&mut a);
        // end of queue, radio off: stops quietly
        assert_eq!(a.playing, None);
        assert_eq!(a.current, None);
    }

    #[test]
    fn repeat_modes() {
        let (mut a, mut rx) = app(2);
        key(&mut a, KeyCode::Enter);
        drain(&mut rx);
        keys(&mut a, "r"); // all
        eof(&mut a);
        eof(&mut a); // wraps
        assert_eq!(a.current, Some(0));
        keys(&mut a, "r"); // one
        drain(&mut rx);
        eof(&mut a);
        assert_eq!(a.current, Some(0));
        assert!(matches!(drain(&mut rx).last(), Some(PlayerCmd::Load(u)) if u.ends_with("id0")));
    }

    #[test]
    fn previous_restarts_after_a_few_seconds() {
        let (mut a, mut rx) = app(3);
        keys(&mut a, "j");
        key(&mut a, KeyCode::Enter);
        eof(&mut a);
        drain(&mut rx);
        a.update(Msg::Mpv(MpvEvent::Time(10.0)));
        keys(&mut a, "H");
        assert_eq!(drain(&mut rx), vec![PlayerCmd::SeekAbs(0.0)]);
        assert_eq!(a.current, Some(1));
        a.update(Msg::Mpv(MpvEvent::Time(1.0)));
        keys(&mut a, "H");
        assert_eq!(a.current, Some(0));
    }

    #[test]
    fn queue_editing() {
        let (mut a, mut rx) = app(6);
        keys(&mut a, "A");
        assert_eq!(a.queue.len(), 6);
        key(&mut a, KeyCode::Tab);
        assert_eq!(a.pane, Pane::Queue);
        keys(&mut a, "2j");
        key(&mut a, KeyCode::Enter); // play index 2
        drain(&mut rx);
        assert_eq!(a.current, Some(2));

        // delete something before the playing track: index follows it
        keys(&mut a, "gg");
        keys(&mut a, "dd");
        assert_eq!(a.queue.len(), 5);
        assert_eq!(a.current, Some(1));
        assert_eq!(a.queue[1].id, "id2");

        // move the playing track down: current follows
        keys(&mut a, "j"); // select the playing item
        keys(&mut a, "J");
        assert_eq!(a.current, Some(2));
        assert_eq!(a.queue[2].id, "id2");
        assert_eq!(a.selected(), Some(2));
        keys(&mut a, "K");
        assert_eq!(a.current, Some(1));

        // delete the playing track itself: it keeps playing, next goes on from there
        keys(&mut a, "dd");
        assert_eq!(a.current, None);
        assert!(a.playing.is_some());
        eof(&mut a);
        assert!(matches!(drain(&mut rx).last(), Some(PlayerCmd::Load(u)) if u.ends_with("id3")));

        keys(&mut a, "D");
        assert!(a.queue.is_empty());
        keys(&mut a, "dd"); // nothing to delete: no panic
    }

    #[test]
    fn counted_delete_and_append() {
        let (mut a, _rx) = app(8);
        keys(&mut a, "3a");
        assert_eq!(a.queue.len(), 3);
        assert_eq!(a.selected(), Some(3)); // stepped past them
        key(&mut a, KeyCode::Tab);
        keys(&mut a, "2dd");
        assert_eq!(a.queue.len(), 1);
    }

    #[test]
    fn errors_skip_ahead_then_give_up() {
        let (mut a, mut rx) = app(6);
        key(&mut a, KeyCode::Enter);
        drain(&mut rx);
        let err = |a: &mut App| {
            a.update(Msg::Mpv(MpvEvent::EndFile { reason: "error".into(), error: Some("nope".into()) }))
        };
        err(&mut a);
        assert_eq!(a.current, Some(1));
        err(&mut a);
        assert_eq!(a.current, Some(2));
        err(&mut a); // third in a row: stop
        assert_eq!(a.playing, None);
        assert!(a.status.as_ref().is_some_and(|s| s.error));
        // a successful load resets the counter
        a.current = None;
        a.resume_at = 0;
        keys(&mut a, " ");
        a.update(Msg::Mpv(MpvEvent::FileLoaded));
        assert_eq!(a.errors, 0);
    }

    #[test]
    fn stale_search_results_are_ignored() {
        let (mut a, _rx) = app(0);
        a.search_seq = 2;
        a.update(Msg::SearchDone { seq: 1, query: "old".into(), result: Ok(vec![track(9)]) });
        assert!(a.results.is_empty());
        a.update(Msg::SearchDone { seq: 2, query: "new".into(), result: Ok(vec![track(1), track(2)]) });
        assert_eq!(a.results.len(), 2);
        assert_eq!(a.selected(), Some(0));
        assert_eq!(a.last_query, "new");
    }

    #[test]
    fn radio_autoplay_appends_only_new_tracks() {
        let (mut a, mut rx) = app(2);
        key(&mut a, KeyCode::Enter);
        drain(&mut rx);
        a.update(Msg::RadioDone {
            purpose: RadioPurpose::Autoplay,
            result: Ok(vec![track(1), track(7), track(8)]), // id1 is already queued
        });
        assert_eq!(a.queue.len(), 4);
        assert_eq!(a.current, Some(2));
        assert!(matches!(drain(&mut rx).last(), Some(PlayerCmd::Load(u)) if u.ends_with("id7")));
    }

    #[test]
    fn commands() {
        let (mut a, mut rx) = app(1);
        keys(&mut a, ":vol 40");
        key(&mut a, KeyCode::Enter);
        assert_eq!(drain(&mut rx), vec![PlayerCmd::SetVolume(40.0)]);
        keys(&mut a, ":vol 900");
        key(&mut a, KeyCode::Enter);
        assert_eq!(drain(&mut rx), vec![PlayerCmd::SetVolume(130.0)]);
        // seeking needs something playing for the relative form
        key(&mut a, KeyCode::Enter);
        drain(&mut rx);
        keys(&mut a, ":seek 1:30");
        key(&mut a, KeyCode::Enter);
        assert_eq!(drain(&mut rx), vec![PlayerCmd::SeekAbs(90.0)]);
        keys(&mut a, ":seek -10");
        key(&mut a, KeyCode::Enter);
        assert_eq!(drain(&mut rx), vec![PlayerCmd::SeekRel(-10.0)]);
        keys(&mut a, ":bogus");
        key(&mut a, KeyCode::Enter);
        assert!(a.status.as_ref().is_some_and(|s| s.error));
        keys(&mut a, ":q");
        key(&mut a, KeyCode::Enter);
        assert!(a.quit);
    }

    #[test]
    fn prompt_editing() {
        let (mut a, _rx) = app(0);
        keys(&mut a, ":");
        assert_eq!(a.mode, Mode::Command);
        keys(&mut a, "hello big world");
        ctrl(&mut a, 'w');
        assert_eq!(a.input, "hello big ");
        ctrl(&mut a, 'u');
        assert_eq!(a.input, "");
        key(&mut a, KeyCode::Backspace); // on empty: leaves the prompt
        assert_eq!(a.mode, Mode::Normal);
        keys(&mut a, "/abc");
        key(&mut a, KeyCode::Esc);
        assert_eq!((a.mode, a.input.as_str()), (Mode::Normal, ""));
    }

    #[test]
    fn transport_keys() {
        let (mut a, mut rx) = app(3);
        // space with nothing playing and an empty queue only informs
        keys(&mut a, " ");
        assert!(drain(&mut rx).is_empty());
        key(&mut a, KeyCode::Enter);
        drain(&mut rx);
        keys(&mut a, "3l");
        keys(&mut a, "h");
        keys(&mut a, " ");
        keys(&mut a, "-");
        keys(&mut a, "2+");
        assert_eq!(
            drain(&mut rx),
            vec![
                PlayerCmd::SeekRel(15.0),
                PlayerCmd::SeekRel(-5.0),
                PlayerCmd::TogglePause,
                PlayerCmd::SetVolume(65.0),
                PlayerCmd::SetVolume(75.0),
            ]
        );
    }

    #[test]
    fn remote_controls() {
        let (mut a, mut rx) = app(3);
        key(&mut a, KeyCode::Enter);
        drain(&mut rx);
        a.update(Msg::Remote(Remote::Next));
        assert_eq!(a.current, Some(1));
        a.update(Msg::Remote(Remote::Pause));
        a.update(Msg::Remote(Remote::SetVolume(0.5)));
        let c = drain(&mut rx);
        assert!(c.contains(&PlayerCmd::SetPause(true)));
        assert!(c.contains(&PlayerCmd::SetVolume(50.0)));
        a.update(Msg::Remote(Remote::Stop));
        assert_eq!(a.playing, None);
    }

    #[test]
    fn shuffle_keeps_history_and_playing_track() {
        let (mut a, _rx) = app(30);
        keys(&mut a, "A");
        key(&mut a, KeyCode::Tab);
        keys(&mut a, "5j");
        key(&mut a, KeyCode::Enter);
        let before: Vec<String> = a.queue.iter().map(|t| t.id.clone()).collect();
        keys(&mut a, "s");
        let after: Vec<String> = a.queue.iter().map(|t| t.id.clone()).collect();
        assert_eq!(before[..=5], after[..=5]);
        let (mut b, mut c) = (before[6..].to_vec(), after[6..].to_vec());
        assert_ne!(b, c, "24 items should not stay in order");
        b.sort();
        c.sort();
        assert_eq!(b, c);
    }

    #[test]
    fn direct_sources_pass_through_to_mpv() {
        let t = Track::direct("/music/Some Song.flac");
        assert_eq!((t.title.as_str(), t.url()), ("Some Song", "/music/Some Song.flac".to_string()));
        let t = Track::direct("song.mp3");
        assert_eq!(t.url(), "./song.mp3");
        let t = Track::direct("https://example.com/a/b.ogg");
        assert_eq!((t.title.as_str(), t.url()), ("b", "https://example.com/a/b.ogg".to_string()));
        // a real video id still becomes a YouTube link
        assert_eq!(track(1).url(), "https://www.youtube.com/watch?v=id1");
        let (mut a, mut rx) = app(0);
        a.play_now(vec![Track::direct("/x/y.wav")]);
        assert!(matches!(drain(&mut rx).last(), Some(PlayerCmd::Load(u)) if u == "/x/y.wav"));
        assert_eq!(a.current, Some(0));
    }

    #[test]
    fn parse_seek_forms() {
        assert_eq!(parse_seek("90"), Some((90.0, false)));
        assert_eq!(parse_seek("1:30"), Some((90.0, false)));
        assert_eq!(parse_seek("1:02:03"), Some((3723.0, false)));
        assert_eq!(parse_seek("+10"), Some((10.0, true)));
        assert_eq!(parse_seek("-10"), Some((-10.0, true)));
        assert_eq!(parse_seek("x"), None);
    }
}
