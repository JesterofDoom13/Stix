//! The theme is a small TOML file that something else (Noctalia, here)
//! regenerates whenever the colour scheme changes. We watch it and swap
//! colours live.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use ratatui::style::Color;
use serde::Deserialize;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::msg::Msg;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    /// Window background (`surface`).
    pub bg: Color,
    /// Bars and panels (`surface_container`).
    pub bg_alt: Color,
    /// Selected rows (`surface_container_high`).
    pub bg_hi: Color,
    /// Popups (`surface_container_highest`).
    pub bg_top: Color,
    pub fg: Color,
    pub fg_dim: Color,
    pub muted: Color,
    pub accent: Color,
    pub accent2: Color,
    pub accent3: Color,
    pub accent_container: Color,
    pub error: Color,
    /// Leave the main background to the terminal, so window opacity works.
    pub transparent: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            bg: Color::Rgb(0x14, 0x14, 0x1c),
            bg_alt: Color::Rgb(0x1b, 0x1b, 0x26),
            bg_hi: Color::Rgb(0x23, 0x23, 0x31),
            bg_top: Color::Rgb(0x2c, 0x2c, 0x3d),
            fg: Color::Rgb(0xd9, 0xdc, 0xe8),
            fg_dim: Color::Rgb(0xa0, 0xa4, 0xb8),
            muted: Color::Rgb(0x5b, 0x60, 0x78),
            accent: Color::Rgb(0x8a, 0xad, 0xf4),
            accent2: Color::Rgb(0xa6, 0xda, 0x95),
            accent3: Color::Rgb(0xc6, 0xa0, 0xf6),
            accent_container: Color::Rgb(0x3b, 0x4a, 0x7a),
            error: Color::Rgb(0xed, 0x87, 0x96),
            transparent: true,
        }
    }
}

#[derive(Deserialize, Default)]
struct Raw {
    #[serde(default)]
    colors: RawColors,
    #[serde(default)]
    options: RawOptions,
}

/// Key names are Material You role names, the same ones Noctalia exposes.
#[derive(Deserialize, Default)]
struct RawColors {
    surface: Option<String>,
    surface_container: Option<String>,
    surface_container_high: Option<String>,
    surface_container_highest: Option<String>,
    on_surface: Option<String>,
    on_surface_variant: Option<String>,
    outline: Option<String>,
    primary: Option<String>,
    secondary: Option<String>,
    tertiary: Option<String>,
    primary_container: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize, Default)]
struct RawOptions {
    transparent: Option<bool>,
}

fn pick(value: &Option<String>, name: &str, default: Color) -> Result<Color> {
    match value {
        None => Ok(default),
        Some(s) => parse_color(s).with_context(|| format!("colors.{name} = {s:?}")),
    }
}

pub fn parse_color(s: &str) -> Result<Color> {
    let h = s.trim().trim_start_matches('#');
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16);
    if !h.is_ascii() {
        bail!("not a hex colour");
    }
    match h.len() {
        // #rrggbb, or #rrggbbaa (alpha ignored)
        6 | 8 => Ok(Color::Rgb(byte(0)?, byte(2)?, byte(4)?)),
        3 => {
            let n = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).map(|v| v * 17);
            Ok(Color::Rgb(n(0)?, n(1)?, n(2)?))
        }
        _ => bail!("expected #rrggbb"),
    }
}

impl Theme {
    pub fn from_toml(text: &str) -> Result<Self> {
        let raw: Raw = toml::from_str(text).context("invalid TOML")?;
        let d = Theme::default();
        let c = &raw.colors;
        Ok(Theme {
            bg: pick(&c.surface, "surface", d.bg)?,
            bg_alt: pick(&c.surface_container, "surface_container", d.bg_alt)?,
            bg_hi: pick(&c.surface_container_high, "surface_container_high", d.bg_hi)?,
            bg_top: pick(
                &c.surface_container_highest,
                "surface_container_highest",
                d.bg_top,
            )?,
            fg: pick(&c.on_surface, "on_surface", d.fg)?,
            fg_dim: pick(&c.on_surface_variant, "on_surface_variant", d.fg_dim)?,
            muted: pick(&c.outline, "outline", d.muted)?,
            accent: pick(&c.primary, "primary", d.accent)?,
            accent2: pick(&c.secondary, "secondary", d.accent2)?,
            accent3: pick(&c.tertiary, "tertiary", d.accent3)?,
            accent_container: pick(&c.primary_container, "primary_container", d.accent_container)?,
            error: pick(&c.error, "error", d.error)?,
            transparent: raw.options.transparent.unwrap_or(d.transparent),
        })
    }

    pub fn to_toml(&self) -> String {
        let h = |c: Color| match c {
            Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
            _ => "#000000".into(),
        };
        format!(
            "[colors]\n\
             surface = \"{}\"\n\
             surface_container = \"{}\"\n\
             surface_container_high = \"{}\"\n\
             surface_container_highest = \"{}\"\n\
             on_surface = \"{}\"\n\
             on_surface_variant = \"{}\"\n\
             outline = \"{}\"\n\
             primary = \"{}\"\n\
             secondary = \"{}\"\n\
             tertiary = \"{}\"\n\
             primary_container = \"{}\"\n\
             error = \"{}\"\n\
             \n\
             [options]\n\
             transparent = {}\n",
            h(self.bg),
            h(self.bg_alt),
            h(self.bg_hi),
            h(self.bg_top),
            h(self.fg),
            h(self.fg_dim),
            h(self.muted),
            h(self.accent),
            h(self.accent2),
            h(self.accent3),
            h(self.accent_container),
            h(self.error),
            self.transparent,
        )
    }
}

/// Default location: where the Noctalia template writes it.
pub fn default_path() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("noctalia/generated/lyre.toml")
}

/// `Ok(None)` when the file does not exist (yet).
pub fn load(path: &Path) -> Result<Option<Theme>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Theme::from_toml(&text).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// Watch `path` and send a [`Msg::Theme`] whenever it changes.
///
/// The *directory* is watched, not the file: generators usually replace the
/// file (write + rename), which a direct file watch would lose track of. The
/// directory is created if needed so the watch works before the first
/// generation. Keep the returned watcher alive.
pub fn watch(path: PathBuf, tx: UnboundedSender<Msg>) -> Result<RecommendedWatcher> {
    let dir = path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    let file_name = path.file_name().map(|n| n.to_owned());

    let (ping_tx, mut ping_rx) = unbounded_channel::<()>();
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        let Ok(event) = res else { return };
        if matches!(event.kind, EventKind::Access(_)) {
            return;
        }
        if event.paths.iter().any(|p| p.file_name() == file_name.as_deref()) {
            let _ = ping_tx.send(());
        }
    })?;
    watcher.watch(&dir, RecursiveMode::NonRecursive)?;

    // Debounce: a write is often several events, and some tools truncate
    // before writing, so wait for things to settle before reading.
    let mut last: Option<Theme> = load(&path).ok().flatten();
    tokio::spawn(async move {
        while ping_rx.recv().await.is_some() {
            tokio::time::sleep(Duration::from_millis(60)).await;
            while ping_rx.try_recv().is_ok() {}
            match load(&path) {
                Ok(Some(theme)) => {
                    if last.as_ref() != Some(&theme) {
                        last = Some(theme.clone());
                        if tx.send(Msg::Theme(theme)).is_err() {
                            break;
                        }
                    }
                }
                Ok(None) => {} // removed; keep what we have
                Err(e) => {
                    if tx.send(Msg::ThemeError(format!("{e:#}"))).is_err() {
                        break;
                    }
                }
            }
        }
    });
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_colours() {
        assert_eq!(parse_color("#ff8000").unwrap(), Color::Rgb(255, 128, 0));
        assert_eq!(parse_color("ff8000").unwrap(), Color::Rgb(255, 128, 0));
        assert_eq!(parse_color("#ff8000cc").unwrap(), Color::Rgb(255, 128, 0));
        assert_eq!(parse_color("#f80").unwrap(), Color::Rgb(255, 136, 0));
        assert!(parse_color("#12345").is_err());
        assert!(parse_color("#gg0000").is_err());
        assert!(parse_color("é").is_err());
    }

    #[test]
    fn missing_keys_fall_back_to_defaults() {
        let t = Theme::from_toml("[colors]\nprimary = \"#010203\"\n").unwrap();
        assert_eq!(t.accent, Color::Rgb(1, 2, 3));
        assert_eq!(t.bg, Theme::default().bg);
        assert!(t.transparent);
        let t = Theme::from_toml("[options]\ntransparent = false\n").unwrap();
        assert!(!t.transparent);
        assert_eq!(Theme::from_toml("").unwrap(), Theme::default());
    }

    #[test]
    fn bad_colour_names_the_key() {
        let e = Theme::from_toml("[colors]\nerror = \"nope\"\n").unwrap_err();
        assert!(format!("{e:#}").contains("colors.error"), "{e:#}");
    }

    #[test]
    fn roundtrips_through_toml() {
        let t = Theme::default();
        assert_eq!(Theme::from_toml(&t.to_toml()).unwrap(), t);
    }

    #[tokio::test]
    async fn watcher_picks_up_writes_and_atomic_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("generated/lyre.toml"); // dir doesn't exist yet
        let (tx, mut rx) = unbounded_channel();
        let _w = watch(path.clone(), tx).unwrap();

        std::fs::write(&path, "[colors]\nprimary = \"#112233\"\n").unwrap();
        let got = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .expect("timed out waiting for first theme");
        match got {
            Some(Msg::Theme(t)) => assert_eq!(t.accent, Color::Rgb(0x11, 0x22, 0x33)),
            other => panic!("unexpected {other:?}"),
        }

        // write-then-rename, the way most generators do it
        let tmp = dir.path().join("generated/.tmp");
        std::fs::write(&tmp, "[colors]\nprimary = \"#445566\"\n").unwrap();
        std::fs::rename(&tmp, &path).unwrap();
        let got = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .expect("timed out waiting for replaced theme");
        match got {
            Some(Msg::Theme(t)) => assert_eq!(t.accent, Color::Rgb(0x44, 0x55, 0x66)),
            other => panic!("unexpected {other:?}"),
        }

        // garbage is reported, not applied
        std::fs::write(&path, "[colors]\nprimary = \"zzz\"\n").unwrap();
        let got = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .expect("timed out waiting for error");
        assert!(matches!(got, Some(Msg::ThemeError(_))), "{got:?}");
    }
}
