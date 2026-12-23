//! Read-only view of the same mixer and browser sessions as the web console.
use crate::State;
use ratatui::{
    Frame,
    layout::{Constraint::Length, Layout, Margin, Rect},
    style::{Color, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Sparkline},
};
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

// Indexed colors keep text and highlights distinct on macOS Terminal.
pub(crate) const BG: Color = Color::Indexed(233);
pub(crate) const PANEL: Color = Color::Indexed(235);
pub(crate) const TEAL: Color = Color::Indexed(80);
pub(crate) const AMBER: Color = Color::Indexed(222);
pub(crate) const TEXT: Color = Color::Indexed(255);
pub(crate) const DIM: Color = Color::Indexed(247);
const TRACK: Color = Color::Indexed(239);
const RED: Color = Color::Indexed(210);

pub struct Dashboard<'a> {
    pub state: &'a State,
    pub listen: SocketAddr,
    pub mixer: Option<IpAddr>,
    pub code: Option<(&'a str, u64)>,
    pub hidden: bool,
    pub uptime: Duration,
    pub clients: usize,
    pub notice: &'a str,
}

// Device labels, firmware and errors can all originate outside the process.
fn clean(value: &str) -> String {
    value
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(160)
        .collect()
}

fn panel(frame: &mut Frame, area: Rect, title: &str, tag: Span<'_>) -> Rect {
    let block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(TRACK)
        .bg(PANEL)
        .title(format!(" {title} ").fg(TEAL).bold())
        .title(Line::from(tag).right_aligned());
    let inner = block.inner(area).inner(Margin::new(1, 0));
    frame.render_widget(block, area);
    inner
}

fn columns(area: Rect) -> [Rect; 2] {
    Layout::horizontal([Length((area.width - 1) / 2), Length(area.width / 2)])
        .spacing(1)
        .areas(area)
}

fn header(frame: &mut Frame, area: Rect, d: &Dashboard<'_>) {
    let s = d.state;
    let status = if s.demo {
        " DEMO ".bg(AMBER)
    } else if s.connected {
        " LIVE ".bg(TEAL)
    } else if s.epoch > 0 {
        " RECONNECTING ".bg(AMBER)
    } else {
        " CONNECTING ".bg(AMBER)
    };
    let mut line = Line::from(vec![
        " ▂▅▇▃ XR MIX  ".fg(TEAL).bold(),
        status.fg(BG).bold(),
        format!("  {}  ", clean(&s.model)).fg(TEXT).bold(),
    ]);
    if let Some(ip) = d.mixer {
        line.push_span(format!("{ip}  ").fg(TEXT));
    }
    if !s.firmware.is_empty() {
        let version = clean(&s.firmware);
        line.push_span(
            if s.demo {
                version
            } else {
                format!("v{version}")
            }
            .fg(DIM),
        );
    }
    frame.render_widget(line, area);
    if area.width >= 64 {
        let t = d.uptime.as_secs();
        let clock = format!("  ↑ {:02}:{:02}:{:02} ", t / 3600, t / 60 % 60, t % 60);
        frame.render_widget(Line::from(clock.fg(DIM).bg(BG)).right_aligned(), area);
    }
}

fn pairing(d: &Dashboard<'_>) -> Line<'static> {
    if d.state.demo {
        return "Simulator · no code required".fg(DIM).into();
    }
    let Some((code, seconds)) = d
        .code
        .filter(|(code, t)| *t > 0 && code.len() == 8 && code.bytes().all(|c| c.is_ascii_digit()))
    else {
        return Line::from(vec![
            " P ".fg(BG).bg(TEAL).bold(),
            "  New pairing code".fg(TEXT),
        ]);
    };
    let digits = if d.hidden {
        "  •••• ••••  ".to_owned()
    } else {
        format!("  {} {}  ", &code[..4], &code[4..])
    };
    Line::from(vec![
        digits.fg(BG).bg(if d.hidden { DIM } else { TEAL }).bold(),
        format!("   {:02}:{:02} left", seconds / 60, seconds % 60).fg(if seconds <= 60 {
            AMBER
        } else {
            TEXT
        }),
    ])
}

fn urls(d: &Dashboard<'_>) -> (String, Option<String>) {
    if d.listen.ip().is_loopback() {
        (format!("http://{}/", d.listen), None)
    } else {
        (
            format!("http://127.0.0.1:{}/", d.listen.port()),
            Some(format!("https://{}/", d.listen)),
        )
    }
}

fn access(frame: &mut Frame, area: Rect, d: &Dashboard<'_>) {
    let [left, right] = columns(area);
    let title = if d.state.demo {
        "SIMULATION"
    } else {
        "PAIRING CODE"
    };
    let tag = if d.code.is_some() && !d.state.demo {
        " Single use "
    } else {
        ""
    };
    let code = panel(frame, left, title, tag.fg(DIM));
    frame.render_widget(pairing(d).centered(), code);
    let hint = if d.state.demo {
        "No mixer traffic"
    } else if d.code.is_none() {
        "Current sessions stay active"
    } else if d.hidden {
        "Press H to reveal"
    } else {
        "Enter in a new browser"
    };
    frame.render_widget(
        Line::from(hint.fg(DIM)).centered(),
        code.rows().nth(1).unwrap(),
    );
    let console = panel(
        frame,
        right,
        "WEB CONSOLE",
        format!(" Browsers {} ", d.clients).fg(DIM),
    );
    let (local, lan) = urls(d);
    frame.render_widget(local.fg(TEXT).bold(), console);
    frame.render_widget(
        lan.map_or_else(|| "Local access only".fg(DIM), |url| url.fg(TEAL)),
        console.rows().nth(1).unwrap(),
    );
}

// The front end uses the same -60 … 0 dBFS range. Never display a missing
// meter as a muted channel or a measured silence.
fn meter(frame: &mut Frame, row: Rect, s: &State, index: usize) {
    let sample = s
        .meters
        .get("1")
        .filter(|_| s.connected)
        .and_then(|v| v.get(index))
        .filter(|db| db.is_finite())
        .copied();
    let value = match sample {
        Some(db) if db <= -128. => "−∞".into(),
        Some(db) => format!("{db:.1}"),
        None => "—".into(),
    };
    let tint = |db: f32| {
        if db >= -0.1 {
            RED
        } else if db >= -12. {
            AMBER
        } else {
            TEAL
        }
    };
    let width = row.width.saturating_sub(7);
    let db = sample.unwrap_or(-128.);
    let count = (((db + 60.) / 60.).clamp(0., 1.) * f32::from(width)).round() as u16;
    for x in 0..width {
        let level = -60. + 60. * f32::from(x + 1) / f32::from(width);
        let (glyph, color) = if x < count {
            ("▌", tint(level.min(db)))
        } else {
            ("·", TRACK)
        };
        frame.buffer_mut()[(row.x + x, row.y)]
            .set_symbol(glyph)
            .set_fg(color);
    }
    frame.render_widget(
        Line::from(value.fg(if db >= -12. { tint(db) } else { DIM })).right_aligned(),
        row,
    );
}

fn strips(frame: &mut Frame, area: Rect, s: &State, buses: bool) {
    let (title, offset, first, count) = if buses {
        ("BUSES", 26, 1, 3)
    } else {
        ("INPUTS", 0, 1, 8)
    };
    for (side, col) in columns(area).into_iter().enumerate() {
        let start = first + side * count;
        let heading = format!("{title}  {start:02}–{:02}", start + count - 1);
        let inner = panel(frame, col, &heading, " dBFS ".fg(DIM));
        let label_width = (inner.width / 3).clamp(8, 15);
        for (i, row) in inner.rows().enumerate() {
            let n = start + i;
            let path = if buses {
                format!("/bus/{n}")
            } else {
                format!("/ch/{n:02}")
            };
            let get = |key: &str| {
                s.values
                    .get(&format!("{path}/{key}"))
                    .filter(|_| s.connected)
            };
            let name = get("config/name")
                .and_then(|v| v.as_str())
                .map(clean)
                .filter(|v| !v.trim().is_empty())
                .unwrap_or_else(|| {
                    if buses {
                        format!("Bus {n}")
                    } else {
                        format!("CH {n:02}")
                    }
                });
            let indicator = match get("mix/on").and_then(|v| v.as_i64()) {
                Some(0) => "M".fg(RED).bold(),
                Some(1) => "·".fg(DIM),
                _ => "?".fg(DIM),
            };
            let label = Line::from(vec![
                format!("{n:02} ").fg(DIM),
                indicator,
                " ".into(),
                name.fg(TEXT),
            ]);
            frame.render_widget(
                label,
                Rect {
                    width: 5 + label_width,
                    ..row
                },
            );
            let pad = 6 + label_width;
            meter(
                frame,
                Rect {
                    x: row.x + pad,
                    width: row.width - pad,
                    ..row
                },
                s,
                offset + n - 1,
            );
        }
    }
}

fn main_lr(frame: &mut Frame, area: Rect, s: &State) {
    let status = match s
        .values
        .get("/lr/mix/on")
        .filter(|_| s.connected)
        .and_then(|v| v.as_i64())
    {
        Some(0) => " MUTED ".fg(BG).bg(RED).bold(),
        Some(1) => " ON ".fg(BG).bg(TEAL).bold(),
        _ => " — ".fg(DIM),
    };
    let inner = panel(frame, area, "MAIN LR", status);
    for (i, row) in inner.rows().enumerate() {
        frame.render_widget(["L", "R"][i].fg(TEXT).bold(), row);
        meter(
            frame,
            Rect {
                x: row.x + 3,
                width: row.width - 3,
                ..row
            },
            s,
            36 + i,
        );
    }
}

fn spectrum(frame: &mut Frame, area: Rect, s: &State) {
    let inner = panel(
        frame,
        area,
        "SPECTRUM   20 Hz – 20 kHz",
        " −84 … 0 dBFS ".fg(DIM),
    );
    let Some(bins) = s.meters.get("4").filter(|v| s.connected && !v.is_empty()) else {
        frame.render_widget(
            Line::from("Waiting for spectrum data".fg(DIM)).centered(),
            inner,
        );
        return;
    };
    let width = usize::from(inner.width);
    let bars = (0..width)
        .map(|x| {
            let start = x * bins.len() / width;
            let end = ((x + 1) * bins.len() / width).max(start + 1);
            let peak = bins[start..end].iter().copied().fold(-84.0, f32::max);
            (peak + 84.).min(84.) as u64
        })
        .collect::<Vec<_>>();
    frame.render_widget(Sparkline::default().data(bars).max(84).fg(TEAL), inner);
}

fn shortcuts(d: &Dashboard<'_>) -> Line<'static> {
    let mut keys = Line::default();
    let mut action = |key: &'static str, text: &'static str| {
        keys.push_span(key.fg(BG).bg(DIM).bold());
        keys.push_span(text.fg(TEXT));
    };
    if !d.state.demo {
        action(" P ", " New code   ");
        if d.code.is_some() {
            action(
                " H ",
                if d.hidden {
                    " Show code   "
                } else {
                    " Hide code   "
                },
            );
        }
    }
    action(" O ", " Open console   ");
    action(" Q ", " Quit");
    keys.centered()
}

fn compact(frame: &mut Frame, area: Rect, d: &Dashboard<'_>) {
    let (local, lan) = urls(d);
    let mut rows = area.rows();
    if area.height >= 4 {
        header(frame, rows.next().unwrap(), d);
    }
    let Some(bottom) = rows.next_back() else {
        return;
    };
    let keys = if area.width >= 60 {
        shortcuts(d)
    } else if d.state.demo {
        "O Open  Q Quit".fg(DIM).into()
    } else {
        "P Code  H Mask  O Open  Q Quit".fg(DIM).into()
    };
    frame.render_widget(keys, bottom);
    let Some(row) = rows.next() else { return };
    frame.render_widget(pairing(d), row);
    if let Some(row) = rows.next() {
        frame.render_widget(local.fg(TEXT), row);
    }
    if let Some(url) = lan
        && let Some(row) = rows.next()
    {
        frame.render_widget(url.fg(TEAL), row);
    }
    if let Some(row) = rows.next() {
        frame.render_widget(clean(d.notice).fg(AMBER), row);
    }
    if let Some(row) = rows.next()
        && bottom.y - row.y >= 4
        && area.width >= 24
    {
        main_lr(frame, Rect { height: 4, ..row }, d.state);
    }
}

/// Prefer pairing and connection details on small screens. At 80×24 all
/// inputs and the main bus fit. Larger screens also show buses and RTA.
pub fn draw(frame: &mut Frame, d: &Dashboard<'_>) {
    let area = frame.area();
    frame.render_widget(Block::default().bg(BG).fg(TEXT), area);
    if area.width < 66 || area.height < 22 {
        return compact(frame, area, d);
    }
    let area = area.inner(Margin::new(if area.width > 100 { 2 } else { 1 }, 0));
    let header_height = if area.height >= 23 { 2 } else { 1 };
    let bus_height = if area.height >= 28 { 5 } else { 0 };
    let extra = area.height - header_height - 4 - 10 - bus_height - 4 - 3;
    let graph_height = if extra >= 5 { extra.min(14) } else { 0 };
    let [
        head,
        pair,
        inputs,
        buses,
        main,
        graph,
        _,
        summary,
        notice,
        keys,
    ] = Layout::vertical([
        Length(header_height),
        Length(4),
        Length(10),
        Length(bus_height),
        Length(4),
        Length(graph_height),
        Length(extra - graph_height),
        Length(1),
        Length(1),
        Length(1),
    ])
    .areas(area);
    let s = d.state;
    header(frame, head, d);
    access(frame, pair, d);
    strips(frame, inputs, s, false);
    if bus_height > 0 {
        strips(frame, buses, s, true);
    }
    main_lr(frame, main, s);
    if graph_height > 0 {
        spectrum(frame, graph, s);
    }
    let stats = Line::from(vec![
        format!("{} settings   {} scenes   ", s.values.len(), s.scenes.len()).fg(DIM),
        if s.armed {
            "MCP armed".fg(AMBER).bold()
        } else {
            "MCP disarmed".fg(DIM)
        },
        format!("   {} pending", s.pending.len()).fg(if s.pending.is_empty() {
            DIM
        } else {
            AMBER
        }),
    ]);
    frame.render_widget(stats.centered(), summary);
    if !d.notice.is_empty() {
        frame.render_widget(Line::from(clean(d.notice).fg(AMBER)).centered(), notice);
    }
    frame.render_widget(shortcuts(d), keys);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    use serde_json::json;

    fn view(s: &State) -> Dashboard<'_> {
        Dashboard {
            state: s,
            listen: "127.0.0.1:8787".parse().unwrap(),
            mixer: Some("192.0.2.10".parse().unwrap()),
            code: Some(("12345678", 207)),
            hidden: false,
            uptime: Duration::from_secs(3723),
            clients: 2,
            notice: "",
        }
    }

    fn screen(width: u16, height: u16, d: &Dashboard<'_>) -> String {
        let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
        term.draw(|frame| draw(frame, d)).unwrap();
        term.backend()
            .buffer()
            .content()
            .chunks(width as usize)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn standard_size_shows_pairing_levels_and_status() {
        let mut s = State {
            connected: true,
            model: "XR16W".into(),
            firmware: "1.22".into(),
            ..State::default()
        };
        s.values.insert("/lr/mix/on".into(), json!(0));
        s.values
            .insert("/ch/01/config/name".into(), json!("\u{1b}Vocal\u{202e}\n"));
        s.values.insert("/ch/01/mix/on".into(), json!(0));
        let mut levels = vec![-128.; 40];
        levels[0] = -12.5;
        levels[15] = -20.5;
        levels[36] = -17.8;
        levels[37] = -21.6;
        s.meters.insert("1".into(), levels);
        let page = screen(80, 24, &view(&s));
        for expected in [
            "LIVE",
            "XR16W",
            "1234 5678",
            "03:27",
            "01:02:03",
            "http://127.0.0.1:8787/",
            "Browsers 2",
            "01 M Vocal",
            "-12.5",
            "-20.5",
            "-17.8",
            "-21.6",
            "MUTED",
            "Quit",
        ] {
            assert!(page.contains(expected), "{expected} missing\n{page}");
        }
        assert!(!page.contains(['\u{1b}', '\u{202e}']));
        s.connected = false;
        let offline = screen(80, 24, &view(&s));
        assert!(!offline.contains("-17.8") && !offline.contains("MUTED"));
    }

    #[test]
    fn masks_or_removes_digits_on_resize_and_in_demo() {
        let s = State::default();
        let mut d = view(&s);
        d.listen = "192.0.2.42:8787".parse().unwrap();
        for (w, h) in [
            (1, 1),
            (24, 3),
            (46, 10),
            (65, 21),
            (66, 22),
            (80, 24),
            (90, 28),
            (132, 40),
        ] {
            d.hidden = true;
            let hidden = screen(w, h, &d);
            assert!(!hidden.contains("1234"));
            if w >= 46 {
                assert!(
                    hidden.contains("•••• ••••") && hidden.contains("https://192.0.2.42:8787/"),
                    "{hidden}"
                );
            }
            d.hidden = false;
            if w >= 24 {
                assert!(screen(w, h, &d).contains("1234 5678"));
            }
        }
        d.code = None;
        assert!(screen(80, 24, &d).contains("New pairing code"));
        let mut demo = State {
            connected: true,
            demo: true,
            ..Default::default()
        };
        demo.meters.insert("4".into(), vec![-24.; 100]);
        for w in [66, 120] {
            let page = screen(w, 40, &view(&demo));
            assert!(
                page.contains("DEMO")
                    && page.contains("BUSES")
                    && page.contains("SPECTRUM")
                    && !page.contains("1234"),
                "{page}"
            );
        }
    }
}
