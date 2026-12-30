//! Experimental, operator-only snapshot commands. They deliberately never
//! enter the normal parameter catalog, browser, MCP or reconnect queues.
//! Snapshot triggers have no transaction IDs. Never retry a trigger on UDP.
use crate::{App, State, driver, setup};
use anyhow::{Context, Result, bail, ensure};
use clap::{Args, ValueEnum};
use rosc::OscType;
use std::{net::SocketAddr, path::Path};
use tokio::{
    net::UdpSocket,
    sync::RwLock,
    time::{self, Duration},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, ValueEnum)]
enum Action {
    Save,
    Load,
    Delete,
}

#[derive(Args)]
pub struct Options {
    #[arg(value_enum)]
    operation: Action,
    /// Hardware slot number, 1–64. Save only accepts an empty slot.
    #[arg(value_parser = clap::value_parser!(u8).range(1..=64))]
    slot: u8,
    /// New name for save or the exact existing name for load/delete.
    #[arg(long)]
    name: String,
    /// Perform the operation after backup and fresh checks. Default is preview.
    #[arg(long, requires = "isolated")]
    apply: bool,
    /// Confirm outputs and phantom-sensitive inputs are disconnected and other controllers stopped.
    #[arg(long)]
    isolated: bool,
}

impl Options {
    fn path(&self, field: &str) -> String {
        format!("/-snap/{:02}/{field}", self.slot)
    }

    fn validate(&self, name: &str, scope: &str) -> Result<()> {
        ensure!((1..=64).contains(&self.slot), "Choose a slot from 1 to 64");
        ensure!(!self.apply || self.isolated, "Applying requires --isolated");
        ensure!(
            !self.name.trim().is_empty()
                && self.name.len() <= 31
                && !self.name.contains(char::is_control),
            "Use a nonempty snapshot name up to 31 UTF-8 bytes without control characters"
        );
        ensure!(
            scope.len() == 59 && scope.bytes().all(|b| matches!(b, b'+' | b'-')),
            "Missing or unfamiliar snapshot scope"
        );
        if self.operation == Action::Save {
            ensure!(
                name.is_empty(),
                "Refusing to overwrite an occupied snapshot"
            );
        } else {
            ensure!(
                name == self.name,
                "Supply the exact current snapshot name with --name"
            );
        }
        Ok(())
    }
}

struct Plan {
    address: SocketAddr,
    epoch: u64,
    identity: (String, String),
    scope: String,
}

impl Plan {
    fn new(s: &State, address: SocketAddr, options: &Options) -> Result<Self> {
        let name = s
            .values
            .get(&options.path("name"))
            .and_then(|v| v.as_str())
            .context("Slot name unavailable")?;
        let scope = s
            .values
            .get(&options.path("scope"))
            .and_then(|v| v.as_str())
            .context("Slot scope unavailable")?;
        options.validate(name, scope)?;
        ensure!(
            s.connected && !s.demo && s.mixer_ip == Some(address.ip()),
            "Live mixer connection required"
        );
        Ok(Self {
            address,
            epoch: s.epoch,
            identity: (s.model.clone(), s.firmware.clone()),
            scope: scope.into(),
        })
    }

    async fn connect(&self) -> Result<UdpSocket> {
        let socket = UdpSocket::bind(if self.address.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        })
        .await?;
        socket.connect(self.address).await?;
        let identity = driver::identity(&query(&socket, "/xinfo").await?)?;
        ensure!(identity == self.identity, "Mixer identity changed");
        Ok(socket)
    }

    // Every pass starts on a fresh socket to exclude unsolicited responses
    // and echoes from the original sync, previous reads and temporary name SET.
    async fn preflight(&self, options: &Options, staged: bool) -> Result<UdpSocket> {
        let socket = self.connect().await?;
        if staged {
            ensure!(
                text(&socket, "/-snap/name").await? == options.name,
                "Temporary name not confirmed"
            );
        }
        let name = text(&socket, &options.path("name")).await?;
        let scope = text(&socket, &options.path("scope")).await?;
        options.validate(&name, &scope)?;
        ensure!(scope == self.scope, "Snapshot scope changed");
        expect_int(&socket, "/-stat/tape/state", 0).await?;
        expect_int(&socket, "/config/solo/mute", 1).await?;
        for i in 1..=6 {
            expect_int(&socket, &format!("/bus/{i}/mix/on"), 0).await?;
        }
        expect_int(&socket, "/lr/mix/on", 0).await?;
        Ok(socket)
    }

    async fn apply(&self, options: &Options, state: &RwLock<State>) -> Result<()> {
        ensure!(
            options.apply && options.isolated,
            "Explicit isolation and apply required"
        );
        let mut socket = self.preflight(options, false).await?;
        let trigger = match options.operation {
            Action::Save => {
                driver::send(
                    &socket,
                    "/-snap/name",
                    vec![OscType::String(options.name.clone())],
                )
                .await?;
                socket = self
                    .preflight(options, true)
                    .await
                    .context("Temporary name may have changed. Save was not sent")?;
                "/-snap/save"
            }
            Action::Load => "/-snap/load",
            Action::Delete => "/-snap/delete",
        };
        {
            let s = state.read().await;
            let latest = Self::new(&s, self.address, options)?;
            ensure!(
                latest.epoch == self.epoch
                    && latest.identity == self.identity
                    && latest.scope == self.scope,
                "Mixer connection or slot changed during review"
            );
        }
        driver::send(
            &socket,
            trigger,
            vec![OscType::Int(i32::from(options.slot))],
        )
        .await?;
        // Never repeat the action. Only metadata can be checked after recall.
        time::sleep(Duration::from_millis(300)).await;
        self.verify(options).await.context("Snapshot trigger sent. Outcome unverified. Keep outputs isolated and inspect the mixer before any retry")
    }

    async fn verify(&self, options: &Options) -> Result<()> {
        let socket = self.connect().await?;
        let actual = text(&socket, &options.path("name")).await?;
        match options.operation {
            Action::Save => ensure!(actual == options.name, "Saved name not confirmed"),
            Action::Delete => ensure!(actual.is_empty(), "Slot still has a name"),
            Action::Load => {
                ensure!(
                    actual == options.name && text(&socket, "/-snap/name").await? == options.name,
                    "Loaded name not confirmed"
                );
                expect_int(&socket, "/-snap/index", i32::from(options.slot)).await?;
            }
        }
        Ok(())
    }
}

async fn query(socket: &UdpSocket, path: &str) -> Result<Vec<OscType>> {
    driver::get(socket, path).await?;
    let msg = time::timeout(Duration::from_millis(800), driver::receive(socket))
        .await
        .with_context(|| format!("No readback for {path}"))??;
    ensure!(msg.addr == path, "Unexpected reply while checking {path}");
    Ok(msg.args)
}

async fn text(socket: &UdpSocket, path: &str) -> Result<String> {
    match query(socket, path).await?.as_slice() {
        [OscType::String(s)] => Ok(s.clone()),
        _ => bail!("Expected text for {path}"),
    }
}

async fn expect_int(socket: &UdpSocket, path: &str, expected: i32) -> Result<()> {
    ensure!(
        query(socket, path).await? == [OscType::Int(expected)],
        "Required readback {path} = {expected} not confirmed"
    );
    Ok(())
}

pub async fn run(app: &App, home: &Path, address: SocketAddr, options: Options) -> Result<()> {
    let plan = Plan::new(&*app.state.read().await, address, &options)?;
    println!(
        "{:?} hardware slot {:02} {:?} on {} · recall scope {}",
        options.operation, options.slot, options.name, address, plan.scope
    );
    println!(
        "Loading can enable phantom power and outputs. Deleting permanently removes the slot. The live settings backup cannot restore a deleted snapshot."
    );
    if !options.apply {
        println!(
            "Preview only. Stop USB transport and other controllers. Mute LR, phones and all six buses. Disconnect outputs and phantom-sensitive inputs before --isolated --apply."
        );
        return Ok(());
    }
    setup::backup(app, home).await?;
    plan.apply(&options, &app.state).await?;
    println!(
        "Slot metadata matches. This cannot verify stored or recalled parameters. Inspect the mixer before reconnecting equipment."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use rosc::{OscPacket, decoder};

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        options: Options,
    }

    #[test]
    fn preview_and_exact_slot_guards() {
        for invalid in [
            "snapshot save 0 --name Scene",
            "snapshot load 65 --name Scene",
            "snapshot delete 2",
            "snapshot delete 2 --name Scene --apply",
        ] {
            assert!(Cli::try_parse_from(invalid.split_whitespace()).is_err());
        }
        let mut options = Cli::parse_from(["snapshot", "save", "64", "--name", "Scene"]).options;
        assert!(!options.apply);
        let scope = "+".repeat(59);
        assert!(options.validate("", &scope).is_ok());
        assert!(options.validate("Scene", &scope).is_err());
        assert!(options.validate("", &"?".repeat(59)).is_err());
        assert!(options.validate("", &scope[1..]).is_err());
        options.operation = Action::Load;
        assert!(options.validate("scene", &scope).is_err());
        assert!(options.validate("", &scope).is_err());
        for invalid in [" ", "bad\nname", &"é".repeat(16)] {
            options.name = invalid.into();
            assert!(options.validate(invalid, &scope).is_err());
        }
    }

    #[derive(PartialEq)]
    enum Fault {
        None,
        LiveBus,
        Transport,
        OccupiedAfterStaging,
        LostReply,
    }

    // Independent loopback peer. Every SET is captured even on failure paths.
    async fn exercise(operation: Action, fault: Fault) -> Result<(Result<()>, Vec<String>)> {
        let mixer = UdpSocket::bind("127.0.0.1:0").await?;
        let address = mixer.local_addr()?;
        let options = Options {
            operation,
            slot: 3,
            name: "Scene".into(),
            apply: true,
            isolated: true,
        };
        let mut s = State {
            connected: true,
            model: "XR16W".into(),
            firmware: "1.22".into(),
            mixer_ip: Some(address.ip()),
            ..Default::default()
        };
        let mut slot = if operation == Action::Save {
            String::new()
        } else {
            options.name.clone()
        };
        let mut temporary = String::new();
        let scope = "+".repeat(59);
        s.values.insert(options.path("name"), slot.clone().into());
        s.values.insert(options.path("scope"), scope.clone().into());
        let plan = Plan::new(&s, address, &options)?;
        let state = RwLock::new(s);
        let apply = plan.apply(&options, &state);
        tokio::pin!(apply);
        let mut buf = [0; 1024];
        let mut writes = vec![];
        let result = loop {
            let (n, peer) = tokio::select! {
                result = &mut apply => break result,
                packet = mixer.recv_from(&mut buf) => packet?,
            };
            let (_, OscPacket::Message(msg)) = decoder::decode_udp(&buf[..n])? else {
                panic!("unexpected OSC bundle")
            };
            if !msg.args.is_empty() {
                writes.push(msg.addr.clone());
                if msg.addr == "/-snap/name" {
                    assert_eq!(msg.args, [OscType::String(options.name.clone())]);
                    temporary = options.name.clone();
                    if fault == Fault::OccupiedAfterStaging {
                        slot = "Other".into();
                    }
                } else {
                    assert_eq!(msg.args, [OscType::Int(3)]);
                    match msg.addr.as_str() {
                        "/-snap/save" => slot = temporary.clone(),
                        "/-snap/load" => temporary = slot.clone(),
                        "/-snap/delete" => slot.clear(),
                        _ => panic!("unexpected write {}", msg.addr),
                    }
                }
                continue;
            }
            if fault == Fault::LostReply && !writes.is_empty() {
                continue;
            }
            let args = match msg.addr.as_str() {
                "/xinfo" => ["127.0.0.1", "Test", "XR16W", "1.22"]
                    .map(|s| OscType::String(s.into()))
                    .to_vec(),
                "/-snap/03/name" => vec![OscType::String(slot.clone())],
                "/-snap/03/scope" => vec![OscType::String(scope.clone())],
                "/-snap/name" => vec![OscType::String(temporary.clone())],
                "/-snap/index" => vec![OscType::Int(3)],
                "/config/solo/mute" => vec![OscType::Int(1)],
                "/-stat/tape/state" => vec![OscType::Int((fault == Fault::Transport).into())],
                "/bus/6/mix/on" if fault == Fault::LiveBus => vec![OscType::Int(1)],
                "/lr/mix/on" => vec![OscType::Int(0)],
                bus if bus.starts_with("/bus/") => vec![OscType::Int(0)],
                _ => panic!("unexpected read {}", msg.addr),
            };
            mixer
                .send_to(&driver::message(&msg.addr, args)?, peer)
                .await?;
        };
        Ok((result, writes))
    }

    #[tokio::test]
    async fn sends_each_trigger_once_and_reads_back() -> Result<()> {
        for (operation, expected) in [
            (Action::Save, vec!["/-snap/name", "/-snap/save"]),
            (Action::Load, vec!["/-snap/load"]),
            (Action::Delete, vec!["/-snap/delete"]),
        ] {
            let (result, writes) = exercise(operation, Fault::None).await?;
            result?;
            assert_eq!(writes, expected);
        }
        Ok(())
    }

    #[tokio::test]
    async fn unsafe_or_changed_state_stops_before_trigger() -> Result<()> {
        for fault in [Fault::LiveBus, Fault::Transport] {
            let (result, writes) = exercise(Action::Load, fault).await?;
            assert!(result.is_err() && writes.is_empty());
        }
        let (result, writes) = exercise(Action::Save, Fault::OccupiedAfterStaging).await?;
        assert!(result.is_err());
        assert_eq!(writes, ["/-snap/name"]);
        Ok(())
    }

    #[tokio::test]
    async fn lost_confirmation_does_not_repeat_trigger() -> Result<()> {
        let (result, writes) = exercise(Action::Delete, Fault::LostReply).await?;
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("Outcome unverified")
        );
        assert_eq!(writes, ["/-snap/delete"]);
        Ok(())
    }
}
