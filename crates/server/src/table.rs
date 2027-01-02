//! One match: its lobby, its players' seats, the clock, and who gets told what.

use hardline_sim::{say, texts::text};
use crate::Lobby as Hall;
use hardline_sim::Match;
use hardline_sim::faction::Faction;
use hardline_sim::landmark::Mode;
use hardline_sim::lobby::Lobby;
use hardline_sim::map::{GameMap, MapInfo, Size};
use hardline_sim::proto::*;
use hardline_sim::tech::TechTree;
use hardline_sim::view::{Event, Notice, View, WATCHER};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};
use tokio::time::MissedTickBehavior;

const TICK: Duration = Duration::from_millis(50);
/// A match nobody is connected to is given up after this long.
const DESERTED: Duration = Duration::from_secs(10 * 60);
/// The same for a lobby.
const UNSTARTED: Duration = Duration::from_secs(60);
/// How long before a lobby is closed those in it are told.
const WARNING: Duration = Duration::from_secs(5 * 60);
/// How long players can look around after the end.
const AFTERWARDS: Duration = Duration::from_secs(15 * 60);
/// Most events kept for a player who is not receiving them.
const BACKLOG: usize = 200;

/// The connection of a player.
pub struct Seat {
    pub name: String,
    pub ai: bool,
    pub hz: f32,
    pub out: mpsc::Sender<ServerMsg>,
    pub number: u64,
}

type Reply = oneshot::Sender<Result<Joined, String>>;

pub enum ToTable {
    Join { seat: Seat, reply: Reply },
    Watch { seat: Seat, reply: Reply },
    Rejoin { seat: Seat, token: String, reply: Reply },
    /// From a player. They go by the number of their connection, as they move up when
    /// somebody before them leaves the lobby.
    Ask { number: u64, ask: Ask },
    /// For good, or only the connection.
    Leave { number: u64 },
    Gone { number: u64 },
    /// The server stops.
    Close,
}

/// For which another map is needed.
pub struct Room {
    pub seats: u8,
    pub size: Size,
    /// Of the map there is.
    pub seed: String,
}

pub enum Ask {
    Choose { faction: Option<Faction>, start: Option<u8>, colour: Option<u8>, team: Option<u8> },
    Ready(bool),
    Reveal(bool),
    /// What another map has to be like, for this many seats or for as many as now.
    /// If the one there is will do, those seats are there at once.
    Room { seats: Option<u8>, reply: oneshot::Sender<Result<Option<Room>, String>> },
    /// That map. Making it takes too long to do it here.
    /// What it takes to win.
    Mode(Mode),
    Humans(bool),
    Map { info: MapInfo, map: Box<GameMap>, seats: u8 },
    Order { seq: u32, command: Command },
    Speed(f32),
}

struct Player {
    token: String,
    line: Line,
}

/// Where updates go: to a player, or to someone who watches.
struct Line {
    seat: Option<Seat>,
    /// When to send the next update.
    due: Instant,
    /// Not sent yet.
    events: Vec<Event>,
}

impl Line {
    fn new(seat: Seat) -> Line {
        Line { seat: Some(seat), due: Instant::now(), events: vec![] }
    }

    fn send(&self, msg: ServerMsg) {
        if let Some(seat) = &self.seat {
            let _ = seat.out.try_send(msg);
        }
    }

    /// Send what there is to see, if it is time to.
    fn update(&mut self, view: impl FnOnce() -> View) {
        let Some(seat) = self.seat.as_ref().filter(|_| self.due <= Instant::now()) else {
            if self.events.len() > BACKLOG {
                // Shots are only for show; words are worth keeping longer.
                self.events.retain(|e| matches!(e, Event::Notice { .. }));
                let extra = self.events.len().saturating_sub(BACKLOG / 2);
                self.events.drain(..extra);
            }
            return;
        };
        self.due = Instant::now() + Duration::from_secs_f32(1.0 / seat.hz).saturating_sub(TICK / 2);
        let Ok(room) = seat.out.try_reserve() else { return }; // a slow line
        room.send(ServerMsg::Update { view: Box::new(view()), events: std::mem::take(&mut self.events) });
    }
}

pub struct Table {
    code: String,
    hall: Arc<Hall>,
    map: GameMap,
    tech: TechTree,
    lobby: Lobby,
    /// Once everybody is ready.
    game: Option<Match>,
    players: Vec<Player>,
    watchers: Vec<Line>,
    opened: Instant,
    /// Since when it has been paused, and how fast it was before.
    paused: Option<(Instant, f32)>,
}

impl Table {
    pub fn new(code: String, info: MapInfo, map: GameMap, tech: TechTree, seats: u8, speed: f32, (watchable, humans): (bool, bool), mode: Mode, hall: Arc<Hall>) -> Table {
        let lobby = Lobby { watchable, humans, mode, solo: hall.house.solo, ..Lobby::new(info, &map, seats, speed) };
        Table { code, hall, map, tech, lobby, game: None, players: vec![], watchers: vec![], opened: Instant::now(), paused: None }
    }

    pub async fn run(mut self, mut orders: mpsc::Receiver<ToTable>) {
        let mut clock = tokio::time::interval(TICK);
        clock.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut last = Instant::now();
        // Since when nobody has been here, and since when it is over.
        let (mut empty, mut over): (Option<Instant>, Option<Instant>) = (None, None);
        let why = loop {
            tokio::select! {
                msg = orders.recv() => match msg {
                    Some(ToTable::Leave { number }) => match self.who(number) {
                        Some(who) if !self.leave(who) => break text("server.closed_match"),
                        Some(_) => {}
                        None => self.look_away(number),
                    },
                    Some(ToTable::Close) => {
                        // Whoever is still playing has won, if that is only one side.
                        if self.game.as_ref().is_some_and(|g| g.over.is_none()) {
                            self.leave(0);
                            self.game.iter_mut().for_each(|g| g.call_off());
                        }
                        self.players.iter_mut().map(|p| &mut p.line).chain(&mut self.watchers).for_each(|l| l.due = Instant::now());
                        self.update();
                        break text("server.closed_match");
                    }
                    Some(msg) => self.handle(msg),
                    None => break text("server.closed_match"),
                },
                _ = clock.tick() => {
                    let dt = last.elapsed().as_secs_f32().min(0.25);
                    last = Instant::now();
                    if self.too_late() {
                        break text("server.too_late");
                    }
                    self.end_pause();
                    if let Some(game) = &mut self.game {
                        game.advance(dt * game.speed);
                        if game.over.is_some() && over.is_none() {
                            over = Some(Instant::now());
                            println!("{}: over after {:.0}s of play", self.code, game.time);
                            self.hall.announce(&self.code, None);
                        }
                        self.update();
                    }
                    let patience = if self.game.is_none() { UNSTARTED } else { DESERTED };
                    if self.players.iter().any(|p| p.line.seat.is_some()) {
                        empty = None;
                    } else if empty.get_or_insert_with(Instant::now).elapsed() > patience {
                        break text("server.closed_match");
                    }
                    if over.is_some_and(|t| t.elapsed() > AFTERWARDS) {
                        break text("server.closed_match");
                    }
                }
            }
        };
        self.hall.remove(&self.code);
        for line in self.players.iter().map(|p| &p.line).chain(&self.watchers) {
            line.send(ServerMsg::Refused { text: why.into() });
        }
        println!("{}: closed", self.code);
    }

    /// Has the lobby been open for too long? Says so in good time.
    fn too_late(&mut self) -> bool {
        let Some(most) = self.hall.house.unstarted.filter(|_| self.game.is_none()) else { return false };
        let left = most.saturating_sub(self.opened.elapsed());
        let closing = (left <= WARNING).then(|| (left.as_secs_f32() / 60.0).ceil() as u8);
        if self.lobby.closing != closing {
            self.lobby.closing = closing;
            self.lobby_changed();
        }
        left.is_zero()
    }

    /// Let a match go on that has been paused for too long.
    fn end_pause(&mut self) {
        let (Some(most), Some((since, speed)), Some(game)) = (self.hall.house.paused, self.paused, &mut self.game) else { return };
        if since.elapsed() < most || game.over.is_some() {
            return;
        }
        self.paused = None;
        game.speed = speed;
        game.tell_all(Notice::Match, say!("server.match_goes_can_be", minutes = most.as_secs() / 60));
        self.announce();
    }

    /// Which player that is, if it is one.
    fn who(&self, number: u64) -> Option<u8> {
        self.players.iter().position(|p| p.line.seat.as_ref().is_some_and(|s| s.number == number)).map(|i| i as u8)
    }

    fn send(&self, who: u8, msg: ServerMsg) {
        self.players[who as usize].line.send(msg);
    }

    fn refuse(&self, who: u8, text: impl Into<String>) {
        self.send(who, ServerMsg::Refused { text: text.into() });
    }

    /// Send everyone what they can see, as often as they want it.
    fn update(&mut self) {
        let Some(game) = &mut self.game else { return };
        for (i, p) in self.players.iter_mut().enumerate() {
            p.line.events.append(&mut game.take_events(i as u8));
            p.line.update(|| game.view(i as u8));
        }
        let record = game.take_record();
        for w in &mut self.watchers {
            w.events.extend(record.iter().cloned());
            w.update(|| game.view_all());
        }
    }

    /// Tell those choosing a match how this one stands.
    fn announce(&self) {
        let about = Listed {
            code: self.code.clone(),
            players: self.lobby.players.iter().map(|p| p.name.clone()).collect(),
            biome: self.map.biome,
            speed: self.game.as_ref().map_or(self.lobby.speed, |g| g.speed),
            started: self.game.is_some(),
            full: self.lobby.full(),
            seats: self.lobby.seats,
            teams: self.lobby.teams(),
            mode: self.lobby.mode,
            watchable: self.lobby.watchable,
            humans: self.lobby.humans,
        };
        let over = self.game.as_ref().is_some_and(|g| g.over.is_some());
        self.hall.announce(&self.code, (!over).then_some(about));
    }

    fn watch(&mut self, seat: Seat) -> Result<Joined, String> {
        if !self.lobby.watchable {
            return Err(text("server.whoever_opened_match_doesnt").into());
        }
        if self.watchers.len() >= MOST_WATCHERS {
            return Err(text("server.too_many_are_watching").into());
        }
        // The players should know that someone sees everything.
        if let Some(game) = &mut self.game {
            game.tell_all(Notice::Match, say!("server.watching", seat = seat.name));
            game.watched = true;
        }
        self.lobby.watchers.push(seat.name.clone());
        self.watchers.push(Line::new(seat));
        Ok(self.joined(WATCHER))
    }

    fn look_away(&mut self, number: u64) {
        let is = |w: &Line| w.seat.as_ref().is_some_and(|s| s.number == number);
        let Some(i) = self.watchers.iter().position(is) else { return };
        self.watchers.remove(i);
        let name = self.lobby.watchers.remove(i);
        if let Some(game) = &mut self.game {
            game.watched = !self.watchers.is_empty();
            game.tell_all(Notice::Match, say!("server.stopped_watching", name = name));
        }
        self.lobby_changed();
    }

    /// Something changed in the lobby: tell everyone, and start if all are ready.
    fn lobby_changed(&mut self) {
        if self.game.is_some() {
            return;
        }
        for (i, p) in self.players.iter().enumerate() {
            p.line.send(ServerMsg::Lobby { lobby: self.lobby.clone(), you: i as u8 });
        }
        for w in &self.watchers {
            w.send(ServerMsg::Lobby { lobby: self.lobby.clone(), you: WATCHER });
        }
        if self.lobby.can_start() {
            let mut game = self.lobby.begin(self.map.clone(), self.tech.clone());
            game.watched = !self.watchers.is_empty();
            game.tell_all(Notice::Match, text("server.match_begins").into());
            self.game = Some(game);
            println!("{}: started", self.code);
        }
        self.announce();
    }

    fn joined(&self, who: u8) -> Joined {
        Joined {
            code: self.code.clone(),
            token: self.players.get(who as usize).map(|p| p.token.clone()).unwrap_or_default(),
            you: who,
            map: self.lobby.map.clone(),
            tech: self.hall.tech.clone(),
        }
    }

    fn join(&mut self, seat: Seat) -> Result<Joined, String> {
        if self.game.is_some() {
            return Err(text("server.match_has_already_started").into());
        }
        let who = self.lobby.sit(seat.name.clone(), seat.ai)?;
        self.players.push(Player {
            token: format!("{:032x}", rand::random::<u128>()),
            line: Line::new(seat),
        });
        Ok(self.joined(who))
    }

    fn rejoin(&mut self, seat: Seat, token: &str) -> Result<Joined, String> {
        let who = self.players.iter().position(|p| p.token == token).ok_or(text("server.seat_not_yours"))?;
        self.lobby.players[who].connected = true;
        if let Some(game) = &mut self.game
            && !std::mem::replace(&mut game.players[who].connected, true)
        {
            game.tell_all(Notice::Match, say!("server.back", seat = seat.name));
        }
        self.players[who].line.due = Instant::now();
        self.players[who].line.seat = Some(seat);
        Ok(self.joined(who as u8))
    }

    /// Someone goes for good. Returns whether the others can go on.
    fn leave(&mut self, who: u8) -> bool {
        self.players[who as usize].line.seat = None;
        match &mut self.game {
            None if who == 0 => {
                return false; // which tells the others
            }
            None => self.stand_up(who),
            Some(game) => {
                game.players[who as usize].connected = false;
                if game.over.is_none() {
                    game.give_up(who);
                }
            }
        }
        self.players.iter().any(|p| p.line.seat.is_some())
    }

    /// Free a seat in the lobby. Those after it move up, and are told so.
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
            ToTable::Watch { seat, reply } => {
                let _ = reply.send(self.watch(seat));
                self.lobby_changed();
            }
            ToTable::Rejoin { seat, token, reply } => {
                let _ = reply.send(self.rejoin(seat, &token));
                self.lobby_changed();
            }
            ToTable::Ask { number, ask } => {
                if let Some(who) = self.who(number) {
                    self.answer(who, ask);
                }
            }
            ToTable::Gone { number } => {
                // Players may be back on another connection already.
                let Some(who) = self.who(number) else { return self.look_away(number) };
                self.players[who as usize].line.seat = None;
                match &mut self.game {
                    Some(game) => {
                        game.players[who as usize].connected = false;
                        let name = game.players[who as usize].name.clone();
                        game.tell_all(Notice::Match, say!("server.lost_connection", name = name));
                    }
                    None if who == 0 => {
                        self.lobby.players[0].connected = false;
                        self.lobby_changed();
                    }
                    None => self.stand_up(who),
                }
            }
            ToTable::Leave { .. } | ToTable::Close => unreachable!("dealt with in run"),
        }
    }

    /// Do what a player asks for.
    fn answer(&mut self, who: u8, ask: Ask) {
        match ask {
            Ask::Choose { .. } | Ask::Ready(_) | Ask::Reveal(_) | Ask::Mode(_) | Ask::Humans(_) if self.game.is_some() => {}
            Ask::Choose { faction, start, colour, team } => {
                if let Err(e) = self.lobby.choose(who, faction, start, colour, team) {
                    self.refuse(who, e);
                }
                self.lobby_changed();
            }
            Ask::Room { reply, .. } if who != 0 => {
                let _ = reply.send(Err(text("server.only_whoever_created_match").into()));
            }
            Ask::Room { reply, .. } if self.game.is_some() => {
                let _ = reply.send(Err(text("server.match_has_started").into()));
            }
            Ask::Room { seats, reply } => {
                let wanted = seats.unwrap_or(self.lobby.seats);
                let size = self.lobby.room_for(wanted);
                let fits = seats.is_some() && size.as_ref().is_ok_and(|s| *s == self.lobby.map.size);
                if fits {
                    self.lobby.seats = wanted;
                    self.lobby_changed();
                }
                let _ = reply.send(size.map(|size| (!fits).then(|| Room { seats: wanted, size, seed: self.lobby.map.seed.clone() })));
            }
            Ask::Map { .. } if who != 0 => {}
            Ask::Map { .. } if self.game.is_some() => self.refuse(0, text("server.match_has_started")),
            // Somebody may have sat down meanwhile.
            Ask::Map { seats, .. } if self.lobby.room_for(seats).is_err() => self.refuse(0, text("server.there_are_more_players")),
            Ask::Map { info, map, seats } => {
                println!("{}: now {} map {}", self.code, info.biome.name(), info.seed);
                self.lobby.seats = seats;
                self.lobby.change_map(info, &map);
                self.map = *map;
                self.lobby_changed();
            }
            Ask::Mode(_) | Ask::Humans(_) if who != 0 => self.refuse(who, text("server.only_whoever_created_match")),
            Ask::Mode(mode) => {
                self.lobby.change_mode(mode);
                self.lobby_changed();
            }
            Ask::Humans(on) => {
                if let Err(e) = self.lobby.for_humans(on) {
                    self.refuse(who, e);
                }
                self.lobby_changed();
            }
            Ask::Reveal(on) => {
                if let Err(e) = self.lobby.set_reveal(on) {
                    self.refuse(who, e);
                }
                self.lobby_changed();
            }
            Ask::Ready(ready) => {
                self.lobby.ready(who, ready);
                self.lobby_changed();
            }
            Ask::Order { seq, command } => {
                let result = match &mut self.game {
                    Some(game) => game.order(who, &command),
                    None => Err(text("server.match_has_not_started").into()),
                };
                let (ok, text, id) = result.map_or_else(|e| (false, e, None), |d| (true, d.text, d.id));
                self.send(who, ServerMsg::Reply { seq, ok, text, id });
                // Let them see at once what came of it.
                self.players[who as usize].line.due = Instant::now();
            }
            Ask::Speed(speed) => {
                if who != 0 {
                    return self.refuse(who, text("server.only_whoever_created_match_can"));
                }
                let Some(speed) = hardline_sim::proto::speed(speed) else { return self.refuse(who, text("server.not_speed")) };
                match &mut self.game {
                    Some(game) if game.over.is_some() => self.refuse(who, text("server.match_over")),
                    Some(game) => {
                        if speed > 0.0 {
                            self.paused = None;
                        } else if self.paused.is_none() {
                            self.paused = Some((Instant::now(), game.speed));
                        }
                        game.speed = speed;
                        game.tell_all(Notice::Match, if speed == 0.0 { text("server.paused").into() } else { say!("server.speed_x", speed = speed) });
                        self.announce();
                    }
                    None => {
                        self.lobby.speed = speed.max(*SPEEDS.start());
                        self.lobby_changed();
                    }
                }
            }
        }
    }
}
