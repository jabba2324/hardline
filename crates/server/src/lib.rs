//! The server: a lobby where clients create and find matches, and one task for
//! each match, which alone decides what happens in it.

mod listing;
mod table;

pub use listing::Listing;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;
use hexfront_sim::map::{GameMap, MapSettings};
use hexfront_sim::proto::*;
use hexfront_sim::tech::TechTree;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use table::{Seat, Table, ToTable};
use tokio::sync::{mpsc, oneshot};

/// Matches going on at once.
const MATCHES: usize = 50;
/// Messages a client may send per second.
const RATE: u32 = 60;
/// Longest message from a client, in bytes.
const LONGEST: usize = 64 * 1024;

pub struct Lobby {
    tech: String,
    tables: Mutex<HashMap<String, Entry>>,
}

struct Entry {
    to: mpsc::Sender<ToTable>,
    about: Listed,
    /// There is a seat free.
    open: bool,
}

/// The index asks for this to see that a server is really there.
const HEALTHY: &str = hexfront_net::index::HEALTHY;

pub fn app(tech: String) -> Router {
    serve(Arc::new(Lobby::new(tech)))
}

pub fn serve(lobby: Arc<Lobby>) -> Router {
    Router::new().route("/health", get(|| async { HEALTHY })).route("/ws", get(connect)).with_state(lobby)
}

async fn connect(ws: WebSocketUpgrade, State(lobby): State<Arc<Lobby>>) -> Response {
    ws.max_message_size(LONGEST).on_upgrade(move |socket| async move {
        client(socket, lobby).await;
    })
}

impl Lobby {
    pub fn new(tech: String) -> Lobby {
        Lobby { tech, tables: Mutex::default() }
    }

    /// Matches waiting for a player, and how many are being played.
    pub fn census(&self) -> (Vec<Listed>, u32) {
        let open = self.matches();
        let playing = self.tables.lock().unwrap().len().saturating_sub(open.len());
        (open, playing as u32)
    }

    fn matches(&self) -> Vec<Listed> {
        let mut all: Vec<Listed> = self.tables.lock().unwrap().values().filter(|t| t.open).map(|t| t.about.clone()).collect();
        all.sort_by(|a, b| a.code.cmp(&b.code));
        all
    }

    fn table(&self, code: &str) -> Option<mpsc::Sender<ToTable>> {
        self.tables.lock().unwrap().get(&code.trim().to_ascii_uppercase()).map(|t| t.to.clone())
    }

    /// Offer the match to others, or stop doing so.
    fn offer(&self, code: &str, open: bool, speed: f32) {
        if let Some(t) = self.tables.lock().unwrap().get_mut(code) {
            t.open = open;
            t.about.speed = speed;
        }
    }

    fn remove(&self, code: &str) {
        self.tables.lock().unwrap().remove(code);
    }
}

/// Short codes that are easy to read out, without letters that look alike.
fn new_code() -> String {
    const LETTERS: &[u8] = b"BCDFGHJKLMNPQRSTVWXZ";
    (0..4).map(|_| LETTERS[rand::random_range(0..LETTERS.len())] as char).collect()
}

/// One connection, from start to end.
struct Client {
    name: String,
    hz: f32,
    /// Where a match puts what it has for this client.
    out: mpsc::Sender<ServerMsg>,
    /// The match it is in, and as whom.
    seat: Option<(mpsc::Sender<ToTable>, u8)>,
    /// Tells connections to the same seat apart.
    number: u64,
}

async fn client(mut socket: WebSocket, lobby: Arc<Lobby>) {
    let (out, mut inbox) = mpsc::channel(64);
    let mut me: Option<Client> = None;
    let mut json = true;
    let (mut second, mut count) = (Instant::now(), 0);
    loop {
        tokio::select! {
            msg = inbox.recv() => {
                let Some(msg) = msg else { break };
                if send(&mut socket, &msg, json).await.is_err() {
                    break;
                }
            }
            msg = tokio::time::timeout(Duration::from_secs(60), socket.recv()) => {
                let Ok(Some(Ok(msg))) = msg else {
                    // Silent for a minute: make sure it is still there.
                    if msg.is_err() && socket.send(Message::Ping(Default::default())).await.is_ok() {
                        continue;
                    }
                    break;
                };
                let msg: Result<ClientMsg, String> = match &msg {
                    Message::Text(t) => { json = true; serde_json::from_str(t).map_err(|e| e.to_string()) }
                    Message::Binary(b) => { json = false; unpack(b) }
                    Message::Close(_) => break,
                    _ => continue,
                };
                if second.elapsed() > Duration::from_secs(1) {
                    (second, count) = (Instant::now(), 0);
                }
                count += 1;
                if count > RATE {
                    tokio::time::sleep(Duration::from_secs(1).saturating_sub(second.elapsed())).await;
                }
                let answer = match (msg, &mut me) {
                    (Err(e), _) => Some(Err(format!("Can't read that: {e}"))),
                    (Ok(ClientMsg::Hello { version, name, hz }), None) => {
                        if version != VERSION {
                            let text = format!("The server is version {VERSION}, this client {version}");
                            let _ = send(&mut socket, &ServerMsg::Refused { text }, json).await;
                            break;
                        }
                        let hz = if hz.is_finite() { hz.clamp(0.2, 20.0) } else { 10.0 };
                        me = Some(Client { name: clean_name(&name), hz, out: out.clone(), seat: None, number: rand::random() });
                        None
                    }
                    (Ok(_), None) => Some(Err("Say hello first".into())),
                    (Ok(ClientMsg::Hello { .. }), Some(_)) => None,
                    (Ok(msg), Some(me)) => me.handle(msg, &lobby).await.transpose(),
                };
                let answer = match answer {
                    Some(Ok(msg)) => msg,
                    Some(Err(text)) => ServerMsg::Refused { text },
                    None => continue,
                };
                if send(&mut socket, &answer, json).await.is_err() {
                    break;
                }
            }
        }
    }
    if let Some(Client { seat: Some((table, who)), number, .. }) = me {
        let _ = table.send(ToTable::Gone { who, number }).await;
    }
}

async fn send(socket: &mut WebSocket, msg: &ServerMsg, json: bool) -> Result<(), axum::Error> {
    let msg = if json {
        Message::Text(serde_json::to_string(msg).expect("messages can always be written").into())
    } else {
        Message::Binary(pack(msg).into())
    };
    // A client that has stopped reading must not hold things up for ever.
    tokio::time::timeout(Duration::from_secs(20), socket.send(msg)).await.map_err(axum::Error::new)?
}

impl Client {
    async fn handle(&mut self, msg: ClientMsg, lobby: &Arc<Lobby>) -> Result<Option<ServerMsg>, String> {
        let playing = self.seat.as_ref().is_some_and(|(t, _)| !t.is_closed());
        match msg {
            ClientMsg::Hello { .. } => Ok(None),
            ClientMsg::List => Ok(Some(ServerMsg::Matches { matches: lobby.matches() })),
            ClientMsg::Create { .. } | ClientMsg::Join { .. } | ClientMsg::Rejoin { .. } if playing => {
                Err("Leave the match you are in first".into())
            }
            ClientMsg::Create { seed, biome, speed } => {
                if lobby.tables.lock().unwrap().len() >= MATCHES {
                    return Err("The server is full. Try again later".into());
                }
                let settings = MapSettings { biome, ..MapSettings::new(seed.unwrap_or_else(|| rand::random::<u32>() as u64)) };
                let map = tokio::task::spawn_blocking(move || GameMap::generate(settings)).await.map_err(|e| e.to_string())?;
                let speed = if speed.is_finite() { speed.clamp(*SPEEDS.start(), *SPEEDS.end()) } else { 1.0 };
                let about = |code: &str| Listed { code: code.into(), host: self.name.clone(), biome: map.biome, speed };
                let (to, orders) = mpsc::channel(256);
                let code = {
                    let mut tables = lobby.tables.lock().unwrap();
                    let code = std::iter::repeat_with(new_code).find(|c| !tables.contains_key(c)).unwrap();
                    tables.insert(code.clone(), Entry { to: to.clone(), about: about(&code), open: true });
                    code
                };
                println!("{code}: created, {} map {}", map.biome.name(), map.seed);
                let tech = TechTree::parse(&lobby.tech)?;
                tokio::spawn(Table::new(code, map, tech, speed, lobby.clone()).run(orders));
                self.sit(to, |seat, reply| ToTable::Join { seat, reply }).await.map(Some)
            }
            ClientMsg::Join { code } => {
                let to = lobby.table(&code).ok_or("There is no such match")?;
                self.sit(to, |seat, reply| ToTable::Join { seat, reply }).await.map(Some)
            }
            ClientMsg::Rejoin { code, token } => {
                let to = lobby.table(&code).ok_or("That match is gone")?;
                self.sit(to, |seat, reply| ToTable::Rejoin { seat, token, reply }).await.map(Some)
            }
            ClientMsg::Choose { faction, start } => {
                self.pass(|who| ToTable::Choose { who, faction, start }).await?;
                Ok(None)
            }
            ClientMsg::Ready { ready } => {
                self.pass(|who| ToTable::Ready { who, ready }).await?;
                Ok(None)
            }
            ClientMsg::Order { seq, command } => {
                self.pass(|who| ToTable::Order { who, seq, command }).await?;
                Ok(None)
            }
            ClientMsg::Speed { speed } => {
                self.pass(|who| ToTable::Speed { who, speed }).await?;
                Ok(None)
            }
            ClientMsg::Leave => {
                self.pass(|who| ToTable::Leave { who }).await?;
                self.seat = None;
                Ok(None)
            }
        }
    }

    async fn sit(
        &mut self,
        table: mpsc::Sender<ToTable>,
        ask: impl FnOnce(Seat, oneshot::Sender<Result<Joined, String>>) -> ToTable,
    ) -> Result<ServerMsg, String> {
        let (reply, answer) = oneshot::channel();
        let seat = Seat { name: self.name.clone(), hz: self.hz, out: self.out.clone(), number: self.number };
        table.send(ask(seat, reply)).await.map_err(|_| "That match is gone")?;
        let joined = answer.await.map_err(|_| "That match is gone")??;
        self.seat = Some((table, joined.you));
        Ok(ServerMsg::Joined(Box::new(joined)))
    }

    async fn pass(&self, msg: impl FnOnce(u8) -> ToTable) -> Result<(), String> {
        let (table, who) = self.seat.as_ref().ok_or("You are not in a match")?;
        table.send(msg(*who)).await.map_err(|_| "The match is over".to_string())
    }
}
