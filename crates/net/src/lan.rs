//! Finding matches on the local network without an index. A client calls out to
//! everyone there; whoever hosts a match answers.

use hardline_sim::proto::{Listed, Registration, ServerInfo};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Where hosts listen for the call.
pub const LAN_PORT: u16 = 7778;
const CALL: &[u8] = b"hardline: who is there?";
/// Longest answer that fits into one packet everywhere.
const LONGEST: usize = 1400;

/// Answers the call for as long as it is there.
pub struct Beacon(Arc<AtomicBool>);

impl Beacon {
    /// `about` gives the server's name and its matches.
    pub fn start(port: u16, version: u32, about: impl Fn() -> (String, Vec<Listed>) + Send + 'static) -> Result<Beacon, String> {
        Beacon::on(LAN_PORT, port, version, about)
    }

    fn on(call: u16, port: u16, version: u32, about: impl Fn() -> (String, Vec<Listed>) + Send + 'static) -> Result<Beacon, String> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, call)).map_err(|e| e.to_string())?;
        socket.set_read_timeout(Some(Duration::from_millis(200))).map_err(|e| e.to_string())?;
        let on = Arc::new(AtomicBool::new(true));
        let still = on.clone();
        // Tells one server that answers on two addresses from two servers.
        let key = format!("{:016x}", rand::random::<u64>());
        std::thread::spawn(move || {
            let mut buf = [0; 64];
            while still.load(Ordering::Relaxed) {
                let Ok((n, from)) = socket.recv_from(&mut buf) else { continue };
                if &buf[..n] != CALL || !near(from.ip()) {
                    continue;
                }
                let (name, matches) = about();
                let card = Registration { key: key.clone(), name, url: None, port, version, matches };
                let text = serde_json::to_vec(&card).expect("messages can always be written");
                if !card.matches.is_empty() && text.len() <= LONGEST {
                    let _ = socket.send_to(&text, from);
                }
            }
        });
        Ok(Beacon(on))
    }
}

impl Drop for Beacon {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

/// On the same network, as far as can be told. Nobody else gets an answer.
fn near(ip: IpAddr) -> bool {
    matches!(ip, IpAddr::V4(ip) if ip.is_private() || ip.is_loopback() || ip.is_link_local())
}

/// Matches hosted on the local network, and on this machine. Takes `time`.
pub fn find(time: Duration) -> Result<Vec<ServerInfo>, String> {
    find_on(LAN_PORT, time)
}

fn find_on(call: u16, time: Duration) -> Result<Vec<ServerInfo>, String> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).map_err(|e| e.to_string())?;
    socket.set_broadcast(true).map_err(|e| e.to_string())?;
    let end = Instant::now() + time;
    let mut found: Vec<(String, ServerInfo)> = vec![];
    let mut buf = [0; LONGEST];
    // Packets get lost, so call twice.
    for turn in [end - time / 2, end] {
        // This machine by itself too: it may not be on any network.
        let sent = [Ipv4Addr::LOCALHOST, Ipv4Addr::BROADCAST].map(|to| socket.send_to(CALL, (to, call)));
        if let [Err(e), Err(_)] = sent {
            return Err(e.to_string());
        }
        while let Some(left) = turn.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
            socket.set_read_timeout(Some(left)).map_err(|e| e.to_string())?;
            let Ok((n, SocketAddr::V4(from))) = socket.recv_from(&mut buf) else { continue };
            let Ok(card) = serde_json::from_slice::<Registration>(&buf[..n]) else { continue };
            let url = format!("{}:{}", from.ip(), card.port);
            let info = ServerInfo { name: hardline_sim::proto::clean(&card.name, 32), url, version: card.version, matches: card.matches };
            match found.iter_mut().find(|f| f.0 == card.key) {
                // The address that others can use, too, is the better one.
                Some(old) if from.ip().is_loopback() => old.1.matches = info.matches,
                Some(old) => old.1 = info,
                None => found.push((card.key, info)),
            }
        }
    }
    let mut found: Vec<ServerInfo> = found.into_iter().map(|f| f.1).collect();
    found.sort_by(|a, b| (&a.name, &a.url).cmp(&(&b.name, &b.url)));
    Ok(found)
}

/// This machine's address on the local network, or on itself if there is none.
pub fn address() -> Ipv4Addr {
    // Sends nothing; it only finds out which way packets would go.
    let way = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|s| s.connect("192.0.2.1:9").and_then(|_| s.local_addr()));
    match way.map(|a| a.ip()) {
        Ok(IpAddr::V4(ip)) if !ip.is_unspecified() => ip,
        _ => Ipv4Addr::LOCALHOST,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hardline_sim::map::Biome;

    #[test]
    fn a_hosted_match_is_found_once() {
        const CALL_PORT: u16 = 27_778;
        let one = Listed { code: "BCDF".into(), players: vec!["Ann".into()], biome: Biome::Moon, speed: 1.0, mode: Default::default(), started: false, full: false, seats: 2, teams: false, watchable: true, humans: false };
        let matches = vec![one];
        let there = matches.clone();
        let beacon = Beacon::on(CALL_PORT, 7777, 3, move || ("Ann's game".into(), there.clone())).unwrap();
        let time = Duration::from_millis(400);
        let found = find_on(CALL_PORT, time).unwrap();
        assert_eq!(found.len(), 1, "it answers on two addresses, but is one: {found:?}");
        assert!(found[0].name == "Ann's game" && found[0].url.ends_with(":7777") && found[0].version == 3 && found[0].matches == matches);
        drop(beacon);
        std::thread::sleep(Duration::from_millis(300));
        assert!(find_on(CALL_PORT, time).unwrap().is_empty());
    }

    #[test]
    fn strangers_get_no_answer() {
        for (ip, ok) in [("192.168.1.7", true), ("10.0.0.2", true), ("127.0.0.1", true), ("8.8.8.8", false), ("::1", false)] {
            assert_eq!(near(ip.parse().unwrap()), ok, "{ip}");
        }
    }
}
