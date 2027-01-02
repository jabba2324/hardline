//! The server: a lobby where clients create and find matches, and one task for
//! each match, which alone decides what happens in it.

mod host;
mod listing;
mod table;

use hardline_sim::{say, texts::text};
pub use host::Host;
pub use listing::Listing;

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use axum::routing::get;
use hardline_sim::map::{Biome, GameMap, MOST_PLAYERS, MapInfo, Size};
use hardline_sim::proto::*;
use hardline_sim::tech::TechTree;
use hardline_sim::view::WATCHER;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use table::{Ask, Room, Seat, Table, ToTable};
use tokio::sync::{mpsc, oneshot};

/// Messages a client may send per second.
const RATE: u32 = 60;
/// Longest message from a client, in bytes.
const LONGEST: usize = 64 * 1024;

/// What differs between a server for everyone and one in somebody's game.
#[derive(Clone, Copy, Debug)]
pub struct House {
    /// Matches going on at once.
    pub matches: usize,
    /// Whether a match can be started alone.
    pub solo: bool,
    /// How long a lobby can go without starting.
    pub unstarted: Option<Duration>,
    /// How long a match can be paused at a time.
    pub paused: Option<Duration>,
}

impl House {
    /// Keeps the server free for matches between players.
    pub const PUBLIC: House = House {
        matches: 50,
        solo: false,
        unstarted: Some(Duration::from_secs(30 * 60)),
        paused: Some(Duration::from_secs(10 * 60)),
    };
    /// Whoever hosts it decides, and nobody else needs it.
    pub const HOME: House = House { matches: 1, solo: true, unstarted: None, paused: None };
}

pub struct Lobby {
    name: String,
    tech: String,
    house: House,
    tables: Mutex<HashMap<String, Entry>>,
}

struct Entry {
    to: mpsc::Sender<ToTable>,
    /// `None` once it is over.
    about: Option<Listed>,
}

/// The index asks for this to see that a server is really there.
const HEALTHY: &str = hardline_net::index::HEALTHY;

pub fn app(name: String, tech: String) -> Router {
    serve(Arc::new(Lobby::new(name, tech, House::PUBLIC)))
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
    /// `name` is what players see in their list of servers.
    pub fn new(name: String, tech: String, house: House) -> Lobby {
        Lobby { name, tech, house, tables: Mutex::default() }
    }

    /// End all matches, telling those in them.
    async fn close(&self) {
        let all: Vec<_> = self.tables.lock().unwrap().values().map(|t| t.to.clone()).collect();
        for t in all {
            let _ = t.send(ToTable::Close).await;
        }
    }

    /// Matches in the lobby or being played, those with a seat free first.
    pub fn matches(&self) -> Vec<Listed> {
        let mut all: Vec<Listed> = self.tables.lock().unwrap().values().filter_map(|t| t.about.clone()).collect();
        all.sort_by(|a, b| (!a.open(), &a.code).cmp(&(!b.open(), &b.code)));
        all
    }

    fn table(&self, code: &str) -> Option<mpsc::Sender<ToTable>> {
        self.tables.lock().unwrap().get(&code.trim().to_ascii_uppercase()).map(|t| t.to.clone())
    }

    /// What others are to know of a match.
    fn announce(&self, code: &str, about: Option<Listed>) {
        if let Some(t) = self.tables.lock().unwrap().get_mut(code) {
            t.about = about;
        }
    }

    fn remove(&self, code: &str) {
        self.tables.lock().unwrap().remove(code);
    }
}

/// Takes a moment, so not where it would hold up others.
async fn generate(seed: Option<String>, biome: Option<Biome>, size: Size) -> Result<(MapInfo, GameMap), String> {
    tokio::task::spawn_blocking(move || MapInfo::generate(seed.as_deref(), biome, size)).await.map_err(|e| e.to_string())
}

/// Short codes that are easy to read out, without letters that look alike.
fn new_code() -> String {
    const LETTERS: &[u8] = b"BCDFGHJKLMNPQRSTVWXZ";
    (0..4).map(|_| LETTERS[rand::random_range(0..LETTERS.len())] as char).collect()
}

/// One connection, from start to end.
struct Client {
    name: String,
    ai: bool,
    hz: f32,
    /// Where a match puts what it has for this client.
    out: mpsc::Sender<ServerMsg>,
    /// The match it is in, and whether only to watch.
    seat: Option<(mpsc::Sender<ToTable>, bool)>,
    /// By which matches know it.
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
                    (Err(e), _) => Some(Err(say!("server.cant_read", e = e))),
                    (Ok(ClientMsg::Hello { version, name, hz, ai }), None) => {
                        if version != VERSION {
                            let text = say!("server.server_version_this_client", VERSION = VERSION, version = version);
                            let _ = send(&mut socket, &ServerMsg::Refused { text }, json).await;
                            break;
                        }
                        let hz = if hz.is_finite() { hz.clamp(0.2, 20.0) } else { 10.0 };
                        me = Some(Client { name: clean_name(&name), ai, hz, out: out.clone(), seat: None, number: rand::random() });
                        None
                    }
                    (Ok(_), None) => Some(Err(text("server.say_hello_first").into())),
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
    if let Some(Client { seat: Some((table, _)), number, .. }) = me {
        let _ = table.send(ToTable::Gone { number }).await;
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
        let watching = self.seat.as_ref().is_some_and(|s| s.1);
        match msg {
            ClientMsg::Hello { .. } => Ok(None),
            ClientMsg::List => Ok(Some(ServerMsg::Matches { server: lobby.name.clone(), matches: lobby.matches() })),
            ClientMsg::Create { .. } | ClientMsg::Join { .. } | ClientMsg::Watch { .. } | ClientMsg::Rejoin { .. } if playing => {
                Err(text("server.leave_match_are_first").into())
            }
            ClientMsg::Create { seed, biome, speed, watchable, seats, mode, humans } => {
                if humans && self.ai {
                    return Err(text("server.are_an_ai_player").into());
                }
                if lobby.tables.lock().unwrap().len() >= lobby.house.matches {
                    return Err(text("server.server_full_try_again").into());
                }
                let seats = seats.clamp(2, MOST_PLAYERS);
                let (info, map) = generate(seed, biome, Size::with_room(seats)).await?;
                let speed = if speed.is_finite() { speed.clamp(*SPEEDS.start(), *SPEEDS.end()) } else { 1.0 };
                let (to, orders) = mpsc::channel(256);
                let code = {
                    let mut tables = lobby.tables.lock().unwrap();
                    let code = std::iter::repeat_with(new_code).find(|c| !tables.contains_key(c)).unwrap();
                    tables.insert(code.clone(), Entry { to: to.clone(), about: None });
                    code
                };
                println!("{code}: created, {} map {}", map.biome.name(), info.seed);
                let tech = TechTree::parse(&lobby.tech)?;
                tokio::spawn(Table::new(code, info, map, tech, seats, speed, (watchable, humans), mode, lobby.clone()).run(orders));
                self.sit(to, |seat, reply| ToTable::Join { seat, reply }).await.map(Some)
            }
            ClientMsg::Join { code } => {
                let to = lobby.table(&code).ok_or(text("server.there_no_such_match"))?;
                self.sit(to, |seat, reply| ToTable::Join { seat, reply }).await.map(Some)
            }
            ClientMsg::Watch { code } => {
                let to = lobby.table(&code).ok_or(text("server.there_no_such_match"))?;
                self.sit(to, |seat, reply| ToTable::Watch { seat, reply }).await.map(Some)
            }
            ClientMsg::Rejoin { code, token } => {
                let to = lobby.table(&code).ok_or(text("server.match_gone"))?;
                self.sit(to, |seat, reply| ToTable::Rejoin { seat, token, reply }).await.map(Some)
            }
            ClientMsg::Choose { .. } | ClientMsg::Ready { .. } | ClientMsg::Order { .. } | ClientMsg::Speed { .. } | ClientMsg::Map { .. } | ClientMsg::Seats { .. } | ClientMsg::Mode { .. } | ClientMsg::Humans { .. } | ClientMsg::Reveal { .. } if watching => {
                Err(text("server.are_only_watching").into())
            }
            ClientMsg::Map { seed, biome } => {
                let Some(Room { seats, size, .. }) = self.room(None).await? else { return Ok(None) };
                let (info, map) = generate(seed, biome, size).await?;
                self.pass(Ask::Map { info, map: Box::new(map), seats }).await?;
                Ok(None)
            }
            ClientMsg::Seats { seats } => {
                let Some(Room { seats, size, seed }) = self.room(Some(seats)).await? else { return Ok(None) };
                let (info, map) = generate(Some(seed), None, size).await?;
                self.pass(Ask::Map { info, map: Box::new(map), seats }).await?;
                Ok(None)
            }
            ClientMsg::Mode { mode } => {
                self.pass(Ask::Mode(mode)).await?;
                Ok(None)
            }
            ClientMsg::Humans { on } => {
                self.pass(Ask::Humans(on)).await?;
                Ok(None)
            }
            ClientMsg::Choose { faction, start, colour, team } => {
                self.pass(Ask::Choose { faction, start, colour, team }).await?;
                Ok(None)
            }
            ClientMsg::Reveal { on } => {
                self.pass(Ask::Reveal(on)).await?;
                Ok(None)
            }
            ClientMsg::Ready { ready } => {
                self.pass(Ask::Ready(ready)).await?;
                Ok(None)
            }
            ClientMsg::Order { seq, command } => {
                self.pass(Ask::Order { seq, command }).await?;
                Ok(None)
            }
            ClientMsg::Speed { speed } => {
                self.pass(Ask::Speed(speed)).await?;
                Ok(None)
            }
            ClientMsg::Leave => {
                let (table, _) = self.seat.take().ok_or(text("server.are_not_match"))?;
                table.send(ToTable::Leave { number: self.number }).await.map_err(|_| text("server.match_over"))?;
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
        let seat = Seat { name: self.name.clone(), ai: self.ai, hz: self.hz, out: self.out.clone(), number: self.number };
        table.send(ask(seat, reply)).await.map_err(|_| text("server.match_gone"))?;
        let joined = answer.await.map_err(|_| text("server.match_gone"))??;
        self.seat = Some((table, joined.you == WATCHER));
        Ok(ServerMsg::Joined(Box::new(joined)))
    }

    /// Ask the match what another map would have to be like.
    async fn room(&self, seats: Option<u8>) -> Result<Option<Room>, String> {
        let (reply, answer) = oneshot::channel();
        self.pass(Ask::Room { seats, reply }).await?;
        answer.await.map_err(|_| text("server.match_over"))?
    }

    async fn pass(&self, ask: Ask) -> Result<(), String> {
        let (table, _) = self.seat.as_ref().ok_or(text("server.are_not_match"))?;
        table.send(ToTable::Ask { number: self.number, ask }).await.map_err(|_| text("server.match_over").to_string())
    }
}
