//! A seat in a match, kept up to date.

use hardline_sim::{say, texts::{says, text}};
use crate::action::Action;
use crate::show::War;
use glam::Vec2;
use hardline_net::{Connection, Form};
use hardline_sim::faction::Faction;
use hardline_sim::hex::Hex;
use hardline_sim::landmark::{Landmark, Mode};
use hardline_sim::lobby::Lobby;
use hardline_sim::map::{Biome, GameMap, MapInfo, Size};
use hardline_sim::proto::{ClientMsg, Command, Joined, ServerInfo, ServerMsg, VERSION, clean_name, speed};
use hardline_sim::relay;
use hardline_sim::sites::{Scene, facing, ore_near};
use hardline_sim::tech::{BuildingDef, Site, TechTree};
use hardline_sim::view::{Event, Notice, Sight, View, WATCHER};
use hardline_sim::{Id, Match};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// How long a server gets to answer.
const PATIENCE: Duration = Duration::from_secs(20);
/// How long to keep trying to get a lost connection back.
const RETRY: Duration = Duration::from_secs(180);

/// Which match to get into.
#[derive(Clone, Debug)]
pub enum Seat {
    /// Alone, without a server.
    Practice { seed: Option<String>, biome: Option<Biome>, tech: String },
    /// Look on while a war goes on that never ends, for behind the menu.
    Show { seed: Option<String>, biome: Option<Biome>, tech: String },
    Create { address: String, seed: Option<String>, biome: Option<Biome>, speed: f32, watchable: bool, seats: u8, mode: Mode, humans: bool },
    Join { address: String, code: String },
    /// Only look on.
    Watch { address: String, code: String },
    Rejoin { address: String, code: String, token: String },
}

/// The result of an order.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub seq: u32,
    pub ok: bool,
    pub text: String,
    /// The building it started.
    pub id: Option<Id>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Playing,
    /// Trying to get the connection back.
    Reconnecting(String),
    /// Gone for good, and why.
    Closed(String),
}

enum Link {
    /// `None` while in the lobby.
    Local(Option<Box<Match>>),
    Remote(Box<Remote>),
}

struct Remote {
    address: String,
    name: String,
    ai: bool,
    hz: f32,
    form: Form,
    conn: Option<Connection>,
    /// Since when it has been gone, and the attempt under way.
    lost: Option<Instant>,
    attempt: Option<Mutex<Receiver<Result<Connection, String>>>>,
    next_try: Instant,
}

pub struct Session {
    link: Link,
    /// Leads both sides of a war that is only for show.
    war: Option<War>,
    pub state: State,
    /// Names the match, for others to join and to come back to.
    pub code: String,
    pub token: String,
    pub map: GameMap,
    /// Its seed and biome. Changes along with it while in the lobby.
    pub info: MapInfo,
    /// With what this player has researched.
    pub tech: TechTree,
    base: TechTree,
    /// Before the match, who plays and as what. `None` once it is on.
    pub lobby: Option<Lobby>,
    /// Which of the players this is, or `WATCHER`.
    pub you: u8,
    /// Empty while in the lobby.
    pub view: View,
    pub sight: Sight,
    /// Which building covers each tile, as far as the player knows.
    pub occupied: HashMap<Hex, Id>,
    /// Counts the views received, so that others can tell when there is a new one.
    pub updates: u64,
    /// Where the ground was levelled for buildings: how far around where.
    pub levelled: Vec<(Vec2, f32)>,
    /// The map shows the objectives.
    marked: bool,
    flat: HashSet<Id>,
    /// What each tile with ore held at first. Worked out when the match begins.
    deposits: BTreeMap<Hex, f32>,
    events: VecDeque<Event>,
    answers: VecDeque<Answer>,
    seq: u32,
    /// The latest order, until somebody asks for it.
    asked: Option<Command>,
}

/// Servers on the index that speak our version.
pub fn browse(index: &str) -> Result<Vec<ServerInfo>, String> {
    let mut all = hardline_net::index::list(index)?;
    all.retain(|s| s.version == VERSION);
    Ok(all)
}

/// How long to wait for hosts on the local network.
const NEARBY: Duration = Duration::from_millis(500);

/// Matches hosted on the local network. Takes a moment. Some may be for another
/// version of the game.
pub fn nearby() -> Result<Vec<ServerInfo>, String> {
    hardline_net::lan::find(NEARBY).map_err(|e| say!("server.cant_look_for_matches", e = e))
}

/// The address of the server with this match: on the local network, or else by
/// asking the index.
pub fn find_match(index: &str, code: &str) -> Result<String, String> {
    let has = |s: &ServerInfo| s.version == VERSION && s.matches.iter().any(|m| m.code.eq_ignore_ascii_case(code));
    if let Some(s) = nearby().ok().and_then(|all| all.into_iter().find(has)) {
        return Ok(s.url);
    }
    let found = browse(index)?.into_iter().find(|s| s.matches.iter().any(|m| m.code.eq_ignore_ascii_case(code)));
    found.map(|s| s.url).ok_or_else(|| say!("server.no_server_list_has", code = code))
}

/// [`Session::open`] without waiting for it.
pub fn open_in_background(seat: Seat, name: String, hz: f32, form: Form) -> Receiver<Result<Session, String>> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let _ = tx.send(Session::open(seat, &name, hz, form));
    });
    rx
}

impl Session {
    /// Get into a match. For one on a server this waits for its answer. `hz` is
    /// how often to be told what goes on there.
    pub fn open(seat: Seat, name: &str, hz: f32, form: Form) -> Result<Session, String> {
        Session::open_as(seat, name, false, hz, form)
    }

    /// The same, for a person or for an AI.
    pub fn open_as(seat: Seat, name: &str, ai: bool, hz: f32, form: Form) -> Result<Session, String> {
        let (address, ask) = match seat {
            Seat::Practice { seed, biome, tech } => {
                let base = TechTree::parse(&tech)?;
                let (info, map) = MapInfo::generate(seed.as_deref(), biome, Size::Small);
                let mut lobby = Lobby { solo: true, ..Lobby::new(info.clone(), &map, 1, 1.0) };
                lobby.sit(clean_name(name), ai)?;
                let mut s = Session::new(Link::Local(None), info, map, base, 0, String::new(), String::new());
                s.lobby = Some(lobby);
                return Ok(s);
            }
            Seat::Show { seed, biome, tech } => {
                let base = TechTree::parse(&tech)?;
                let (info, map) = MapInfo::generate(seed.as_deref(), biome, Size::Small);
                let (game, war) = War::begin(map.clone(), base.clone());
                let mut s = Session::new(Link::Local(Some(Box::new(game))), info, map, base, WATCHER, String::new(), String::new());
                s.war = Some(war);
                s.update(0.0);
                return Ok(s);
            }
            Seat::Create { address, seed, biome, speed, watchable, seats, mode, humans } => (address, ClientMsg::Create { seed, biome, speed, watchable, seats, mode, humans }),
            Seat::Join { address, code } => (address, ClientMsg::Join { code }),
            Seat::Watch { address, code } => (address, ClientMsg::Watch { code }),
            Seat::Rejoin { address, code, token } => (address, ClientMsg::Rejoin { code, token }),
        };
        let conn = Connection::open_as(&address, name, ai, hz, form)?;
        conn.send(ask);
        let joined = wait_for(&conn, |m| if let ServerMsg::Joined(j) = m { Some(*j) } else { None })?;
        let Joined { ref code, ref token, ref tech, .. } = joined;
        let (map, base) = (joined.map.map()?, TechTree::parse(tech)?);
        // The lobby, or the match itself if this seat was taken back.
        let first = wait_for(&conn, |m| matches!(m, ServerMsg::Lobby { .. } | ServerMsg::Update { .. }).then_some(m))?;
        let link = Remote {
            address,
            name: name.into(),
            ai,
            hz,
            form,
            conn: Some(conn),
            lost: None,
            attempt: None,
            next_try: Instant::now(),
        };
        let mut s = Session::new(Link::Remote(Box::new(link)), joined.map.clone(), map, base, joined.you, code.clone(), token.clone());
        s.take(first);
        Ok(s)
    }

    fn new(link: Link, info: MapInfo, map: GameMap, base: TechTree, you: u8, code: String, token: String) -> Session {
        Session {
            link,
            war: None,
            state: State::Playing,
            code,
            token,
            sight: Sight::default(),
            occupied: HashMap::new(),
            info,
            map,
            tech: base.clone(),
            base,
            lobby: None,
            you,
            view: View::default(),
            updates: 0,
            levelled: vec![],
            marked: false,
            flat: HashSet::new(),
            deposits: BTreeMap::new(),
            events: VecDeque::new(),
            answers: VecDeque::new(),
            seq: 0,
            asked: None,
        }
    }

    pub fn online(&self) -> bool {
        self.address().is_some()
    }

    /// Only looking on, seeing everything.
    pub fn watching(&self) -> bool {
        self.you == WATCHER
    }

    /// Not a match at all, but the war behind the menu.
    pub fn is_show(&self) -> bool {
        self.war.is_some()
    }

    /// Where that war is.
    pub fn front(&self) -> Option<Hex> {
        self.war.as_ref().map(|w| w.middle)
    }

    /// The server it is on.
    pub fn address(&self) -> Option<&str> {
        if let Link::Remote(r) = &self.link { Some(&r.address) } else { None }
    }

    /// The match itself, when practising. For tests, and for trying things out.
    pub fn practice(&mut self) -> Option<&mut Match> {
        match &mut self.link {
            Link::Local(game) => game.as_deref_mut(),
            Link::Remote(_) => None,
        }
    }

    pub fn faction(&self) -> Faction {
        let you = self.you as usize;
        match &self.lobby {
            Some(l) => l.players.get(you).map(|p| p.faction),
            None => self.view.players.get(you).map(|p| p.faction),
        }
        .unwrap_or_default()
    }

    /// Do something. What came of an order turns up in [`Session::answers`]
    /// under the number returned here.
    pub fn act(&mut self, action: Action) -> u32 {
        self.seq += 1;
        let seq = self.seq;
        if self.watching() && action != Action::Leave {
            self.answers.push_back(Answer { seq, ok: false, text: text("server.are_only_watching").into(), id: None });
            return seq;
        }
        match &mut self.link {
            Link::Local(game) => {
                let result = match (action, &mut *game, &mut self.lobby) {
                    (Action::Leave, ..) => {
                        self.state = State::Closed(text("server.left_match").into());
                        return seq;
                    }
                    (Action::Order(c), Some(game), _) => game.order(0, &c),
                    (Action::Order(_), ..) => Err(text("server.match_has_not_started").into()),
                    (Action::Speed(x), game, lobby) => match speed(x) {
                        Some(x) => {
                            lobby.iter_mut().for_each(|l| l.speed = x);
                            game.iter_mut().for_each(|g| g.speed = x);
                            Ok(say!("server.speed_set", x = x).into())
                        }
                        None => Err(text("server.not_speed").into()),
                    },
                    (Action::Choose { faction, start, colour, team }, _, Some(l)) => l.choose(0, faction, start, colour, team).map(|_| Default::default()),
                    (Action::Reveal(on), _, Some(l)) => l.set_reveal(on).map(|_| Default::default()),
                    (Action::Ready(ready), game, Some(l)) => {
                        l.ready(0, ready);
                        if l.can_start() {
                            *game = Some(Box::new(l.begin(self.map.clone(), self.base.clone())));
                        }
                        Ok(Default::default())
                    }
                    (Action::Map { seed, biome }, None, Some(l)) => {
                        let (info, map) = MapInfo::generate(seed.as_deref(), biome, l.map.size);
                        l.change_map(info.clone(), &map);
                        (self.info, self.map) = (info, map);
                        Ok(Default::default())
                    }
                    (Action::Seats(seats), None, Some(l)) => l.room_for(seats).map(|size| {
                        l.seats = seats;
                        if size != l.map.size {
                            let (info, map) = MapInfo::generate(Some(&l.map.seed), None, size);
                            l.change_map(info.clone(), &map);
                            (self.info, self.map) = (info, map);
                        }
                        Default::default()
                    }),
                    (Action::Mode(mode), None, Some(l)) => {
                        l.change_mode(mode);
                        Ok(Default::default())
                    }
                    (Action::Humans(on), None, Some(l)) => l.for_humans(on).map(|_| Default::default()),
                    (Action::Mode(_) | Action::Humans(_) | Action::Seats(_) | Action::Choose { .. } | Action::Ready(_) | Action::Reveal(_) | Action::Map { .. }, ..) => Err(text("server.match_has_started").into()),
                };
                let (ok, text, id) = result.map_or_else(|e| (false, e, None), |d| (true, d.text, d.id));
                self.answers.push_back(Answer { seq, ok, text, id });
                if let Some(game) = game {
                    let view = game.view(0);
                    self.receive(view);
                }
            }
            Link::Remote(r) => {
                let msg = match action {
                    Action::Order(command) => ClientMsg::Order { seq, command },
                    Action::Speed(speed) => ClientMsg::Speed { speed },
                    Action::Choose { faction, start, colour, team } => ClientMsg::Choose { faction, start, colour, team },
                    Action::Seats(seats) => ClientMsg::Seats { seats },
                    Action::Mode(mode) => ClientMsg::Mode { mode },
                    Action::Humans(on) => ClientMsg::Humans { on },
                    Action::Reveal(on) => ClientMsg::Reveal { on },
                    Action::Ready(ready) => ClientMsg::Ready { ready },
                    Action::Map { seed, biome } => ClientMsg::Map { seed, biome },
                    Action::Leave => {
                        self.state = State::Closed(text("server.left_match").into());
                        ClientMsg::Leave
                    }
                };
                match &r.conn {
                    Some(c) => c.send(msg),
                    None => self.answers.push_back(Answer { seq, ok: false, text: text("server.not_connected").into(), id: None }),
                }
            }
        }
        seq
    }

    /// Order a command. See [`Session::act`].
    pub fn order(&mut self, command: Command) -> u32 {
        self.asked = Some(command.clone());
        self.act(Action::Order(command))
    }

    /// The latest order since this was last called.
    pub fn asked(&mut self) -> Option<Command> {
        self.asked.take()
    }

    /// Take in what has come from the server, or let a practice match go on for
    /// `dt` seconds.
    pub fn update(&mut self, dt: f32) {
        let news: Vec<Result<ServerMsg, String>> = match &mut self.link {
            Link::Local(None) => return,
            Link::Local(Some(game)) if let Some(war) = &mut self.war => {
                war.direct(game, dt);
                game.advance(dt);
                self.events.extend(game.take_record());
                (0..2).for_each(|who| drop(game.take_events(who)));
                let view = game.view_all();
                return self.receive(view);
            }
            Link::Local(Some(game)) => {
                game.advance(dt * game.speed);
                self.events.extend(game.take_events(0));
                let view = game.view(0);
                return self.receive(view);
            }
            Link::Remote(r) => match &r.conn {
                Some(c) => std::iter::from_fn(|| c.poll()).take(200).collect(),
                None => vec![],
            },
        };
        for m in news {
            match m {
                Ok(m) => self.take(m),
                Err(why) => {
                    self.lose(why);
                    break;
                }
            }
        }
        self.reconnect();
    }

    /// Wait up to `time` for something to come from the server, and take it in.
    pub fn wait(&mut self, time: Duration) {
        let Link::Remote(r) = &self.link else {
            std::thread::sleep(time);
            return self.update(time.as_secs_f32());
        };
        match r.conn.as_ref().map(|c| c.wait(time)) {
            Some(Some(Ok(m))) => self.take(m),
            Some(Some(Err(why))) => self.lose(why),
            Some(None) => {}
            None => std::thread::sleep(time.min(Duration::from_millis(100))),
        }
        self.update(0.0);
    }

    fn take(&mut self, m: ServerMsg) {
        match m {
            ServerMsg::Lobby { lobby: l, you } => {
                self.you = you;
                if l.map != self.info {
                    match l.map.map() {
                        Ok(map) => (self.info, self.map) = (l.map.clone(), map),
                        Err(e) => self.state = State::Closed(e),
                    }
                }
                self.lobby = Some(l);
                self.updates += 1;
            }
            ServerMsg::Update { view, events } => {
                self.receive(*view);
                self.events.extend(events);
                // Nobody may be reading them.
                let extra = self.events.len().saturating_sub(1000);
                self.events.drain(..extra);
            }
            ServerMsg::Reply { seq, ok, text, id } => self.answers.push_back(Answer { seq, ok, text, id }),
            ServerMsg::Refused { text } if says(&text, "server.closed_match") || says(&text, "server.too_late") => self.state = State::Closed(text),
            ServerMsg::Refused { text } => self.events.push_back(Event::Notice { kind: Notice::Refused, text }),
            ServerMsg::Matches { .. } | ServerMsg::Joined(_) => {}
        }
    }

    fn lose(&mut self, why: String) {
        if let Link::Remote(r) = &mut self.link
            && self.state == State::Playing
        {
            r.conn = None;
            r.lost = Some(Instant::now());
            r.next_try = Instant::now();
            self.state = State::Reconnecting(why);
        }
    }

    fn reconnect(&mut self) {
        let (Link::Remote(r), State::Reconnecting(why)) = (&mut self.link, &self.state) else { return };
        if r.lost.is_some_and(|t| t.elapsed() > RETRY) {
            self.state = State::Closed(why.clone());
            return;
        }
        let Some(attempt) = &r.attempt else {
            if r.next_try <= Instant::now() {
                let (tx, rx) = channel();
                let (address, name, ai, hz, form) = (r.address.clone(), r.name.clone(), r.ai, r.hz, r.form);
                let code = self.code.clone();
                let ask = if self.you == WATCHER { ClientMsg::Watch { code } } else { ClientMsg::Rejoin { code, token: self.token.clone() } };
                std::thread::spawn(move || {
                    let _ = tx.send(Connection::open_as(&address, &name, ai, hz, form).and_then(|c| {
                        c.send(ask);
                        wait_for(&c, |m| matches!(m, ServerMsg::Joined(_)).then_some(())).map(|_| c)
                    }));
                });
                r.attempt = Some(Mutex::new(rx));
            }
            return;
        };
        let Ok(result) = attempt.lock().unwrap().try_recv() else { return };
        r.attempt = None;
        match result {
            Ok(c) => {
                (r.conn, r.lost) = (Some(c), None);
                self.state = State::Playing;
            }
            // The server is there, but the match isn't any more.
            Err(e) if ["server.match_gone", "server.there_no_such_match", "server.seat_not_yours"].iter().any(|k| says(&e, k)) => self.state = State::Closed(e),
            Err(_) => r.next_try = Instant::now() + Duration::from_secs(2),
        }
    }

    fn receive(&mut self, view: View) {
        self.updates += 1;
        self.lobby = None;
        // Those who only watch have no side, and see everybody's.
        let side = view.players.get(view.you as usize).map(|p| p.faction);
        if view.done.len() != self.tech.done.len() || side != self.tech.side {
            self.tech = side.map_or(self.base.clone(), |s| self.base.clone().side(s));
            view.done.iter().for_each(|id| self.tech.complete(id));
        }
        self.tech.cheapen(view.holding(view.you, Landmark::ScrapYard).is_some());
        if view.territory() && !self.marked {
            self.map.mark_objectives();
            self.marked = true;
        }
        for b in &view.buildings {
            if self.flat.insert(b.id)
                && let Some(def) = self.base.building(&b.def)
            {
                let reach = self.map.flatten_for(def, b.at, b.ground);
                self.levelled.push((b.at.to_plane(), reach));
            }
        }
        if self.deposits.is_empty() {
            self.deposits = self.map.deposits(&self.base.ore);
        }
        for (h, _) in view.ore.iter().filter(|o| o.1 == 0) {
            if let Some(t) = self.map.get_mut(*h).filter(|t| t.ore) {
                t.ore = false;
            }
        }
        for h in &view.felled {
            self.map.fell(*h);
        }
        for h in &view.ruined {
            self.map.collapse(*h);
        }
        self.occupied = view.occupied();
        self.sight = view.sight(&self.map, &self.tech);
        self.view = view;
    }

    /// The ore on a tile and what it held at first, as far as the player knows.
    pub fn ore(&self, h: Hex) -> Option<(f32, f32)> {
        let all = *self.deposits.get(&h)?;
        let part = self.view.ore.iter().find(|o| o.0 == h).map_or(1.0, |o| o.1 as f32 / 100.0);
        Some((all * part, all))
    }

    /// The same for all that a mine there reaches.
    pub fn ore_around(&self, at: Hex) -> (f32, f32) {
        at.spiral(1).into_iter().filter_map(|h| self.ore(h)).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1))
    }

    /// Seconds a mine there can still go on at full speed, or `None` if that is no mine.
    /// Others that share its ore make it less.
    pub fn lasts(&self, def: &BuildingDef, at: Hex) -> Option<f32> {
        let base = self.base.building(&def.id).filter(|d| d.site == Site::Ore)?;
        let pace = base.makes.ore + base.per_ore * ore_near(&self.map, at) as f32;
        Some(self.ore_around(at).0 / pace)
    }

    /// Everything that happened since this was last asked.
    pub fn events(&mut self) -> Vec<Event> {
        self.events.drain(..).collect()
    }

    pub fn answers(&mut self) -> Vec<Answer> {
        self.answers.drain(..).collect()
    }

    /// For checking where the player can build.
    pub fn scene(&self) -> Scene<'_> {
        self.view.scene(&self.map, &self.tech, &self.occupied)
    }

    /// The best places for a building, best first: linked to the network, near
    /// the base, mines where there is the most ore and nothing else on top of it,
    /// and nothing where it would block the way out. Those that close a way through come last.
    pub fn sites(&self, def: &str, most: usize) -> Result<Vec<Hex>, String> {
        let scene = self.scene();
        let d = self.tech.buildable(def)?;
        if scene.posts.is_empty() {
            return Err(text("server.need_working_command_hub").into());
        }
        let mut near: Vec<Hex> = scene.posts.iter().flat_map(|p| p.at.spiral(self.tech.build_radius)).collect();
        near.sort();
        near.dedup();
        let hub = scene.posts.iter().find(|p| p.hub).unwrap_or(&scene.posts[0]).at;
        let mut found: Vec<(bool, i32, i32, Hex)> = near
            .into_iter()
            .filter(|h| scene.legal(d, *h).is_ok())
            .map(|h| {
                // The most tiles, but not where there is hardly anything left on them.
                let ore = h.spiral(1).into_iter().filter_map(|t| self.ore(t)).map(|(left, _)| (left / self.base.ore.hex * 20.0).min(10.0)).sum::<f32>() as i32;
                let new = relay::node(&self.map, d, h, facing(&self.map, d, h));
                let linked = !d.linked || relay::link_for(&new, scene.posts.iter(), self.tech.relay_range).is_some();
                (!linked, if d.site == Site::Ore { -ore } else { (ore_near(&self.map, h) as i32).min(1) }, h.distance(hub), h)
            })
            .collect();
        found.sort();
        if d.relay {
            // A relay post is for getting further out.
            found.sort_by_key(|f| (f.0, -f.2, f.3));
        }
        // Not where it would shut units in: whoever wants a wall can choose the place.
        let good: Vec<Hex> = found.into_iter().map(|f| f.3).collect();
        let clear = |h: &Hex| scene.shuts_in(d, *h).is_none();
        let mut places: Vec<Hex> = good.iter().copied().filter(|h| scene.blocks_way(d, *h).is_none() && clear(h)).take(most).collect();
        if places.len() < most {
            let rest: Vec<Hex> = good.into_iter().filter(|h| !places.contains(h) && clear(h)).take(most - places.len()).collect();
            places.extend(rest);
        }
        Ok(places)
    }
}

/// Read messages until there is one that `want` wants.
fn wait_for<T>(conn: &Connection, mut want: impl FnMut(ServerMsg) -> Option<T>) -> Result<T, String> {
    let end = Instant::now() + PATIENCE;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match conn.wait(left) {
            Some(Ok(ServerMsg::Refused { text })) => return Err(text),
            Some(Ok(m)) => {
                if let Some(t) = want(m) {
                    return Ok(t);
                }
            }
            Some(Err(e)) => return Err(e),
            None => break,
        }
    }
    Err(text("server.server_doesnt_answer").into())
}

/// Ask the server at `address` for its name and matches.
pub fn look_up(address: &str, name: &str) -> Result<ServerInfo, String> {
    let conn = Connection::open(address, name, 1.0, Form::Json)?;
    conn.send(ClientMsg::List);
    let (name, matches) = wait_for(&conn, |m| if let ServerMsg::Matches { server, matches } = m { Some((server, matches)) } else { None })?;
    Ok(ServerInfo { name, url: address.into(), version: VERSION, matches })
}
