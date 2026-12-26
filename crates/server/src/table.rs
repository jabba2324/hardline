//! One match: its lobby, its players' seats, the clock, and who gets told what.

use crate::Lobby as Hall;
use hexfront_sim::Match;
use hexfront_sim::faction::Faction;
use hexfront_sim::lobby::Lobby;
use hexfront_sim::map::GameMap;
use hexfront_sim::proto::*;
use hexfront_sim::tech::TechTree;
use hexfront_sim::view::{Event, Notice};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use tokio::time::MissedTickBehavior;

const TICK: Duration = Duration::from_millis(50);
/// Players to a match.
const PLAYERS: u8 = 2;
/// A match nobody is connected to is given up after this long.
const DESERTED: Duration = Duration::from_secs(10 * 60);
/// The same for a lobby.
const UNSTARTED: Duration = Duration::from_secs(60);
/// How long players can look around after the end.
const AFTERWARDS: Duration = Duration::from_secs(15 * 60);
/// Most events kept for a player who is not receiving them.
const BACKLOG: usize = 200;

/// The connection of a player.
pub struct Seat {
    pub name: String,
    pub hz: f32,
    pub out: mpsc::Sender<ServerMsg>,
    pub number: u64,
}

type Reply = oneshot::Sender<Result<Joined, String>>;

pub enum ToTable {
    Join { seat: Seat, reply: Reply },
    Rejoin { seat: Seat, token: String, reply: Reply },
    Choose { who: u8, faction: Option<Faction>, start: Option<u8> },
    Ready { who: u8, ready: bool },
    Order { who: u8, seq: u32, command: Command },
    Speed { who: u8, speed: f32 },
    Leave { who: u8 },
    Gone { who: u8, number: u64 },
}

struct Player {
    token: String,
    seat: Option<Seat>,
    /// When to send the next update.
    due: Instant,
    /// Not sent yet.
    events: Vec<Event>,
}

pub struct Table {
    code: String,
    hall: Arc<Hall>,
    map: GameMap,
    checksum: u64,
    tech: TechTree,
    lobby: Lobby,
    /// Once everybody is ready.
    game: Option<Match>,
    players: Vec<Player>,
}

impl Table {
    pub fn new(code: String, map: GameMap, tech: TechTree, speed: f32, hall: Arc<Hall>) -> Table {
        let (checksum, lobby) = (map.checksum(), Lobby::new(&map, PLAYERS, speed));
        Table { code, hall, map, checksum, tech, lobby, game: None, players: vec![] }
    }

    pub async fn run(mut self, mut orders: mpsc::Receiver<ToTable>) {
        let mut clock = tokio::time::interval(TICK);
        clock.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut last = Instant::now();
        // Since when nobody has been here, and since when it is over.
        let (mut empty, mut over): (Option<Instant>, Option<Instant>) = (None, None);
        loop {
            tokio::select! {
                msg = orders.recv() => match msg {
                    Some(ToTable::Leave { who }) => {
                        if !self.leave(who) {
                            break;
                        }
                    }
                    Some(msg) => self.handle(msg),
                    None => break,
                },
                _ = clock.tick() => {
                    let dt = last.elapsed().as_secs_f32().min(0.25);
                    last = Instant::now();
                    if let Some(game) = &mut self.game {
                        game.advance(dt * game.speed);
                        if game.over.is_some() && over.is_none() {
                            over = Some(Instant::now());
                            println!("{}: over after {:.0}s of play", self.code, game.time);
                        }
                        self.update();
                    }
                    let patience = if self.game.is_none() { UNSTARTED } else { DESERTED };
                    if self.players.iter().any(|p| p.seat.is_some()) {
                        empty = None;
                    } else if empty.get_or_insert_with(Instant::now).elapsed() > patience {
                        break;
                    }
                    if over.is_some_and(|t| t.elapsed() > AFTERWARDS) {
                        break;
                    }
                }
            }
        }
        self.hall.remove(&self.code);
        println!("{}: closed", self.code);
    }

    fn send(&self, who: u8, msg: ServerMsg) {
        if let Some(seat) = &self.players[who as usize].seat {
            let _ = seat.out.try_send(msg);
        }
    }

    fn refuse(&self, who: u8, text: impl Into<String>) {
        self.send(who, ServerMsg::Refused { text: text.into() });
    }

    /// Send every player what they can see, as often as they want it.
    fn update(&mut self) {
        let Some(game) = &mut self.game else { return };
        for (i, p) in self.players.iter_mut().enumerate() {
            let who = i as u8;
            p.events.append(&mut game.take_events(who));
            let Some(seat) = p.seat.as_ref().filter(|_| p.due <= Instant::now()) else {
                if p.events.len() > BACKLOG {
                    // Shots are only for show; words are worth keeping longer.
                    p.events.retain(|e| matches!(e, Event::Notice { .. }));
                    let extra = p.events.len().saturating_sub(BACKLOG / 2);
                    p.events.drain(..extra);
                }
                continue;
            };
            p.due = Instant::now() + Duration::from_secs_f32(1.0 / seat.hz).saturating_sub(TICK / 2);
            let Ok(room) = seat.out.try_reserve() else { continue }; // a slow line
            room.send(ServerMsg::Update { view: Box::new(game.view(who)), events: std::mem::take(&mut p.events) });
        }
    }

    /// Something changed in the lobby: tell everyone, and start if all are ready.
    fn lobby_changed(&mut self) {
        if self.game.is_some() {
            return;
        }
        self.hall.offer(&self.code, !self.lobby.full(), self.lobby.speed);
        for who in 0..self.players.len() as u8 {
            self.send(who, ServerMsg::Lobby(self.lobby.clone()));
        }
        if self.lobby.can_start() {
            let mut game = self.lobby.begin(self.map.clone(), self.tech.clone());
            game.tell_all(Notice::Match, "The match begins".into());
            self.game = Some(game);
            println!("{}: started", self.code);
        }
    }

    fn joined(&self, who: u8) -> Joined {
        Joined {
            code: self.code.clone(),
            token: self.players[who as usize].token.clone(),
            you: who,
            seed: self.map.seed,
            biome: self.map.biome,
            checksum: self.checksum,
            tech: self.hall.tech.clone(),
        }
    }

    fn join(&mut self, seat: Seat) -> Result<Joined, String> {
        if self.game.is_some() {
            return Err("That match has already started".into());
        }
        let who = self.lobby.sit(seat.name.clone())?;
        self.players.push(Player {
            token: format!("{:032x}", rand::random::<u128>()),
            seat: Some(seat),
            due: Instant::now(),
            events: vec![],
        });
        Ok(self.joined(who))
    }

    fn rejoin(&mut self, seat: Seat, token: &str) -> Result<Joined, String> {
        let who = self.players.iter().position(|p| p.token == token).ok_or("That seat is not yours")?;
        self.lobby.players[who].connected = true;
        if let Some(game) = &mut self.game
            && !std::mem::replace(&mut game.players[who].connected, true)
        {
            game.tell_all(Notice::Match, format!("{} is back", seat.name));
        }
        self.players[who].due = Instant::now();
        self.players[who].seat = Some(seat);
        Ok(self.joined(who as u8))
    }

    /// Someone goes for good. Returns whether the others can go on.
    fn leave(&mut self, who: u8) -> bool {
        self.players[who as usize].seat = None;
        match &mut self.game {
            None if who == 0 => {
                for other in 1..self.players.len() as u8 {
                    self.refuse(other, CLOSED);
                }
                return false;
            }
            None => self.stand_up(who),
            Some(game) => {
                game.players[who as usize].connected = false;
                if game.over.is_none() {
                    game.give_up(who);
                }
            }
        }
        self.players.iter().any(|p| p.seat.is_some())
    }

    /// Free a seat in the lobby. Only the last one can go, or the others would
    /// change places; with two players that is all there is.
    fn stand_up(&mut self, who: u8) {
        self.players.remove(who as usize);
        self.lobby.players.remove(who as usize);
        for p in &mut self.lobby.players {
            p.ready = false;
        }
        self.lobby_changed();
    }

    fn handle(&mut self, msg: ToTable) {
        match msg {
            ToTable::Join { seat, reply } => {
                // If whoever asked is gone by now, `Gone` follows.
                let _ = reply.send(self.join(seat));
                self.lobby_changed();
            }
            ToTable::Rejoin { seat, token, reply } => {
                let _ = reply.send(self.rejoin(seat, &token));
                self.lobby_changed();
            }
            ToTable::Choose { .. } | ToTable::Ready { .. } if self.game.is_some() => {}
            ToTable::Choose { who, faction, start } => {
                if let Err(e) = self.lobby.choose(who, faction, start) {
                    self.refuse(who, e);
                }
                self.lobby_changed();
            }
            ToTable::Ready { who, ready } => {
                self.lobby.ready(who, ready);
                self.lobby_changed();
            }
            ToTable::Order { who, seq, command } => {
                let result = match &mut self.game {
                    Some(game) => game.order(who, &command),
                    None => Err("The match has not started yet".into()),
                };
                let (ok, text, id) = result.map_or_else(|e| (false, e, None), |d| (true, d.text, d.id));
                self.send(who, ServerMsg::Reply { seq, ok, text, id });
            }
            ToTable::Speed { who, speed } => {
                if who != 0 {
                    return self.refuse(who, "Only whoever created the match can change its speed");
                }
                if !speed.is_finite() {
                    return self.refuse(who, "That is not a speed");
                }
                let speed = if speed <= 0.0 { 0.0 } else { speed.clamp(*SPEEDS.start(), *SPEEDS.end()) };
                match &mut self.game {
                    Some(game) => {
                        game.speed = speed;
                        game.tell_all(Notice::Match, if speed == 0.0 { "Paused".into() } else { format!("Speed {speed}x") });
                    }
                    None => {
                        self.lobby.speed = speed.max(*SPEEDS.start());
                        self.lobby_changed();
                    }
                }
            }
            ToTable::Gone { who, number } => {
                // Not if they are back on another connection already.
                let Some(p) = self.players.get_mut(who as usize) else { return };
                if p.seat.as_ref().is_none_or(|s| s.number != number) {
                    return;
                }
                p.seat = None;
                match &mut self.game {
                    Some(game) => {
                        game.players[who as usize].connected = false;
                        let name = game.players[who as usize].name.clone();
                        game.tell_all(Notice::Match, format!("{name} lost the connection"));
                    }
                    None if who == 0 => {
                        self.lobby.players[0].connected = false;
                        self.lobby_changed();
                    }
                    None => self.stand_up(who),
                }
            }
            ToTable::Leave { .. } => unreachable!("dealt with in run"),
        }
    }
}
