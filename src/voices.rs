//! Who says what, and when. The script is in `voices.ron` and `announcers.ron`, each
//! line's sound in `assets/voices`. Whoever is given an order answers at once; what
//! units say by themselves waits until nobody else speaks, and is mostly left unsaid.
//! The announcer has a voice of her own beside them. `sound.rs` plays it all.

use hardline_sim::texts::{self, says};
use crate::assets::assets_dir;
use crate::camera::CameraRig;
use crate::faction::Faction;
use crate::game::{Selected, Unit};
use crate::mixer::{Clip, decode};
use crate::play::Game;
use crate::sound::Ears;
use crate::{World3d, WorldGone};
use bevy::prelude::*;
use hardline_sim::Id;
use hardline_sim::proto::Command;
use hardline_sim::tech::{Round, TechTree};
use hardline_sim::units::Kind;
use hardline_sim::view::{Event, Notice, Outcome, Target, UnitView};
use rand::{random, random_range};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

macro_rules! occasions {
    ($($when:ident $field:ident),* $(,)?) => {
        /// What there are lines for.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum When { $($when),* }

        impl When {
            #[cfg(test)]
            const ALL: &[When] = &[$(When::$when),*];

            fn name(self) -> &'static str {
                match self { $(When::$when => stringify!($field)),* }
            }
        }

        /// How somebody speaks, and all that they say.
        #[derive(Debug, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Part {
            /// Who speaks. Lines that several units share have no voice of their own.
            #[serde(default)]
            voice: String,
            /// Whose lines it has beside its own.
            #[serde(default)]
            also: Vec<String>,
            $(#[serde(default)] $field: Vec<String>),*
        }

        impl Part {
            fn lines(&self, when: When) -> &[String] {
                match when { $(When::$when => &self.$field),* }
            }

            fn add(&mut self, other: &Part) {
                $(self.$field.extend_from_slice(&other.$field);)*
            }
        }
    };
}

occasions! {
    Ready ready, Select select, Go go, Attack attack, Work work, Board board, Land land,
    Kill kill, Hurt hurt, Trouble trouble, Flee flee, Healed healed, Promoted promoted, Lost lost,
    Start start, Built built, Research research, SuperReady super_ready, SuperEnemy super_enemy, Strike strike, Captured captured, Taking taking, Taken taken, Bomber bomber, Emp emp,
    Attacked attacked, LostBuilding lost_building, LostUnit lost_unit, Spotted spotted, Offline offline,
    NoEnergy no_energy, NoWater no_water, Full full, OreLow ore_low, NoOre no_ore, Cannot cannot, Storm storm, StormOver storm_over,
    Paused paused, PlayerGone player_gone, Victory victory, Defeat defeat,
}

fn script() -> BTreeMap<String, Part> {
    let read = |name: &str| {
        let path = assets_dir().join("data").join(name);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let parts: BTreeMap<String, Part> = ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        parts
    };
    let mut all = read("voices.ron");
    all.extend(read("announcers.ron"));
    let (shared, mut all): (BTreeMap<_, _>, BTreeMap<_, _>) = all.into_iter().partition(|(_, p)| p.voice.is_empty());
    for (who, part) in &mut all {
        for name in std::mem::take(&mut part.also) {
            part.add(shared.get(&name).unwrap_or_else(|| panic!("{who} shares the lines of {name}, which don't exist")));
        }
    }
    all
}

/// "attack-open_fire" for what is shouted then. make_voices.py names the files the same way.
fn slug(when: When, text: &str) -> String {
    let words: Vec<String> = text.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect();
    format!("{}-{}", when.name(), words.join("_"))
}

fn file(voice: &str, slug: &str) -> PathBuf {
    assets_dir().join(format!("voices/{voice}/{slug}.ogg"))
}

/// Units and the announcer can speak at the same time, but not two units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Units,
    Announcer,
}

/// A line on its way from its file to the ears.
pub struct Line {
    pub slot: Slot,
    pub clip: Clip,
    /// Where it is said, if it isn't an answer to the player.
    pub at: Option<Vec3>,
    pub name: String,
    turn: u32,
}

/// Something the announcer has yet to say.
struct News {
    when: When,
    urgent: bool,
    until: f32,
}

/// What was known of a unit when it was last looked at.
struct Was {
    who: String,
    health: f32,
    ammo: Option<u32>,
    aims: bool,
    mends: bool,
    pinned: bool,
    stunned: bool,
    whole: bool,
    level: u8,
    flees: bool,
    aboard: usize,
    at: Vec3,
}

#[derive(Resource)]
pub struct Speech {
    script: BTreeMap<String, Part>,
    /// All that has happened since the last frame.
    pub heard: Vec<Event>,
    pub order: Option<Command>,
    pub refused: bool,
    units: HashMap<Id, Was>,
    /// Who shot last at a building, or a unit.
    shots: HashMap<(bool, Id), (Id, f32)>,
    news: VecDeque<News>,
    last: HashMap<When, f32>,
    /// Which line somebody had last.
    which: HashMap<(String, When), usize>,
    /// Until when somebody speaks. While the file is read that is a guess.
    busy: [f32; 2],
    /// When the player was last answered.
    answered: f32,
    /// A unit that is about to come out, and since when.
    due: Option<(String, f32)>,
    unfolding: f32,
    began: Option<f32>,
    over: bool,
    was_paused: bool,
    low: [bool; 2],
    now: f32,
    turn: [u32; 2],
    tx: Sender<Line>,
    rx: Mutex<Receiver<Line>>,
}

/// Not more often than every so many seconds, or it would be a nuisance.
fn gap(when: When) -> f32 {
    match when {
        When::Hurt | When::Attack => 9.0,
        When::Healed | When::Promoted => 12.0,
        When::Kill | When::Work | When::Board => 10.0,
        When::Trouble => 7.0,
        When::Flee | When::Lost => 5.0,
        When::Ready => 2.0,
        When::Built | When::Research => 3.0,
        When::Attacked | When::Spotted => 30.0,
        When::Captured | When::Taking | When::Taken => 8.0,
        When::LostUnit => 20.0,
        When::LostBuilding | When::Cannot => 8.0,
        When::NoEnergy | When::NoWater | When::Full | When::OreLow | When::NoOre => 45.0,
        When::Offline => 10.0,
        _ => 0.0,
    }
}

/// What the announcer has to say about a message.
fn announce(kind: Notice, text: &str, is_building: impl Fn(&str) -> bool) -> Option<When> {
    let is = |key| says(text, key);
    let building = |key| texts::heard(text, key, "name").is_some_and(&is_building);
    Some(match kind {
        Notice::Ready if is("news.charged_ready_fire") => When::SuperReady,
        Notice::Ready if is("news.stealth_bomber_ready_choose") => When::Bomber,
        Notice::Captured => When::Captured,
        Notice::Attack if is("news.capturing_at") => When::Taking,
        Notice::Lost if is("news.has_taken") => When::Taken,
        Notice::Built if is("news.out_relay_range_offline") => When::Offline,
        Notice::Built => When::Built,
        Notice::Research => When::Research,
        Notice::Attack if building("news.under_attack_at") => When::Attacked,
        Notice::Lost if building("news.destroyed") => When::LostBuilding,
        Notice::Lost => When::LostUnit,
        Notice::Spotted if is("news.enemy_spotted_at") => When::Spotted,
        Notice::Spotted => When::SuperEnemy,
        Notice::Refused => When::Cannot,
        Notice::Info if is("news.energy_has_run_short") => When::NoEnergy,
        Notice::Info if is("news.there_no_room_for_more") => When::Full,
        Notice::Info if is("news.at_running_out_ore") => When::OreLow,
        Notice::Info if is("news.at_has_no_ore") => When::NoOre,
        Notice::Info if is("news.lightning_storm_more_energy") => When::Storm,
        Notice::Info if is("news.storm_has_passed") => When::StormOver,
        Notice::Match if is("news.out_match") || is("news.has_surrendered") || is("server.lost_connection") => When::PlayerGone,
        _ => return None,
    })
}

/// How a unit answers an order.
fn reply(order: &Command) -> Option<(When, &[Id])> {
    Some(match order {
        Command::Move { units, .. } | Command::Reverse { units, .. } | Command::Lay { units, .. } | Command::Salvage { units, .. } => (When::Go, units),
        Command::Board { units, .. } => (When::Go, units),
        Command::Attack { units, .. } => (When::Attack, units),
        Command::Stop { units } | Command::Stance { units, .. } => (When::Select, units),
        Command::Fly { units, on } => (if *on { When::Work } else { When::Land }, units),
        Command::Unload { units, .. } => (When::Work, units),
        Command::Build { drones, .. } => (When::Work, drones),
        Command::Deploy { unit } => (When::Work, std::slice::from_ref(unit)),
        _ => return None,
    })
}

impl Speech {
    fn new() -> Self {
        let (tx, rx) = channel();
        Speech {
            script: script(),
            heard: vec![],
            order: None,
            refused: false,
            units: default(),
            shots: default(),
            news: default(),
            last: default(),
            which: default(),
            busy: [0.0; 2],
            answered: -9.0,
            due: None,
            unfolding: -9.0,
            began: None,
            over: false,
            was_paused: false,
            low: [false; 2],
            now: 0.0,
            turn: [0; 2],
            tx,
            rx: Mutex::new(rx),
        }
    }

    fn part(&self, who: &str, faction: Faction) -> Option<String> {
        let own = format!("federation/{who}");
        if faction == Faction::StarFederation && self.script.contains_key(&own) {
            return Some(own);
        }
        self.script.contains_key(who).then(|| who.to_owned())
    }

    /// Have somebody say something. False if they have nothing to say about it.
    fn say(&mut self, slot: Slot, who: &str, when: When, at: Option<Vec3>) -> bool {
        let Some(part) = self.script.get(who).filter(|p| !p.lines(when).is_empty()) else { return false };
        let lines = part.lines(when).len();
        // Not the same one twice.
        let which = self.which.entry((who.to_owned(), when)).or_insert_with(|| random_range(0..lines));
        *which = (*which + if lines > 2 { random_range(1..lines) } else { 1 }) % lines;
        let line = slug(when, &part.lines(when)[*which]);
        let (path, name) = (file(&part.voice, &line), format!("{who} {line}"));
        self.turn[slot as usize] += 1;
        let (turn, tx) = (self.turn[slot as usize], self.tx.clone());
        self.busy[slot as usize] = self.now + 1.5;
        self.last.insert(when, self.now);
        std::thread::spawn(move || match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| decode(&b)) {
            Ok(clip) => drop(tx.send(Line { slot, clip, at, name, turn })),
            Err(e) => warn!("{}: {e}", path.display()),
        });
        true
    }

    /// Lines that can be heard from now on. Whoever spoke before in the same place stops.
    pub fn lines(&mut self) -> Vec<Line> {
        let mut all: Vec<Line> = self.rx.lock().unwrap().try_iter().collect();
        all.retain(|l| l.turn == self.turn[l.slot as usize]);
        for l in &all {
            self.busy[l.slot as usize] = self.now + l.clip.len() as f32 / crate::mixer::RATE as f32;
        }
        all
    }

    pub fn anybody(&self) -> bool {
        self.busy.iter().any(|b| *b > self.now)
    }

    fn rested(&self, when: When) -> bool {
        self.last.get(&when).is_none_or(|t| self.now - t >= gap(when))
    }

    fn tell(&mut self, when: When) {
        let urgent = matches!(when, When::Start | When::SuperReady | When::SuperEnemy | When::Strike | When::Victory | When::Defeat);
        if !self.rested(when) || self.news.iter().any(|n| n.when == when) {
            return;
        }
        self.last.insert(when, self.now);
        let news = News { when, urgent, until: self.now + if urgent { 15.0 } else { 5.0 } };
        if urgent { self.news.push_front(news) } else { self.news.push_back(news) }
    }

    /// Something a unit says by itself, if nobody else is speaking and it is not too much.
    fn chat(&mut self, who: &str, when: When, at: Vec3, chance: f32, ears: &Ears) {
        let quiet = self.busy.iter().all(|b| *b < self.now - 0.6);
        let near = when == When::Ready || ears.hear(at, REACH).0 > 0.06;
        if quiet && near && self.rested(when) && random::<f32>() < chance {
            self.say(Slot::Units, who, when, (when != When::Ready).then_some(at));
        }
    }

    /// An answer to the player, at once.
    fn answer(&mut self, who: &str, when: When) {
        if self.now - self.answered < 0.7 {
            return;
        }
        // There may be nothing special to say.
        let instead: &[When] = match when {
            When::Attack => &[When::Attack, When::Work, When::Go],
            When::Work | When::Land => &[when, When::Go],
            _ => &[when, When::Select],
        };
        if instead.iter().any(|w| self.say(Slot::Units, who, *w, None)) {
            self.answered = self.now;
        }
    }

    fn forget(&mut self) {
        self.units.clear();
        self.shots.clear();
        self.news.clear();
        self.last.clear();
        self.busy = [self.now; 2];
        self.turn = self.turn.map(|t| t + 1);
        (self.began, self.over, self.was_paused, self.low, self.due) = (None, false, false, [false; 2], None);
    }
}

/// How far units are heard, in metres.
pub const REACH: f32 = 55.0;

pub fn plugin(app: &mut App) {
    app.insert_resource(Speech::new());
}

pub fn follow(
    real: Res<Time<Real>>,
    game: Option<Res<Game>>,
    world: Res<World3d>,
    rig: Res<CameraRig>,
    clicked: Query<&Unit, Changed<Selected>>,
    mut gone: MessageReader<WorldGone>,
    mut speech: ResMut<Speech>,
) {
    let s = &mut *speech;
    s.now = real.elapsed_secs();
    let now = s.now;
    let (heard, order, refused) = (std::mem::take(&mut s.heard), s.order.take(), std::mem::take(&mut s.refused));
    let Some(game) = game.filter(|g| gone.read().count() == 0 && *world == World3d::There && g.lobby.is_none() && !g.is_show()) else {
        if s.began.is_some() {
            s.forget();
        }
        return;
    };
    let (view, tech, ears) = (&game.view, &game.tech, Ears::new(&rig));
    let watching = game.watching();
    let side = |who: u8| view.players.get(who as usize).map_or(Faction::NeoAlliance, |p| p.faction);
    let mine = |who: u8| watching || who == game.you;

    if s.began.is_none() {
        s.began = Some(now);
        s.over = view.outcome.is_some();
        // Whoever comes back later has heard it.
        if view.time < 10.0 {
            s.tell(When::Start);
        }
        remember(s, &view.units, tech, &side, &mine);
        return;
    }

    // Answers first.
    if order.is_some() && matches!(order, Some(Command::Deploy { .. })) {
        s.unfolding = now;
    }
    if let Some((when, ids)) = order.as_ref().and_then(reply) {
        let able: Vec<&UnitView> = if ids.is_empty() {
            view.units.iter().filter(|u| u.owner == game.you && tech.unit(&u.def).is_some_and(|d| d.builds)).collect()
        } else {
            view.units.iter().filter(|u| ids.contains(&u.id)).collect()
        };
        // An MCV may be gone already.
        let gone = || ids.iter().find_map(|id| s.units.get(id)).map(|w| w.who.clone());
        let who = if able.is_empty() { gone() } else { Some(able[random_range(0..able.len())]).and_then(|u| s.part(&u.def, side(u.owner))) };
        if let Some(who) = who {
            s.answer(&who, when);
        }
    } else if now - s.began.unwrap() > 1.0 {
        let picked: Vec<&Unit> = clicked.iter().filter(|u| mine(u.v.owner)).collect();
        if !picked.is_empty() {
            let v = &picked[random_range(0..picked.len())].v;
            let flees = v.own.as_ref().is_some_and(|o| o.fleeing);
            let when = if flees { When::Flee } else { When::Select };
            if let Some(who) = s.part(&v.def, side(v.owner)) {
                s.answer(&who, when);
            }
        }
    }

    let buildings = |name: &str| tech.buildings.iter().any(|b| b.name == name);
    let mut told = vec![];
    if refused {
        told.push(When::Cannot);
    }
    for e in heard {
        match e {
            Event::Notice { kind, text } => {
                if let (Notice::Ready, Some(name)) = (kind, texts::heard(&text, "news.ready", "name")) {
                    s.due = Some((name.to_owned(), now));
                }
                // The commissar has something to say about that.
                if kind == Notice::Info
                    && says(&text, "news.shot_who_fled_others")
                    && let Some(u) = view.units.iter().find(|u| mine(u.owner) && tech.unit(&u.def).is_some_and(|d| d.purges > 0))
                    && let Some(who) = s.part(&u.def, side(u.owner))
                {
                    s.chat(&who, When::Work, spot(u), 1.0, &ears);
                }
                if kind == Notice::Built {
                    // It could, after all.
                    s.unfolding = -9.0;
                }
                let when = announce(kind, &text, buildings);
                // Those who watch are told of everything, but none of it is theirs.
                told.extend(when.filter(|w| !watching || matches!(w, When::Storm | When::StormOver | When::SuperEnemy)));
            }
            Event::Strike { owner, round, .. } if watching || owner != game.you => told.push(if round == Round::Emp { When::Emp } else { When::Strike }),
            Event::Shot { by: Some(by), target, round, .. } => {
                match target {
                    Target::Unit(id) => drop(s.shots.insert((false, id), (by, now))),
                    Target::Building(id) => drop(s.shots.insert((true, id), (by, now))),
                    Target::Ground(_) => {}
                }
                if round == Round::Charge
                    && let Some((who, at)) = s.units.get(&by).map(|w| (w.who.clone(), w.at))
                {
                    s.chat(&who, When::Work, at, 0.8, &ears);
                }
            }
            Event::Destroyed { id, building, .. } => {
                let by = s.shots.remove(&(building, id)).filter(|b| now - b.1 < 6.0);
                if let Some(w) = s.units.remove(&id) {
                    s.chat(&w.who, When::Lost, w.at, 0.7, &ears);
                } else if let Some((who, at)) = by.and_then(|b| s.units.get(&b.0)).map(|w| (w.who.clone(), w.at)) {
                    s.chat(&who, When::Kill, at, 0.4, &ears);
                }
            }
            _ => {}
        }
    }
    // It may only be that the ground isn't flat.
    if told.contains(&When::Cannot) && now - s.unfolding < 2.0 {
        told.retain(|w| *w != When::Cannot);
        s.unfolding = -9.0;
        s.answered = -9.0;
        if let Some(who) = s.part("mcv", game.faction()) {
            s.answer(&who, When::Trouble);
        }
    }
    let low = [!watching && view.economy.flow < 0.99, !watching && view.economy.stock.steel < 1.0];
    if low[0] && !s.low[0] {
        told.push(When::NoWater);
    }
    let paused = view.speed <= 0.0;
    if paused && !s.was_paused && view.outcome.is_none() {
        told.push(When::Paused);
    }
    s.was_paused = paused;
    let of_team = |team: u8| view.players.iter().find(|p| p.team == team).map(|p| p.faction).unwrap_or_default();
    let mut speaks = game.faction();
    if let Some(end) = view.outcome.filter(|_| !s.over) {
        s.over = true;
        s.news.clear();
        match end {
            Outcome::Won => told = vec![When::Victory],
            Outcome::Lost => told = vec![When::Defeat],
            Outcome::WonBy(team) => {
                speaks = of_team(team);
                told = vec![When::Victory];
            }
            Outcome::Draw => {}
        }
    }
    let ended = view.outcome.is_some();
    if let (true, Some(Outcome::WonBy(team))) = (ended, view.outcome) {
        speaks = of_team(team);
    }
    told.into_iter().for_each(|w| s.tell(w));
    s.news.retain(|n| n.until > now);
    if s.busy[Slot::Announcer as usize] < now - if s.news.front().is_some_and(|n| n.urgent) { 0.0 } else { 0.5 }
        && let Some(news) = s.news.pop_front()
        && let Some(who) = s.part("announcer", speaks)
    {
        s.say(Slot::Announcer, &who, news.when, None);
    }

    // And whatever befalls the units.
    for u in view.units.iter().filter(|u| mine(u.owner) && !ended) {
        let (Some(who), Some(def)) = (s.part(&u.def, side(u.owner)), tech.unit(&u.def)) else { continue };
        let own = u.own.as_ref();
        let Some(w) = s.units.get(&u.id) else {
            if s.due.take_if(|d| d.0 == def.name && now - d.1 < 2.0).is_some() {
                s.chat(&who, When::Ready, spot(u), 1.0, &ears);
            }
            continue;
        };
        let at = spot(u);
        let ammo = own.and_then(|o| o.ammo);
        let spent = ammo < w.ammo;
        let empty = spent && ammo == Some(0);
        let aboard = own.map_or(0, |o| o.cargo.len());
        let builds = def.builds || def.mends.as_ref().is_some_and(|m| m.steel > 0.0);
        let mut says = vec![];
        if own.is_some_and(|o| o.fleeing) && !w.flees {
            says.push((When::Flee, 1.0));
        }
        if empty || low[1] && !s.low[1] && builds {
            says.push((When::Trouble, 0.8));
        } else if def.lays.is_some() && spent {
            says.push((When::Work, 0.7));
        }
        if u.health < w.health - 0.02 * u.whole {
            says.push((When::Hurt, 0.25));
        }
        if aboard > w.aboard {
            says.push((When::Board, 0.6));
        }
        if u.mending.is_some() && !w.mends {
            says.push((When::Work, 0.5));
        }
        if u.stunned && !w.stunned {
            says.push((When::Trouble, 0.5));
        }
        if u.level > w.level {
            says.push((When::Promoted, 0.8));
        }
        if whole(u) && !w.whole {
            says.push((When::Healed, 0.5));
        }
        if u.pinned && !w.pinned && ammo.is_none() && !builds {
            says.push((When::Trouble, 0.4));
        }
        if u.aim.is_some() && !w.aims {
            says.push((if def.suppresses > 0 { When::Work } else { When::Attack }, 0.2));
        }
        for (when, chance) in says {
            s.chat(&who, when, at, chance, &ears);
        }
    }
    s.low = low;
    s.shots.retain(|_, b| now - b.1 < 6.0);
    remember(s, &view.units, tech, &side, &mine);
}

fn whole(u: &UnitView) -> bool {
    u.health >= u.whole * 0.999
}

fn spot(u: &UnitView) -> Vec3 {
    Vec2::from(u.at).extend(0.0).xzy()
}

fn remember(s: &mut Speech, units: &[UnitView], tech: &TechTree, side: &impl Fn(u8) -> Faction, mine: &impl Fn(u8) -> bool) {
    let mut now = HashMap::new();
    for u in units.iter().filter(|u| mine(u.owner) && u.kind != Kind::Mine && tech.unit(&u.def).is_some()) {
        let Some(who) = s.part(&u.def, side(u.owner)) else { continue };
        let own = u.own.as_ref();
        now.insert(
            u.id,
            Was {
                who,
                health: u.health,
                ammo: own.and_then(|o| o.ammo),
                aims: u.aim.is_some(),
                mends: u.mending.is_some(),
                pinned: u.pinned,
                stunned: u.stunned,
                whole: whole(u),
                level: u.level,
                flees: own.is_some_and(|o| o.fleeing),
                aboard: own.map_or(0, |o| o.cargo.len()),
                at: spot(u),
            },
        );
    }
    s.units = now;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_has_something_to_say() {
        let (tech, parts) = (TechTree::embedded(), script());
        for u in tech.units.iter().filter(|u| u.kind != Kind::Mine && u.id != "hornet") {
            let part = parts.get(&u.id).unwrap_or_else(|| panic!("{} never says anything", u.id));
            let suicide = u.weapon.as_ref().is_some_and(|w| w.suicide);
            for (when, least) in [(When::Ready, 4), (When::Select, 8), (When::Go, 8), (When::Hurt, 4), (When::Lost, 3), (When::Healed, 2), (When::Promoted, 2)] {
                assert!(part.lines(when).len() >= least, "{} has too few lines for {when:?}", u.id);
            }
            assert_eq!(u.weapon.is_some(), !part.lines(When::Kill).is_empty(), "{} and killing", u.id);
            assert!(u.weapon.is_none() || !part.lines(When::Attack).is_empty(), "{} attacks in silence", u.id);
            assert!(suicide || !part.lines(When::Trouble).is_empty(), "{} is never in trouble", u.id);
            assert!(u.carries == 0 || !part.lines(When::Board).is_empty() && !part.lines(When::Work).is_empty(), "{} has passengers", u.id);
            assert!(u.flies.is_none() || !part.lines(When::Land).is_empty(), "{} lands", u.id);
            let federation = part.voice.starts_with("veteran");
            assert!(federation || part.voice.starts_with("sergeant"), "{} speaks like {}", u.id, part.voice);
        }
        for name in ["announcer", "federation/announcer"] {
            let part = &parts[name];
            // A message and its sound are enough when ore runs out.
            for when in When::ALL[When::Start as usize..].iter().filter(|w| !matches!(w, When::OreLow | When::NoOre)) {
                assert!(!part.lines(*when).is_empty(), "{name} has no lines for {when:?}");
            }
        }
        for name in parts.keys() {
            let id = name.strip_prefix("federation/").unwrap_or(name);
            assert!(id == "announcer" || tech.unit(id).is_some(), "who is {name}?");
        }
    }

    #[test]
    fn every_line_is_spoken_and_short() {
        let mut files = HashMap::new();
        for (who, part) in &script() {
            for when in When::ALL {
                for text in part.lines(*when) {
                    assert!(text.split(' ').count() <= 7, "{who} talks too much: {text}");
                    let path = file(&part.voice, &slug(*when, text));
                    if let Some(other) = files.insert(path.clone(), text.clone()) {
                        assert_eq!(&other, text, "both are in {}", path.display());
                        continue;
                    }
                    let clip = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| decode(&b)).unwrap_or_else(|e| panic!("{}: {e}; run make_voices.py", path.display()));
                    let long = clip.len() as f32 / crate::mixer::RATE as f32;
                    assert!((0.3..5.0).contains(&long), "{who} takes {long} s to say {text}");
                    assert!(clip.iter().any(|x| x.unsigned_abs() > 4000), "{who} only whispers {text}");
                }
            }
        }
        for dir in std::fs::read_dir(assets_dir().join("voices")).unwrap() {
            for f in std::fs::read_dir(dir.unwrap().path()).unwrap().map(|f| f.unwrap().path()) {
                assert!(files.contains_key(&f), "nobody says {}", f.display());
            }
        }
    }

    #[test]
    fn messages_are_announced() {
        let is = |n: &str| n == "Barracks";
        for (kind, text, when) in [
            (Notice::Attack, "Barracks under attack at 3,4", Some(When::Attacked)),
            (Notice::Attack, "Marine under attack at 3,4", None),
            (Notice::Lost, "Barracks destroyed", Some(When::LostBuilding)),
            (Notice::Lost, "Helix destroyed, with 2 on board", Some(When::LostUnit)),
            (Notice::Ready, "Nuclear Silo is charged and ready to fire", Some(When::SuperReady)),
            (Notice::Ready, "Marine ready", None),
            (Notice::Spotted, "Enemy Marine spotted at 1,2", Some(When::Spotted)),
            (Notice::Spotted, "Bravo has a Nuclear Silo at 1,2", Some(When::SuperEnemy)),
            (Notice::Built, "Barracks is out of relay range and offline. Bridge the gap with a Relay Post.", Some(When::Offline)),
            (Notice::Info, "Ore Mine at 3,4 is running out of ore", Some(When::OreLow)),
            (Notice::Info, "Ore Mine at 3,4 has no ore left: build another one elsewhere", Some(When::NoOre)),
            (Notice::Info, "Mine defused", None),
            (Notice::Match, "Bravo is out of the match", Some(When::PlayerGone)),
            (Notice::Match, "The match begins", None),
        ] {
            assert_eq!(announce(kind, text, is), when, "{text}");
        }
        // The rules still say these, where they are looked for.
        let rules = [include_str!("../crates/sim/src/rules.rs"), include_str!("../crates/sim/src/rules/posts.rs"), include_str!("../crates/sim/src/rules/strike.rs")].concat();
        let own = include_str!("voices.rs");
        let keys: Vec<&str> = own.split("is(\"").skip(1).chain(own.split("building(\"").skip(1)).filter_map(|k| k.split('"').next()).filter(|k| k.starts_with("news.")).collect();
        assert!(keys.len() > 12, "{keys:?}");
        for key in keys.into_iter().chain(["news.ready", "news.shot_who_fled_others"]) {
            assert!(rules.contains(&format!("\"{key}\"")), "nobody says {key}");
        }
    }

    #[test]
    fn only_the_last_answer_is_heard() {
        let mut s = Speech::new();
        s.now = 10.0;
        s.answer("marine", When::Select);
        s.now = 11.0;
        s.answer("marine", When::Go);
        s.now = 11.2;
        // Too soon after that.
        s.answer("marine", When::Attack);
        let mut got = vec![];
        for _ in 0..200 {
            got.extend(s.lines());
            std::thread::sleep(std::time::Duration::from_millis(5));
            if !got.is_empty() {
                break;
            }
        }
        assert_eq!(got.len(), 1);
        assert!(got[0].name.starts_with("marine go-"), "{}", got[0].name);
        assert!(s.anybody() && s.busy[0] > 11.4);
        assert_eq!(s.part("engineer", Faction::StarFederation).unwrap(), "federation/engineer");
        assert_eq!(s.part("tank", Faction::StarFederation).unwrap(), "tank");
    }
}
