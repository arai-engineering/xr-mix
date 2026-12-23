use crate::{
    App,
    dashboard::{self, Dashboard},
    discovery::{self, Mixer},
};
use anyhow::{Result, bail};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::{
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

pub async fn monitor(
    screen: &mut Screen,
    app: &App,
    listen: SocketAddr,
    mut code: Option<String>,
    open: bool,
) -> Result<()> {
    let start = Instant::now();
    let mut hidden = false;
    let mut notice = if open && open_browser(listen).is_err() {
        "Could not open browser. Use the URL above."
    } else {
        ""
    };
    let mut message_at = start;
    let mut ticks = tokio::time::interval(Duration::from_millis(80));
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        ticks.tick().await;
        if message_at.elapsed() > Duration::from_secs(4) {
            notice = "";
        }
        let state = app.state.read().await;
        let demo = state.demo;
        let seconds = code
            .as_deref()
            .map(|c| app.db.pair_seconds(c))
            .transpose()?
            .flatten();
        if seconds.is_none() && code.take().is_some() {
            notice = "Code no longer active. Press P to pair another browser.";
            message_at = Instant::now();
        }
        screen.0.draw(|frame| {
            dashboard::draw(
                frame,
                &Dashboard {
                    state: &state,
                    listen,
                    mixer: state.mixer_ip,
                    code: code.as_deref().zip(seconds),
                    hidden,
                    uptime: start.elapsed(),
                    clients: app.clients.load(Ordering::Relaxed),
                    notice: if notice.is_empty() {
                        &state.connection_error
                    } else {
                        notice
                    },
                },
            );
            drop(state);
        })?;
        match key()? {
            Some(KeyCode::Char('q')) => return Ok(()),
            Some(KeyCode::Char('p')) if !demo => {
                code = Some(app.db.pair()?);
                hidden = false;
                notice = "New code ready. Previous codes have expired.";
            }
            Some(KeyCode::Char('h')) if code.is_some() => {
                hidden = !hidden;
                notice = if hidden {
                    "Pairing code hidden"
                } else {
                    "Pairing code visible"
                };
            }
            Some(KeyCode::Char('o')) => {
                notice = if open_browser(listen).is_ok() {
                    "Opening the console…"
                } else {
                    "Could not open browser. Use the URL above."
                };
            }
            _ => continue,
        }
        message_at = Instant::now();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
