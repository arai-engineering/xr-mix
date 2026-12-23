//! Read-only X AIR discovery. Each interface gets an ephemeral socket so
//! discovery replies never reach the live mixer's command queue.
use crate::driver;
use anyhow::{Context, Result};
use if_addrs::IfAddr;
use rosc::{OscPacket, OscType, decoder};
use serde::Serialize;
use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use tokio::net::UdpSocket;
use tokio::task::JoinSet;
use tokio::time::{self, Duration};

const PORT: u16 = 10024;
const RETRY: Duration = Duration::from_millis(550);

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct Mixer {
    pub ip: IpAddr,
    pub name: String,
    pub model: String,
    pub firmware: String,
}

// Neither terminal controls nor direction overrides belong in a device label.
fn label(value: &str) -> String {
    value
        .trim()
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(64)
        .collect()
}

fn reply(ip: IpAddr, packet: &[u8]) -> Option<Mixer> {
    if !packet.starts_with(b"/xinfo\0") {
        return None;
    }
    let ([], OscPacket::Message(msg)) = decoder::decode_udp(packet).ok()? else {
        return None;
    };
    let (model, firmware) = driver::identity(&msg.args).ok()?;
    let OscType::String(name) = &msg.args[1] else {
        return None;
    };
    // Never redirect a connection to an address supplied in the OSC payload.
    Some(Mixer {
        ip,
        name: label(name),
        model,
        firmware: label(&firmware),
    })
}

#[derive(Clone, Copy)]
enum Target {
    Direct(SocketAddr),
    Broadcast {
        local: Ipv4Addr,
        mask: Ipv4Addr,
        broadcast: Ipv4Addr,
    },
}

impl Target {
    fn accepts(self, peer: SocketAddr) -> bool {
        match self {
            Self::Direct(addr) => peer == addr,
            Self::Broadcast {
                local,
                mask,
                broadcast,
            } => {
                peer.port() == PORT
                    && matches!(peer.ip(), IpAddr::V4(ip)
                        if (ip & mask) == (local & mask) && ip != broadcast && ip != local)
            }
        }
    }

    async fn probe(self, retry: Duration) -> Result<BTreeMap<IpAddr, Mixer>> {
        let (source, dest) = match self {
            Self::Direct(addr) if addr.is_ipv6() => (IpAddr::V6(Ipv6Addr::UNSPECIFIED), addr),
            Self::Direct(addr) => (IpAddr::V4(Ipv4Addr::UNSPECIFIED), addr),
            Self::Broadcast {
                local, broadcast, ..
            } => (IpAddr::V4(local), SocketAddr::new(broadcast.into(), PORT)),
        };
        let socket = UdpSocket::bind((source, 0)).await?;
        if matches!(self, Self::Broadcast { .. }) {
            socket.set_broadcast(true)?;
        }
        let query = driver::message("/xinfo", vec![])?;
        let mut found = BTreeMap::new();
        let mut buf = [0; 1024];
        // Fixed receive windows. Incoming traffic cannot extend the deadline.
        for _ in 0..3 {
            let deadline = time::Instant::now() + retry;
            time::timeout_at(deadline, socket.send_to(&query, dest)).await??;
            loop {
                let (size, peer) = tokio::select! {
                    biased;
                    _ = time::sleep_until(deadline) => break,
                    packet = socket.recv_from(&mut buf) => packet?,
                };
                if size < buf.len()
                    && self.accepts(peer)
                    && let Some(mixer) = reply(peer.ip(), &buf[..size])
                {
                    found.insert(mixer.ip, mixer);
                }
            }
        }
        Ok(found)
    }
}

/// Broadcast on each active IPv4 interface and also try an optional known
/// address directly, in parallel. No host enumeration or mixer subscriptions.
pub async fn scan(preferred: Option<IpAddr>) -> Result<Vec<Mixer>> {
    let mut tasks = JoinSet::new();
    if let Some(ip) = preferred {
        tasks.spawn(Target::Direct(SocketAddr::new(ip, PORT)).probe(RETRY));
    }
    let interfaces = match if_addrs::get_if_addrs() {
        Ok(list) => list,
        Err(_) if preferred.is_some() => vec![],
        Err(e) => return Err(e).context("Cannot list network interfaces"),
    };
    for iface in interfaces {
        if iface.is_oper_up()
            && !iface.is_loopback()
            && !iface.is_p2p()
            && let IfAddr::V4(addr) = iface.addr
            && let Some(broadcast) = addr.broadcast
            && (1..=30).contains(&addr.prefixlen)
        {
            let target = Target::Broadcast {
                local: addr.ip,
                mask: addr.netmask,
                broadcast,
            };
            tasks.spawn(target.probe(RETRY));
        }
    }
    // A disconnected adapter must not hide another interface's replies.
    let mut found = BTreeMap::new();
    let mut success = false;
    let mut failed = None;
    while let Some(task) = tasks.join_next().await {
        match task? {
            Ok(devices) => {
                success = true;
                found.extend(devices);
            }
            Err(err) => failed = Some(err),
        }
    }
    if !success && let Some(err) = failed {
        return Err(err).context("Could not send X AIR discovery requests");
    }
    Ok(found.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response(model: &str) -> Result<Vec<u8>> {
        driver::message(
            "/xinfo",
            vec![
                OscType::String("192.0.2.23".into()),
                OscType::String("\x1b\nMélangeur\u{202e}".into()),
                OscType::String(model.into()),
                OscType::String("1.22\r".into()),
            ],
        )
    }

    #[test]
    fn only_complete_xinfo_from_supported_mixers() -> Result<()> {
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let mut packet = response("XR16")?;
        assert_eq!(
            reply(ip, &packet),
            Some(Mixer {
                ip,
                name: "Mélangeur".into(),
                model: "XR16".into(),
                firmware: "1.22".into(),
            })
        );
        assert!(reply(ip, &response("XR18")?).is_none());
        assert!(reply(ip, &driver::message("/xinfo", vec![])?).is_none());
        assert!(reply(ip, &packet[..packet.len() - 1]).is_none());
        packet.push(0);
        assert!(reply(ip, &packet).is_none());
        Ok(())
    }

    #[test]
    fn restrict_broadcast_replies_to_the_local_network_and_mixer_port() -> Result<()> {
        let target = Target::Broadcast {
            local: "192.0.2.5".parse()?,
            mask: "255.255.255.128".parse()?,
            broadcast: "192.0.2.127".parse()?,
        };
        assert!(target.accepts("192.0.2.25:10024".parse()?));
        assert!(!target.accepts("192.0.2.25:10023".parse()?));
        assert!(!target.accepts("192.0.2.150:10024".parse()?));
        assert!(!target.accepts("192.0.2.127:10024".parse()?));
        Ok(())
    }

    #[tokio::test]
    async fn loopback_retries_lost_probe_and_deduplicates_replies() -> Result<()> {
        let mixer = UdpSocket::bind("127.0.0.1:0").await?;
        let target = Target::Direct(mixer.local_addr()?);
        let fake = async {
            let mut buf = [0; 64];
            for attempt in 0..3 {
                let (n, peer) = mixer.recv_from(&mut buf).await?;
                assert_eq!(&buf[..n], driver::message("/xinfo", vec![])?);
                if attempt > 0 {
                    mixer.send_to(&response("XR16W")?, peer).await?;
                }
            }
            Ok::<_, anyhow::Error>(())
        };
        let probe = target.probe(Duration::from_millis(100));
        let (_, found) = time::timeout(Duration::from_secs(3), async {
            tokio::try_join!(fake, probe)
        })
        .await??;
        assert_eq!(found.len(), 1);
        assert_eq!(found[&mixer.local_addr()?.ip()].model, "XR16W");
        Ok(())
    }
}
