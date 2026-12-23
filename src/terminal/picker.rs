use super::{KeyCode, Mixer, Screen, automatic, discovery, key};
use crate::dashboard::{AMBER, BG, DIM, PANEL, TEAL, TEXT};
use anyhow::Result;
use ratatui::{
    Frame,
    layout::{Constraint::Length, Layout, Margin, Rect},
    style::Stylize,
    text::Line,
    widgets::{Block, BorderType, List, ListItem, ListState, Paragraph, Wrap},
};
use std::net::IpAddr;
use std::time::Duration;

#[derive(Default)]
struct Picker {
    found: Vec<Mixer>,
    previous: Option<IpAddr>,
    selected: usize,
    manual: Option<String>,
    hint: String,
}

pub(super) async fn run(
    screen: &mut Screen,
    previous: Option<IpAddr>,
    mut choose: bool,
) -> Result<Option<IpAddr>> {
    let mut picker = Picker {
        previous,
        ..Default::default()
    };
    let mut ticks = tokio::time::interval(Duration::from_millis(60));
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    'scan: loop {
        picker.found.clear();
        picker.hint.clear();
        let scan = discovery::scan(previous);
        tokio::pin!(scan);
        let mut tick = 0;
        loop {
            tokio::select! {
                result = &mut scan => {
                    match result {
                        Ok(found) => picker.found = found,
                        Err(err) => picker.hint = err.to_string(),
                    }
                    break;
                }
                _ = ticks.tick() => {
                    screen.0.draw(|f| picker.draw(f, Some(tick)))?;
                    tick = (tick+1) % 8;
                    match key()? {
                        Some(KeyCode::Char('q') | KeyCode::Esc) => return Ok(None),
                        Some(KeyCode::Char('m')) => {
                            picker.manual = Some(String::new());
                            break;
                        }
                        _ => (),
                    }
                }
            }
        }
        if !choose && let Some(ip) = automatic(&picker.found, previous) {
            return Ok(Some(ip));
        }
        // Once the user reaches the picker, rescanning must never auto-select.
        choose = true;
        picker.selected = picker
            .found
            .iter()
            .position(|m| Some(m.ip) == previous)
            .unwrap_or(0);
        loop {
            ticks.tick().await;
            screen.0.draw(|f| picker.draw(f, None))?;
            let Some(k) = key()? else { continue };
            if k == KeyCode::Char('q') {
                return Ok(None);
            }
            if let Some(input) = &mut picker.manual {
                picker.hint.clear();
                match k {
                    KeyCode::Esc => picker.manual = None,
                    KeyCode::Backspace => {
                        input.pop();
                    }
                    KeyCode::Char(c)
                        if input.len() < 45 && (c.is_ascii_hexdigit() || c == '.' || c == ':') =>
                    {
                        input.push(c)
                    }
                    KeyCode::Enter => match input.parse::<IpAddr>() {
                        Ok(ip)
                            if !ip.is_multicast()
                                && !ip.is_unspecified()
                                && ip != std::net::Ipv4Addr::BROADCAST =>
                        {
                            return Ok(Some(ip));
                        }
                        _ => picker.hint = "Enter the IP of a single mixer.".into(),
                    },
                    _ => (),
                }
                continue;
            }
            match k {
                KeyCode::Esc => return Ok(None),
                KeyCode::Char('m') => {
                    picker.manual = Some(String::new());
                    picker.hint.clear();
                }
                KeyCode::Char('r') => continue 'scan,
                KeyCode::Up | KeyCode::Char('k') => {
                    picker.selected = picker.selected.saturating_sub(1)
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    picker.selected =
                        (picker.selected + 1).min(picker.found.len().saturating_sub(1))
                }
                KeyCode::Enter => {
                    if let Some(m) = picker.found.get(picker.selected) {
                        return Ok(Some(m.ip));
                    }
                }
                _ => (),
            }
        }
    }
}

impl Picker {
    fn draw(&self, frame: &mut Frame, scanning: Option<usize>) {
        let area = frame.area();
        frame.render_widget(Block::default().bg(BG).fg(TEXT), area);
        let height = (self.found.len().min(12) as u16 + 12)
            .max(15)
            .min(area.height);
        let width = area.width.min(84);
        let bounds = Rect::new(
            (area.width - width) / 2,
            (area.height - height) / 2,
            width,
            height,
        );
        let panel = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(TEAL)
            .bg(PANEL)
            .title(" ▂▅▇▃ XR MIX  /  DISCOVERY ".fg(TEAL).bold());
        let inner = panel.inner(bounds).inner(Margin::new(1, 0));
        frame.render_widget(panel, bounds);
        let [title, last, devices, hint, keys] = Layout::vertical([
            Length(2),
            Length(2),
            ratatui::layout::Constraint::Fill(1),
            Length(2),
            Length(2),
        ])
        .areas(inner);
        let (heading, help, actions) = if let Some(input) = &self.manual {
            frame.render_widget(format!("  {input}▏").fg(TEAL).bold(), devices);
            (
                "Enter mixer IP",
                "Enter a numeric address, without the port.",
                "Enter Connect    Esc Back    Q Quit",
            )
        } else if let Some(tick) = scanning {
            let spinner = [
                "▁▂▄▆",
                "▂▄▆█",
                "▄▆█▆",
                "▆█▆▄",
                "█▆▄▂",
                "▆▄▂▁",
                "▄▂▁▂",
                "▂▁▂▄",
            ];
            frame.render_widget(spinner[tick].fg(TEAL), devices);
            (
                "Searching for mixers…",
                "Listening for XR16 and XR16W on the local network.",
                "M Manual IP    Q Quit",
            )
        } else if self.found.is_empty() {
            (
                "No mixers found",
                "Check the mixer's network connection or enter its IP.",
                "R Search again    M Manual IP    Q Quit",
            )
        } else {
            let rows = self.found.iter().map(|m| {
                ListItem::new(Line::from(vec![
                    format!("{:<16}  {:<7}  ", m.ip, m.model).bold(),
                    format!("{:<10.10}  {}", m.firmware, m.name).into(),
                ]))
            });
            let list = List::new(rows)
                .highlight_symbol("▸ ")
                .highlight_style(ratatui::style::Style::new().fg(BG).bg(TEAL).bold());
            frame.render_stateful_widget(
                list,
                devices,
                &mut ListState::default().with_selected(Some(self.selected)),
            );
            let help = if self.previous.is_some()
                && !self.found.iter().any(|m| Some(m.ip) == self.previous)
            {
                "Last address missing. Check the chosen mixer before connecting."
            } else {
                "Select a mixer to read its current settings."
            };
            (
                "Choose your mixer",
                help,
                "↑↓ Select    Enter Connect    R Search again    M Manual IP    Q Quit",
            )
        };
        frame.render_widget(heading.fg(TEXT).bold(), title);
        let details = self.previous.map_or_else(
            || "X AIR   /   OSC   /   UDP 10024".into(),
            |ip| format!("Last address    {ip}"),
        );
        frame.render_widget(details.fg(DIM), last);
        let note = if self.hint.is_empty() {
            help.fg(DIM)
        } else {
            self.hint.as_str().fg(AMBER)
        };
        frame.render_widget(Paragraph::new(note).wrap(Wrap { trim: true }), hint);
        frame.render_widget(
            Paragraph::new(actions.fg(TEAL).bold()).wrap(Wrap { trim: true }),
            keys,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn picker_renders_scan_no_results_manual_and_multiple_mixers() -> Result<()> {
        let mut terminal = Terminal::new(TestBackend::new(80, 24))?;
        let mut picker = Picker::default();
        for step in 0..4 {
            match step {
                2 => picker.manual = Some("192.0.2.3".into()),
                3 => {
                    picker.manual = None;
                    for i in 1..=12 {
                        picker.found.push(Mixer {
                            ip: format!("192.0.2.{i}").parse()?,
                            name: format!("Room {i}"),
                            firmware: "1.22".into(),
                            model: "XR16W".into(),
                        });
                    }
                    picker.selected = 11;
                }
                _ => (),
            }
            terminal.draw(|frame| picker.draw(frame, (step == 0).then_some(0)))?;
            let output = format!("{}", terminal.backend());
            assert!(output.contains(
                [
                    "Searching for mixers",
                    "No mixers found",
                    "192.0.2.3",
                    "Room 12"
                ][step]
            ));
        }
        Ok(())
    }
}
