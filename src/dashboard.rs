//! Terminal supervision for agents and browsers. Mixer data stays in the browser.
use crate::{State, terminal::Supervisor};
use ratatui::{
    Frame,
    layout::{
        Constraint::{Fill, Length},
        Layout, Margin, Rect,
    },
    style::{Color, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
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
    pub view: &'a Supervisor,
    pub mcp_only: bool,
    pub demo_token: Option<&'a str>,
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
            !c.is_control() && !matches!(*c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(320)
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

fn pairing(d: &Dashboard<'_>, compact: bool) -> Line<'static> {
    let Some((code, seconds)) = d
        .code
        .filter(|(code, t)| *t > 0 && code.len() == 8 && code.bytes().all(|c| c.is_ascii_digit()))
    else {
        return Line::from(vec![
            " P ".fg(BG).bg(TEAL).bold(),
            "  New local admin code".fg(TEXT),
        ]);
    };
    let digits = if d.hidden {
        "  •••• ••••  ".to_owned()
    } else {
        format!("  {} {}  ", &code[..4], &code[4..])
    };
    let label = if compact { "Local admin " } else { "" };
    let expiry = if compact {
        format!(" {}", countdown(seconds))
    } else {
        format!("   {} left", countdown(seconds))
    };
    Line::from(vec![
        label.fg(TEXT),
        digits.fg(BG).bg(if d.hidden { DIM } else { TEAL }).bold(),
        expiry.fg(if seconds <= 60 { AMBER } else { TEXT }),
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

fn addresses(frame: &mut Frame, area: Rect, d: &Dashboard<'_>) {
    let (local, lan) = urls(d);
    let compact = area.height < 4 || area.width < 66;
    if d.state.demo || d.mcp_only || compact {
        let mut lines = Vec::new();
        if let Some(token) = d.demo_token.filter(|_| d.state.demo) {
            let text = if d.hidden {
                "H  Reveal demo token".into()
            } else {
                clean(token)
            };
            lines.push(Line::from(text.fg(AMBER)));
        } else if d.state.demo {
            lines.push(Line::from("Demo token revoked".fg(DIM)));
        } else if !d.mcp_only {
            lines.push(pairing(d, true));
        }
        let suffix = if d.mcp_only { "mcp" } else { "" };
        lines.push(Line::from(format!("{local}{suffix}").fg(TEXT)));
        if let Some(lan) = lan {
            lines.push(Line::from(format!("{lan}{suffix}").fg(TEAL)));
        }
        let area = if compact {
            area
        } else {
            panel(
                frame,
                area,
                if d.mcp_only {
                    "MCP ENDPOINT"
                } else {
                    "SIMULATION"
                },
                "".into(),
            )
        };
        frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
        return;
    }
    let [left, right] = columns(area);
    let tag = if d.code.is_some() { " Single use " } else { "" };
    let code = panel(frame, left, "LOCAL ADMIN CODE", tag.fg(DIM));
    let hint = if d.code.is_none() {
        "Invite guests from Settings"
    } else if d.hidden {
        "Press H to reveal"
    } else {
        "Use on this computer only"
    };
    frame.render_widget(
        Paragraph::new(vec![pairing(d, false), Line::from(hint.fg(DIM))]).centered(),
        code,
    );
    let console = panel(
        frame,
        right,
        "WEB CONSOLE",
        format!(" Browsers {} ", d.clients).fg(DIM),
    );
    let access = lan.map_or_else(|| "Local access only".fg(DIM), |url| url.fg(TEAL));
    frame.render_widget(
        Paragraph::new(vec![Line::from(local.fg(TEXT).bold()), access.into()]),
        console,
    );
}

fn countdown(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

fn permissions(frame: &mut Frame, row: Rect, d: &Dashboard<'_>, now: i64) {
    let remaining = d.state.arm_until.saturating_sub(now);
    let armed = d.state.armed && remaining > 0;
    let status = if armed {
        format!(
            " {} {} ",
            if d.state.proposals_only {
                "REVIEW"
            } else {
                "ARMED"
            },
            countdown(remaining as u64)
        )
        .fg(BG)
        .bg(AMBER)
    } else {
        " DISARMED ".fg(BG).bg(TEAL)
    };
    let mut line = Line::from(vec![" MCP ".fg(TEXT).bold(), status.bold()]);
    if row.width >= 56 {
        let count = d
            .state
            .access
            .iter()
            .filter(|a| !a.read_only && !a.proposal_only)
            .count();
        line.push_span(
            format!(
                "  {count} control · {} review · {} read",
                d.state.reviewers.len(),
                d.state.viewers.len()
            )
            .fg(DIM),
        );
    }
    frame.render_widget(line, row);
    let stop = match row.width {
        0..=29 => " X ",
        30..=65 => " X DISARM ",
        _ => " X  EMERGENCY DISARM ",
    };
    frame.render_widget(Line::from(stop.fg(BG).bg(RED).bold()).right_aligned(), row);
}

fn tabs(frame: &mut Frame, row: Rect, d: &Dashboard<'_>) {
    let count = d.state.pending.len();
    let mut line = Line::default();
    let names = if row.width >= 52 {
        ["Approvals", "Agents", "Activity", "Sessions"]
    } else {
        ["Req", "IDs", "Log", "Web"]
    };
    for (i, title) in names.into_iter().take(d.view.tabs()).enumerate() {
        let suffix = if i == 0 && count > 0 {
            format!(" ({count})")
        } else {
            String::new()
        };
        let color = if i == 0 && count > 0 { AMBER } else { TEAL };
        let tab = format!(" {} {title}{suffix} ", i + 1);
        line.push_span(if d.view.tab == i {
            tab.fg(BG).bg(color).bold()
        } else if i == 0 && count > 0 {
            tab.fg(AMBER).bold()
        } else {
            tab.fg(DIM)
        });
    }
    let next = "Tab  Next view ";
    if line.width() + next.len() < usize::from(row.width) {
        frame.render_widget(Line::from(next.fg(DIM)).right_aligned(), row);
    }
    frame.render_widget(line, row);
}

fn activity(frame: &mut Frame, area: Rect, d: &Dashboard<'_>, first: usize) {
    let s = d.state;
    let heading = if d.view.tab == 2 {
        "ACTIVITY"
    } else {
        "RECENT ACTIVITY"
    };
    let tag = if s.mcp_activity.is_empty() {
        String::new()
    } else {
        format!(" {} / {}   Newest first ", first + 1, s.mcp_activity.len())
    };
    let inner = panel(frame, area, heading, tag.fg(DIM));
    if s.mcp_activity.is_empty() {
        frame.render_widget("Waiting for agent activity".fg(DIM), inner);
        return;
    }
    let lines = s
        .mcp_activity
        .iter()
        .skip(first)
        .take(inner.height.into())
        .map(|message| {
            let message = clean(message);
            match message.split_once(" UTC  ") {
                Some((time, body)) => {
                    let mut line = Line::from(format!("{time} UTC  ").fg(DIM));
                    let (event, outcome) = body.rsplit_once(" · ").unwrap_or((body, ""));
                    let color = match outcome {
                        "succeeded" => TEAL,
                        "pending" => AMBER,
                        "failed" => RED,
                        _ => {
                            line.push_span(body.to_owned().fg(TEXT));
                            return line;
                        }
                    };
                    line.push_span(event.to_owned().fg(TEXT));
                    line.push_span(format!(" · {outcome}").fg(color));
                    line
                }
                None => Line::from(message.fg(TEXT)),
            }
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

fn approvals(frame: &mut Frame, area: Rect, d: &Dashboard<'_>) {
    let s = d.state;
    let Some(proposal) = s.pending.get(d.view.request) else {
        let [empty, recent] = Layout::vertical([Length(4), Fill(1)]).areas(area);
        let empty = panel(frame, empty, "APPROVALS", "".into());
        let hint = if empty.width < 58 {
            "Waiting for guarded changes."
        } else if s.access.is_empty() {
            "Use xr-mix agent NAME --read-only to register an observer."
        } else {
            "Guarded edits appear here for up to two minutes."
        };
        frame.render_widget(
            Paragraph::new(vec![
                Line::from("No pending requests".fg(TEXT).bold()),
                Line::from(hint.fg(DIM)),
            ]),
            empty,
        );
        if recent.height >= 3 {
            activity(frame, recent, d, 0);
        }
        return;
    };
    let ttl = proposal.seconds_left();
    let title = format!("REQUEST  {} / {}", d.view.request + 1, s.pending.len());
    let inner = panel(
        frame,
        area,
        &title,
        format!(" {} left ", countdown(ttl)).fg(if ttl <= 30 { RED } else { AMBER }),
    );
    let [summary, evidence, changes] = Layout::vertical([
        Length(1),
        Length(if proposal.review.is_some() { 6 } else { 0 }),
        Fill(1),
    ])
    .areas(inner);
    if let Some(review) = &proposal.review {
        let c = &review.check;
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(c.evidence.as_str().fg(TEXT)),
                Line::from(c.suggestion.as_str().fg(TEAL)),
                Line::from(c.limitation.as_str().fg(AMBER)),
            ])
            .wrap(Wrap { trim: true }),
            evidence,
        );
    }
    let stale = !proposal.current(s);
    let mut source = Line::default();
    if stale {
        source.push_span(" STALE ".bg(RED).fg(BG).bold());
    }
    source.push_span(
        format!(
            " Change {} / {}   ",
            d.view.change + 1,
            proposal.changes.len()
        )
        .fg(DIM),
    );
    source.push_span(clean(&proposal.agent).fg(TEAL).bold());
    if source.width() + 26 < usize::from(summary.width) {
        source.push_span("   Original → Requested".fg(DIM));
    }
    frame.render_widget(source, summary);
    let lines = proposal
        .changes
        .iter()
        .skip(d.view.change)
        .take(changes.height.into())
        .map(|change| {
            let old = proposal.before.get(&change.path);
            let is_stale = s.values.get(&change.path) != old;
            let before = old
                .map(|v| clean(&v.to_string()))
                .unwrap_or_else(|| "—".into());
            Line::from(vec![
                if is_stale {
                    "! ".fg(RED).bold()
                } else {
                    "  ".into()
                },
                format!(
                    "{:<width$}  ",
                    clean(&change.path),
                    width = if changes.width < 52 { 0 } else { 25 }
                )
                .fg(TEXT),
                before.fg(DIM),
                "  →  ".fg(TEAL),
                clean(&change.value.to_string())
                    .fg(if is_stale { RED } else { AMBER })
                    .bold(),
            ])
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), changes);
}

fn relative(seconds: i64) -> String {
    match seconds {
        86400.. => format!("{}d {}h", seconds / 86400, seconds / 3600 % 24),
        3600.. => format!("{}h {}m", seconds / 3600, seconds / 60 % 60),
        60.. => format!("{}m {}s", seconds / 60, seconds % 60),
        _ => format!("{}s", seconds.max(0)),
    }
}

fn agents(frame: &mut Frame, area: Rect, d: &Dashboard<'_>, now: i64) {
    let agents = &d.state.access;
    let inner = panel(frame, area, "AGENTS", format!(" {} ", agents.len()).fg(DIM));
    if agents.is_empty() {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from("No active agents".fg(TEXT).bold()),
                Line::from(
                    "Run xr-mix agent NAME --read-only in another terminal with the same --home."
                        .fg(DIM),
                ),
            ])
            .wrap(Wrap { trim: true }),
            inner,
        );
        return;
    }
    let [labels, table] = Layout::vertical([Length(1), Fill(1)]).areas(inner);
    let small = inner.width < 57;
    let row_height = if small { 2 } else { 1 };
    let visible = usize::from(table.height / row_height);
    let start = (d.view.agent + 1).saturating_sub(visible);
    let label = if small {
        "Role  /  Expires  /  Last seen"
    } else {
        "  Role         Expires in   Last seen      Agent"
    };
    frame.render_widget(label.fg(DIM), labels);
    let mut rows = table.rows();
    for (index, a) in agents.iter().enumerate().skip(start).take(visible) {
        let selected = index == d.view.agent;
        let role = if a.read_only {
            "Read-only"
        } else if a.proposal_only {
            "Propose"
        } else {
            "Control"
        };
        let ttl = a.expires.saturating_sub(now);
        let expiry = if ttl > 0 {
            relative(ttl)
        } else {
            "Expired".into()
        };
        let seen = a
            .last_seen
            .map(|t| {
                if small {
                    relative(now.saturating_sub(t))
                } else {
                    format!("{} ago", relative(now.saturating_sub(t)))
                }
            })
            .unwrap_or_else(|| "Never".into());
        let cursor = if selected {
            "▸ ".fg(TEAL)
        } else {
            "  ".into()
        };
        let name = clean(&a.name);
        let mut line = Line::from(cursor);
        if small {
            line.push_span(name.as_str().fg(TEXT));
            frame.render_widget(line, rows.next().unwrap());
            line = Line::default();
        }
        let role = if small {
            format!("{role}  ")
        } else {
            format!("{role:<12} ")
        };
        line.push_span(role.fg(if a.read_only { DIM } else { TEAL }));
        let expiry = if small {
            format!("{expiry}  ")
        } else {
            format!("{expiry:<11} ")
        };
        line.push_span(expiry.fg(if ttl < 3600 { AMBER } else { TEXT }));
        line.push_span(format!("{seen:<14} ").fg(DIM));
        if !small {
            line.push_span(name.as_str().fg(TEXT));
        }
        frame.render_widget(
            if selected {
                line.bg(TRACK).bold()
            } else {
                line
            },
            rows.next().unwrap(),
        );
    }
}

fn sessions(frame: &mut Frame, area: Rect, d: &Dashboard<'_>, now: i64) {
    let list = d.view.sessions.as_deref().unwrap_or_default();
    let position = if list.is_empty() {
        String::new()
    } else {
        format!(" {} / {} ", d.view.browser + 1, list.len())
    };
    let inner = panel(frame, area, "BROWSER SESSIONS", position.fg(DIM));
    let compact = inner.width < 55;
    let [guide, labels, table] = Layout::vertical([
        Length(u16::from(inner.height >= 4 || list.is_empty())),
        Length(u16::from(!compact && !list.is_empty())),
        Fill(1),
    ])
    .areas(inner);
    let hint = if inner.width >= 62 {
        "O  Open console → Settings → Sessions to create a guest QR code"
    } else {
        "O → Settings → Sessions"
    };
    frame.render_widget(hint.fg(TEAL), guide);
    if list.is_empty() {
        frame.render_widget("No sessions or invitations".fg(DIM), table);
        return;
    }
    frame.render_widget(
        "  Status    Role             Expires in   Name".fg(DIM),
        labels,
    );
    let visible = usize::from(table.height / if compact { 2 } else { 1 });
    let start = (d.view.browser + 1).saturating_sub(visible);
    let mut rows = table.rows();
    for (index, b) in list.iter().enumerate().skip(start).take(visible) {
        let selected = index == d.view.browser;
        let (status, color) = if b.pending {
            ("Pending", AMBER)
        } else if b.online {
            ("Online", TEAL)
        } else {
            ("Offline", DIM)
        };
        let role = crate::terminal::browser_role(b);
        let ttl = relative(b.expires.saturating_sub(now));
        let cursor = if selected {
            "▸ ".fg(TEAL)
        } else {
            "  ".into()
        };
        let mut line = Line::from(vec![cursor, format!("{status:<9} ").fg(color)]);
        if !compact {
            line.push_span(format!("{role:<16} ").fg(TEXT));
            line.push_span(format!("{ttl:<12} ").fg(DIM));
        }
        line.push_span(clean(&b.name).fg(TEXT));
        frame.render_widget(
            if selected {
                line.bg(TRACK).bold()
            } else {
                line
            },
            rows.next().unwrap(),
        );
        if compact {
            frame.render_widget(format!("  {role} · {ttl}").fg(DIM), rows.next().unwrap());
        }
    }
}

fn help(frame: &mut Frame, area: Rect, d: &Dashboard<'_>) {
    let [info, actions, keys_row] = Layout::vertical([Length(1), Length(1), Length(1)]).areas(area);
    if d.view.busy || !d.notice.is_empty() {
        let notice = if d.view.busy {
            "Processing…   X to disarm now".into()
        } else {
            clean(d.notice)
        };
        frame.render_widget(Line::from(notice.fg(AMBER)).left_aligned(), info);
    } else if d.view.tab == 3 {
        let access = match (d.state.demo, d.listen.ip().is_loopback(), info.width) {
            (true, _, 60..) => "Demo guests stay on this host · Try a private browser window",
            (true, _, _) => "Demo guests stay on this host",
            (_, true, 60..) => "Local only · Use cert and serve --listen for LAN guests",
            (_, true, _) => "Local only · LAN via --listen",
            (_, false, _) => "LAN guests use HTTPS",
        };
        frame.render_widget(Line::from(access.fg(DIM)).centered(), info);
    } else if !d.mcp_only && info.width >= 36 {
        let (local, lan) = urls(d);
        let mut endpoint = Line::from(vec!["MCP  ".fg(DIM), format!("{local}mcp").fg(TEXT)]);
        if let Some(url) = lan
            && endpoint.width() + url.len() + 6 <= usize::from(info.width)
        {
            endpoint.push_span(format!("   {url}mcp").fg(TEAL));
        }
        frame.render_widget(endpoint.centered(), info);
    }
    let views = if d.view.sessions.is_some() {
        "1–4 Select view"
    } else {
        "1–3 Select view"
    };
    let browser_action = match d.view.selected_browser() {
        Some(b) if b.pending => "V Cancel invite  ↑↓ Select",
        Some(_) => "V Revoke session  ↑↓ Select",
        None => "O  Open console → Settings",
    };
    if area.width < 66 {
        let context = match d.view.tab {
            0 if !d.state.pending.is_empty() => "A Approve  R Reject  ←→ Req  ↑↓",
            1 if !d.state.access.is_empty() => "V Revoke  ↑↓ Select",
            2 => "↑↓ Scroll",
            3 => browser_action,
            _ => views,
        };
        let keys = if d.mcp_only {
            if d.demo_token.is_some() {
                "W Arm  H Token  Q Quit"
            } else {
                "W Arm  Q Quit"
            }
        } else if d.state.demo && d.demo_token.is_some() {
            "W Arm  H Token  O Open  Q Quit"
        } else if d.state.demo {
            "W Arm  O Open  Q Quit"
        } else if d.code.is_some() {
            "W Arm  P Admin  H Mask  O Web  Q"
        } else {
            "W Arm  P Admin  O Open  Q Quit"
        };
        frame.render_widget(context.fg(TEAL), actions);
        frame.render_widget(keys.fg(TEXT), keys_row);
        return;
    }
    let action = match d.view.tab {
        0 if !d.state.pending.is_empty() => {
            "A Approve   R Reject   ←→ Request   ↑↓ PgUp PgDn Changes"
        }
        1 if !d.state.access.is_empty() => "V Revoke   ↑↓ Select agent",
        2 => "↑↓ PgUp PgDn Scroll activity",
        3 => browser_action,
        _ => views,
    };
    frame.render_widget(Line::from(action.fg(TEAL)).centered(), actions);
    let mut shortcuts = String::from("Y Proposals  W Arm 15m  Q Quit");
    if d.demo_token.is_some() {
        shortcuts.push_str(if d.hidden {
            "   H Show token"
        } else {
            "   H Hide token"
        });
    } else if !d.mcp_only && !d.state.demo {
        shortcuts.push_str("   P Admin code");
        if d.code.is_some() {
            shortcuts.push_str(if d.hidden { "   H Show" } else { "   H Hide" });
        }
    }
    if !d.mcp_only {
        shortcuts.push_str("   O Open console");
    }
    frame.render_widget(Line::from(shortcuts.fg(TEXT)).centered(), keys_row);
}

fn confirm(frame: &mut Frame, area: Rect, message: &str) {
    let dialog = area.centered(Length(68), Length(9));
    frame.render_widget(Clear, dialog);
    let block = Block::bordered()
        .title(" CONFIRM ACTION ".fg(AMBER).bold())
        .border_type(BorderType::Rounded)
        .border_style(AMBER)
        .bg(PANEL);
    let inner = block.inner(dialog).inner(Margin::new(1, 0));
    frame.render_widget(block, dialog);
    let [text, action] = Layout::vertical([Fill(1), Length(1)]).areas(inner);
    frame.render_widget(
        Paragraph::new(clean(message).fg(TEXT)).wrap(Wrap { trim: true }),
        text,
    );
    let help = if action.width >= 39 {
        "Enter Confirm    Esc Cancel    X Disarm"
    } else {
        "Enter Confirm  Esc Cancel"
    };
    frame.render_widget(help.fg(AMBER).bold(), action);
}

pub fn draw(frame: &mut Frame, d: &Dashboard<'_>) {
    let area = frame.area();
    frame.render_widget(Block::default().bg(BG).fg(TEXT), area);
    let now = time::OffsetDateTime::now_utc().unix_timestamp();
    let area = area.inner(Margin::new(u16::from(area.width > 58), 0));
    let tiny = area.height < 14 || area.width < 32;
    let head_h = u16::from(area.height >= 6);
    let access_h = if tiny {
        area.height.saturating_sub(4).min(3)
    } else if area.width >= 66 {
        4
    } else {
        3
    };
    let [head, status, access, tabs_row, body, foot] = Layout::vertical([
        Length(head_h),
        Length(1),
        Length(access_h),
        Length(u16::from(!tiny)),
        Fill(1),
        Length(if tiny { 1 } else { 3 }),
    ])
    .areas(area);
    header(frame, head, d);
    permissions(frame, status, d, now);
    addresses(frame, access, d);
    if tiny {
        frame.render_widget("Expand terminal for review".fg(AMBER), body);
        frame.render_widget("Q Quit".fg(DIM), foot);
    } else {
        tabs(frame, tabs_row, d);
        match d.view.tab {
            0 => approvals(frame, body, d),
            1 => agents(frame, body, d, now),
            3 => sessions(frame, body, d, now),
            _ => activity(frame, body, d, d.view.activity),
        }
        help(frame, foot, d);
    }
    if let Some(message) = &d.view.confirm {
        confirm(
            frame,
            Rect {
                y: access.y,
                height: area.bottom().saturating_sub(access.y),
                ..area
            },
            &message.message,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    use serde_json::json;

    fn view<'a>(s: &'a State, supervisor: &'a Supervisor) -> Dashboard<'a> {
        Dashboard {
            state: s,
            view: supervisor,
            mcp_only: false,
            demo_token: None,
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
    fn supervision_and_pairing_survive_resizing() {
        let state = State {
            connected: true,
            model: "XR16W".into(),
            firmware: "1.22".into(),
            mcp_activity: vec!["10:20:30 UTC  Voice\u{1b}\n\u{202e} get_channel".into()],
            ..Default::default()
        };
        let v = Supervisor::default();
        let mut d = view(&state, &v);
        let page = screen(80, 24, &d);
        for expected in [
            "LIVE",
            "XR16W",
            "LOCAL ADMIN CODE",
            "1234 5678",
            "03:27",
            "01:02:03",
            "http://127.0.0.1:8787/",
            "Browsers 2",
            "No pending requests",
            "Voice get_channel",
            "EMERGENCY DISARM",
            "W Arm",
            "Q Quit",
        ] {
            assert!(page.contains(expected), "{expected} missing\n{page}");
        }
        assert!(!page.contains(['\u{1b}', '\u{202e}']));
        assert!(!page.contains("dBFS"));
        d.listen = "192.0.2.42:8787".parse().unwrap();
        for (w, h) in [
            (1, 1),
            (24, 3),
            (46, 10),
            (56, 21),
            (66, 22),
            (80, 24),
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
        }
        d.code = None;
        assert!(screen(80, 24, &d).contains("New local admin code"));
    }

    #[test]
    fn browser_sessions_show_roles_and_access_without_credentials() {
        use crate::terminal::example_session;
        let mut state = State::default();
        let mut v = Supervisor::default();
        v.tab = 3;
        let mut guest = example_session("never-display-id", "Keys", false);
        guest.role = "viewer".into();
        guest.bus = None;
        guest.online = false;
        v.sessions = Some(vec![
            example_session("private-id", "Voice\u{202e}", true),
            example_session("other-id", "Drummer", false),
            guest,
        ]);
        let mut d = view(&state, &v);
        let page = screen(80, 24, &d);
        for text in [
            "4 Sessions",
            "Pending",
            "Online",
            "Offline",
            "Voice",
            "Drummer",
            "Keys",
            "Monitor bus 3",
            "Viewer",
            "V Cancel invite",
            "Settings",
            "Local only",
            "--listen",
        ] {
            assert!(page.contains(text), "{text} missing\n{page}");
        }
        assert!(!page.contains("-id") && !page.contains('\u{202e}'));
        d.listen = "192.0.2.42:8787".parse().unwrap();
        assert!(screen(80, 24, &d).contains("LAN guests use HTTPS"));
        v.browser = 1;
        for (w, h) in [(32, 14), (46, 21), (66, 14), (80, 24)] {
            let page = screen(w, h, &view(&state, &v));
            for text in [
                "Local admin",
                "Drummer",
                "Monitor bus 3",
                "V Revoke session",
            ] {
                assert!(
                    page.to_lowercase().contains(&text.to_lowercase()),
                    "{text} missing\n{page}"
                );
            }
        }
        state.demo = true;
        let mut d = view(&state, &v);
        d.demo_token = Some("private-token");
        d.hidden = true;
        let demo = screen(80, 24, &d);
        assert!(demo.contains("4 Sessions") && demo.contains("Demo guests"));
        assert!(
            !demo.contains("1234") && !demo.contains("private-token") && !demo.contains("P Admin")
        );
    }

    #[test]
    fn mcp_only_shows_endpoint_and_masks_demo_token_even_with_a_prompt() {
        let state = State {
            demo: true,
            ..Default::default()
        };
        let mut v = Supervisor::default();
        v.ask("Arm agent writes?".into(), json!({"action":"arm"}));
        let mut d = view(&state, &v);
        d.mcp_only = true;
        d.demo_token = Some("dummy-token");
        d.hidden = true;
        let page = screen(80, 24, &d);
        assert!(page.contains("http://127.0.0.1:8787/mcp"));
        assert!(
            !page.contains("dummy-token")
                && !page.contains("1234 5678")
                && !page.contains("4 Sessions")
                && !page.contains("Open console")
        );
        assert!(
            page.contains("Arm agent writes?")
                && page.contains("Enter Confirm")
                && page.contains("EMERGENCY DISARM")
        );
        d.hidden = false;
        assert!(screen(80, 24, &d).contains("dummy-token"));
    }

    #[tokio::test]
    async fn proposal_diff_and_permissions_follow_the_real_queue() {
        let app = crate::test_app().await;
        app.db.issue("agent", "studio", "secret", 300).unwrap();
        app.db.arm(true).unwrap();
        let path = "/headamp/01/gain";
        app.command(
            app.db.identify("secret"),
            json!({"action":"set","changes":[{"path":path,"value":0.35}]}),
        )
        .await
        .unwrap();
        let mut state = app.state.write().await;
        let mut v = Supervisor::default();
        let page = screen(80, 24, &view(&state, &v));
        for expected in [
            "REQUEST",
            "studio",
            path,
            "→",
            "0.35",
            "ARMED",
            "A Approve",
            "R Reject",
        ] {
            assert!(page.contains(expected), "{expected} missing\n{page}");
        }
        state.values.remove(path);
        assert!(screen(80, 24, &view(&state, &v)).contains("STALE"));
        v.tab = 1;
        let agents = screen(80, 24, &view(&state, &v));
        for expected in ["studio", "Control", "Expires in", "Last seen", "V Revoke"] {
            assert!(agents.contains(expected), "{expected} missing\n{agents}");
        }
        assert!(!agents.contains("secret"));
        v.tab = 2;
        state.mcp_activity = vec!["recent activity".into(), "older activity".into()];
        v.activity = 1;
        let history = screen(80, 24, &view(&state, &v));
        assert!(history.contains("older activity") && !history.contains("recent activity"));
    }
}
