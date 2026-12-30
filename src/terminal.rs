use crate::{
    App,
    dashboard::{self, Dashboard},
    discovery::{self, Mixer},
    sessions::BrowserSession,
};
use anyhow::{Result, bail};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::{
    collections::VecDeque,
    net::{IpAddr, SocketAddr},
    process::Stdio,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

mod picker;

pub struct Screen(ratatui::DefaultTerminal);
impl Screen {
    pub fn new() -> Result<Self> {
        Ok(Self(ratatui::try_init()?))
    }
}
impl Drop for Screen {
    fn drop(&mut self) {
        ratatui::restore();
    }
}

// Raw mode handles typed Ctrl+C as a key. Also restore the terminal when
// the parent process or a service manager signals us directly.
pub async fn interrupted() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => (),
                _ = term.recv() => (),
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

fn key() -> Result<Option<KeyCode>> {
    while event::poll(Duration::ZERO)? {
        if let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            return Ok(Some(match key.code {
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    KeyCode::Char('q')
                }
                KeyCode::Char(c) => KeyCode::Char(c.to_ascii_lowercase()),
                k => k,
            }));
        }
    }
    Ok(None)
}

// Refuse to silently change targets when the previous mixer is missing, or
// choose between multiple devices that may control different physical outputs.
fn automatic(found: &[Mixer], previous: Option<IpAddr>) -> Option<IpAddr> {
    match found {
        [one] if previous.is_none_or(|ip| one.ip == ip) => Some(one.ip),
        _ => None,
    }
}

pub async fn select(
    screen: Option<&mut Screen>,
    previous: Option<IpAddr>,
    choose: bool,
) -> Result<Option<IpAddr>> {
    if let Some(screen) = screen {
        return picker::run(screen, previous, choose).await;
    }
    eprintln!("Searching for XR16 and XR16W mixers…");
    let found = discovery::scan(previous).await?;
    if let Some(ip) = automatic(&found, previous) {
        eprintln!("Discovered {} at {ip}", found[0].model);
        return Ok(Some(ip));
    }
    for m in &found {
        eprintln!("  {}  {}  {}", m.ip, m.model, m.name);
    }
    let reason = match found.len() {
        0 => "No mixers replied",
        1 => "The responding mixer differs from the last address",
        _ => "Multiple mixers replied",
    };
    bail!("{reason}. Set --mixer <IP> or run serve --choose in a terminal.")
}

pub fn open_browser(listen: SocketAddr) -> std::io::Result<()> {
    let host = if listen.ip().is_loopback() {
        listen
    } else {
        SocketAddr::from(([127, 0, 0, 1], listen.port()))
    };
    #[cfg(target_os = "macos")]
    let mut command = tokio::process::Command::new("open");
    #[cfg(windows)]
    let mut command = {
        let mut cmd = tokio::process::Command::new("rundll32.exe");
        cmd.arg("url.dll,FileProtocolHandler");
        cmd
    };
    #[cfg(not(any(windows, target_os = "macos")))]
    let mut command = tokio::process::Command::new("xdg-open");
    let mut child = command
        .arg(format!("http://{host}/"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    tokio::spawn(async move {
        let _ = child.wait().await;
    });
    Ok(())
}

pub struct Confirmation {
    pub message: String,
    command: serde_json::Value,
    created: Instant,
}

#[derive(Default)]
pub struct Supervisor {
    pub tab: usize,
    pub request: usize,
    pub change: usize,
    pub agent: usize,
    pub activity: usize,
    pub sessions: Option<Vec<BrowserSession>>,
    pub browser: usize,
    pub confirm: Option<Confirmation>,
    pub busy: bool,
    selected: Option<String>,
}

impl Supervisor {
    pub fn tabs(&self) -> usize {
        if self.sessions.is_some() { 4 } else { 3 }
    }

    pub fn selected_browser(&self) -> Option<&BrowserSession> {
        self.sessions.as_ref()?.get(self.browser)
    }

    fn set_sessions(&mut self, sessions: Vec<BrowserSession>) {
        // Online status, pairing and expiry can reorder or remove rows.
        self.browser = self
            .selected_browser()
            .and_then(|current| sessions.iter().position(|s| s.id == current.id))
            .unwrap_or_else(|| self.browser.min(sessions.len().saturating_sub(1)));
        self.sessions = Some(sessions);
    }

    fn cancel(&mut self) {
        self.confirm = None;
    }

    fn sync(&mut self, s: &crate::State) {
        if let Some(selected) = &self.selected {
            if let Some(index) = s.pending.iter().position(|p| &p.id == selected) {
                self.request = index;
            } else {
                self.change = 0;
            }
        }
        self.request = self.request.min(s.pending.len().saturating_sub(1));
        self.selected = s.pending.get(self.request).map(|p| p.id.clone());
        self.agent = self.agent.min(s.access.len().saturating_sub(1));
        self.activity = self.activity.min(s.mcp_activity.len().saturating_sub(1));
        if let Some(dialog) = &self.confirm {
            let cmd = &dialog.command;
            let valid = match cmd["action"].as_str() {
                Some("arm") => !s.armed && s.connected,
                Some("revoke") => s.access.iter().any(|a| a.identity == cmd["identity"]),
                Some("revoke_browser") => self
                    .selected_browser()
                    .is_some_and(|b| matches_browser(b, cmd)),
                Some("reject" | "approve") => {
                    s.armed
                        && s.pending
                            .iter()
                            .any(|p| p.id == cmd["id"] && p.seconds_left() > 0)
                }
                _ => false,
            };
            if !valid || dialog.created.elapsed() > Duration::from_secs(30) {
                self.cancel();
            }
        }
    }

    pub(super) fn ask(&mut self, message: String, command: serde_json::Value) {
        self.confirm = Some(Confirmation {
            message,
            command,
            created: Instant::now(),
        });
    }

    // Bind decisions to a proposal ID or credential at review time. List rows
    // can move while a browser operator or the expiry timer updates the queue.
    fn input(
        &mut self,
        k: KeyCode,
        s: &crate::State,
        page: usize,
    ) -> Result<Option<serde_json::Value>> {
        use KeyCode::*;
        use serde_json::json;
        if k == Char('x') {
            self.cancel();
            return Ok(Some(json!({"action":"disarm"})));
        }
        if self.confirm.is_some() {
            if k == Esc {
                self.cancel();
            }
            if k == Enter {
                return Ok(self.confirm.take().map(|dialog| dialog.command));
            }
            return Ok(None);
        }
        match k {
            Tab => self.tab = (self.tab + 1) % self.tabs(),
            BackTab => self.tab = (self.tab + self.tabs() - 1) % self.tabs(),
            Char(c @ '1'..='3') => self.tab = (c as u8 - b'1') as usize,
            Char('4') if self.sessions.is_some() => self.tab = 3,
            Char('w' | 'y') => {
                anyhow::ensure!(
                    !self.busy && !s.armed,
                    "Disarm first to start a new session"
                );
                anyhow::ensure!(s.connected, "Mixer is offline");
                if k == Char('y') {
                    self.ask(
                        "Allow proposals for 15 minutes? Direct agent edits stay disabled."
                            .to_owned(),
                        json!({"action":"arm","proposals_only":true}),
                    );
                } else {
                    self.ask("Allow all control agents to edit the mix for 15 minutes? Routine edits apply immediately.".to_owned(),json!({"action":"arm"}));
                }
            }
            Char('a' | 'r') if self.tab == 0 && !self.busy => {
                let Some(p) = s.pending.get(self.request) else {
                    bail!("No pending requests")
                };
                let approve = k == Char('a');
                if approve {
                    anyhow::ensure!(
                        s.armed && p.current(s),
                        "Mixer changed or request expired. Reject and request a new edit."
                    );
                }
                let verb = if approve { "Approve" } else { "Reject" };
                let action = if approve { "approve" } else { "reject" };
                self.ask(
                    format!("{verb} all {} changes from {}?", p.changes.len(), p.agent),
                    json!({"action":action,"id":p.id,"confirm":true}),
                );
            }
            Char('v') if self.tab == 1 => {
                let Some(a) = s.access.get(self.agent) else {
                    bail!("No agent selected")
                };
                self.ask(
                    format!(
                        "Revoke access for {} and cancel their pending requests?",
                        a.name
                    ),
                    json!({"action":"revoke","name":a.name,"identity":a.identity}),
                );
            }
            Char('v') if self.tab == 3 => {
                let Some(b) = self.selected_browser() else {
                    bail!("No browser session or invitation selected")
                };
                let verb = if b.pending {
                    "Cancel invitation"
                } else {
                    "Revoke browser access"
                };
                self.ask(
                    format!("{verb} for {} ({})?", b.name, browser_role(b)),
                    json!({"action":"revoke_browser","id":b.id,"pending":b.pending}),
                );
            }
            Left | Right if self.tab == 0 && !s.pending.is_empty() => {
                let n = s.pending.len();
                self.request = (self.request + if k == Right { 1 } else { n - 1 }) % n;
                self.selected = None;
                self.change = 0;
            }
            Up | Down | PageUp | PageDown | Home | End => {
                let (offset, len) = match self.tab {
                    0 => (
                        &mut self.change,
                        s.pending.get(self.request).map_or(0, |p| p.changes.len()),
                    ),
                    1 => (&mut self.agent, s.access.len()),
                    3 => (
                        &mut self.browser,
                        self.sessions.as_ref().map_or(0, Vec::len),
                    ),
                    _ => (&mut self.activity, s.mcp_activity.len()),
                };
                let limit = len.saturating_sub(1);
                *offset = match k {
                    Up => offset.saturating_sub(1),
                    Down => offset.saturating_add(1).min(limit),
                    PageUp => offset.saturating_sub(page),
                    PageDown => offset.saturating_add(page).min(limit),
                    Home => 0,
                    _ => limit,
                };
            }
            _ => {}
        }
        Ok(None)
    }
}

pub(crate) fn browser_role(b: &BrowserSession) -> String {
    match (b.role.as_str(), b.bus) {
        ("admin", _) => "Admin".into(),
        ("operator", _) => "Operator".into(),
        ("monitor", Some(bus)) => format!("Monitor bus {bus}"),
        ("viewer", _) => "Viewer".into(),
        _ => "Unknown".into(),
    }
}

fn matches_browser(b: &BrowserSession, command: &serde_json::Value) -> bool {
    command["id"] == b.id && command["pending"] == b.pending
}

async fn execute(app: App, body: serde_json::Value) -> Result<String> {
    let action = body["action"].as_str().unwrap_or_default().to_owned();
    if action == "revoke_browser" {
        // Recheck at confirmation, including the interval between UI refreshes.
        let Some(target) = app
            .db
            .browser_sessions()?
            .into_iter()
            .find(|b| matches_browser(b, &body))
        else {
            bail!("Browser session changed. Review it again.")
        };
        app.db.revoke_browser(&target.id)?;
        return Ok(if target.pending {
            "Invitation canceled"
        } else {
            "Browser access revoked"
        }
        .into());
    }
    let proposals_only = body["proposals_only"] == true;
    let result = app.command(None, body).await?;
    Ok(match action.as_str() {
        "arm" if proposals_only => "Proposals only for 15 minutes".into(),
        "arm" => "Agent control enabled for 15 minutes".into(),
        "disarm" => "Disarmed. Pending requests cleared. Sent changes remain in place.".into(),
        "revoke" => "Agent access revoked".into(),
        "approve" => format!("Applied and verified {} changes", result["applied"]),
        _ => "Request rejected".into(),
    })
}

// Keep a held navigation key from queuing seconds of input ahead of X.
fn next_input(queue: &mut VecDeque<KeyCode>) -> Result<Option<KeyCode>> {
    while let Some(k) = key()? {
        if matches!(k, KeyCode::Char('x' | 'q')) {
            queue.clear();
            return Ok(Some(k));
        }
        if queue.len() < 32 {
            queue.push_back(k);
        }
    }
    Ok(queue.pop_front())
}

pub async fn monitor(
    screen: &mut Screen,
    app: &App,
    listen: SocketAddr,
    mut code: Option<String>,
    open: bool,
    mcp_only: bool,
    demo_token: Option<String>,
) -> Result<()> {
    let start = Instant::now();
    let mut hidden = demo_token.is_some();
    let mut notice = if open && open_browser(listen).is_err() {
        "Could not open browser. Use the URL above.".to_owned()
    } else {
        String::new()
    };
    let mut view = Supervisor::default();
    let mut keys = VecDeque::new();
    let mut job: Option<tokio::task::JoinHandle<Result<String>>> = None;
    let mut message_at = start;
    let mut refresh_sessions = start;
    let mut ticks = tokio::time::interval(Duration::from_millis(70));
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        if message_at.elapsed() > Duration::from_secs(5) {
            notice.clear();
        }
        if job.as_ref().is_some_and(|task| task.is_finished()) {
            let outcome = job.take().unwrap().await?;
            notice = outcome.unwrap_or_else(|e| e.to_string());
            message_at = Instant::now();
            view.busy = false;
        }
        if !mcp_only && Instant::now() >= refresh_sessions {
            match app.db.browser_sessions() {
                Ok(sessions) => view.set_sessions(sessions),
                Err(error) => {
                    view.set_sessions(Vec::new());
                    notice = format!("Could not list browser sessions. {error}");
                    message_at = Instant::now();
                }
            }
            refresh_sessions = Instant::now() + Duration::from_secs(1);
        }
        let seconds = code
            .as_deref()
            .map(|c| app.db.pair_seconds(c))
            .transpose()?
            .flatten();
        if seconds.is_none() && code.take().is_some() {
            notice = "Local admin code inactive. Press P for a new one.".to_owned();
            message_at = Instant::now();
        }
        let state = app.state.read().await;
        view.sync(&state);
        let token = demo_token
            .as_deref()
            .filter(|_| state.agents.iter().any(|a| a == "Demo"));
        let size = screen.0.size()?;
        let small = size.width < 32 || size.height < 14;
        if small {
            view.cancel();
        }
        screen.0.draw(|frame| {
            dashboard::draw(
                frame,
                &Dashboard {
                    state: &state,
                    listen,
                    mixer: state.mixer_ip,
                    view: &view,
                    mcp_only,
                    demo_token: token,
                    code: code.as_deref().zip(seconds),
                    hidden,
                    uptime: start.elapsed(),
                    clients: app.clients.load(Ordering::Relaxed),
                    notice: if notice.is_empty() {
                        &state.connection_error
                    } else {
                        &notice
                    },
                },
            );
        })?;
        let Some(k) = next_input(&mut keys)? else {
            continue;
        };
        if k == KeyCode::Char('q') {
            if state.armed {
                app.db.arm(false)?;
            }
            return Ok(());
        }
        if small && matches!(k, KeyCode::Char('a' | 'r' | 'w' | 'v')) {
            continue;
        }
        let page = usize::from(size.height.saturating_sub(16).max(1));
        let command = view.input(k, &state, page);
        let demo = state.demo;
        drop(state);
        match command {
            Ok(Some(body)) => {
                if body["action"] == "revoke_browser" {
                    refresh_sessions = Instant::now();
                }
                if matches!(body["action"].as_str(), Some("approve" | "reject")) {
                    // Verification may take seconds. Never block keyboard
                    // processing, especially the emergency stop, on the driver.
                    job = Some(tokio::spawn(execute(app.clone(), body)));
                    view.busy = true;
                } else {
                    notice = execute(app.clone(), body)
                        .await
                        .unwrap_or_else(|e| e.to_string());
                }
            }
            Err(error) => notice = error.to_string(),
            Ok(None) if view.confirm.is_some() => continue,
            Ok(None) => match k {
                KeyCode::Char('p') if !mcp_only && !demo => {
                    code = Some(app.db.pair()?);
                    hidden = false;
                    notice = "New local admin code ready. Guest invitations stay valid.".into();
                }
                KeyCode::Char('h') if code.is_some() || token.is_some() => {
                    hidden = !hidden;
                    notice.clear();
                }
                KeyCode::Char('o') if !mcp_only => {
                    notice = if open_browser(listen).is_ok() {
                        "Opening the console…"
                    } else {
                        "Could not open browser. Use the URL above."
                    }
                    .into();
                }
                _ => continue,
            },
        }
        message_at = Instant::now();
    }
}

#[cfg(test)]
pub(crate) fn example_session(id: &str, name: &str, pending: bool) -> BrowserSession {
    BrowserSession {
        id: id.into(),
        name: name.into(),
        role: "monitor".into(),
        bus: Some(3),
        expires: time::OffsetDateTime::now_utc().unix_timestamp() + 1800,
        pending,
        online: !pending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_confirmation_tracks_ids_and_pending_state() -> Result<()> {
        use KeyCode::{BackTab, Char, Down, Enter, Esc, Tab};
        let state = crate::State::default();
        let mut ui = Supervisor::default();
        ui.input(Char('4'), &state, 6)?;
        assert_eq!(ui.tab, 0); // MCP-only has no browser sessions.
        let first = || example_session("id1", "Keys", false);
        let second = || example_session("id2", "Vocal", true);
        ui.set_sessions(vec![first(), second()]);
        ui.input(BackTab, &state, 6)?;
        assert_eq!(ui.tab, 3);
        ui.input(Down, &state, 6)?;
        ui.input(Char('v'), &state, 6)?;
        ui.set_sessions(vec![second(), first()]);
        ui.sync(&state);
        assert_eq!(ui.browser, 0);
        let cancel = ui.input(Enter, &state, 6)?.unwrap();
        assert_eq!(cancel["id"], "id2");
        assert_eq!(cancel["pending"], true);

        ui.input(Char('v'), &state, 6)?;
        ui.set_sessions(vec![example_session("id2", "Vocal", false), first()]);
        ui.sync(&state);
        assert!(ui.confirm.is_none() && ui.input(Enter, &state, 6)?.is_none());
        ui.input(Char('v'), &state, 6)?;
        ui.set_sessions(vec![example_session("other", "Vocal", false)]);
        ui.sync(&state);
        assert!(ui.confirm.is_none() && ui.input(Enter, &state, 6)?.is_none());

        ui.input(Tab, &state, 6)?;
        assert_eq!(ui.tab, 0);
        ui.input(Char('4'), &state, 6)?;
        ui.input(Char('v'), &state, 6)?;
        ui.input(Esc, &state, 6)?;
        assert!(ui.input(Enter, &state, 6)?.is_none());
        ui.input(Char('v'), &state, 6)?;
        let revoke = ui.input(Enter, &state, 6)?.unwrap();
        assert_eq!(revoke["id"], "other");
        assert_eq!(revoke["pending"], false);
        Ok(())
    }

    #[tokio::test]
    async fn terminal_revokes_one_browser_and_cancels_the_other_invite() -> Result<()> {
        use KeyCode::{Char, Enter};
        let app = crate::test_app().await;
        let first = app.db.invite("Drums", "monitor", Some(3))?;
        let second = app.db.invite("Keys", "viewer", None)?;
        let state = crate::State::default();
        let mut ui = Supervisor::default();
        ui.set_sessions(app.db.browser_sessions()?);
        ui.input(Char('4'), &state, 6)?;
        let confirm = |ui: &mut Supervisor| -> Result<serde_json::Value> {
            ui.input(Char('v'), &state, 6)?;
            Ok(ui.input(Enter, &state, 6)?.unwrap())
        };

        // An invitation can be used after the last screen refresh.
        let stale = confirm(&mut ui)?;
        let token = app.db.exchange(&first.code, false)?;
        assert!(execute(app.clone(), stale).await.is_err());
        assert!(app.db.browser(&token, false).is_some());
        ui.set_sessions(app.db.browser_sessions()?);
        execute(app.clone(), confirm(&mut ui)?).await?;
        assert!(app.db.browser(&token, false).is_none());
        ui.set_sessions(app.db.browser_sessions()?);
        assert_eq!(ui.selected_browser().unwrap().id, second.id);
        execute(app.clone(), confirm(&mut ui)?).await?;
        assert!(app.db.browser_sessions()?.is_empty());
        assert!(app.db.exchange(&second.code, false).is_err());
        Ok(())
    }

    #[test]
    fn auto_connect_only_when_unambiguous_and_expected() {
        let a = Mixer {
            ip: "192.0.2.1".parse().unwrap(),
            name: String::new(),
            model: "XR16".into(),
            firmware: "1.22".into(),
        };
        let b = Mixer {
            ip: "192.0.2.2".parse().unwrap(),
            ..a.clone()
        };
        let one = std::slice::from_ref(&a);
        assert_eq!(automatic(&[], None), None);
        assert_eq!(automatic(one, None), Some(a.ip));
        assert_eq!(automatic(one, Some(a.ip)), Some(a.ip));
        assert_eq!(automatic(one, Some(b.ip)), None);
        assert_eq!(automatic(&[a.clone(), b], Some(a.ip)), None);
    }

    async fn setup() -> Result<App> {
        let app = crate::test_app().await;
        app.db.issue("agent", "studio", "token", 3600)?;
        app.db.arm(true)?;
        for value in [0.2, 0.5] {
            app.command(
                app.db.identify("token"),
                serde_json::json!({
                    "action":"set","changes":[{"path":"/headamp/01/gain","value":value}]
                }),
            )
            .await?;
        }
        Ok(app)
    }

    #[tokio::test]
    async fn emergency_disarm_wins_over_confirmation_and_busy_command_queue() -> Result<()> {
        use KeyCode::{Char, Enter};
        let app = setup().await?;
        let auth = app.db.identify("token");
        let grant = app.db.permit("studio")?;
        let mut ui = Supervisor::default();
        let state = app.state.read().await;
        ui.sync(&state);
        ui.input(Char('a'), &state, 6)?;
        assert!(ui.confirm.is_some());
        ui.busy = true;
        let stop = ui.input(Char('x'), &state, 6)?.unwrap();
        assert!(ui.confirm.is_none() && ui.input(Enter, &state, 6)?.is_none());
        drop(state);
        let lock = app.serial.lock().await;
        tokio::time::timeout(Duration::from_secs(1), execute(app.clone(), stop)).await??;
        let state = app.state.read().await;
        assert!(state.pending.is_empty() && !state.armed);
        drop(state);
        drop(lock);
        app.db.arm(true)?;
        assert!(grant.check().is_err());
        let old = app
            .command(
                auth,
                serde_json::json!({"action":"set","changes":[{"path":"/lr/mix/on","value":0}]}),
            )
            .await;
        assert!(old.is_err());
        Ok(())
    }

    #[tokio::test]
    async fn proposal_mode_requires_confirmation_and_preserves_operator_lockout() -> Result<()> {
        let app = crate::test_app().await;
        app.db.issue("agent", "operator", "token", 300)?;
        let mut ui = Supervisor::default();
        let state = app.state.read().await;
        assert!(ui.input(KeyCode::Char('y'), &state, 6)?.is_none());
        assert!(!app.db.armed());
        let request = ui.input(KeyCode::Enter, &state, 6)?.unwrap();
        drop(state);
        assert_eq!(request["proposals_only"], true);
        app.command(None, request).await?;
        assert!(app.state.read().await.proposals_only);
        assert!(app.db.permit("operator").is_err());
        Ok(())
    }

    #[tokio::test]
    async fn review_tracks_request_ids_and_cancels_when_expired() -> Result<()> {
        use KeyCode::{Char, Enter, Right};
        let app = setup().await?;
        let mut ui = Supervisor::default();
        let mut state = app.state.write().await;
        ui.sync(&state);
        ui.input(Right, &state, 6)?;
        ui.sync(&state);
        let selected = state.pending[1].id.clone();
        ui.input(Char('r'), &state, 6)?;
        state.pending.remove(0);
        ui.sync(&state);
        assert_eq!(ui.request, 0);
        let reject = ui.input(Enter, &state, 6)?.unwrap();
        assert_eq!(reject["id"], selected);
        ui.input(Char('a'), &state, 6)?;
        state.pending[0].created -= Duration::from_secs(121);
        app.db.refresh(&mut state)?;
        assert!(state.pending.is_empty());
        ui.sync(&state);
        assert!(ui.confirm.is_none() && ui.input(Enter, &state, 6)?.is_none());
        assert!(
            state
                .mcp_activity
                .iter()
                .any(|m| m.contains("request expired"))
        );
        Ok(())
    }

    #[tokio::test]
    async fn rotation_invalidates_requests_and_outstanding_revoke_dialog() -> Result<()> {
        use KeyCode::{Char, Enter};
        let app = setup().await?;
        let mut ui = Supervisor::default();
        let mut state = app.state.write().await;
        ui.input(Char('2'), &state, 6)?;
        ui.input(Char('v'), &state, 6)?;
        let revoke = ui.input(Enter, &state, 6)?.unwrap();
        app.db.issue("agent", "studio", "replacement", 3600)?;
        app.db.refresh(&mut state)?;
        assert!(state.pending.is_empty());
        drop(state);
        assert!(execute(app.clone(), revoke).await.is_err());
        assert!(app.db.identify("replacement").is_some());
        Ok(())
    }
}
