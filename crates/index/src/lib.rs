//! The index: servers register here and keep saying that they are still there;
//! clients ask for the list. Nothing is stored, so after a restart the list
//! fills up again within seconds.
//!
//! GET    /servers        the list
//! POST   /servers        a `Registration`; answers with the address listed
//! DELETE /servers/{key}  leave
//!
//! Anyone can register, so an address only gets on the list once a server has
//! been seen to answer there.

use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{delete, get};
use axum::{Json, Router};
use hardline_sim::proto::{Registration, ServerInfo, clean, clean_name};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;

/// Most servers on the list, and most from one address.
const MOST: usize = 500;
const EACH: usize = 10;
/// Most matches listed for a server.
const OPEN: usize = 50;

#[derive(Clone)]
pub struct Settings {
    pub behind_proxy: bool,
    pub allow_private: bool,
    /// How long a server stays on the list without a word from it.
    pub patience: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        Self { behind_proxy: false, allow_private: false, patience: Duration::from_secs(35) }
    }
}

struct Entry {
    key: String,
    from: IpAddr,
    heard: Instant,
    info: ServerInfo,
}

struct Index {
    settings: Settings,
    /// By address.
    servers: Mutex<HashMap<String, Entry>>,
    /// Only so many addresses are tried out at once.
    checks: Semaphore,
}

type Refusal = (StatusCode, String);

fn refuse(text: impl Into<String>) -> Refusal {
    (StatusCode::BAD_REQUEST, text.into())
}

pub fn app(settings: Settings) -> Router {
    let index = Arc::new(Index { settings, servers: Mutex::default(), checks: Semaphore::new(8) });
    Router::new()
        .route("/health", get(|| async { "hardline index" }))
        .route("/servers", get(list).post(register))
        .route("/servers/{key}", delete(withdraw))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .with_state(index)
}

impl Index {
    /// The servers still there.
    fn current(&self) -> std::sync::MutexGuard<'_, HashMap<String, Entry>> {
        let mut servers = self.servers.lock().unwrap();
        servers.retain(|_, e| e.heard.elapsed() < self.settings.patience);
        servers
    }
}

async fn list(State(index): State<Arc<Index>>) -> Json<Vec<ServerInfo>> {
    let mut all: Vec<ServerInfo> = index.current().values().map(|e| e.info.clone()).collect();
    all.sort_by(|a, b| b.matches.len().cmp(&a.matches.len()).then_with(|| a.name.cmp(&b.name)));
    Json(all)
}

async fn withdraw(State(index): State<Arc<Index>>, Path(key): Path<String>) -> StatusCode {
    index.servers.lock().unwrap().retain(|_, e| e.key != key);
    StatusCode::NO_CONTENT
}

async fn register(
    State(index): State<Arc<Index>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(server): Json<Registration>,
) -> Result<String, Refusal> {
    let forwarded = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()?.rsplit(',').next()?.trim().parse().ok());
    let from = forwarded.filter(|_| index.settings.behind_proxy).unwrap_or(peer.ip()).to_canonical();
    if !(16..=64).contains(&server.key.len()) || !server.key.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err(refuse("Bad key"));
    }
    let url = match &server.url {
        Some(url) => tidy(url).ok_or_else(|| refuse("The address should look like wss://play.example.com"))?,
        None if from.is_ipv6() => format!("ws://[{from}]:{}/ws", server.port),
        None => format!("ws://{from}:{}/ws", server.port),
    };

    let known = {
        let servers = index.current();
        if servers.get(&url).is_some_and(|e| e.key != server.key) {
            return Err((StatusCode::CONFLICT, format!("{url} is already registered")));
        }
        let known = servers.contains_key(&url);
        if !known && (servers.len() >= MOST || servers.values().filter(|e| e.from == from).count() >= EACH) {
            return Err((StatusCode::TOO_MANY_REQUESTS, "Too many servers".into()));
        }
        known
    };
    if !known {
        let _turn = index.checks.try_acquire().map_err(|_| (StatusCode::SERVICE_UNAVAILABLE, "Busy. Try again".into()))?;
        let (at, private) = (url.clone(), index.settings.allow_private);
        let there = tokio::task::spawn_blocking(move || {
            if !private && !is_public(&at) {
                return Err(format!("{at} is not a public address"));
            }
            if hardline_net::index::healthy(&at) { Ok(()) } else { Err(format!("No server answers at {at}. Is the port open?")) }
        });
        there.await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?.map_err(refuse)?;
        println!("{url}: listed");
    }

    // Everything here is shown to players.
    let name = clean(&server.name, 32);
    let mut matches = server.matches;
    matches.truncate(OPEN);
    for m in &mut matches {
        m.players.truncate(8);
        m.players.iter_mut().for_each(|p| *p = clean_name(p));
        m.code = clean(&m.code, 8);
    }
    let info = ServerInfo {
        name: if name.is_empty() { "Unnamed server".into() } else { name },
        url: url.clone(),
        version: server.version,
        matches,
    };
    let mut servers = index.servers.lock().unwrap();
    if servers.get(&url).is_some_and(|e| e.key != server.key) {
        return Err((StatusCode::CONFLICT, format!("{url} is already registered")));
    }
    servers.insert(url.clone(), Entry { key: server.key, from, heard: Instant::now(), info });
    Ok(url)
}

/// An address in full, if it looks like one.
fn tidy(url: &str) -> Option<String> {
    let ok = |c: char| c.is_ascii_alphanumeric() || ".-:/_[]".contains(c);
    let full = hardline_net::url(url);
    (url.len() <= 200 && url.chars().all(ok) && host(&full).is_some_and(|h| !h.0.is_empty())).then_some(full)
}

/// Host and port of a full address.
fn host(url: &str) -> Option<(String, u16)> {
    let (scheme, rest) = url.split_once("://")?;
    let host = rest.split('/').next()?;
    let usual = if scheme == "wss" { 443 } else { 80 };
    // Not the colons inside an IPv6 address.
    match host.rsplit_once(':').filter(|(_, p)| !p.contains(']')) {
        Some((h, p)) => Some((h.trim_matches(['[', ']']).into(), p.parse().ok()?)),
        None => Some((host.trim_matches(['[', ']']).into(), usual)),
    }
}

/// Without this the index could be made to call at machines inside the network
/// that it runs in.
fn is_public(url: &str) -> bool {
    let Some(mut found) = host(url).and_then(|h| h.to_socket_addrs().ok()).map(|a| a.peekable()) else { return false };
    found.peek().is_some() && found.all(|a| public(a.ip().to_canonical()))
}

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let shared = ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]);
            let odd = ip.octets()[0] == 0 || ip.octets()[0] >= 224;
            !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_documentation() || shared || odd)
        }
        IpAddr::V6(ip) => ip.segments()[0] & 0xe000 == 0x2000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_tidied_or_refused() {
        assert_eq!(tidy("wss://play.example.com").as_deref(), Some("wss://play.example.com/ws"));
        assert_eq!(tidy("play.example.com:9000").as_deref(), Some("ws://play.example.com:9000/ws"));
        for bad in ["", "wss://", "wss://a b", "ws://x/?q=<script>", "ws://user@host"] {
            assert_eq!(tidy(bad), None, "{bad}");
        }
        assert_eq!(host("ws://[2a01::1]:7777/ws"), Some(("2a01::1".into(), 7777)));
        assert_eq!(host("wss://a.example/ws"), Some(("a.example".into(), 443)));
    }

    #[test]
    fn only_public_addresses_count() {
        for (ip, want) in [
            ("8.8.8.8", true), ("192.168.1.4", false), ("10.0.0.1", false), ("172.17.0.2", false), ("127.0.0.1", false),
            ("169.254.169.254", false), ("100.64.0.1", false), ("0.0.0.0", false), ("::1", false), ("fd00::1", false), ("2a01:4f8::1", true),
        ] {
            assert_eq!(public(ip.parse().unwrap()), want, "{ip}");
        }
        assert!(!is_public("ws://localhost:7777/ws"));
    }
}
