use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Margin, Position, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols;
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Cell, Clear, LineGauge, Padding, Paragraph, Row, Table,
};

use crate::app::{App, Mode, Pane, Track};
use crate::theme::Theme;

/// Two panes side by side when there is room, one otherwise.
const WIDE: u16 = 100;

pub fn draw(f: &mut Frame, app: &mut App) {
    let t = app.theme;
    let area = f.area();
    f.render_widget(Block::new().style(base(&t)), area);

    let [body, now, status] = Layout::vertical([
        Constraint::Min(3),
        Constraint::Length(4),
        Constraint::Length(1),
    ])
    .areas(area);

    if body.width >= WIDE {
        let [left, right] =
            Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(body);
        draw_pane(f, app, left, Pane::Results);
        draw_pane(f, app, right, Pane::Queue);
    } else {
        draw_pane(f, app, body, app.pane);
    }
    draw_now_playing(f, app, now);
    draw_status(f, app, status);
    if app.show_help {
        draw_help(f, &t, area);
    }
}

fn base(t: &Theme) -> Style {
    Style::new()
        .fg(t.fg)
        .bg(if t.transparent { Color::Reset } else { t.bg })
}

fn fmt_time(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    let (h, m, s) = (s / 3600, (s / 60) % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn draw_pane(f: &mut Frame, app: &mut App, area: Rect, pane: Pane) {
    let t = app.theme;
    let focused = app.pane == pane;
    if focused {
        // rows inside the border, for page motions
        app.page = area.height.saturating_sub(2) as usize;
    }

    let (tracks, selected): (&Vec<Track>, Option<usize>) = match pane {
        Pane::Results => (&app.results, app.results_state.selected()),
        Pane::Queue => (&app.queue, app.queue_state.selected()),
    };

    let block = make_block(&t, focused, &title_for(app, pane));

    if tracks.is_empty() {
        let hint = match pane {
            Pane::Results => "press / to search YouTube Music",
            Pane::Queue => "empty · Enter plays a result, a queues it",
        };
        let inner = block.inner(area);
        f.render_widget(block, area);
        // roughly centred vertically
        let hint_area = Rect { y: inner.y + inner.height / 2, height: 1.min(inner.height), ..inner };
        f.render_widget(
            Paragraph::new(hint)
                .style(Style::new().fg(t.muted))
                .alignment(Alignment::Center),
            hint_area,
        );
        return;
    }

    let playing_id = app.playing.as_ref().map(|p| p.id.as_str());
    let rows: Vec<Row> = tracks
        .iter()
        .enumerate()
        .map(|(i, track)| {
            let is_playing = match pane {
                Pane::Queue => app.current == Some(i),
                Pane::Results => playing_id == Some(track.id.as_str()),
            };
            let bar = if focused && selected == Some(i) {
                Span::styled("▌", Style::new().fg(t.accent))
            } else {
                Span::raw(" ")
            };
            let marker = if is_playing {
                Span::styled(if app.paused { "‖" } else { "▶" }, Style::new().fg(t.accent2))
            } else {
                Span::raw(" ")
            };
            let title_style = if is_playing {
                Style::new().fg(t.accent2).add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(t.fg)
            };
            Row::new(vec![
                Cell::from(bar),
                Cell::from(marker),
                Cell::from(Span::styled(track.title.clone(), title_style)),
                Cell::from(Span::styled(track.artist.clone(), Style::new().fg(t.fg_dim))),
                Cell::from(
                    Line::from(Span::styled(track.duration.clone(), Style::new().fg(t.muted)))
                        .right_aligned(),
                ),
            ])
        })
        .collect();

    let highlight = if focused {
        Style::new().bg(t.bg_hi)
    } else {
        Style::new().bg(t.bg_alt)
    };
    let table = Table::new(
        rows,
        [
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Fill(3),
            Constraint::Fill(2),
            Constraint::Length(5),
        ],
    )
    .column_spacing(1)
    .row_highlight_style(highlight)
    .block(block);

    match pane {
        Pane::Results => f.render_stateful_widget(table, area, &mut app.results_state),
        Pane::Queue => f.render_stateful_widget(table, area, &mut app.queue_state),
    }
}

fn title_for(app: &App, pane: Pane) -> String {
    match pane {
        Pane::Results if app.searching => " Results · searching… ".into(),
        Pane::Results if app.last_query.is_empty() => " Results ".into(),
        Pane::Results => format!(" Results · “{}” ({}) ", app.last_query, app.results.len()),
        Pane::Queue => format!(" Queue ({}) ", app.queue.len()),
    }
}

fn make_block<'a>(t: &Theme, focused: bool, title: &str) -> Block<'a> {
    let title_style = if focused {
        Style::new().fg(t.accent).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(t.fg_dim)
    };
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(if focused { t.accent } else { t.muted }))
        .title(Line::from(title.to_string()).style(title_style))
}

fn draw_now_playing(f: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;
    let block = Block::new()
        .style(Style::new().fg(t.fg).bg(t.bg_alt))
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    f.render_widget(block, area);
    let [l1, l2, l3, l4] = Layout::vertical([Constraint::Length(1); 4]).areas(inner);

    let Some(track) = &app.playing else {
        f.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled("♪ ", Style::new().fg(t.muted)),
                Span::styled("nothing playing", Style::new().fg(t.muted)),
            ])),
            l1,
        );
        draw_info(f, app, l4);
        return;
    };

    // title line, with a state tag on the right
    let state = if app.loading {
        Some(("loading…", t.accent3))
    } else if app.buffering {
        Some(("buffering…", t.accent3))
    } else if app.paused {
        Some(("paused", t.accent2))
    } else {
        None
    };
    let icon = if app.paused { "‖ " } else { "▶ " };
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(icon, Style::new().fg(t.accent2)),
            Span::styled(track.title.clone(), Style::new().fg(t.fg).add_modifier(Modifier::BOLD)),
        ])),
        l1,
    );
    if let Some((text, color)) = state {
        f.render_widget(
            Paragraph::new(Span::styled(text, Style::new().fg(color))).alignment(Alignment::Right),
            l1,
        );
    }

    let mut sub = vec![Span::styled(track.artist.clone(), Style::new().fg(t.accent))];
    if let Some(album) = &track.album {
        sub.push(Span::styled("  ·  ", Style::new().fg(t.muted)));
        sub.push(Span::styled(album.clone(), Style::new().fg(t.fg_dim)));
    }
    f.render_widget(Paragraph::new(Line::from(sub)), l2);

    // progress
    let total = app.duration;
    let ratio = match total {
        Some(d) if d > 0.0 => (app.time / d).clamp(0.0, 1.0),
        _ => 0.0,
    };
    let [left, bar, right] = Layout::horizontal([
        Constraint::Length(8),
        Constraint::Fill(1),
        Constraint::Length(8),
    ])
    .areas(l3);
    f.render_widget(
        Paragraph::new(fmt_time(app.time)).style(Style::new().fg(t.fg_dim)),
        left,
    );
    f.render_widget(
        LineGauge::default()
            .filled_style(Style::new().fg(t.accent))
            .unfilled_style(Style::new().fg(t.muted))
            .filled_symbol(symbols::line::THICK_HORIZONTAL)
            .unfilled_symbol(symbols::line::HORIZONTAL)
            .label("")
            .ratio(ratio),
        bar,
    );
    f.render_widget(
        Paragraph::new(total.map_or("--:--".into(), fmt_time))
            .style(Style::new().fg(t.fg_dim))
            .alignment(Alignment::Right),
        right,
    );
    draw_info(f, app, l4);
}

fn draw_info(f: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;
    let dim = Style::new().fg(t.muted);
    let val = Style::new().fg(t.fg_dim);
    let line = Line::from(vec![
        Span::styled("vol ", dim),
        Span::styled(format!("{:.0}%", app.volume), val),
        Span::styled("   repeat ", dim),
        Span::styled(app.repeat.label(), val),
        Span::styled("   radio ", dim),
        Span::styled(if app.radio { "on" } else { "off" }, val),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

fn draw_status(f: &mut Frame, app: &App, area: Rect) {
    let t = app.theme;
    let (badge, color) = match app.mode {
        Mode::Normal => (" NORMAL ", t.accent),
        Mode::Search => (" SEARCH ", t.accent3),
        Mode::Command => (" COMMAND ", t.accent2),
    };
    let badge_w = badge.len() as u16;
    let hint = "? help ";
    let [b, mid, r] = Layout::horizontal([
        Constraint::Length(badge_w),
        Constraint::Fill(1),
        Constraint::Length(hint.len() as u16),
    ])
    .areas(area);

    f.render_widget(
        Paragraph::new(Span::styled(
            badge,
            Style::new().fg(t.bg).bg(color).add_modifier(Modifier::BOLD),
        )),
        b,
    );
    f.render_widget(Paragraph::new(hint).style(Style::new().fg(t.muted)), r);

    let mid_area = mid.inner(Margin { horizontal: 1, vertical: 0 });
    match app.mode {
        Mode::Search | Mode::Command => {
            let prompt = if app.mode == Mode::Search { "/" } else { ":" };
            let line = Line::from(vec![
                Span::styled(prompt, Style::new().fg(color).add_modifier(Modifier::BOLD)),
                Span::styled(app.input.clone(), Style::new().fg(t.fg)),
            ]);
            let x = mid_area.x + line.width() as u16;
            f.render_widget(Paragraph::new(line), mid_area);
            f.set_cursor_position(Position::new(x.min(mid_area.right().saturating_sub(1)), mid_area.y));
        }
        Mode::Normal => {
            let mut spans = Vec::new();
            let mut keys = String::new();
            if let Some(c) = app.count {
                keys.push_str(&c.to_string());
            }
            if let Some(p) = app.pending {
                keys.push(p);
            }
            if !keys.is_empty() {
                spans.push(Span::styled(
                    format!("{keys}  "),
                    Style::new().fg(t.accent2).add_modifier(Modifier::BOLD),
                ));
            }
            if let Some(s) = &app.status {
                let c = if s.error { t.error } else { t.fg_dim };
                spans.push(Span::styled(s.text.clone(), Style::new().fg(c)));
            }
            f.render_widget(Paragraph::new(Line::from(spans)), mid_area);
        }
    }
}

const HELP: &[(&str, &str)] = &[
    ("j k  ↓ ↑", "move (5j, 12k)"),
    ("gg G  3G", "top, bottom, line"),
    ("Ctrl-d Ctrl-u", "half page"),
    ("Tab", "switch Results / Queue"),
    ("Enter", "play (a result: from here on)"),
    ("Space", "pause / resume"),
    ("h l  ← →", "seek 5s (3l = 15s)"),
    ("H L  < >", "previous / next track"),
    ("- +", "volume"),
    ("/", "search YouTube Music"),
    (":", "command (:vol :seek :repeat :q)"),
    ("a  A", "queue track(s) / all results"),
    ("dd  D", "remove from queue / clear"),
    ("J K", "move queue item down / up"),
    ("gp", "jump to playing track"),
    ("R", "radio from this track"),
    ("r  s", "cycle repeat / shuffle"),
    ("yy", "copy link"),
    ("q", "quit"),
];

fn draw_help(f: &mut Frame, t: &Theme, area: Rect) {
    let w = 56.min(area.width.saturating_sub(2));
    let h = (HELP.len() as u16 + 2).min(area.height.saturating_sub(2));
    let [_, mid, _] = Layout::vertical([Constraint::Fill(1), Constraint::Length(h), Constraint::Fill(1)]).areas(area);
    let [_, popup, _] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(w), Constraint::Fill(1)]).areas(mid);

    let lines: Vec<Line> = HELP
        .iter()
        .map(|(k, d)| {
            Line::from(vec![
                Span::styled(format!(" {k:<14}"), Style::new().fg(t.accent).add_modifier(Modifier::BOLD)),
                Span::styled((*d).to_string(), Style::new().fg(t.fg)),
            ])
        })
        .collect();
    f.render_widget(Clear, popup);
    f.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(Style::new().fg(t.accent))
                .style(Style::new().bg(t.bg_top).fg(t.fg))
                .title(Line::from(" keys ").style(Style::new().fg(t.accent).add_modifier(Modifier::BOLD))),
        ),
        popup,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
    use tokio::sync::mpsc::unbounded_channel;

    use crate::api::Api;
    use crate::app::Options;
    use crate::msg::Msg;
    use crate::player::{MpvEvent, Player};

    fn demo() -> App {
        let (player, _rx) = Player::detached();
        let (tx, _msgs) = unbounded_channel();
        let mut app = App::new(
            Theme::default(),
            player,
            tx,
            Arc::new(Api::new()),
            Options { radio: true, volume: 70.0, theme_path: "/tmp/lyre.toml".into() },
        );
        let tracks: Vec<Track> = [
            ("Around the World", "Daft Punk", "Homework", "3:49"),
            ("One More Time", "Daft Punk", "Discovery", "5:20"),
            ("Harder, Better, Faster, Stronger", "Daft Punk", "Discovery", "3:44"),
            ("Get Lucky", "Daft Punk, Pharrell Williams", "Random Access Memories", "6:09"),
            ("Instant Crush", "Daft Punk, Julian Casablancas", "Random Access Memories", "5:37"),
        ]
        .iter()
        .enumerate()
        .map(|(i, (t, a, al, d))| Track {
            id: format!("id{i}"),
            title: t.to_string(),
            artist: a.to_string(),
            album: Some(al.to_string()),
            duration: d.to_string(),
            cover: None,
        })
        .collect();
        app.update(Msg::SearchDone { seq: 0, query: "daft punk".into(), result: Ok(tracks) });
        app
    }

    fn press(app: &mut App, c: KeyCode) {
        app.handle_key(KeyEvent::new(c, KeyModifiers::NONE));
    }

    fn render(app: &mut App, w: u16, h: u16) -> Buffer {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        term.draw(|f| draw(f, app)).unwrap();
        term.backend().buffer().clone()
    }

    fn text(buf: &Buffer) -> String {
        let a = buf.area;
        (0..a.height)
            .map(|y| {
                (0..a.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn wide_layout_shows_both_panes() {
        let mut app = demo();
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Char('j'));
        press(&mut app, KeyCode::Enter); // play #3 and queue the rest
        app.update(Msg::Mpv(MpvEvent::FileLoaded));
        app.update(Msg::Mpv(MpvEvent::Duration(Some(224.0))));
        app.update(Msg::Mpv(MpvEvent::Time(83.0)));
        let out = text(&render(&mut app, 110, 18));
        println!("{out}");
        assert!(out.contains("Results · “daft punk” (5)"));
        assert!(out.contains("Queue (3)"));
        assert!(out.contains("1:23"));
        assert!(out.contains("3:44"));
        assert!(out.contains("NORMAL"));
        assert!(out.contains("vol 70%"));
    }

    #[test]
    fn narrow_layout_shows_the_focused_pane_only() {
        let mut app = demo();
        let out = text(&render(&mut app, 60, 14));
        println!("{out}");
        assert!(out.contains("Results"));
        assert!(!out.contains("Queue ("));
        press(&mut app, KeyCode::Tab);
        let out = text(&render(&mut app, 60, 14));
        println!("{out}");
        assert!(out.contains("Queue (0)"));
        assert!(out.contains("empty"));
    }

    #[test]
    fn prompt_help_and_tiny_terminals_do_not_panic() {
        let mut app = demo();
        press(&mut app, KeyCode::Char('/'));
        for c in "hello".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        let out = text(&render(&mut app, 80, 12));
        println!("{out}");
        assert!(out.contains("SEARCH"));
        assert!(out.contains("/hello"));
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('?'));
        println!("{}", text(&render(&mut app, 80, 26)));
        for (w, h) in [(1, 1), (10, 3), (20, 5), (30, 8), (200, 60)] {
            render(&mut app, w, h);
        }
    }

    #[test]
    fn a_new_theme_changes_colours_on_the_next_frame() {
        let mut app = demo();
        let before = render(&mut app, 100, 16);
        let badge = (1u16, before.area.height - 1); // inside " NORMAL "
        assert_eq!(before[badge].bg, Theme::default().accent);

        let mut t = Theme::default();
        t.accent = Color::Rgb(255, 0, 128);
        t.transparent = false;
        t.bg = Color::Rgb(10, 20, 30);
        app.update(Msg::Theme(t));
        let after = render(&mut app, 100, 16);
        assert_eq!(after[badge].bg, Color::Rgb(255, 0, 128));
        // opaque mode paints the background; transparent mode leaves it to the terminal
        assert_eq!(after[(40u16, 3u16)].bg, Color::Rgb(10, 20, 30));
        assert_eq!(before[(40u16, 3u16)].bg, Color::Reset);
    }
}
