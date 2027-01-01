//! A single owner of the X AIR socket. The console sends GET responses,
//! unsolicited /xremote changes and meter blobs to the same ephemeral port.
use crate::{Change, State, Values, fx, params, store::Permit, telemetry};
use anyhow::{Context, Result, bail, ensure};
use rosc::{OscMessage, OscPacket, OscType, decoder, encoder};
use serde_json::{Value, json};
use std::collections::{BTreeMap, VecDeque};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::UdpSocket;
use tokio::sync::{RwLock, mpsc, oneshot, watch};
use tokio::time::{self, Duration, Instant, MissedTickBehavior};

type Shared = Arc<RwLock<State>>;
type Session = Option<mpsc::Sender<Batch>>;

struct Batch {
    changes: Vec<Change>,
    permit: Option<Permit>,
    fx: Values,
    result: oneshot::Sender<Result<()>>,
}

// A stopped batch has a verified prefix and an unsent remainder. Unlike a
// failed readback, losing permission does not invalidate the mixer session.
#[derive(Debug)]
pub(crate) struct Stopped {
    pub applied: usize,
    reason: anyhow::Error,
}

impl std::fmt::Display for Stopped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Batch stopped ({} applied). {}",
            self.applied, self.reason
        )
    }
}

impl std::error::Error for Stopped {}

fn check_write(
    permit: Option<&Permit>,
    applied: usize,
    change: &Change,
    state: &State,
) -> Result<()> {
    if let Some(permit) = permit {
        if let Permit::Browser { access, .. } = permit
            && !access.allows_change(change, &state.values)
        {
            return Err(Stopped {
                applied,
                reason: anyhow::anyhow!("Monitor assignment changed"),
            }
            .into());
        }
        permit
            .check_target(change, state)
            .map_err(|reason| Stopped { applied, reason })?;
        permit
            .check()
            .map_err(|reason| Stopped { applied, reason })?;
    }
    Ok(())
}

#[derive(Clone)]
pub struct Driver(watch::Receiver<Session>);

impl Driver {
    pub async fn apply(&self, changes: Vec<Change>) -> Result<()> {
        self.apply_checked(changes, None, Values::new()).await
    }

    pub async fn apply_checked(
        &self,
        changes: Vec<Change>,
        permit: Option<Permit>,
        fx: Values,
    ) -> Result<()> {
        // Each session owns a separate queue. Previously queued writes can
        // never be consumed by a new connection, even across a fast restart.
        let sender = self
            .0
            .borrow()
            .clone()
            .context("Mixer offline or syncing")?;
        for change in &changes {
            params::validate(change, &fx)?;
        }
        let (result, rx) = oneshot::channel();
        sender
            .try_send(Batch {
                changes,
                permit,
                fx,
                result,
            })
            .map_err(|_| anyhow::anyhow!("Mixer offline or busy"))?;
        rx.await.context("Connection lost. Last write unverified")?
    }
}

pub fn start(addr: Option<SocketAddr>, state: Shared) -> Driver {
    let (active, rx) = watch::channel(None);
    tokio::spawn(async move {
        if let Some(addr) = addr {
            loop {
                // Starting over uses a new socket, a fresh identity probe
                // and a full read of the console. Never upload cached state.
                if let Err(error) = Live::run(addr, &state, &active).await {
                    tracing::warn!(%error, "XR connection ended");
                    state.write().await.connection_error = error.to_string();
                }
                active.send_replace(None);
                {
                    let mut state = state.write().await;
                    if state.connected {
                        state.epoch = state.epoch.wrapping_add(1);
                    }
                    state.connected = false;
                    state.values.clear();
                    state.meters.clear();
                    state.telemetry = Default::default();
                }
                tokio::select! {
                    _ = active.closed() => return,
                    _ = time::sleep(Duration::from_secs(2)) => (),
                }
            }
        } else {
            demo(state, active).await;
        }
    });
    Driver(rx)
}

const BANKS: [(&str, usize); 6] = [
    ("0", 8),
    ("1", 40),
    ("4", 100),
    ("6", 39),
    ("8", 4),
    ("9", 4),
];

fn meter(id: &str, data: &[u8]) -> Option<Vec<f32>> {
    let (_, n) = BANKS.iter().find(|(bank, _)| *bank == id)?;
    let count = u32::from_le_bytes(data.get(..4)?.try_into().ok()?) as usize;
    if count != *n || data.len() != 4 + 2 * count {
        return None;
    }
    Some(
        data[4..]
            .chunks_exact(2)
            .map(|pair| f32::from(i16::from_le_bytes([pair[0], pair[1]])) / 256.0)
            .collect(),
    )
}

pub(crate) fn message(path: &str, args: Vec<OscType>) -> Result<Vec<u8>> {
    Ok(encoder::encode(&OscPacket::Message(OscMessage {
        addr: path.into(),
        args,
    }))?)
}

pub(crate) async fn send(socket: &UdpSocket, path: &str, args: Vec<OscType>) -> Result<()> {
    socket.send(&message(path, args)?).await?;
    Ok(())
}

pub(crate) async fn get(socket: &UdpSocket, path: &str) -> Result<()> {
    send(socket, path, Vec::new()).await
}

pub(crate) async fn receive(socket: &UdpSocket) -> Result<OscMessage> {
    let mut buffer = [0; 4096];
    loop {
        let n = socket.recv(&mut buffer).await?;
        // Some firmwares omit trailing OSC padding for the odd-sized
        // gain-reduction bank. Allow only the missing alignment bytes.
        if !buffer[..n].starts_with(b"/") || n == buffer.len() {
            continue;
        }
        let end = if buffer[..n].starts_with(b"/meters/6\0") && n % 4 == 2 {
            n + 2
        } else {
            n
        };
        buffer[n..end].fill(0);
        if let Ok(([], OscPacket::Message(msg))) = decoder::decode_udp(&buffer[..end]) {
            return Ok(msg);
        }
    }
}

pub(crate) fn identity(args: &[OscType]) -> Result<(String, String)> {
    if let [
        OscType::String(_),
        OscType::String(_),
        OscType::String(model),
        OscType::String(version),
        ..,
    ] = args
    {
        ensure!(
            matches!(model.as_str(), "XR16" | "XR16W"),
            "Expected XR16 or XR16W"
        );
        return Ok((model.clone(), version.clone()));
    }
    bail!("Invalid /xinfo response")
}

struct Live<'a> {
    socket: UdpSocket,
    state: &'a Shared,
    refresh: VecDeque<String>,
    last_info: Instant,
    last_packet: Instant,
    last_meter: BTreeMap<String, Instant>,
    detail_channel: Option<u8>,
    next_keepalive: Instant,
}

impl<'a> Live<'a> {
    async fn run(
        addr: SocketAddr,
        state: &'a Shared,
        active: &watch::Sender<Session>,
    ) -> Result<()> {
        let socket = UdpSocket::bind(if addr.is_ipv4() {
            "0.0.0.0:0"
        } else {
            "[::]:0"
        })
        .await?;
        socket.connect(addr).await?;
        get(&socket, "/xinfo").await?;
        let msg = time::timeout(Duration::from_secs(2), receive(&socket)).await??;
        ensure!(msg.addr == "/xinfo", "Expected /xinfo response");
        let (model, firmware) = identity(&msg.args)?;
        {
            let mut s = state.write().await;
            s.demo = false;
            s.model = model;
            s.firmware = firmware;
            s.connection_error.clear();
            s.connected = false;
            s.values.clear();
            s.meters.clear();
        }
        let mut live = Self {
            socket,
            state,
            refresh: VecDeque::new(),
            last_info: Instant::now(),
            last_packet: Instant::now(),
            last_meter: BTreeMap::new(),
            detail_channel: None,
            next_keepalive: Instant::now(),
        };
        let paths = params::paths();
        live.refresh.extend(paths.iter().cloned());
        let mut poll = paths.iter().cycle();
        let mut backfill = true;
        let mut syncing = true;
        let mut periodic = time::interval(Duration::from_millis(25));
        periodic.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let mut transport = time::interval(Duration::from_secs(1));
        transport.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let mut burst = time::interval(Duration::from_millis(4));
        burst.set_missed_tick_behavior(MissedTickBehavior::Skip);
        let (tx, mut requests) = mpsc::channel::<Batch>(1);
        live.maintain().await?;
        loop {
            tokio::select! {
                _ = active.closed() => return Ok(()),
                msg = receive(&live.socket) => {live.observe(msg?).await?;}
                _ = periodic.tick() => {
                    live.maintain().await?;
                    if live.refresh.is_empty() {
                        get(&live.socket,poll.next().unwrap()).await?;
                    }
                }
                _ = transport.tick(), if !syncing => {
                    // Bound stale analyzer attribution after a lost /xremote
                    // notification. This reads the shared selection only.
                    for path in telemetry::RTA_PATHS {
                        get(&live.socket, path).await?;
                    }
                    // Elapsed/remaining time can advance without an
                    // /xremote event from the recorder.
                    for path in ["/-stat/usbmounted", "/-stat/tape/state", "/-stat/tape/etime", "/-stat/tape/rtime"] {
                        get(&live.socket, path).await?;
                    }
                }
                _ = burst.tick(), if syncing || !live.refresh.is_empty() => {
                    // Pace GETs. Lost replies get a second pass, then ongoing
                    // reconciliation at 40 parameters/s alongside /xremote.
                    for _ in 0..3 {
                        if let Some(path) = live.refresh.pop_front() {
                            get(&live.socket,&path).await?;
                        }
                    }
                    if syncing && live.refresh.is_empty() {
                        let mut s = state.write().await;
                        if backfill {
                            live.refresh.extend(paths.iter().filter(|path| !s.values.contains_key(*path)).cloned());
                            backfill = false;
                        } else {
                            ensure!(s.values.contains_key("/lr/mix/on") && s.values.contains_key("/ch/01/mix/fader"),"Incomplete mixer sync");
                            s.connected = true;
                            syncing = false;
                            active.send_replace(Some(tx.clone()));
                            tracing::info!(model=%s.model, parameters=s.values.len(), "XR synchronized");
                        }
                    }
                }
                Some(batch) = requests.recv(), if !syncing => {
                    if !batch.result.is_closed() {
                        let result = live.apply(&batch.changes, batch.permit.as_ref(), &batch.fx).await;
                        let failed = result.as_ref().is_err_and(|e| !e.is::<Stopped>());
                        let _ = batch.result.send(result);
                        if failed {
                            bail!("Mixer write could not be verified, resyncing")
                        }
                    }
                }
            }
        }
    }

    async fn maintain(&mut self) -> Result<()> {
        ensure!(
            self.last_packet.elapsed() < Duration::from_secs(2),
            "Mixer stopped responding"
        );
        ensure!(
            self.last_info.elapsed() < Duration::from_secs(10),
            "Mixer identity timed out"
        );
        // Expire each bank independently. A live control connection
        // does not imply the last spectrum or meter reading is fresh.
        let before = self.last_meter.len();
        let selected = {
            let s = self.state.read().await;
            self.last_meter.retain(|id, t| {
                t.elapsed() < Duration::from_secs(1) && !s.telemetry.awaiting_analyzer(id)
            });
            telemetry::selected(&s)
        };
        if self.last_meter.len() != before {
            self.state
                .write()
                .await
                .meters
                .retain(|id, _| self.last_meter.contains_key(id));
        }
        let renew = Instant::now() >= self.next_keepalive;
        // Follow the operator's shared analyzer selection with a read-only
        // meter subscription. Never change the RTA source to collect data.
        if self.detail_channel != selected {
            self.detail_channel = selected;
            self.last_meter.remove("0");
            let mut s = self.state.write().await;
            s.telemetry.detail_requested();
            s.meters.remove("0");
            drop(s);
            if !renew && let Some(channel) = selected {
                self.request_detail(channel).await?;
            }
        }
        if renew {
            get(&self.socket, "/xinfo").await?;
            get(&self.socket, "/xremote").await?;
            for (id, _) in BANKS {
                if id == "0" {
                    if let Some(channel) = selected {
                        self.request_detail(channel).await?;
                    }
                    continue;
                }
                send(
                    &self.socket,
                    "/meters",
                    vec![OscType::String(format!("/meters/{id}"))],
                )
                .await?;
            }
            self.next_keepalive = Instant::now() + Duration::from_secs(4);
        }
        Ok(())
    }

    async fn request_detail(&self, channel: u8) -> Result<()> {
        send(
            &self.socket,
            "/meters",
            vec![
                OscType::String("/meters/0".into()),
                OscType::Int(i32::from(channel) - 1),
            ],
        )
        .await
    }

    async fn observe(&mut self, msg: OscMessage) -> Result<Option<Change>> {
        let path = msg.addr;
        if path == "/xinfo" {
            let (model, firmware) = identity(&msg.args)?;
            let s = self.state.read().await;
            ensure!(model == s.model && firmware == s.firmware, "Mixer changed");
            self.last_info = Instant::now();
        } else if let Some(id) = path.strip_prefix("/meters/") {
            if let [OscType::Blob(bytes)] = &msg.args[..]
                && let Some(values) = meter(id, bytes)
            {
                let mut s = self.state.write().await;
                if (id == "0"
                    && (self.detail_channel.is_none()
                        || self.detail_channel != telemetry::selected(&s)))
                    || s.telemetry.awaiting_analyzer(id)
                {
                    return Ok(None);
                }
                self.last_meter.insert(id.to_owned(), Instant::now());
                if s.connected && (id != "4" || telemetry::analyzer_known(&s)) {
                    s.telemetry.observe(id, &values);
                }
                s.meters.insert(id.to_owned(), values);
            } else {
                if BANKS.iter().any(|(bank, _)| *bank == id) {
                    self.last_meter.remove(id);
                    let mut s = self.state.write().await;
                    s.meters.remove(id);
                    s.telemetry.invalid(id);
                }
                return Ok(None);
            }
        } else if let [arg] = &msg.args[..]
            && let Some(value) = params::decode(&path, arg)
        {
            let mut s = self.state.write().await;
            s.telemetry.confirm_analyzer(&path);
            let old = s.values.insert(path.clone(), value.clone());
            if s.connected && old.as_ref() != Some(&value) {
                telemetry::changed(&mut s, &path);
            }
            let changed = old.is_some_and(|old| old != value);
            if changed && let Some(prefixes) = refresh_prefixes(&path) {
                if path.starts_with("/fx/") {
                    s.values.retain(|p, _| !p.starts_with(&prefixes[0]));
                }
                let sends: Vec<_> = prefixes
                    .iter()
                    .filter_map(|prefix| prefix.strip_prefix("/bus/"))
                    .map(|bus| format!("/mix/0{bus}"))
                    .collect();
                let targets = |p: &str| {
                    prefixes.iter().any(|prefix| p.starts_with(prefix))
                        || sends.iter().any(|send| p.contains(send))
                };
                self.refresh.retain(|p| !targets(p));
                self.refresh
                    .extend(params::paths().into_iter().filter(|p| targets(p)));
            } else if changed && s.connected {
                // A fader changed from another controller. Some consoles
                // only push the addressed half of a stereo link.
                for peer in linked_paths(&path, &s.values) {
                    if !self.refresh.contains(&peer) {
                        self.refresh.push_front(peer);
                    }
                }
            }
            self.last_packet = Instant::now();
            return Ok(Some(Change { path, value }));
        } else {
            // A malformed selection event may indicate a new, unsupported
            // source or tap. Stop attributing readings to the old one now.
            if telemetry::RTA_PATHS.contains(&path.as_str()) {
                let mut s = self.state.write().await;
                s.values.remove(&path);
                s.telemetry.lose_analyzer();
                for id in ["0", "4"] {
                    self.last_meter.remove(id);
                    s.meters.remove(id);
                }
            }
            return Ok(None);
        }
        self.last_packet = Instant::now();
        Ok(None)
    }

    // Only the supervised, single-parameter advisor path incurs this extra
    // traffic. Keep processing meter and /xremote packets during the check.
    async fn verify_review(&mut self, expected: Values) -> Result<()> {
        let expected: Vec<_> = expected.into_iter().collect();
        for group in expected.chunks(4) {
            let mut pending: Values = group.iter().cloned().collect();
            for path in pending.keys() {
                get(&self.socket, path).await?;
            }
            let deadline = Instant::now() + Duration::from_millis(180);
            while !pending.is_empty() {
                let msg = time::timeout_at(deadline, receive(&self.socket))
                    .await
                    .context("Missing settings during advisor recheck")??;
                if let Some(actual) = self.observe(msg).await?
                    && let Some(want) = pending.remove(&actual.path)
                {
                    ensure!(
                        want == actual.value,
                        "{} changed during advisor recheck",
                        actual.path
                    );
                }
            }
        }
        Ok(())
    }

    async fn apply(
        &mut self,
        changes: &[Change],
        permit: Option<&Permit>,
        fx: &Values,
    ) -> Result<()> {
        if let Some(Permit::Agent {
            proposal_only: true,
            approved: Some(review),
            ..
        }) = permit
        {
            let expected = review
                .readbacks(&self.state.read().await.values)
                .map_err(|reason| Stopped { applied: 0, reason })?;
            self.verify_review(expected)
                .await
                .map_err(|reason| Stopped { applied: 0, reason })?;
        }
        for (i, c) in changes.iter().enumerate() {
            self.maintain().await?;
            let arg = {
                let state = self.state.read().await;
                ensure!(
                    state.values.contains_key(&c.path),
                    "No current value for {}",
                    c.path
                );
                fx::check_algorithm(&c.path, fx, &state.values)?;
                params::encode(c, &state.values)?
            };
            let float = matches!(arg, OscType::Float(_));
            // Check after any wait for a writable socket. WouldBlock means no
            // packet was sent. Never resend a SET that reached the socket.
            let packet = message(&c.path, vec![arg])?;
            loop {
                self.socket.writable().await?;
                check_write(permit, i, c, &*self.state.read().await)?;
                match self.socket.try_send(&packet) {
                    Ok(_) => break,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
                    Err(e) => return Err(e.into()),
                }
            }
            // Always finish readback for an already transmitted write.
            self.verify(c, float)
                .await
                .with_context(|| format!("{} unverified after {i} successful changes", c.path))?;
            if c.path.contains("/par/") {
                let state = self.state.read().await;
                fx::check_algorithm(&c.path, fx, &state.values)?;
                params::validate(c, &state.values)?;
            }
        }
        Ok(())
    }

    async fn verify(&mut self, change: &Change, float: bool) -> Result<()> {
        // The mixer itself propagates linked controls. Read the other
        // halves without assuming their values or sending any further SETs.
        let cutting = (change.path.ends_with("/level") || change.path.ends_with("/grpon"))
            && change.value.as_f64() == Some(0.);
        let mut pending = vec![change.path.clone()];
        pending.extend(linked_paths(&change.path, &self.state.read().await.values));
        for _ in 0..3 {
            for path in &pending {
                get(&self.socket, path).await?;
            }
            let deadline = Instant::now() + Duration::from_millis(140);
            while let Ok(msg) = time::timeout_at(deadline, receive(&self.socket)).await {
                if let Some(actual) = self.observe(msg?).await?
                    && ((!cutting && actual.path != change.path)
                        || (actual.value.is_f64() == float
                            && matches_readback(change, &actual.value)))
                {
                    pending.retain(|path| *path != actual.path);
                    if pending.is_empty() {
                        return Ok(());
                    }
                }
            }
        }
        bail!("Readback mismatch or timeout")
    }
}

fn refresh_prefixes(path: &str) -> Option<Vec<String>> {
    if path == "/config/linkcfg/preamp" {
        return Some(vec!["/headamp/".into()]);
    }
    if path.starts_with("/fx/")
        && let Some(base) = path.strip_suffix("/type")
    {
        return Some(vec![format!("{base}/par/")]);
    }
    for (group, width) in [("ch", 2), ("bus", 1)] {
        if let Some(pair) = path.strip_prefix(&format!("/config/{group}link/")) {
            return Some(
                pair.split('-')
                    .map(|n| format!("/{group}/{n:0>width$}/"))
                    .collect(),
            );
        }
    }
    None
}

fn matches_readback(change: &Change, actual: &Value) -> bool {
    if !actual.is_f64() {
        return *actual == change.value;
    }
    let Some(want) = change.value.as_f64() else {
        return false;
    };
    let got = actual.as_f64().unwrap();
    // Hardware quantizes normalized floats. Zero on a send must still
    // verify as exactly zero before a patch change can proceed.
    let path = &change.path;
    let tolerance = if path.ends_with("/fader") || path.ends_with("/level") {
        // XR16W firmware can truncate instead of rounding to nearest.
        if want == 0.0 { 0.0 } else { 0.00101 }
    } else if path.ends_with("/pan") {
        0.0026
    } else {
        0.01
    };
    (want - got).abs() <= tolerance
}

fn demo_values() -> Values {
    let mut values = params::defaults();
    for (p, v) in &mut values {
        if p.ends_with("/mix/on")
            || p.starts_with("/dca/") && p.ends_with("/on")
            || p.starts_with("/config/linkcfg/")
            || p.ends_with("/mix/lr") && !p.starts_with("/bus/")
        {
            *v = json!(1);
        } else if p.ends_with("/fader") {
            *v = json!(0.75);
        } else if p.ends_with("/level") {
            *v = json!(0.0);
        } else if p.ends_with("/tap") {
            *v = json!(4);
        } else if p.ends_with("/type") && p.contains("/eq/") {
            *v = json!(2);
        } else if p.ends_with("/f") && p.contains("/eq/") {
            let band: usize = p.split('/').rev().nth(1).unwrap().parse().unwrap();
            let frequencies = if p.starts_with("/bus/") || p.starts_with("/lr/") {
                [0.14, 0.28, 0.43, 0.60, 0.74, 0.90]
            } else {
                [0.17, 0.39, 0.65, 0.85, 0.0, 0.0]
            };
            *v = json!(frequencies[band - 1]);
        }
    }
    let names = [
        "Kick",
        "Snare",
        "Hi-hat",
        "Toms",
        "OH L",
        "OH R",
        "Bass",
        "Guitar",
        "Keys L",
        "Keys R",
        "Synth",
        "Percussion",
        "Lead Vox",
        "Harmony",
        "Room L",
        "Room R",
    ];
    let colors = [3, 3, 3, 3, 1, 1, 2, 4, 5, 5, 5, 3, 6, 6, 7, 7];
    for (i, name) in names.into_iter().enumerate() {
        let ch = format!("/ch/{:02}", i + 1);
        let shared = if matches!(i, 5 | 9 | 15) { i - 1 } else { i };
        let assignments = [1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 1, 4, 4, 8, 8];
        values.insert(format!("{ch}/config/name"), json!(name));
        values.insert(format!("{ch}/config/color"), json!(colors[i]));
        values.insert(format!("{ch}/config/insrc"), json!(i));
        if i >= 8 {
            // Line trim spans -12..+20 dB. Start at unity.
            values.insert(
                format!("/headamp/{:02}/gain", params::headamp(i + 1)),
                json!(0.375),
            );
        }
        values.insert(format!("{ch}/config/rtnsrc"), json!(i));
        values.insert(format!("{ch}/grp/dca"), json!(assignments[i]));
        values.insert(format!("{ch}/grp/mute"), json!(assignments[i]));
        values.insert(
            format!("{ch}/mix/fader"),
            json!(0.71 - ((shared * 7) % 11) as f32 * 0.024),
        );
        values.insert(
            format!("{ch}/mix/pan"),
            json!(match i {
                4 | 8 | 14 => 0.05,
                5 | 9 | 15 => 0.95,
                _ => 0.5,
            }),
        );
        values.insert(format!("{ch}/eq/on"), json!(1));
        values.insert(format!("{ch}/eq/1/g"), json!(0.61));
        values.insert(format!("{ch}/eq/2/g"), json!(0.38));
        values.insert(format!("{ch}/eq/3/g"), json!(0.55));
        values.insert(format!("{ch}/dyn/on"), json!(1));
        values.insert(format!("{ch}/dyn/ratio"), json!(6));
        values.insert(format!("{ch}/gate/on"), json!(i32::from(i < 4)));
        values.insert(format!("{ch}/gate/thr"), json!(0.32));
        for n in 1..=10 {
            values.insert(
                format!("{ch}/mix/{n:02}/level"),
                json!(0.21 + ((shared * 13 + n * 7) % 12) as f32 * 0.03),
            );
            if n <= 6 {
                values.insert(format!("{ch}/mix/{n:02}/tap"), json!(3));
            }
        }
    }
    for (group, names) in [
        ("dca", ["Drums", "Band", "Vocals", "Room"]),
        ("rtn", ["Plate", "Echo", "Comp", "Limiter"]),
        ("fxsend", ["Plate", "Echo", "Comp", "Limiter"]),
    ] {
        for (i, name) in names.into_iter().enumerate() {
            values.insert(format!("/{group}/{}/config/name", i + 1), json!(name));
            values.insert(format!("/{group}/{}/config/color", i + 1), json!(i + 2));
        }
    }
    for (i, name) in ["Drummer", "Keys", "Guitar", "Vocal", "Cue L", "Cue R"]
        .into_iter()
        .enumerate()
    {
        values.insert(format!("/bus/{}/config/name", i + 1), json!(name));
        values.insert(format!("/bus/{}/config/color", i + 1), json!(i + 1));
        if i < 4 {
            values.insert(format!("/routing/aux/{:02}/src", i + 1), json!(26 + i));
            values.insert(format!("/routing/aux/{:02}/pos", i + 1), json!(10));
        }
    }
    for (n, id) in [2, 10, 43, 38].into_iter().enumerate() {
        fx::reset_demo(&mut values, &format!("/fx/{}", n + 1), id);
    }
    // Give the four demo faceplates distinct, illustrative settings. Nothing
    // here is a factory preset or a starting point for the live console.
    for (slot, row) in [
        (
            1,
            json!([
                0.14, 0.38, 0.6, 0.75, 0.84, 0.5, 0.58, 0.8, 0.5, 0.68, 0.36, 0.2, 0.08, 0.12,
                0.59, 0.56
            ]),
        ),
        (
            2,
            json!([0.42, 0.125, 1, 4, 2, 0.5, 0.64, 0.8, 0.72, 0.32, 0.24, 0.68]),
        ),
        (
            3,
            json!([
                0, 0.65, 0.37, 0.2, 0.5, 0.75, 0.5, 0, 0.5, 0.68, 0.6, 0.4, 0.625, 0.5
            ]),
        ),
        (4, json!([0.0, 0.944, 0.22, 0.4, 0.3, 0.48, 1, 0])),
    ] {
        for (i, value) in row.as_array().unwrap().iter().enumerate() {
            values.insert(format!("/fx/{slot}/par/{:02}", i + 1), value.clone());
        }
    }
    for (path, value) in [
        ("/routing/main/02/src", json!(1)),
        ("/routing/usb/01/src", json!(36)),
        ("/routing/usb/02/src", json!(37)),
        ("/config/solo/level", json!(0.68)),
        ("/config/solo/source", json!(1)),
        ("/rtn/aux/config/name", json!("Playback")),
        ("/lr/config/name", json!("Main LR")),
        ("/config/chlink/5-6", json!(1)),
        ("/config/chlink/9-10", json!(1)),
        ("/config/chlink/15-16", json!(1)),
        ("/-stat/usbmounted", json!(1)),
        ("/-stat/tape/file", json!("Rehearsal.wav")),
        ("/-stat/tape/rtime", json!(7200)),
        ("/-stat/rta/source", json!(31)),
        ("/-snap/index", json!(1)),
        ("/-snap/01/name", json!("Soundcheck")),
        ("/-snap/02/name", json!("Encore")),
    ] {
        values.insert(path.into(), value);
    }
    values
}

// Stereo links belong to strips. Resolve their patched physical inputs
// before looking for a trim partner, including shared or repatched inputs.
fn line_trim_pairs(values: &Values) -> impl Iterator<Item = [String; 2]> + '_ {
    (1..=16).step_by(2).filter_map(|left| {
        let right = left + 1;
        if values.get(&format!("/config/chlink/{left}-{right}"))? != 1 {
            return None;
        }
        let trim = |ch| {
            let socket = params::input_socket(values, &format!("/ch/{ch:02}"))?;
            (socket > 8).then(|| format!("/headamp/{:02}/gain", params::headamp(socket)))
        };
        let pair = [trim(left)?, trim(right)?];
        (pair[0] != pair[1] && pair.iter().all(|p| values.contains_key(p))).then_some(pair)
    })
}

/// Other parameters the console can affect implicitly. Used both to
/// validate possible feedback paths and to refresh real mixer state.
pub(crate) fn linked_paths(path: &str, values: &Values) -> Vec<String> {
    let mut peers = Vec::new();
    let enabled = |key: &str| values.get(key).is_some_and(|v| v == 1);
    if path.starts_with("/headamp/") && enabled("/config/linkcfg/preamp") {
        for pair in line_trim_pairs(values) {
            if let Some(i) = pair.iter().position(|p| p == path)
                && !peers.contains(&pair[1 - i])
            {
                peers.push(pair[1 - i].clone());
            }
        }
        return peers;
    }
    let sibling = |group: &str, number: usize| {
        let first = (number - 1) / 2 * 2 + 1;
        enabled(&format!("/config/{group}link/{first}-{}", first + 1))
            .then_some(if number == first { first + 1 } else { first })
    };
    let mut parts = path.trim_start_matches('/').splitn(3, '/');
    let (Some(kind @ ("ch" | "bus" | "rtn")), Some(id), Some(suffix)) =
        (parts.next(), parts.next(), parts.next())
    else {
        return peers;
    };
    let mut strips = vec![format!("/{kind}/{id}")];
    let group = match suffix.split('/').next() {
        Some("mix") if !suffix.ends_with("/pan") => "fdrmute",
        Some("gate" | "dyn") => "dyn",
        Some("eq" | "geq") => "eq",
        Some("preamp") => "preamp",
        _ => return peers,
    };
    if kind != "rtn"
        && enabled(&format!("/config/linkcfg/{group}"))
        && let Ok(i @ 1..) = id.parse::<usize>()
        && let Some(other) = sibling(kind, i)
    {
        let width = if kind == "ch" { 2 } else { 1 };
        let peer = format!("/{kind}/{other:0width$}");
        peers.push(format!("{peer}/{suffix}"));
        strips.push(peer);
    }
    if let Some((destination, control)) =
        suffix.strip_prefix("mix/").and_then(|s| s.split_once('/'))
        && let Ok(n @ 1..=6) = destination.parse::<usize>()
        && let Some(other) = sibling("bus", n)
    {
        peers.extend(
            strips
                .iter()
                .map(|strip| format!("{strip}/mix/{other:02}/{control}")),
        );
    }
    peers.retain(|p| values.contains_key(p));
    peers
}

fn demo_apply(values: &mut Values, change: Change) {
    let Change { path, mut value } = change;
    if path == "/config/linkcfg/preamp" && value == 1 && values.get(&path) == Some(&json!(0)) {
        for [left, right] in line_trim_pairs(values).collect::<Vec<_>>() {
            values.insert(right, values[&left].clone());
        }
    }
    if path.starts_with("/fx/")
        && let Some(slot) = path.strip_suffix("/type")
    {
        fx::reset_demo(values, slot, value.as_u64().unwrap() as usize);
        return;
    }
    // Browser JSON encodes the endpoints of normalized sliders as integers.
    if path.contains("/par/") && values[&path].is_f64() {
        value = json!(value.as_f64().unwrap());
    }
    for peer in linked_paths(&path, values) {
        values.insert(peer, value.clone());
    }
    if path == "/-stat/tape/state" && value == 0 {
        values.insert("/-stat/tape/etime".into(), json!(0));
    }
    values.insert(path, value);
}

fn demo_gain(position: f32) -> f32 {
    if position <= 0.0 {
        -128.0
    } else if position < 0.0625 {
        480.0 * position - 90.0
    } else if position < 0.25 {
        160.0 * position - 70.0
    } else if position < 0.5 {
        80.0 * position - 50.0
    } else {
        40.0 * position - 30.0
    }
}

fn demo_levels(s: &mut State, t: f32) {
    let v = &s.values;
    let number = |key: &str| v.get(key).and_then(Value::as_f64).unwrap_or_default() as f32;
    let mut levels = vec![-128.0; 40];
    let mut dynamics = vec![0.0; 39];
    let mut dca = vec![-128.0_f32; 4];
    let mut solo = -128.0_f32;
    let mut detail = vec![-128.0; 8];
    let source = number("/-stat/rta/source") as usize;
    for i in 0..16 {
        let ch = format!("/ch/{:02}", i + 1);
        let x = i as f32;
        // Decaying pulses plus a slower envelope create deterministic,
        // visually distinct meter motion without creating any audio.
        let pulse = (t * (1.9 + (i % 4) as f32 * 0.22) + x * 0.49).fract();
        let trim = params::input_socket(v, &ch)
            .filter(|&input| input > 8 && number(&format!("{ch}/preamp/rtnsw")) == 0.0)
            .map(|input| {
                number(&format!("/headamp/{:02}/gain", params::headamp(input))) * 32.0 - 12.0
            })
            .unwrap_or_default();
        let pre = -19.0 + 13.0 * (-3.6 * pulse).exp() + 4.0 * (t * 2.7 + x).sin()
            - (i % 5) as f32 * 1.8
            + trim;
        levels[i] = pre;
        let gate = number(&format!("{ch}/gate/thr")) * 80.0 - 80.0;
        if number(&format!("{ch}/gate/on")) > 0.0 && pre < gate {
            dynamics[i] = -20.0;
        }
        let thr = number(&format!("{ch}/dyn/thr")) * 60.0 - 60.0;
        dynamics[i + 16] = -number(&format!("{ch}/dyn/on")) * (pre - thr).max(0.0) * 0.45;
        let mut gain = demo_gain(number(&format!("{ch}/mix/fader")));
        let mut live = number(&format!("{ch}/mix/on")) > 0.0;
        let groups = number(&format!("{ch}/grp/dca")) as u8;
        let mute = number(&format!("{ch}/grp/mute")) as u8;
        for (k, level) in dca.iter_mut().enumerate() {
            if groups & (1 << k) != 0 {
                gain += demo_gain(number(&format!("/dca/{}/fader", k + 1)));
                live &= number(&format!("/dca/{}/on", k + 1)) > 0.0;
                *level = level.max(pre + gain);
            }
            if mute & (1 << k) != 0 {
                live &= number(&format!("/config/mute/{}", k + 1)) == 0.0;
            }
        }
        let post = if live { pre + gain } else { -128.0 };
        if i == source {
            detail = vec![
                pre,
                pre,
                dynamics[i],
                dynamics[i + 16],
                post,
                post,
                pre,
                pre,
            ];
        }
        if number(&format!("/-stat/solosw/{:02}", i + 1)) > 0.0 {
            solo = solo.max(pre);
        }
        if !live {
            continue;
        }
        if number(&format!("{ch}/mix/lr")) > 0.0 {
            let pan = number(&format!("{ch}/mix/pan"));
            levels[36] = levels[36].max(post + 10.0 * (1.0 - pan).log10());
            levels[37] = levels[37].max(post + 10.0 * pan.log10());
        }
        for n in 1..=10 {
            let route = format!("{ch}/mix/{n:02}");
            let signal = if number(&format!("{route}/tap")) < 4.0 {
                pre
            } else {
                post
            };
            let level = demo_gain(number(&format!("{route}/level")));
            levels[25 + n] = levels[25 + n].max(signal + level);
        }
    }
    for k in 0..4 {
        let fx = levels[32 + k] + demo_gain(number(&format!("/fxsend/{}/mix/fader", k + 1)));
        for side in 0..2 {
            levels[18 + 2 * k + side] = if number(&format!("/fxsend/{}/mix/on", k + 1)) > 0.0 {
                (fx - 4.0 + (t + (side + k) as f32).sin()).max(-128.0)
            } else {
                -128.0
            };
        }
    }
    for side in 0..2 {
        levels[36 + side] = if number("/lr/mix/on") > 0.0 {
            (levels[36 + side] + demo_gain(number("/lr/mix/fader"))).clamp(-128.0, 0.0)
        } else {
            -128.0
        };
        let monitor = if solo > -128.0 {
            solo
        } else {
            levels[36 + side]
        };
        if number("/config/solo/mute") == 0.0 {
            levels[38 + side] = (monitor + demo_gain(number("/config/solo/level"))).max(-128.0);
        }
        if number("/-stat/tape/state") == 2.0 {
            levels[16 + side] = -20.0 + 4.0 * (t + side as f32).sin();
        }
    }
    let reference = match source {
        0..=15 => levels[source],
        16..=20 => levels[16 + (source - 16) * 2],
        21..=30 => levels[source + 5],
        31 => levels[36].max(levels[37]),
        _ => levels[38].max(levels[39]),
    };
    let rta = (0..100)
        .map(|i| {
            let x = i as f32;
            let peak = 16.0 * (-((x - 30.0 - 8.0 * (t * 1.6).sin()) / 7.0).powi(2)).exp();
            let ripple = 5.0 * (x * 0.5 + t * 1.4).sin() + 3.0 * (x * 7.7 - t * 9.3).sin();
            (reference - 25.0 - 0.19 * x + peak + ripple).clamp(-128.0, 0.0)
        })
        .collect();
    let tape = vec![levels[36], levels[37], levels[16], levels[17]];
    s.meters = [
        ("0", detail),
        ("1", levels),
        ("4", rta),
        ("6", dynamics),
        ("8", dca),
        ("9", tape),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    if telemetry::selected(s).is_none() {
        s.meters.remove("0");
    }
    for path in telemetry::RTA_PATHS {
        s.telemetry.confirm_analyzer(path);
    }
    for (id, values) in &s.meters {
        s.telemetry.observe(id, values);
    }
}

async fn demo_batch(
    state: &Shared,
    changes: Vec<Change>,
    permit: Option<&Permit>,
    fx: &Values,
) -> Result<()> {
    let mut s = state.write().await;
    for (i, change) in changes.into_iter().enumerate() {
        if i > 0 && permit.is_some() {
            // Simulated writes have no network round trip to let the operator
            // intercede. Give disarm and revocation a chance between edits.
            drop(s);
            tokio::task::yield_now().await;
            s = state.write().await;
        }
        check_write(permit, i, &change, &s)?;
        fx::check_algorithm(&change.path, fx, &s.values)?;
        params::validate(&change, &s.values)?;
        if s.values.get(&change.path) != Some(&change.value) {
            telemetry::changed(&mut s, &change.path);
        }
        demo_apply(&mut s.values, change);
    }
    Ok(())
}

async fn demo(state: Shared, active: watch::Sender<Session>) {
    let (tx, mut requests) = mpsc::channel::<Batch>(1);
    {
        let mut s = state.write().await;
        s.demo = true;
        s.model = "XR16W".into();
        s.firmware = "Simulator".into();
        s.values = demo_values();
        demo_levels(&mut s, 0.0);
        s.connected = true;
        active.send_replace(Some(tx));
    }
    let start = Instant::now();
    let mut tick = time::interval(Duration::from_millis(50));
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut last_second = 0;
    loop {
        tokio::select! {
            _ = active.closed() => break,
            Some(batch) = requests.recv() => {
                if batch.result.is_closed() {continue;}
                let result = demo_batch(&state, batch.changes, batch.permit.as_ref(), &batch.fx).await;
                let _ = batch.result.send(result);
            }
            _ = tick.tick() => {
                let elapsed = start.elapsed();
                let mut s = state.write().await;
                if elapsed.as_secs() > last_second {
                    if let Some(mode @ (2|4|5|6)) = s.values["/-stat/tape/state"].as_i64() {
                        let t = s.values["/-stat/tape/etime"].as_u64().unwrap_or_default();
                        let t = match mode {5=> t+8, 6=>t.saturating_sub(8), _=>t+1};
                        s.values.insert("/-stat/tape/etime".into(),json!(t));
                        s.values.insert("/-stat/tape/rtime".into(),json!(7200u64.saturating_sub(t)));
                    }
                    last_second = elapsed.as_secs();
                }
                demo_levels(&mut s,elapsed.as_secs_f32());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(path: &str, value: Value) -> Change {
        Change {
            path: path.into(),
            value,
        }
    }

    fn blob(n: u32) -> Vec<u8> {
        let mut bytes = n.to_le_bytes().to_vec();
        for _ in 0..n {
            bytes.extend_from_slice(&(-6144i16).to_le_bytes());
        }
        bytes
    }

    #[test]
    fn interprets_only_correct_little_endian_meter_banks() {
        for (bank, n) in BANKS {
            let mut bytes = blob(n as u32);
            assert_eq!(meter(bank, &bytes), Some(vec![-24.0; n]));
            bytes.pop();
            assert!(meter(bank, &bytes).is_none());
        }
        assert!(meter("0", &blob(40)).is_none());
        assert!(meter("unknown", &blob(40)).is_none());
        assert!(meter("1", &[255; 4]).is_none());
        assert!(meter("1", &[]).is_none());
    }

    #[test]
    fn matches_hardware_rounding_but_requires_silence_for_cut_sends() {
        let fader = set("/lr/mix/fader", json!(0.75));
        assert!(matches_readback(&fader, &json!(767.0 / 1023.0)));
        assert!(matches_readback(
            &set("/lr/mix/fader", json!(0.375)),
            &json!(0.37438905239105225)
        ));
        assert!(!matches_readback(&fader, &json!(0.7511)));
        let cut = set("/rtn/1/mix/09/level", json!(0.0));
        assert!(!matches_readback(&cut, &json!(0.00001)));
        assert!(matches_readback(&cut, &json!(0.0)));
        assert_eq!(
            refresh_prefixes("/config/chlink/9-10").unwrap(),
            ["/ch/09/", "/ch/10/"]
        );
        assert_eq!(
            refresh_prefixes("/config/buslink/3-4").unwrap(),
            ["/bus/3/", "/bus/4/"]
        );
        assert_eq!(refresh_prefixes("/fx/2/type").unwrap(), ["/fx/2/par/"]);
    }

    #[tokio::test]
    async fn simulator_matches_catalog_and_rejects_bad_batches_before_editing() -> Result<()> {
        let state = Arc::new(RwLock::new(State::default()));
        let mut driver = start(None, state.clone());
        time::timeout(Duration::from_secs(2), driver.0.changed()).await??;
        {
            let s = state.read().await;
            assert!(s.demo && s.connected);
            for (p, v) in &s.values {
                if params::writable(p) && !p.starts_with("/-snap/") {
                    params::validate(&set(p, v.clone()), &s.values)?;
                }
            }
            assert!(
                params::paths()
                    .iter()
                    .all(|p| p.contains("/par/") || s.values.contains_key(p))
            );
            // Main LR has no input-specific detail subscription.
            assert!(!s.meters.contains_key("0"));
            for (key, n) in BANKS.into_iter().filter(|(id, _)| *id != "0") {
                assert_eq!(s.meters[key].len(), n);
            }
        }
        let mute = set("/ch/09/mix/on", json!(0));
        assert!(
            driver
                .apply(vec![mute.clone(), set("/-action/initall", json!(1))])
                .await
                .is_err()
        );
        assert_eq!(state.read().await.values[&mute.path], 1);
        driver
            .apply(vec![mute, set("/lr/mix/on", json!(0))])
            .await?;
        let mut s = state.write().await;
        assert_eq!(s.values["/ch/10/mix/on"], 0);
        demo_levels(&mut s, 1.0);
        assert_eq!(s.meters["1"][36..38], [-128.0, -128.0]);
        Ok(())
    }

    #[test]
    fn demo_trim_follows_line_socket_and_leaves_other_inputs_alone() {
        let mut s = State {
            values: demo_values(),
            ..Default::default()
        };
        s.values.insert("/ch/01/config/insrc".into(), json!(8));
        demo_apply(&mut s.values, set("/config/linkcfg/preamp", json!(0)));
        demo_levels(&mut s, 1.0);
        let before = s.meters["1"].clone();
        demo_apply(&mut s.values, set("/headamp/17/gain", json!(0.140625)));
        demo_levels(&mut s, 1.0);
        for (i, &level) in before.iter().take(16).enumerate() {
            let expected = if matches!(i, 0 | 8) {
                level - 7.5
            } else {
                level
            };
            assert!((s.meters["1"][i] - expected).abs() < 0.0001);
        }
    }

    #[test]
    fn line_trim_link_follows_the_patched_pair_and_relinks_from_the_left() {
        let mut v = demo_values();
        let left = "/headamp/17/gain";
        let right = "/headamp/18/gain";
        assert_eq!(linked_paths(left, &v), [right]);
        assert_eq!(linked_paths(right, &v), [left]);
        demo_apply(&mut v, set(left, json!(0.140625)));
        assert_eq!(v[right], 0.140625);
        demo_apply(&mut v, set("/config/linkcfg/preamp", json!(0)));
        demo_apply(&mut v, set(right, json!(0.375)));
        assert_eq!(v[left], 0.140625);
        assert_eq!(v[right], 0.375);
        demo_apply(&mut v, set("/config/linkcfg/preamp", json!(1)));
        assert_eq!(v[right], 0.140625);
        v.insert("/ch/10/config/insrc".into(), json!(11));
        assert_eq!(linked_paths(left, &v), ["/headamp/20/gain"]);
        assert!(linked_paths(right, &v).is_empty());
    }

    #[test]
    fn stereo_sends_cover_both_input_and_destination_links() {
        let mut v = demo_values();
        v.insert("/config/buslink/1-2".into(), json!(1));
        let path = "/ch/10/mix/01/level";
        assert_eq!(
            linked_paths(path, &v),
            [
                "/ch/09/mix/01/level",
                "/ch/10/mix/02/level",
                "/ch/09/mix/02/level"
            ]
        );
        assert!(linked_paths("/ch/10/mix/pan", &v).is_empty());
        v.insert("/config/linkcfg/fdrmute".into(), json!(0));
        assert_eq!(linked_paths(path, &v), ["/ch/10/mix/02/level"]);
        assert_eq!(
            linked_paths("/rtn/1/mix/02/level", &v),
            ["/rtn/1/mix/01/level"]
        );
    }

    fn agent_grant() -> Result<(Arc<crate::store::Store>, Permit)> {
        let db = Arc::new(crate::store::Store::new(
            rusqlite::Connection::open_in_memory()?,
        )?);
        db.issue("agent", "Bot", "secret", 900)?;
        db.arm(true)?;
        let permit = db.permit("Bot")?;
        Ok((db, permit))
    }

    #[tokio::test]
    async fn demo_revocation_stops_before_the_next_change() -> Result<()> {
        let (db, permit) = agent_grant()?;
        let state = Arc::new(RwLock::new(State {
            connected: true,
            values: demo_values(),
            ..State::default()
        }));
        let changes = vec![set("/lr/mix/on", json!(0)), set("/lr/mix/on", json!(1))];
        let fx = Values::new();
        let (result, revoke) = tokio::join!(
            biased;
            demo_batch(&state, changes, Some(&permit), &fx),
            async { db.revoke("Bot") }
        );
        revoke?;
        assert_eq!(result.unwrap_err().downcast::<Stopped>()?.applied, 1);
        assert_eq!(state.read().await.values["/lr/mix/on"], 0);
        Ok(())
    }

    #[tokio::test]
    async fn advisor_recheck_gets_only_and_refuses_missing_or_changed_values() -> Result<()> {
        let client = UdpSocket::bind("127.0.0.1:0").await?;
        let mixer = UdpSocket::bind("127.0.0.1:0").await?;
        client.connect(mixer.local_addr()?).await?;
        mixer.connect(client.local_addr()?).await?;
        let state = Arc::new(RwLock::new(State {
            connected: true,
            values: demo_values(),
            ..State::default()
        }));
        let mut session = Live {
            socket: client,
            state: &state,
            refresh: VecDeque::new(),
            last_info: Instant::now(),
            last_packet: Instant::now(),
            last_meter: BTreeMap::new(),
            detail_channel: None,
            next_keepalive: Instant::now() + Duration::from_secs(4),
        };
        let key = "/ch/01/mix/on";
        for reply in [Some(1), Some(0), None] {
            let expected = Values::from([(key.into(), json!(1))]);
            let (verified, responded) = tokio::join!(session.verify_review(expected), async {
                let request = time::timeout(Duration::from_secs(1), receive(&mixer)).await??;
                assert_eq!(request.addr, key);
                assert!(request.args.is_empty());
                if let Some(value) = reply {
                    send(&mixer, key, vec![OscType::Int(value)]).await?;
                }
                Ok::<_, anyhow::Error>(())
            });
            responded?;
            assert_eq!(verified.is_ok(), reply == Some(1));
        }
        assert_eq!(state.read().await.values[key], 0);
        Ok(())
    }

    #[tokio::test]
    async fn detail_follows_the_requested_input_without_writing_the_analyzer() -> Result<()> {
        let client = UdpSocket::bind("127.0.0.1:0").await?;
        let mixer = UdpSocket::bind("127.0.0.1:0").await?;
        client.connect(mixer.local_addr()?).await?;
        mixer.connect(client.local_addr()?).await?;
        let state = Arc::new(RwLock::new(State {
            connected: true,
            values: demo_values(),
            ..State::default()
        }));
        let mut session = Live {
            socket: client,
            state: &state,
            refresh: VecDeque::new(),
            last_info: Instant::now(),
            last_packet: Instant::now(),
            last_meter: BTreeMap::new(),
            detail_channel: None,
            next_keepalive: Instant::now() + Duration::from_secs(4),
        };
        let source = |v| OscMessage {
            addr: "/-stat/rta/source".into(),
            args: vec![OscType::Int(v)],
        };
        let frame = |id, count| OscMessage {
            addr: format!("/meters/{id}"),
            args: vec![OscType::Blob(blob(count))],
        };
        session.observe(source(8)).await?;
        session.maintain().await?;
        let request = time::timeout(Duration::from_secs(1), receive(&mixer)).await??;
        assert_eq!(request.addr, "/meters");
        assert_eq!(
            request.args,
            vec![OscType::String("/meters/0".into()), OscType::Int(8)]
        );
        // Late source-free packets during the switch must not populate either bank.
        session.observe(frame(0, 8)).await?;
        session.observe(frame(4, 100)).await?;
        assert!(state.read().await.meters.is_empty());
        session.observe(source(31)).await?;
        session.maintain().await?;
        session.observe(frame(0, 8)).await?;
        assert!(session.detail_channel.is_none());
        assert!(state.read().await.meters.is_empty());
        {
            let mut s = state.write().await;
            s.telemetry.fill_window([-15.; 40], [-2.; 39], [-50.; 100]);
            s.meters.insert("4".into(), vec![-50.; 100]);
            assert!(s.telemetry.current(15, true));
        }
        session.observe(source(99)).await?;
        {
            let s = state.read().await;
            assert!(!s.telemetry.current(15, true));
            assert!(s.telemetry.current(15, false));
            assert!(!s.meters.contains_key("4"));
            assert!(!s.values.contains_key("/-stat/rta/source"));
        }
        // A malformed frame immediately removes the bank's previous good data.
        session.observe(frame(1, 40)).await?;
        assert!(state.read().await.meters.contains_key("1"));
        let generation = state.read().await.telemetry.generation();
        session.observe(frame(1, 39)).await?;
        let s = state.read().await;
        assert!(s.meters.is_empty());
        assert_ne!(s.telemetry.generation(), generation);
        Ok(())
    }

    #[tokio::test]
    async fn loopback_mixer_bootstraps_renews_and_drops_stale_session() -> Result<()> {
        let (db, permit) = agent_grant()?;
        let socket = UdpSocket::bind("127.0.0.1:0").await?;
        let state = Arc::new(RwLock::new(State::default()));
        let mut driver = start(Some(socket.local_addr()?), state.clone());
        let fader = set("/ch/09/mix/fader", json!(0.7));
        assert!(driver.apply(vec![fader.clone()]).await.is_err());
        let renewed = tokio::sync::Notify::new();
        let fake = async {
            let mut buf = [0; 256];
            let (n, peer) = socket.recv_from(&mut buf).await?;
            assert_eq!(buf[..n], message("/xinfo", vec![])?);
            socket.connect(peer).await?;
            let info = |model: &str| {
                vec![
                    OscType::String("127.0.0.1".into()),
                    OscType::String("Test".into()),
                    OscType::String(model.into()),
                    OscType::String("1.22".into()),
                ]
            };
            send(&socket, "/xinfo", info("XR16W")).await?;
            let mut values = demo_values();
            let mut renewals = 0;
            let mut writes = 0;
            loop {
                let msg = receive(&socket).await?;
                match msg.addr.as_str() {
                    "/xinfo" => send(&socket, "/xinfo", info("XR16W")).await?,
                    "/xremote" => {
                        renewals += 1;
                        if renewals == 2 {
                            renewed.notify_one();
                        }
                    }
                    "/meters" => {
                        let OscType::String(ref path) = msg.args[0] else {
                            bail!("Meter ID missing")
                        };
                        let (_, count) = BANKS.iter().find(|(k, _)| path.ends_with(k)).unwrap();
                        send(&socket, path, vec![OscType::Blob(blob(*count as u32))]).await?;
                    }
                    "/lr/mix/on" if !msg.args.is_empty() => {
                        // Withdraw permission after the first SET but before
                        // readback. The second (unmute) must never be sent.
                        assert_eq!(msg.args, vec![OscType::Int(0)]);
                        db.arm(false)?;
                        values.insert(msg.addr, json!(0));
                    }
                    path if path.starts_with("/fx/") && !msg.args.is_empty() => {
                        let expected = match path {
                            "/fx/1/type" => OscType::Int(10),
                            "/fx/1/par/03" => OscType::Int(2),
                            "/fx/1/par/01" => OscType::Float(1.0),
                            _ => bail!("Unexpected FX write to {path}"),
                        };
                        assert_eq!(msg.args, vec![expected.clone()]);
                        demo_apply(
                            &mut values,
                            set(path, params::decode(path, &expected).unwrap()),
                        );
                    }
                    path if !msg.args.is_empty() => {
                        assert_eq!(path, "/ch/09/mix/fader");
                        writes += 1;
                        values.insert(path.into(), json!(0.7));
                        // Deliberately unequal values to test real peer readback.
                        values.insert("/ch/10/mix/fader".into(), json!(0.69));
                    }
                    path if params::writable(path)
                        && !path.starts_with("/-snap/")
                        && values.contains_key(path) =>
                    {
                        send(
                            &socket,
                            path,
                            vec![params::encode(&set(path, values[path].clone()), &values)?],
                        )
                        .await?;
                        if path == "/ch/10/mix/fader" && writes > 0 {
                            assert_eq!(writes, 1);
                            assert!(renewals >= 2);
                            send(&socket, "/xinfo", info("XR18")).await?;
                            return Ok::<(), anyhow::Error>(());
                        }
                    }
                    _ => {}
                }
            }
        };
        let client = async {
            driver.0.changed().await?;
            renewed.notified().await;
            while !state.read().await.meters.contains_key("4") {
                tokio::task::yield_now().await;
            }
            {
                let s = state.read().await;
                assert!(s.connected && !s.demo);
                assert_eq!(s.model, "XR16W");
                assert_eq!(s.meters["4"].len(), 100);
            }
            // A type switch clears the old shape. Wait for the new slot
            // to report a discrete choice and a normalized float.
            driver.apply(vec![set("/fx/1/type", json!(10))]).await?;
            let choice = "/fx/1/par/03";
            let time = "/fx/1/par/01";
            let edits = vec![set(choice, json!(2)), set(time, json!(1))];
            let fx = loop {
                let s = state.read().await;
                assert!(!s.values.contains_key("/fx/1/par/16"));
                if s.values.contains_key(choice) && s.values.contains_key(time) {
                    break fx::snapshot(&edits, &[], &s.values)?;
                }
                drop(s);
                tokio::task::yield_now().await;
            };
            driver.apply_checked(edits, None, fx).await?;
            assert_eq!(state.read().await.values[choice], json!(2));
            assert_eq!(state.read().await.values[time], json!(1.0));
            let changes = vec![set("/lr/mix/on", json!(0)), set("/lr/mix/on", json!(1))];
            let stopped = driver
                .apply_checked(changes, Some(permit), Values::new())
                .await
                .unwrap_err();
            assert_eq!(stopped.downcast::<Stopped>()?.applied, 1);
            assert_eq!(state.read().await.values["/lr/mix/on"], 0);
            assert!(!driver.0.has_changed()?);
            // The console can still edit immediately on this same session.
            driver.apply(vec![fader.clone()]).await?;
            driver.0.changed().await?;
            assert!(driver.apply(vec![fader]).await.is_err());
            while state.read().await.connected {
                tokio::task::yield_now().await;
            }
            let s = state.read().await;
            assert_eq!(s.epoch, 1);
            assert!(s.values.is_empty() && s.meters.is_empty());
            Ok::<(), anyhow::Error>(())
        };
        time::timeout(Duration::from_secs(30), async {
            tokio::try_join!(fake, client)
        })
        .await??;
        Ok(())
    }

    // Only loopback sockets. A fake console interleaves meter frames and
    // unrelated updates with GET replies and deliberately drops a SET.
    #[tokio::test]
    async fn ordered_writes_halt_on_failed_verification() -> Result<()> {
        let client = UdpSocket::bind("127.0.0.1:0").await?;
        let mixer = UdpSocket::bind("127.0.0.1:0").await?;
        client.connect(mixer.local_addr()?).await?;
        mixer.connect(client.local_addr()?).await?;
        let state = Arc::new(RwLock::new(State {
            connected: true,
            values: demo_values(),
            ..State::default()
        }));
        let mut session = Live {
            socket: client,
            state: &state,
            refresh: VecDeque::new(),
            last_info: Instant::now(),
            last_packet: Instant::now(),
            last_meter: BTreeMap::new(),
            detail_channel: None,
            next_keepalive: Instant::now() + Duration::from_secs(4),
        };
        let fake = async {
            let mut sets = Vec::new();
            for _ in 0..6 {
                let msg = receive(&mixer).await?;
                if !msg.args.is_empty() {
                    sets.push(msg);
                } else {
                    send(&mixer, "/ch/08/mix/on", vec![OscType::Int(0)]).await?;
                    send(&mixer, "/meters/1", vec![OscType::Blob(blob(40))]).await?;
                    let actual = if msg.addr == "/lr/mix/on" {
                        OscType::Int(0)
                    } else {
                        OscType::Float(0.1)
                    };
                    send(&mixer, &msg.addr, vec![actual]).await?;
                }
            }
            Ok::<_, anyhow::Error>(sets)
        };
        let changes = [
            set("/lr/mix/on", json!(0)),
            set("/ch/01/mix/fader", json!(0.7)),
            set("/lr/mix/on", json!(1)),
        ];
        let (writes, result) = time::timeout(Duration::from_secs(3), async {
            let fx = Values::new();
            tokio::join!(fake, session.apply(&changes, None, &fx))
        })
        .await?;
        let writes = writes?;
        assert!(result.is_err());
        assert_eq!(writes.len(), 2);
        assert_eq!(writes[0].addr, changes[0].path);
        assert_eq!(writes[1].addr, changes[1].path);
        let s = state.read().await;
        assert_eq!(s.values["/lr/mix/on"], 0);
        assert_eq!(s.values["/ch/08/mix/on"], 0);
        assert_eq!(s.meters["1"], vec![-24.0; 40]);
        Ok(())
    }
}
