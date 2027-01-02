//! A match as it is played: every unit and building, what they do from moment
//! to moment, the players' orders, and what each player gets to see of it.

use crate::{say, texts::text};
use crate::Id;
use crate::economy::{Economy, Plant, Stock};
use crate::faction::Faction;
use crate::hex::{HEX_WIDTH, Hex};
use crate::landmark::{Landmark, Mode};
use crate::map::{Biome, GameMap, Terrain};
use crate::pathfind::find_path;
use crate::proto::Command;
use crate::relay::{self, Link, Node};
use crate::sites::{rollout_spot, Scene, can_afford, check_site, facing, ore_near};
use crate::tech::{BuildingDef, Class, Defuses, Flies, Footprint, Gear, Round, Site, Supply, TechTree, UnitDef, WeaponDef};
use crate::units::{Empty, Kind, Stance, Vitals, reach};
use crate::view::*;
use crate::weather::Sky;
use glam::{Vec2, Vec3, Vec3Swizzles};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha12Rng;
use drive::Driving;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

mod drive;
mod posts;
mod scrap;
mod strike;
mod veterans;

/// Longest step the rules are worked out in.
pub const STEP: f32 = 0.05;
/// A site starts out with this much of its health and gains the rest as it goes up.
const FRAME: f32 = 0.1;
/// Seconds between looking what every player can see.
const LOOK: f32 = 0.2;
/// Seconds after which something seen, or a shortage, is news again.
const FORGET: f32 = 20.0;
/// Seconds between being told that there is no room for more steel.
const FULL: f32 = 60.0;
/// Seconds between warnings about being under attack.
const ALARM: f32 = 8.0;
/// Seconds for which a unit that finds no way to an attacker stops trying.
const WARY: f32 = 4.0;
/// Most seconds a unit flees for.
const FLIGHT: f32 = 15.0;
/// New matches start in the morning.
pub const MORNING: f32 = 0.1;
/// Most things waiting in one queue.
const QUEUE: usize = 20;

pub struct Unit {
    pub id: Id,
    pub owner: u8,
    /// Its owner's.
    team: u8,
    pub def: String,
    pub kind: Kind,
    pub speed: f32,
    /// Can take off and land. `kind` says which it is now.
    flies: Option<Flies>,
    /// Comes down as soon as there is somewhere to stand.
    landing: bool,
    pub at: Vec2,
    /// The hex it counts as standing on.
    pub hex: Hex,
    /// Radians; 0 looks along -z.
    pub heading: f32,
    pub path: VecDeque<Hex>,
    pub goal: Option<Hex>,
    pub vitals: Vitals,
    attack: Option<Attack>,
    pub stance: Stance,
    /// On its way because the player said so: fighting must not keep it.
    marching: bool,
    /// Where it was going before it stopped to fight.
    resume: Option<Hex>,
    /// Running from the enemy, until this time at the latest.
    fleeing: Option<f32>,
    /// Until when it keeps its nerve, having lost it before.
    nerve: f32,
    /// Until when it does not go after anyone, having found no way.
    wary: f32,
    /// Its place on the hex, or in a nest.
    seat: u32,
    /// On its way to a free place to fight from.
    shifting: bool,
    cooldown: f32,
    /// Its turret, relative to the heading.
    turret: f32,
    aim: Option<Vec2>,
    velocity: Vec2,
    /// How it drives, if it does.
    gear: Option<Gear>,
    driving: Driving,
    /// Where it stood before a vehicle came along.
    post: Option<Vec2>,
    pub job: Option<Id>,
    /// What it is repairing or healing.
    mending: Option<Target>,
    working: bool,
    charging: bool,
    loading: bool,
    /// It has a weapon. Those who lay mines have ammo without one.
    armed: bool,
    /// The second gun, if somebody else is at it.
    gunner: Option<Gun>,
    /// Shots so far, for weapons that fire in salvos.
    fired: u32,
    /// Until when everybody hears it, although it is under water.
    loud: f32,
    /// What it was after when a wall came in the way, which it takes down first.
    beyond: Option<Attack>,
    /// Infantry on board. They are nowhere else meanwhile.
    pub cargo: Vec<Unit>,
    /// The ship it wants to board.
    boarding: Option<Id>,
    /// Puts everybody ashore once it has arrived.
    unloading: bool,
    /// Seconds until the next one goes ashore, or since work on the next drone began.
    work: f32,
    /// The ship that sent it out, and that it goes back to.
    home: Option<Id>,
    /// Can't stop in the air.
    plane: bool,
    /// Half the gap it keeps from others in the air, if not the usual.
    bulk: f32,
    /// Where a plane is to drop its bombs, and whether it is doing so.
    run: Option<Vec2>,
    dropping: bool,
    /// Flying on after a run, to come round again from far enough.
    away: bool,
    /// What a plane circles round while it has nothing to do.
    hold: Option<Vec2>,
    /// Where it is to lay mines, one after the other.
    laying: VecDeque<Hex>,
    /// The wreck it takes apart, or is on its way to.
    scrap: Option<Id>,
    /// Told to stop: it looks for no other wreck until it gets another order.
    resting: bool,
    /// Seconds for which an EMP has stopped it.
    stun: f32,
    /// What it has destroyed, and how good that has made it, 0 to 3.
    pub kills: u32,
    pub level: u8,
    /// When it was hit last.
    hit: f32,
}

#[derive(Clone, Copy)]
struct Attack {
    target: Target,
    /// Where the target was when the way there was worked out.
    planned: Option<Hex>,
    /// Its own idea, not the player's order.
    auto: bool,
    /// Where the target was seen last.
    last: Option<Hex>,
}

/// The gun of a building that has one.
#[derive(Clone, Copy, Default)]
struct Gun {
    target: Option<Target>,
    aim: Option<Vec2>,
    /// Which way it points, in the world.
    heading: f32,
    cooldown: f32,
    /// Seconds until it looks for a better target.
    scan: f32,
    fired: u32,
    /// What the player wants it to fire at, whenever it can.
    order: Option<Target>,
}

pub struct Building {
    pub id: Id,
    pub owner: u8,
    /// Its owner's.
    team: u8,
    pub def: String,
    pub at: Hex,
    pub tiles: Vec<Hex>,
    /// Tiles under or next to it that still have ore.
    pub ore_tiles: u32,
    /// Its owner knows that it runs out.
    low: bool,
    pub ground: f32,
    pub node: Node,
    pub health: f32,
    /// Finished and linked to a hub; see relay.rs.
    pub online: bool,
    /// Shut down by its owner: it uses nothing and does nothing, but still
    /// passes the link on and counts for what needs it.
    pub off: bool,
    link: Option<Vec3>,
    pub site: Option<SiteView>,
    /// When it was placed; drones take the oldest site first.
    placed: f32,
    pub queue: VecDeque<String>,
    pub progress: f32,
    /// Where it sends what it makes.
    rally: Option<Hex>,
    gun: Option<Gun>,
    /// Where its sound waves go right now.
    wave: Option<Vec2>,
    /// How many infantry it has room for.
    shelters: u32,
    /// Only its owner's units get through.
    wall: bool,
    /// It has a relay post, and needs a link.
    linked: bool,
    /// Seconds that a super weapon has charged.
    pub charge: f32,
    /// Seconds for which an EMP has stopped it.
    stun: f32,
}

impl Building {
    /// It does nothing, as its owner or an EMP has stopped it.
    fn idle(&self) -> bool {
        self.off || self.stun > 0.0
    }

    fn stunned(&self) -> bool {
        self.stun > 0.0
    }
}

/// A unit that was killed or fled lately, for the morale of the others.
struct Loss {
    owner: u8,
    at: Hex,
    when: f32,
}

struct Shot {
    left: f32,
    owner: u8,
    /// Who fired, and from where.
    by: Target,
    from: Hex,
    target: Target,
    damage: f32,
    round: Round,
    /// Where it comes down, and the weapon if it hurts whatever is near there.
    spot: Vec2,
    splash: Option<Box<WeaponDef>>,
}

/// Ground that burns.
struct Fire {
    owner: u8,
    by: Target,
    at: Vec2,
    until: f32,
    arms: Box<WeaponDef>,
}

pub struct Player {
    pub name: String,
    pub faction: Faction,
    /// Index into `lobby::COLOURS`.
    pub colour: u8,
    /// The tree, with what this player has researched.
    pub tech: TechTree,
    pub economy: Economy,
    pub connected: bool,
    /// Not a person. Only for show.
    pub ai: bool,
    /// Those with the same one are allies: they see what each other sees.
    pub team: u8,
    pub out: bool,
    /// What it had has been doomed.
    ended: bool,
    sight: Sight,
    /// The same as if nobody were jamming, and what is hidden that way.
    open: Sight,
    jammed: Vec<Hex>,
    /// Enemies under water that something of the player's notices.
    heard: HashSet<Id>,
    /// Enemy buildings as last seen.
    known: BTreeMap<Id, BuildingView>,
    /// How much ore is left where some is gone, in percent, as last seen.
    ore: BTreeMap<Hex, u8>,
    /// Flattened forest that it has seen.
    felled: BTreeSet<Hex>,
    /// Houses that have come down.
    ruined: BTreeSet<Hex>,
    /// Enemy units in sight at the last look.
    /// Enemy units seen lately, and when last.
    watched: HashMap<Id, f32>,
    /// When there was last too little energy.
    short: f32,
    /// When there was last no room for steel.
    full: f32,
    events: Vec<Event>,
    alarm: f32,
    /// The hub has an alarm of its own, which nothing else holds up.
    hub_alarm: f32,
}

impl Player {
    fn info(&self) -> PlayerInfo {
        PlayerInfo { name: self.name.clone(), faction: self.faction, colour: self.colour, team: self.team, connected: self.connected, ai: self.ai, out: self.out }
    }

    fn tell(&mut self, kind: Notice, text: impl Into<String>) {
        self.events.push(Event::Notice { kind, text: text.into() });
    }
}

pub struct Match {
    pub map: GameMap,
    pub players: Vec<Player>,
    pub units: BTreeMap<Id, Unit>,
    pub buildings: BTreeMap<Id, Building>,
    /// Which building covers each tile.
    pub occupied: HashMap<Hex, Id>,
    pub time: f32,
    pub day: f32,
    pub days: u32,
    pub sky: Sky,
    /// How fast it is being played; only for showing.
    pub speed: f32,
    /// Set once it is decided: the team that won, or `None` for a draw.
    pub over: Option<Option<u8>>,
    /// Somebody is watching: keep a record for them of what happens.
    pub watched: bool,
    /// Everybody sees everything.
    revealed: bool,
    record: Vec<Event>,
    base: TechTree,
    shots: Vec<Shot>,
    fires: Vec<Fire>,
    pub wrecks: BTreeMap<Id, scrap::Wreck>,
    /// What each tile with ore held at first, and what is left of it.
    ore: BTreeMap<Hex, (f32, f32)>,
    /// Where tracked vehicles have flattened the forest. The map has plains there.
    felled: BTreeSet<Hex>,
    /// Houses that have come down.
    ruined: BTreeSet<Hex>,
    /// What others have taken so far.
    shelled: BTreeMap<Hex, f32>,
    strikes: Vec<strike::Strike>,
    /// What it takes to win, and how many victory points each team has.
    pub mode: Mode,
    points: [f32; crate::map::MOST_PLAYERS as usize],
    /// Objectives and tech buildings, and when they were last looked at.
    posts: Vec<posts::Post>,
    minded: f32,
    /// Where there is radiation, and seconds until the next dose of it.
    zones: Vec<strike::Zone>,
    dose: f32,
    /// Seconds until those who stand in a fire are hurt again.
    scorch: f32,
    /// Whoever jams, where, and how far.
    jams: Vec<(u8, Hex, i32)>,
    /// Whoever sends out sound waves that suppress, what that is, where, and how far.
    waves: Vec<(u8, Target, Hex, i32)>,
    losses: Vec<Loss>,
    /// What those who are out still have, and seconds until each of it blows up.
    doomed: Vec<(f32, Target)>,
    /// Decides which shots miss.
    luck: ChaCha12Rng,
    next: Id,
    /// The relay network has to be worked out again.
    rewire: bool,
    look: f32,
}

/// What an order led to.
#[derive(Debug, Default)]
pub struct Done {
    pub text: String,
    /// The building it started.
    pub id: Option<Id>,
}

impl Done {
    /// Some of the units did not listen.
    fn but(mut self, fled: usize) -> Done {
        if fled > 0 {
            self.text += &say!("answers.but_fleeing", fled = fled);
        }
        self
    }
}

impl From<String> for Done {
    fn from(text: String) -> Self {
        Done { text, id: None }
    }
}

/// The heading that looks along `to`.
pub fn yaw(to: Vec2) -> f32 {
    (-to.x).atan2(-to.y)
}

fn wrap(a: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (a + PI).rem_euclid(TAU) - PI
}

/// Turn some of the way from one heading to another.
pub fn turn(from: f32, to: f32, part: f32) -> f32 {
    wrap(from + wrap(to - from) * part.min(1.0))
}

/// Which idle drone goes to which waiting site: oldest site first, nearest
/// drone first.
fn assign<S: Copy, D: Copy>(sites: &[(S, Vec2)], idle: &[(D, Vec2)]) -> Vec<(D, S)> {
    let mut free = idle.to_vec();
    let mut jobs = vec![];
    for (site, at) in sites {
        let nearest = (0..free.len()).min_by(|a, b| free[*a].1.distance(*at).total_cmp(&free[*b].1.distance(*at)));
        let Some(i) = nearest else { break };
        jobs.push((free.swap_remove(i).0, *site));
    }
    jobs
}

/// How far from the middle of a site a drone circles.
pub fn orbit(footprint: Footprint) -> f32 {
    match footprint {
        Footprint::Small => 1.15,
        Footprint::Large => 2.95,
    }
}

/// Half the gap a flyer keeps from others.
fn room(u: &Unit) -> f32 {
    if u.bulk > 0.0 {
        u.bulk
    } else if u.flies.is_some() || u.home.is_some() {
        0.36
    } else if !u.armed {
        0.48
    } else {
        0.95
    }
}

/// How far a unit that has to touch its target looks for one, in hexes.
const SCENT: f32 = 6.0;
/// How long it takes to fix a charge to something, in seconds.
const PLANTING: f32 = 1.2;
/// For how long those keep their nerve who have seen a commissar shoot, in seconds.
const CALM: f32 = 15.0;
/// Enough to finish off anything.
const ALL: f32 = 1e9;
/// How far those who have planted a charge run from it.
const CLEAR: i32 = 4;
/// For how long everybody hears a submarine that has fired, in seconds.
const LOUD: f32 = 4.0;
/// From so many hexes away a flying bomb goes down on its target.
const DIVE: f32 = 2.5;
/// Seconds between one going ashore and the next.
const GANGWAY: f32 = 0.35;
/// How far a drone is from its ship when it lands on it.
const DECK: f32 = 0.9;
/// Seconds that bombs fall for.
const FALL: f32 = 0.8;
/// Seconds between one time that a fire hurts and the next.
const SCORCH: f32 = 0.5;
/// How fast planes turn, in radians per second, and how much of their speed they
/// keep while they have nothing to do.
const BANK: f32 = 1.9;
const LOITER: f32 = 0.4;
/// How far from its middle they circle over a place.
const ROUND: f32 = 2.9;
/// A unit in the air with less energy than this comes down.
const DRY: f32 = 1.0;
/// How long it takes to lay a mine, and until that can go off.
const DIG: f32 = 1.2;
const LIVE: f32 = 1.5;
/// What is left of the health of those who get out of a wrecked vehicle.
const WRECKED: f32 = 0.5;

impl Match {
    /// Everybody starts with an MCV at the given place. A match with one player
    /// goes on for as long as they like.
    pub fn new(map: GameMap, tech: TechTree, players: Vec<(String, Faction, Hex)>) -> Match {
        let mut m = Match {
            losses: vec![],
            doomed: vec![],
            luck: ChaCha12Rng::seed_from_u64(map.seed),
            sky: Sky::new(map.seed, &tech.storm),
            ore: map.deposits(&tech.ore).into_iter().map(|(h, all)| (h, (all, all))).collect(),
            felled: BTreeSet::new(),
            ruined: BTreeSet::new(),
            shelled: BTreeMap::new(),
            map,
            players: vec![],
            units: BTreeMap::new(),
            buildings: BTreeMap::new(),
            occupied: HashMap::new(),
            time: 0.0,
            day: MORNING,
            days: 1,
            speed: 1.0,
            over: None,
            watched: false,
            revealed: false,
            record: vec![],
            base: tech,
            shots: vec![],
            fires: vec![],
            wrecks: BTreeMap::new(),
            strikes: vec![],
            mode: Mode::Conquest,
            points: Default::default(),
            posts: vec![],
            minded: 0.0,
            zones: vec![],
            dose: 0.0,
            scorch: 0.0,
            jams: vec![],
            waves: vec![],
            next: 1,
            rewire: false,
            look: 0.0,
        };
        for (name, faction, start) in players {
            m.seat(name, faction, start);
        }
        for (what, at) in m.map.landmarks.clone() {
            m.add_post(what, at);
        }
        m.look_around();
        m
    }

    fn seat(&mut self, name: String, faction: Faction, start: Hex) {
        let who = self.players.len() as u8;
        let tech = self.base.clone().side(faction);
        // What the first hub will have room for.
        let room = tech.buildings.iter().find(|b| b.hub).map_or(tech.start, |b| b.storage);
        self.players.push(Player {
            name,
            faction,
            colour: who,
            economy: Economy { stock: tech.start, room, power: 1.0, flow: 1.0, ..Default::default() },
            tech,
            connected: true,
            ai: false,
            team: who,
            out: false,
            ended: false,
            sight: Sight::default(),
            open: Sight::default(),
            jammed: vec![],
            heard: HashSet::new(),
            known: BTreeMap::new(),
            ore: BTreeMap::new(),
            felled: BTreeSet::new(),
            ruined: BTreeSet::new(),
            watched: HashMap::new(),
            short: f32::MIN,
            full: f32::MIN,
            events: vec![],
            alarm: 0.0,
            hub_alarm: 0.0,
        });
        self.spawn_unit(who, "mcv", start);
    }

    /// Who is on which team. Everybody is on their own without this.
    pub fn team_up(&mut self, teams: &[u8]) {
        for (p, t) in self.players.iter_mut().zip(teams) {
            p.team = *t;
        }
        for u in self.units.values_mut() {
            u.team = self.players[u.owner as usize].team;
        }
        for b in self.buildings.values_mut() {
            b.team = self.players[b.owner as usize].team;
        }
        self.look_around();
    }

    /// Nobody wins, as it can't go on.
    pub fn call_off(&mut self) {
        if self.over.is_none() {
            self.over = Some(None);
            self.tell_all(Notice::Match, text("answers.match_was_called_off").into());
        }
    }

    fn allied(&self, a: u8, b: u8) -> bool {
        self.players[a as usize].team == self.players[b as usize].team
    }

    /// Somebody to shoot at, for this player.
    fn hostile(&self, who: u8, other: u8) -> bool {
        !self.allied(who, other) && !self.players[other as usize].out
    }

    /// Lift the fog of war.
    pub fn reveal(&mut self) {
        self.revealed = true;
        self.look_around();
    }

    fn name(&mut self) -> Id {
        self.next += 1;
        self.next - 1
    }

    pub fn spawn_unit(&mut self, owner: u8, def: &str, at: Hex) -> Id {
        let id = self.name();
        let d = self.players[owner as usize].tech.unit(def).expect("unit def");
        let unit = Unit {
            id,
            owner,
            team: self.players[owner as usize].team,
            def: d.id.clone(),
            kind: d.kind,
            speed: d.speed,
            flies: d.flies,
            landing: false,
            at: at.to_plane(),
            hex: at,
            heading: 2.6,
            path: VecDeque::new(),
            goal: None,
            vitals: Vitals::full(d),
            attack: None,
            stance: Stance::default(),
            marching: false,
            resume: None,
            fleeing: None,
            nerve: 0.0,
            wary: 0.0,
            seat: 0,
            shifting: false,
            cooldown: 0.0,
            turret: 0.0,
            aim: None,
            velocity: Vec2::ZERO,
            gear: d.gear.map(|g| if g.tracked == Some(self.players[owner as usize].faction) { Gear { on: crate::tech::On::Tracks, ..g } } else { g }),
            driving: Driving::default(),
            post: None,
            job: None,
            mending: None,
            working: false,
            charging: false,
            loading: false,
            fired: 0,
            loud: 0.0,
            beyond: None,
            cargo: vec![],
            boarding: None,
            unloading: false,
            work: 0.0,
            home: None,
            plane: d.plane,
            bulk: d.bulk,
            run: None,
            dropping: false,
            away: false,
            hold: None,
            laying: VecDeque::new(),
            scrap: None,
            resting: false,
            stun: 0.0,
            kills: 0,
            level: 0,
            hit: f32::MIN,
            armed: d.weapon.is_some(),
            gunner: d.gunner.then(Gun::default),
        };
        self.units.insert(id, unit);
        id
    }

    fn spawn_building(&mut self, owner: u8, def: &BuildingDef, centre: Hex, tiles: Vec<Hex>, unaided: bool) -> Id {
        let id = self.name();
        let ground = self.map.on_ground(centre).y;
        self.map.flatten_for(def, centre, ground);
        let turn = facing(&self.map, def, centre);
        for t in &tiles {
            self.occupied.insert(*t, id);
        }
        self.units.retain(|_, u| u.kind != Kind::Mine || !tiles.contains(&u.hex));
        let building = Building {
            id,
            owner,
            team: self.players[owner as usize].team,
            def: def.id.clone(),
            at: centre,
            tiles,
            ore_tiles: ore_near(&self.map, centre),
            low: false,
            ground,
            node: relay::node(&self.map, def, centre, turn),
            health: def.health * FRAME,
            online: false,
            off: false,
            link: None,
            site: Some(SiteView { progress: 0.0, total: def.build_time, unaided, builders: 0 }),
            placed: self.time,
            queue: VecDeque::new(),
            progress: 0.0,
            rally: None,
            gun: def.weapon.is_some().then(Gun::default),
            wave: None,
            shelters: def.shelters,
            wall: def.wall,
            linked: def.linked,
            charge: 0.0,
            stun: 0.0,
        };
        self.buildings.insert(id, building);
        id
    }

    /// Have a building put itself up, for free: to try things out with.
    pub fn put_up(&mut self, owner: u8, def: &str, at: Hex) -> Option<Id> {
        let def = self.base.building(def)?.clone();
        let tiles = check_site(&self.map, &self.occupied, &def, at).ok()?;
        Some(self.spawn_building(owner, &def, at, tiles, true))
    }

    /// Leave only so much of the ore on a tile, from 0 to 1: to try things out with.
    pub fn deplete(&mut self, at: Hex, part: f32) {
        if let Some((all, left)) = self.ore.get_mut(&at) {
            *left = left.min(*all * part);
        }
    }

    fn scene(&self, who: u8) -> Scene<'_> {
        let p = &self.players[who as usize];
        Scene {
            map: &self.map,
            tech: &p.tech,
            stock: p.economy.stock,
            owned: &p.economy.owned,
            drones: self.units.values().filter(|u| u.owner == who && p.tech.unit(&u.def).is_some_and(|d| d.builds)).count(),
            hatching: self.buildings.values().filter(|b| b.owner == who).flat_map(|b| &b.queue).filter(|q| p.tech.unit(q).is_some_and(|d| d.builds)).count(),
            hubs: self.buildings.values().filter(|b| b.owner == who && b.node.hub && b.site.is_none()).count(),
            backlog: self.buildings.values().filter(|b| b.owner == who && !b.wall && b.site.is_some_and(|s| !s.unaided)).count(),
            occupied: &self.occupied,
            gates: self.buildings.values().filter(|b| b.owner == who && b.wall).map(|b| b.at).collect(),
            standing: self.units.values().filter(|u| u.kind != Kind::Flying && u.kind != Kind::Mine).map(|u| u.hex).collect(),
            posts: self.buildings.values().filter(|b| b.owner == who && b.online && b.linked).map(|b| b.node).collect(),
            movers: self.units.values().filter(|u| u.owner == who && u.kind != Kind::Flying).map(|u| (u.hex, u.kind)).collect(),
            makers: self.buildings.values().filter(|b| b.owner == who).filter_map(|b| Some((b.at, p.tech.building(&b.def)?))).collect(),
        }
    }

    // --- orders ---------------------------------------------------------------

    /// Carry out a player's order, or say why not.
    pub fn order(&mut self, who: u8, command: &Command) -> Result<Done, String> {
        if self.over.is_some() {
            return Err(text("answers.match_over").into());
        }
        if self.players[who as usize].out {
            return Err(text("answers.are_out_match").into());
        }
        let own = |units: &[Id]| -> Result<Vec<Id>, String> {
            let mut mine: Vec<Id> = units.iter().copied().filter(|u| self.units.get(u).is_some_and(|u| u.owner == who && u.home.is_none() && u.kind != Kind::Mine)).collect();
            mine.sort_unstable();
            mine.dedup();
            if mine.is_empty() { Err(text("answers.have_no_such_units").into()) } else { Ok(mine) }
        };
        match command {
            Command::Move { units, to } => {
                let (units, fled) = self.steady(own(units)?)?;
                self.order_move(who, &units, *to).map(|d| d.but(fled))
            }
            Command::Reverse { units, to } => {
                let (units, fled) = self.steady(own(units)?)?;
                if !units.iter().any(|u| self.units[u].reverses()) {
                    return Err(text("answers.nothing_selected_can_reverse").into());
                }
                let done = self.order_move(who, &units, *to)?;
                for id in &units {
                    self.units.get_mut(id).unwrap().go_astern();
                }
                Ok(done.but(fled))
            }
            Command::Attack { units, target } if units.iter().any(|b| self.has_gun(who, *b)) => {
                let guns: Vec<Id> = units.iter().copied().filter(|b| self.has_gun(who, *b)).collect();
                let units = own(units).unwrap_or_default();
                let aimed = self.order_guns(who, &guns, *target);
                let sent = if units.is_empty() { None } else { Some(self.steady(units).and_then(|(units, _)| self.order_attack(who, &units, *target))) };
                match sent {
                    Some(Ok(done)) => Ok(done),
                    _ => aimed,
                }
            }
            Command::Attack { units, target } => {
                let (units, fled) = self.steady(own(units)?)?;
                self.order_attack(who, &units, *target).map(|d| d.but(fled))
            }
            Command::Stop { units } => {
                let guns: Vec<Id> = units.iter().copied().filter(|b| self.has_gun(who, *b)).collect();
                for id in &guns {
                    self.buildings.get_mut(id).unwrap().gun.as_mut().unwrap().order = None;
                }
                let units = match own(units) {
                    Err(_) if !guns.is_empty() => return Ok(text("answers.firing_at_will").to_string().into()),
                    units => units?,
                };
                let (units, fled) = self.steady(units)?;
                for id in units {
                    let u = self.units.get_mut(&id).unwrap();
                    u.halt();
                    (u.attack, u.job, u.resume, u.beyond) = (None, None, None, None);
                    (u.boarding, u.unloading) = (None, false);
                    (u.scrap, u.resting) = (None, true);
                    u.laying.clear();
                }
                Ok(Done::from(text("answers.stopping").to_string()).but(fled))
            }
            Command::Fly { units, on } => {
                let (units, fled) = self.steady(own(units)?)?;
                self.order_fly(&units, *on).map(|d| d.but(fled))
            }
            Command::Board { units, ship } => {
                let (units, fled) = self.steady(own(units)?)?;
                self.order_board(who, &units, *ship).map(|d| d.but(fled))
            }
            Command::Unload { units, to } => {
                let units = own(units)?;
                self.order_unload(who, &units, *to)
            }
            Command::Lay { units, to } => {
                let (units, fled) = self.steady(own(units)?)?;
                self.order_lay(who, &units, *to).map(|d| d.but(fled))
            }
            Command::Stance { units, stance } => {
                let units = own(units)?;
                self.order_stance(&units, *stance)
            }
            Command::Build { building, at, drones } => {
                let scene = self.scene(who);
                let tiles = scene.placement_from_menu(building, *at)?;
                let linked = scene.tech.building(building).is_some_and(|d| scene.works_at(d, *at));
                let shut_in = scene.tech.building(building).and_then(|d| scene.shuts_in(d, *at).or_else(|| scene.blocks_way(d, *at)));
                let p = &mut self.players[who as usize];
                let def = p.tech.building(building).unwrap().clone();
                p.economy.stock = p.economy.stock.minus(def.cost);
                let id = self.spawn_building(who, &def, *at, tiles, false);
                let mut free = false;
                for u in self.units.values_mut().filter(|u| u.owner == who && u.job.is_none()) {
                    if self.players[who as usize].tech.unit(&u.def).is_some_and(|d| d.builds) {
                        free = true;
                        if drones.contains(&u.id) && u.path.is_empty() {
                            u.job = Some(id);
                        }
                    }
                }
                let done = if free {
                    say!("answers.drone_its_way_build", def = def.name)
                } else {
                    say!("answers.placed_will_be_built", def = def.name)
                };
                let done = if linked { done } else { done + text("answers.no_relay_post_range") };
                let text = if let Some(what) = shut_in { say!("answers.careful", done = done, what = what) } else { done };
                Ok(Done { text, id: Some(id) })
            }
            Command::Make { at, item } => self.order_make(who, *at, item),
            Command::Cancel { at } => {
                let b = self.buildings.get_mut(at).filter(|b| b.owner == who).ok_or(text("answers.have_no_such_building"))?;
                if let Some(site) = b.site {
                    return self.abandon(who, *at, site);
                }
                if b.ore_tiles == 0 && self.base.building(&b.def).is_some_and(|d| d.site == Site::Ore) {
                    return Ok(self.take_down(*at).into());
                }
                let id = b.queue.pop_back().ok_or(text("answers.nothing_cancel"))?;
                if b.queue.is_empty() {
                    b.progress = 0.0;
                }
                let p = &mut self.players[who as usize];
                let (name, cost) = p.tech.item(&id).map_or((id.clone(), Stock::default()), |i| (i.0.to_string(), i.1));
                p.economy.stock = p.economy.stock.plus(cost);
                Ok(say!("answers.cancelled", name = name).into())
            }
            Command::Power { at, on } => {
                let b = self.buildings.get_mut(at).filter(|b| b.owner == who).ok_or(text("answers.have_no_such_building"))?;
                let def = self.players[who as usize].tech.building(&b.def).unwrap();
                if b.site.is_some() {
                    return Err(say!("answers.not_finished_yet", def = def.name));
                }
                if !def.can_shut_down() {
                    return Err(say!("answers.cant_be_shut_down", def = def.name));
                }
                b.off = !on;
                Ok(format!("{} {}", def.name, if *on { text("answers.started_up") } else { text("answers.shut_down") }).into())
            }
            Command::Salvage { units, wreck } => {
                let units = own(units)?;
                self.order_salvage(who, &units, *wreck)
            }
            Command::Strike { at, to } if self.posts.iter().any(|p| p.id == *at) => self.order_bomber(who, *at, *to),
            Command::Strike { at, to } => self.order_strike(who, *at, *to),
            Command::Rally { at, to } => self.order_rally(who, *at, *to),
            Command::Deploy { unit } => self.order_deploy(who, *unit),
            Command::Surrender => {
                self.give_up(who);
                Ok(text("answers.you_surrendered").to_string().into())
            }
        }
    }

    /// Give up a building that isn't finished. What went into it is lost.
    fn abandon(&mut self, who: u8, at: Id, site: SiteView) -> Result<Done, String> {
        let p = &mut self.players[who as usize];
        let def = p.tech.building(&self.buildings[&at].def).unwrap();
        if site.unaided {
            return Err(say!("answers.puts_itself_up_cant", def = def.name));
        }
        let back = def.cost.times((1.0 - site.progress / site.total).clamp(0.0, 1.0));
        let text = say!("answers.site_cancelled", def = def.name);
        p.economy.stock = p.economy.stock.plus(back);
        self.take_down(at);
        Ok(text.into())
    }

    /// Remove a building without a trace, and say so.
    fn take_down(&mut self, at: Id) -> String {
        let b = self.buildings.remove(&at).unwrap();
        for h in b.tiles {
            self.occupied.remove(&h);
        }
        self.rewire = true;
        say!("answers.taken_down", name = self.base.building(&b.def).map_or(b.def.as_str(), |d| &d.name))
    }

    fn order_rally(&mut self, who: u8, at: Id, to: Option<Hex>) -> Result<Done, String> {
        let b = self.buildings.get_mut(&at).filter(|b| b.owner == who).ok_or(text("answers.have_no_such_building"))?;
        let tech = &self.players[who as usize].tech;
        let def = tech.building(&b.def).unwrap();
        if !tech.sends_out(def) {
            return Err(say!("answers.makes_nothing_goes_rally", def = def.name));
        }
        if let Some(to) = to {
            if !self.map.contains(to) {
                return Err(text("building.outside_map").into());
            }
            let stands = |k: Kind| k == Kind::Flying || to.spiral(2).iter().any(|h| self.map.get(*h).is_some_and(|t| k.cost(t.terrain).is_some()));
            if !def.produces.iter().filter_map(|u| tech.unit(u)).any(|u| stands(u.kind)) {
                return Err(say!("answers.nothing_from_could_get", def = crate::tech::a(&def.name)));
            }
        }
        b.rally = to;
        Ok(match to {
            Some(to) => say!("answers.new_units_go", q = to.q, r = to.r),
            None => text("answers.new_units_wait_outside").to_string(),
        }
        .into())
    }

    /// The player is out, and the match is over if only one is left.
    pub fn give_up(&mut self, who: u8) {
        self.players[who as usize].out = true;
        let name = self.players[who as usize].name.clone();
        self.tell_all(Notice::Match, say!("news.has_surrendered", name = name));
        self.settle();
    }

    pub fn tell_all(&mut self, kind: Notice, text: String) {
        for p in &mut self.players {
            p.tell(kind, text.clone());
        }
        self.note(Event::Notice { kind, text });
    }

    fn note(&mut self, e: Event) {
        if self.watched {
            self.record.push(e);
        }
    }

    /// Those that still take orders, and how many don't.
    fn steady(&self, ids: Vec<Id>) -> Result<(Vec<Id>, usize), String> {
        let all = ids.len();
        let ids: Vec<Id> = ids.into_iter().filter(|id| self.units[id].fleeing.is_none()).collect();
        if ids.is_empty() && all > 0 {
            return Err(text("news.they_have_lost_their").into());
        }
        let fled = all - ids.len();
        Ok((ids, fled))
    }

    /// Tiles that such a unit of this player can't enter.
    fn blocked(&self, who: u8, kind: Kind) -> HashSet<Hex> {
        let mut out: HashSet<Hex> = self.occupied.keys().filter(|h| bars(&self.occupied, &self.buildings, **h, who, self.players[who as usize].team, kind)).copied().collect();
        if kind.on_foot() {
            // A house is taken only once those inside are gone; as far as anybody can see.
            let sight = &self.players[who as usize].sight;
            out.extend(self.held().into_iter().filter(|(h, o)| !self.allied(*o, who) && sight.sees(*h)).map(|(h, _)| h));
        }
        if kind != Kind::Flying {
            out.extend(self.mines_known(who));
        }
        out
    }

    /// Where a player knows of enemy mines.
    fn mines_known(&self, who: u8) -> impl Iterator<Item = Hex> {
        let heard = &self.players[who as usize].heard;
        self.units.values().filter(move |u| u.kind == Kind::Mine && !self.allied(u.owner, who) && heard.contains(&u.id)).map(|u| u.hex)
    }

    /// How much less damage it takes where it is: among trees, in a nest or in a house.
    fn cover(&self, u: &Unit) -> f32 {
        if !u.kind.hides() {
            return 0.0;
        }
        let nest = |b: &Building| b.owner == u.owner && b.shelters > 0 && b.site.is_none();
        match self.map.get(u.hex).map(|t| t.terrain) {
            Some(Terrain::House | Terrain::Ruin) => self.base.urban,
            Some(Terrain::Forest) => self.base.cover,
            _ if self.occupied.get(&u.hex).and_then(|b| self.buildings.get(b)).is_some_and(nest) => self.base.cover,
            _ => 0.0,
        }
    }

    fn in_cover(&self, u: &Unit) -> bool {
        self.cover(u) > 0.0
    }

    /// Houses with somebody in them, and whose they are.
    fn held(&self) -> HashMap<Hex, u8> {
        let inside = self.units.values().filter(|u| u.kind.hides() && self.map.get(u.hex).is_some_and(|t| t.terrain == Terrain::House));
        inside.map(|u| (u.hex, u.owner)).collect()
    }

    /// How many such units of a player can stand here. Flying ones keep clear of
    /// each other by themselves.
    fn limit(&self, who: u8, kind: Kind, h: Hex) -> u32 {
        // Walls are for passing through.
        if self.occupied.get(&h).and_then(|b| self.buildings.get(b)).is_some_and(|b| b.wall) {
            return 0;
        }
        let nest = self.occupied.get(&h).and_then(|b| self.buildings.get(b)).filter(|b| b.owner == who && b.site.is_none());
        match kind {
            Kind::Infantry | Kind::Swimmer | Kind::Diver => nest.map_or(self.base.crowd, |b| b.shelters),
            // They take up the room of more than one.
            Kind::Heavy => 2,
            _ => 1,
        }
    }

    /// The place this unit would get on a hex; `None` if others have taken them
    /// all, or are on their way to do so.
    fn free_seat(&self, id: Id, h: Hex) -> Option<u32> {
        let me = &self.units[&id];
        let there = |u: &&Unit| u.team == me.team && alike(u.kind, me.kind) && u.id != id && u.stop() == h;
        let taken: Vec<u32> = self.units.values().filter(there).map(|u| u.seat).collect();
        let limit = self.limit(me.owner, me.kind, h);
        if taken.len() as u32 >= limit { None } else { (0..limit).find(|s| !taken.contains(s)) }
    }

    /// The nearest hex with room for this unit, the way there and its place on
    /// it. With a target it has to be in range of that.
    fn free_spot(&self, id: Id, target: Option<(Vec2, f32)>) -> Option<(Vec<Hex>, u32)> {
        let u = &self.units[&id];
        let blocked = self.blocked(u.owner, u.kind);
        let stands = |h: &Hex| self.map.get(*h).is_some_and(|t| u.kind.cost(t.terrain).is_some()) && !blocked.contains(h);
        let near = |h: &Hex| target.is_none_or(|(p, range)| in_reach(*h, p, range));
        let open = u.hex.spiral(8).into_iter().filter(|h| stands(h) && near(h)).filter_map(|h| Some((h, self.free_seat(id, h)?)));
        // The nearest may be behind a wall or up a cliff; don't look forever.
        open.take(6).find_map(|(h, seat)| {
            let way = find_path(&self.map, u.kind, &blocked, u.hex, h)?;
            (way.last().is_none_or(|end| *end == h) && way.len() as i32 <= u.hex.distance(h) + 6).then_some((way, seat))
        })
    }

    /// A unit in range of its target stops at the next hex, if there is room.
    /// Otherwise it goes on to where there is.
    fn take_position(&mut self, id: Id, target: Vec2, range: f32) {
        let u = &self.units[&id];
        let Some(&next) = u.path.front().filter(|_| !u.marching && !u.shifting) else { return };
        if u.kind == Kind::Flying {
            self.units.get_mut(&id).unwrap().halt();
            return;
        }
        if u.path.len() > 1 && !in_reach(next, target, range) {
            return;
        }
        let free = self.free_seat(id, next);
        let other = if free.is_none() { self.free_spot(id, Some((target, range))) } else { None };
        let u = self.units.get_mut(&id).unwrap();
        if let Some((way, seat)) = other {
            u.go(way);
            (u.seat, u.shifting) = (seat, true);
        } else {
            u.path.truncate(1);
            u.goal = u.path.back().copied();
            u.seat = free.unwrap_or(u.seat);
        }
    }

    /// Units that have come to stand where there is no room for them move over.
    fn spread(&mut self) {
        let standing: Vec<Id> = self.units.values().filter(|u| u.kind != Kind::Flying && u.path.is_empty() && u.boarding.is_none()).map(|u| u.id).collect();
        for id in standing {
            let u = &self.units[&id];
            if self.free_seat(id, u.hex).is_some() {
                continue;
            }
            let arms = self.players[u.owner as usize].tech.unit(&u.def).and_then(|d| d.weapon.as_ref());
            let fights = u.aim.zip(arms.filter(|a| !a.by_hand()).map(|a| self.range(u, a)));
            let spot = self.free_spot(id, fights).or_else(|| fights.and_then(|_| self.free_spot(id, None)));
            if let Some((way, seat)) = spot {
                let u = self.units.get_mut(&id).unwrap();
                u.go(way);
                (u.seat, u.shifting) = (seat, true);
            }
        }
    }

    /// Send units towards `goal`, spreading them over nearby free tiles, a tile
    /// each if possible. Drones sent to a building site help to build it.
    /// Infantry fills nests and houses.
    fn order_move(&mut self, who: u8, ids: &[Id], goal: Hex) -> Result<Done, String> {
        let kinds: HashSet<Kind> = ids.iter().map(|id| self.units[id].kind).collect();
        let blocked: HashMap<Kind, HashSet<Hex>> = kinds.into_iter().map(|k| (k, self.blocked(who, k))).collect();
        let around: Vec<Hex> = goal.spiral(6);
        let limits: HashMap<(Hex, Kind), u32> =
            blocked.keys().flat_map(|k| around.iter().map(move |h| (*h, *k))).map(|(h, k)| ((h, k), self.limit(who, k, h))).collect();
        // Who stays where, apart from those who are being sent off.
        let mut taken: HashMap<Hex, Vec<(Kind, u32)>> = HashMap::new();
        for u in self.units.values().filter(|u| self.allied(u.owner, who) && u.kind != Kind::Flying && !ids.contains(&u.id)) {
            taken.entry(u.stop()).or_default().push((u.kind, u.seat));
        }
        let map = &self.map;
        let site = self.occupied.get(&goal).filter(|s| self.buildings.get(s).is_some_and(|b| b.owner == who && b.site.is_some())).copied();
        let house = |h: Hex| map.get(h).is_some_and(|t| t.terrain == Terrain::House);
        let (mut any, mut short) = (false, false);
        for (i, id) in ids.iter().enumerate() {
            let u = self.units.get_mut(id).unwrap();
            let foe = u.aim;
            (u.attack, u.resume, u.landing, u.beyond) = (None, None, false, None);
            (u.boarding, u.unloading) = (None, false);
            (u.scrap, u.resting) = (None, false);
            u.laying.clear();
            u.halt();
            let blocked = &blocked[&u.kind];
            if u.kind == Kind::Flying {
                any = true;
                let builds = self.players[who as usize].tech.unit(&u.def).is_some_and(|d| d.builds);
                if builds {
                    u.job = site;
                }
                if site.is_none() || !builds {
                    let spots = goal.spiral(3);
                    let to = spots.iter().filter(|h| map.contains(**h)).nth(i).copied().unwrap_or(goal);
                    if !map.contains(to) {
                        return Err(text("building.outside_map").into());
                    }
                    u.go([to]);
                    u.marching = true;
                }
                continue;
            }
            // The emptiest tile near there, but nests are for filling up. So are
            // houses, for those who are sent to one.
            let kind = u.kind;
            let room = |h: &Hex| {
                let there = taken.get(h).map_or(&[][..], |t| t);
                let same: Vec<u32> = there.iter().filter(|t| alike(t.0, kind)).map(|t| t.1).collect();
                let limit = limits[&(*h, kind)];
                let seat = (0..limit).find(|s| (same.len() as u32) < limit && !same.contains(s))?;
                Some((if self.occupied.contains_key(h) || house(goal) && house(*h) { 0 } else { there.len() }, *h, seat))
            };
            let stands = |h: &&Hex| map.get(**h).is_some_and(|t| kind.cost(t.terrain).is_some()) && !blocked.contains(h);
            let near = around.iter().filter(|h| h.distance(goal) <= 3).filter(stands).filter_map(room).min_by_key(|r| r.0);
            let spot = near.or_else(|| around.iter().filter(stands).filter_map(room).min_by_key(|r| r.0));
            let (target, seat) = spot.map_or((goal, 0), |r| (r.1, r.2));
            taken.entry(target).or_default().push((kind, seat));
            if let Some(steps) = find_path(map, u.kind, blocked, u.hex, target) {
                u.go(steps);
                u.choose_gear(foe);
                (u.marching, u.seat) = (!u.path.is_empty(), seat);
                short |= u.goal.is_some_and(|end| end != target);
                u.goal = u.goal.map(|_| target);
                any = true;
            }
        }
        match (any, short) {
            (true, false) => Ok(text("answers.moving_out").to_string().into()),
            (true, true) => Ok(text("answers.there_no_way_there").to_string().into()),
            _ => Err(text("answers.cant_get_there").into()),
        }
    }

    fn order_attack(&mut self, who: u8, ids: &[Id], target: Target) -> Result<Done, String> {
        if !self.in_view(who, target) {
            return Err(text("answers.cant_see_target").into());
        }
        if self.owner(target).is_some_and(|o| o != who && self.allied(o, who)) {
            return Err(text("answers.they_are_side").into());
        }
        // For those who lay mines, a place on the ground is for one of them; and those
        // who defuse them go there and do.
        let does = |id: &Id, what: fn(&UnitDef) -> bool| self.base.unit(&self.units[id].def).is_some_and(what);
        let special: Vec<Id> = match target {
            Target::Ground(_) => ids.iter().copied().filter(|id| does(id, |d| d.lays.is_some())).collect(),
            Target::Unit(t) if self.units[&t].kind == Kind::Mine => ids.iter().copied().filter(|id| does(id, |d| d.defuses.is_some())).collect(),
            _ => vec![],
        };
        if !special.is_empty() {
            let done = match target {
                Target::Ground(h) => self.order_lay(who, &special, Some(h)),
                Target::Unit(t) => self.order_move(who, &special, self.units[&t].hex).map(|_| text("answers.way_defuse").to_string().into()),
                Target::Building(_) => unreachable!(),
            };
            let rest: Vec<Id> = ids.iter().copied().filter(|id| !special.contains(id)).collect();
            return match self.order_attack(who, &rest, target) {
                Ok(d) if done.is_err() => Ok(d),
                _ => done,
            };
        }
        let (mut any, mut empty, mut ceased, mut unfit) = (false, 0, 0, 0);
        let class = self.class(target);
        let sunk = matches!(target, Target::Unit(id) if self.submerged(&self.units[&id]));
        let what = if sunk { text("answers.what_under_water") } else { class.map_or(text("words.that"), Class::plural) };
        for id in ids {
            if self.weapons(*id).next().is_some() && self.arms(*id, target).is_none() {
                unfit += 1;
                continue;
            }
            let u = self.units.get_mut(id).unwrap();
            if u.armed && u.stance == Stance::CeaseFire {
                ceased += 1;
            } else if u.armed && target != Target::Unit(*id) {
                u.attack = Some(Attack { target, planned: None, auto: false, last: None });
                (u.marching, u.resume, u.beyond, u.boarding, u.unloading) = (false, None, None, None, false);
                u.laying.clear();
                any = true;
                empty += u.vitals.ammo.is_some_and(|n| n == 0) as u32;
                u.landing = false;
            }
        }
        // Allowed, as it is the only way to clear something away, but not unnoticed.
        let own = if self.owner(target) == Some(who) { text("answers.own") } else { "" };
        let but = match (empty, ceased) {
            (0, 0) => String::new(),
            (n, 0) => say!("answers.but_out_ammo", n = n),
            (0, n) => say!("answers.but_told_cease_fire", n = n),
            (n, m) => say!("answers.but_out_ammo_told", n = n, m = m),
        };
        match (any, ceased) {
            (false, 0) if unfit > 0 => Err(say!("answers.they_have_nothing_can", what = what)),
            (false, 0) => Err(text("answers.nothing_selected_can_fire").into()),
            (false, _) => Err(text("answers.they_have_been_told").into()),
            _ => {
                let but = if unfit > 0 { say!("answers.but_cant_hit", but = but, unfit = unfit, what = what) } else { but };
                Ok(say!("answers.attacking", own = own, but = but).into())
            }
        }
    }

    /// Take off or land. Whoever is in the air counts as an aircraft.
    fn order_fly(&mut self, ids: &[Id], on: bool) -> Result<Done, String> {
        let (mut any, mut dry) = (false, false);
        for id in ids {
            let u = self.units.get_mut(id).unwrap();
            let Some(how) = u.flies else { continue };
            if !on {
                u.landing = u.kind == Kind::Flying;
                any = true;
            } else if u.kind == Kind::Flying {
                (u.landing, any) = (false, true);
            } else if u.vitals.energy < DRY * 5.0 {
                dry = true;
            } else {
                (u.kind, u.speed, u.velocity, u.landing) = (Kind::Flying, how.speed, Vec2::ZERO, false);
                // From up there the last bit is all that matters.
                if let Some(end) = u.goal {
                    u.path = [end].into();
                }
                any = true;
            }
        }
        match (any, dry) {
            (true, _) => Ok((if on { text("answers.taking_off") } else { text("answers.landing") }).to_string().into()),
            (_, true) => Err(text("answers.not_enough_energy_take").into()),
            _ => Err(text("answers.nothing_selected_can_take").into()),
        }
    }

    /// Those with jetpacks: staying up takes energy, and what goes up comes down.
    fn hover(&mut self, dt: f32) {
        let up: Vec<Id> = self.units.values().filter(|u| u.flies.is_some() && u.kind == Kind::Flying).map(|u| u.id).collect();
        for id in up {
            let u = self.units.get_mut(&id).unwrap();
            u.vitals.energy = (u.vitals.energy - u.flies.unwrap().energy * dt).max(0.0);
            if u.vitals.energy <= DRY && !u.landing {
                u.landing = true;
                u.halt();
                let name = self.base.unit(&u.def).map_or("", |d| &d.name);
                self.players[u.owner as usize].tell(Notice::Stuck, say!("news.low_energy_has_land", name = name));
            }
            if !u.landing || !u.path.is_empty() {
                continue;
            }
            let (owner, def, here) = (u.owner, u.def.clone(), u.hex);
            let d = self.players[owner as usize].tech.unit(&def).unwrap();
            let (kind, speed) = (d.kind, d.speed);
            let blocked = self.blocked(owner, kind);
            let seat = |h: Hex| {
                let clear = self.map.get(h).is_some_and(|t| kind.cost(t.terrain).is_some()) && !blocked.contains(&h);
                let taken: Vec<u32> = self.units.values().filter(|o| self.allied(o.owner, owner) && o.id != id && alike(o.kind, kind) && o.stop() == h).map(|o| o.seat).collect();
                let limit = self.limit(owner, kind, h);
                if clear && (taken.len() as u32) < limit { (0..limit).find(|s| !taken.contains(s)) } else { None }
            };
            let Some((to, place)) = here.spiral(24).into_iter().find_map(|h| Some((h, seat(h)?))) else { continue };
            let u = self.units.get_mut(&id).unwrap();
            if to == here {
                (u.kind, u.speed, u.landing, u.seat) = (kind, speed, false, place);
            }
            u.go([to]);
        }
    }

    fn has_gun(&self, who: u8, id: Id) -> bool {
        self.buildings.get(&id).is_some_and(|b| b.owner == who && b.gun.is_some())
    }

    /// Have turrets fire at something, for as long as they can.
    fn order_guns(&mut self, who: u8, ids: &[Id], target: Target) -> Result<Done, String> {
        if !self.in_view(who, target) {
            return Err(text("answers.cant_see_target").into());
        }
        if self.owner(target).is_some_and(|o| o != who && self.allied(o, who)) {
            return Err(text("answers.they_are_side").into());
        }
        let mut why = text("answers.it_is_not_finished").to_string();
        let mut any = false;
        for id in ids {
            let b = &self.buildings[id];
            let at = b.at.to_plane();
            let def = self.players[who as usize].tech.building(&b.def).unwrap();
            let arms = def.weapon.as_ref().unwrap();
            let Some(far) = self.point(target, at).map(|p| p.distance(at)) else { continue };
            if b.site.is_some() {
                continue;
            }
            why = if !self.can_hit(arms, target) {
                say!("answers.cant_hit", def = def.name)
            } else if far > in_hexes(arms.range) {
                say!("answers.out_range_reaches_hexes", def = def.name, range = arms.range)
            } else if far < arms.least * HEX_WIDTH {
                say!("answers.too_close_cant_hit", def = def.name, least = arms.least)
            } else {
                any = true;
                self.buildings.get_mut(id).unwrap().gun.as_mut().unwrap().order = Some(target);
                continue;
            };
        }
        if any { Ok(text("answers.firing_at").to_string().into()) } else { Err(why) }
    }

    /// Places taken on a ship.
    fn berths(u: &Unit) -> u32 {
        u.cargo.iter().filter_map(|c| c.kind.berths()).sum()
    }

    /// Can somebody get from one to the other, between a ship and the shore? An
    /// aircraft (`air`) comes down to them, on whatever level they are.
    fn gangway(&self, air: bool, a: Hex, b: Hex) -> bool {
        a.distance(b) <= 1 && (air || a == b || self.map.can_step(Kind::Swimmer, a, b))
    }

    /// Where a ship and someone ashore can meet, and the ways there: the nearest
    /// to where the ship is now, or else to them.
    fn meeting(&self, ship: Id, id: Id) -> Option<(Vec<Hex>, Vec<Hex>)> {
        let (s, u) = (&self.units[&ship], &self.units[&id]);
        if s.kind == Kind::Flying {
            // It picks them up where they are.
            return Some((if self.gangway(true, u.hex, s.hex) { vec![] } else { vec![u.hex] }, vec![]));
        }
        if s.kind == Kind::Vehicle {
            // As far as it can go towards them; they walk the rest.
            if self.gangway(false, u.hex, s.hex) {
                return Some((vec![], vec![]));
            }
            let mut way = find_path(&self.map, s.kind, &self.blocked(s.owner, s.kind), s.hex, u.hex).unwrap_or_default();
            if let Some(i) = way.iter().position(|h| self.gangway(false, u.hex, *h)) {
                way.truncate(i + 1);
            }
            return Some((way, vec![]));
        }
        let (sea, land) = (self.blocked(s.owner, s.kind), self.blocked(u.owner, u.kind));
        let walk = |to: Hex| find_path(&self.map, u.kind, &land, u.hex, to).unwrap_or_default();
        let sail = |to: Hex| find_path(&self.map, s.kind, &sea, s.hex, to).unwrap_or_default();
        let way = walk(s.hex);
        let shore = way.last().copied().unwrap_or(u.hex);
        if self.gangway(false, shore, s.hex) {
            return Some((vec![], way));
        }
        let course = sail(shore);
        if course.last().is_some_and(|w| self.gangway(false, shore, *w)) {
            return Some((course, way));
        }
        let mut coast: Vec<(Hex, Hex)> = vec![];
        for w in self.map.water_from(s.hex, 1500) {
            let ashore = |n: &Hex| self.map.get(*n).is_some_and(|t| !t.terrain.is_water() && u.kind.cost(t.terrain).is_some());
            coast.extend(w.neighbors().filter(|n| ashore(n) && !land.contains(n) && self.gangway(false, w, *n)).map(|n| (w, n)));
        }
        coast.sort_by_key(|(_, n)| n.distance(u.hex));
        coast.into_iter().take(24).find_map(|(w, n)| {
            let way = walk(n);
            let course = sail(w);
            (way.last().copied().unwrap_or(u.hex) == n && course.last().copied().unwrap_or(s.hex) == w).then_some((course, way))
        })
    }

    /// The shortest way for somebody to where they can step over to a ship at `end`: not
    /// just the nearest shore, as there may be a cliff between.
    fn way_aboard(&self, u: &Unit, air: bool, end: Hex) -> Option<Vec<Hex>> {
        if self.gangway(air, u.hex, end) {
            return Some(vec![]);
        }
        let land = self.blocked(u.owner, u.kind);
        let mut shores: Vec<Hex> = end.neighbors().chain([end]).filter(|n| self.map.get(*n).is_some_and(|t| u.kind.cost(t.terrain).is_some()) && self.gangway(air, *n, end)).collect();
        shores.sort_by_key(|n| n.distance(u.hex));
        let ways = shores.into_iter().filter_map(|n| find_path(&self.map, u.kind, &land, u.hex, n).filter(|w| w.last() == Some(&n)));
        ways.min_by_key(|w| w.len())
    }

    /// Infantry goes on board, and the ship comes to the shore for them.
    fn order_board(&mut self, who: u8, ids: &[Id], ship: Id) -> Result<Done, String> {
        let s = self.units.get(&ship).filter(|s| s.owner == who).ok_or(text("answers.have_nothing_like_board"))?;
        let def = self.players[who as usize].tech.unit(&s.def).unwrap();
        let (name, room) = (def.name.clone(), def.carries);
        if room == 0 {
            return Err(say!("answers.has_no_room_for", name = name));
        }
        let mut taken = Self::berths(s);
        taken += self.units.values().filter(|u| u.boarding == Some(ship) && !ids.contains(&u.id)).filter_map(|u| u.kind.berths()).sum::<u32>();
        let (mut going, mut left): (Vec<Id>, usize) = (vec![], 0);
        for id in ids.iter().filter(|id| **id != ship) {
            let Some(n) = self.units[id].kind.berths() else { continue };
            if taken + n > room {
                left += 1;
                continue;
            }
            taken += n;
            going.push(*id);
        }
        let Some(first) = going.first() else {
            return Err(if left > 0 { say!("answers.full", name = name) } else { text("answers.only_infantry_can_go").into() });
        };
        let (course, _) = self.meeting(ship, *first).ok_or(text("answers.there_no_shore_where"))?;
        let s = self.units.get_mut(&ship).unwrap();
        let air = s.kind == Kind::Flying;
        s.unloading = false;
        s.laying.clear();
        if !course.is_empty() {
            (s.attack, s.resume, s.beyond) = (None, None, None);
            s.go(course);
            s.marching = true;
        }
        let end = s.stop();
        for id in going {
            let u = &self.units[&id];
            let way = self.way_aboard(u, air, end).unwrap_or_default();
            let u = self.units.get_mut(&id).unwrap();
            u.halt();
            (u.attack, u.resume, u.beyond, u.unloading) = (None, None, None, false);
            u.go(way);
            u.marching = !u.path.is_empty();
            u.boarding = Some(ship);
        }
        let but = if left > 0 { say!("answers.but_there_no_room", left = left) } else { String::new() };
        Ok(say!("answers.going_board", but = but).into())
    }

    /// Whoever has come to their ship goes on board.
    fn embark(&mut self) {
        let waiting: Vec<(Id, Id)> = self.units.values().filter_map(|u| Some((u.id, u.boarding?))).collect();
        for (id, ship) in waiting {
            let u = &self.units[&id];
            let owner = u.owner;
            let Some(s) = self.units.get(&ship).filter(|s| s.owner == owner) else {
                self.units.get_mut(&id).unwrap().boarding = None;
                continue;
            };
            let tech = &self.players[owner as usize].tech;
            let room = tech.unit(&s.def).map_or(0, |d| d.carries);
            let name = tech.unit(&u.def).map_or(String::new(), |d| d.name.clone());
            let berths = u.kind.berths();
            let air = s.kind == Kind::Flying;
            if self.gangway(air, u.hex, s.hex) && (s.kind.is_ship() || s.path.is_empty()) {
                if berths.is_some_and(|n| Self::berths(s) + n <= room) {
                    let mut u = self.units.remove(&id).unwrap();
                    u.halt();
                    (u.boarding, u.attack, u.resume, u.beyond, u.aim) = (None, None, None, None, None);
                    self.units.get_mut(&ship).unwrap().cargo.push(u);
                    self.count_riders(ship);
                } else {
                    let u = self.units.get_mut(&id).unwrap();
                    u.halt();
                    u.boarding = None;
                    self.players[owner as usize].tell(Notice::Stuck, say!("answers.there_no_room_board", name = name));
                }
            } else if u.path.is_empty() && s.path.is_empty() {
                // It has gone somewhere else meanwhile.
                let way = self.way_aboard(u, air, s.hex);
                let u = self.units.get_mut(&id).unwrap();
                if let Some(way) = way {
                    u.go(way);
                    u.marching = true;
                } else {
                    u.boarding = None;
                    self.players[owner as usize].tell(Notice::Stuck, say!("answers.cant_get_board_from", name = name));
                }
            }
        }
    }

    /// Free land beside a ship here, or below an aircraft, for somebody to go ashore.
    fn ashore(&self, air: bool, from: Hex, who: u8, kind: Kind) -> Option<(Hex, u32)> {
        let blocked = self.blocked(who, kind);
        let stands = |h: &Hex| self.map.get(*h).is_some_and(|t| !t.terrain.is_water() && kind.cost(t.terrain).is_some()) && !blocked.contains(h);
        let seat = |h: Hex| {
            let limit = self.limit(who, kind, h);
            let taken: Vec<u32> = self.units.values().filter(|o| self.allied(o.owner, who) && alike(o.kind, kind) && o.stop() == h).map(|o| o.seat).collect();
            if (taken.len() as u32) < limit { (0..limit).find(|s| !taken.contains(s)) } else { None }
        };
        let first: Vec<Hex> = from.spiral(1).into_iter().filter(|h| stands(h) && self.gangway(air, from, *h)).collect();
        let behind: Vec<Hex> = first.iter().flat_map(|a| a.neighbors().filter(|h| stands(h) && self.map.can_step(kind, *a, *h)).collect::<Vec<_>>()).collect();
        first.iter().chain(&behind).find_map(|h| Some((*h, seat(*h)?)))
    }

    /// Ships go to the shore and put everybody on land.
    fn order_unload(&mut self, who: u8, ids: &[Id], to: Option<Hex>) -> Result<Done, String> {
        let laden: Vec<Id> = ids.iter().copied().filter(|id| !self.units[id].cargo.is_empty()).collect();
        if laden.is_empty() {
            return Err(text("answers.there_nobody_board").into());
        }
        let mut taken: HashSet<Hex> = HashSet::new();
        for id in &laden {
            let s = &self.units[id];
            let kind = s.cargo[0].kind;
            let air = s.kind == Kind::Flying;
            let fits = |w: &Hex| !taken.contains(w) && self.ashore(air, *w, who, kind).is_some();
            if air {
                let Some(spot) = to.unwrap_or(s.hex).spiral(24).into_iter().find(fits) else { return Err(text("answers.there_nowhere_land").into()) };
                taken.insert(spot);
                let s = self.units.get_mut(id).unwrap();
                (s.attack, s.resume, s.beyond) = (None, None, None);
                s.halt();
                if spot != s.hex {
                    s.go([spot]);
                }
                (s.marching, s.unloading) = (!s.path.is_empty(), true);
                continue;
            }
            if s.kind == Kind::Vehicle {
                let way = to.and_then(|to| find_path(&self.map, s.kind, &self.blocked(who, s.kind), s.hex, to)).unwrap_or_default();
                if self.ashore(false, way.last().copied().unwrap_or(s.hex), who, kind).is_none() {
                    return Err(text("answers.there_no_room_for").into());
                }
                let s = self.units.get_mut(id).unwrap();
                (s.attack, s.resume, s.beyond) = (None, None, None);
                s.halt();
                s.go(way);
                (s.marching, s.unloading) = (!s.path.is_empty(), true);
                continue;
            }
            let water = self.map.water_from(s.hex, 2500);
            let spot = match to {
                None => water.into_iter().find(fits),
                Some(to) => {
                    let mut water: Vec<Hex> = water.into_iter().filter(|w| w.neighbors().any(|n| self.map.get(n).is_some_and(|t| !t.terrain.is_water()))).collect();
                    water.sort_by_key(|w| w.distance(to));
                    water.into_iter().find(fits)
                }
            };
            let way = spot.and_then(|w| find_path(&self.map, s.kind, &self.blocked(who, s.kind), s.hex, w).filter(|p| p.last().copied().unwrap_or(s.hex) == w));
            let Some(way) = way else { return Err(text("answers.there_no_shore_land").into()) };
            taken.insert(way.last().copied().unwrap_or(s.hex));
            let s = self.units.get_mut(id).unwrap();
            (s.attack, s.resume, s.beyond) = (None, None, None);
            s.halt();
            s.go(way);
            (s.marching, s.unloading) = (!s.path.is_empty(), true);
        }
        let land = laden.iter().all(|id| self.units[id].kind == Kind::Vehicle);
        Ok((if land { text("answers.letting_them_out") } else { text("answers.putting_them_ashore") }).to_string().into())
    }

    /// One after the other they leave ships that have come to the shore.
    fn land_troops(&mut self, dt: f32) {
        let ships: Vec<Id> = self.units.values().filter(|u| u.unloading && u.path.is_empty()).map(|u| u.id).collect();
        for id in ships {
            let s = self.units.get_mut(&id).unwrap();
            s.work -= dt;
            if s.work > 0.0 {
                continue;
            }
            let (owner, at, hex, air) = (s.owner, s.at, s.hex, s.kind == Kind::Flying);
            let Some(kind) = s.cargo.first().map(|c| c.kind) else {
                s.unloading = false;
                continue;
            };
            let spot = self.ashore(air, hex, owner, kind);
            let s = self.units.get_mut(&id).unwrap();
            let Some((h, seat)) = spot else {
                s.unloading = false;
                self.players[owner as usize].tell(Notice::Stuck, text("news.there_no_room_ashore"));
                continue;
            };
            s.work = GANGWAY;
            let mut c = s.cargo.remove(0);
            (c.at, c.hex, c.seat, c.heading) = (at, h, seat, yaw(h.to_plane() - at));
            c.go([h]);
            self.units.insert(c.id, c);
            self.count_riders(id);
        }
    }

    /// Those on board of a ship with ports fire at what comes near, as long as
    /// the ship itself fights.
    fn fire_from_deck(&mut self, dt: f32) {
        let ports = |u: &Unit| self.players[u.owner as usize].tech.unit(&u.def).is_some_and(|d| d.ports);
        let ships: Vec<Id> = self.units.values().filter(|u| !u.cargo.is_empty() && ports(u)).map(|u| u.id).collect();
        for id in ships {
            let s = self.units.get_mut(&id).unwrap();
            s.cargo.iter_mut().for_each(|c| c.cooldown = (c.cooldown - dt).max(0.0));
            if s.stance == Stance::CeaseFire || s.stance != Stance::Attack && s.attack.is_none() {
                continue;
            }
            for i in 0..self.units[&id].cargo.len() {
                let s = &self.units[&id];
                let c = &s.cargo[i];
                if c.cooldown > 0.0 {
                    continue;
                }
                let (owner, at, told) = (s.owner, s.at, s.attack.map(|a| a.target));
                let stand = s.footing();
                let Some(def) = self.players[owner as usize].tech.unit(&c.def) else { continue };
                let arms: Vec<(&WeaponDef, f32)> = def.weapons().filter(|w| !w.by_hand() && w.least == 0.0 && c.vitals.can_fight(w)).map(|w| (w, self.range(s, w))).collect();
                let near = |t: &Target| arms.iter().any(|(w, range)| self.can_hit(w, *t) && self.within(owner, at, *t, *range, stand));
                let target = told.filter(near).or_else(|| if arms.is_empty() { None } else { self.best_target(owner, at, &arms, stand) });
                let shot = target.and_then(|t| {
                    let w = arms.iter().find(|(w, range)| self.can_hit(w, t) && self.within(owner, at, t, *range, stand))?;
                    Some((t, self.point(t, at)?, w.0.clone()))
                });
                // Along the rails, on both sides.
                let place = Vec2::new(if i.is_multiple_of(2) { -0.22 } else { 0.22 }, 0.1 + 0.25 * (i / 2) as f32);
                let from = at + Vec2::from_angle(-s.heading).rotate(place);
                let c = &mut self.units.get_mut(&id).unwrap().cargo[i];
                let Some((target, goal, arms)) = shot else {
                    c.cooldown = LOOK;
                    continue;
                };
                if c.vitals.spend_shot(&arms).is_ok() {
                    c.fired += 1;
                    c.cooldown = arms.pause(c.fired);
                    let man = c.id;
                    let arms = self.drilled(Target::Unit(man), &arms);
                    self.shoot(Target::Unit(id), owner, from, target, goal, &arms);
                    if let Some(s) = self.shots.last_mut() {
                        s.by = Target::Unit(man);
                    }
                }
            }
        }
    }

    /// A drone takes off from its ship.
    fn launch(&mut self, id: Id, target: Target) {
        let ship = &self.units[&id];
        let (owner, at, hex, heading) = (ship.owner, ship.at, ship.hex, ship.heading);
        let Some(kind) = self.players[owner as usize].tech.unit(&ship.def).and_then(|d| Some(d.launches.as_ref()?.unit.clone())) else { return };
        let drone = self.spawn_unit(owner, &kind, hex);
        let d = self.units.get_mut(&drone).unwrap();
        (d.at, d.heading, d.home, d.stance) = (at, heading, Some(id), Stance::Attack);
        d.attack = Some(Attack { target, planned: None, auto: false, last: None });
    }

    /// Ships build new drones for those that did not come back.
    fn launch_drones(&mut self, dt: f32) {
        let ships: Vec<Id> = self.units.values().filter(|u| u.armed && !u.stunned()).map(|u| u.id).collect();
        for id in ships {
            let s = &self.units[&id];
            let owner = s.owner as usize;
            let Some((l, most)) = self.players[owner].tech.unit(&s.def).and_then(|d| Some((d.launches.clone()?, d.ammo?))) else { continue };
            let out = self.units.values().filter(|u| u.home == Some(id)).count() as u32;
            let s = self.units.get_mut(&id).unwrap();
            let have = s.vitals.ammo.unwrap_or(0);
            if have + out >= most {
                s.work = 0.0;
                continue;
            }
            s.work = (s.work + dt).min(l.every);
            let e = &mut self.players[owner].economy;
            if s.work >= l.every && e.stock.covers(l.cost) {
                e.stock = e.stock.minus(l.cost);
                (s.work, s.vitals.ammo) = (0.0, Some(have + 1));
            }
        }
    }

    /// Drones with nothing left to do go back to their ship, and fall out of the
    /// sky without one.
    fn call_drones(&mut self) {
        let idle: Vec<(Id, Id)> = self.units.values().filter(|u| u.attack.is_none()).filter_map(|u| Some((u.id, u.home?))).collect();
        for (id, ship) in idle {
            let Some(s) = self.units.get(&ship) else {
                let u = &self.units[&id];
                self.hurt(&Shot { left: 0.0, owner: u.owner, by: Target::Unit(id), from: u.hex, target: Target::Unit(id), damage: ALL, round: Round::Shell, spot: u.at, splash: None });
                continue;
            };
            let (at, hex) = (s.at, s.hex);
            let u = self.units.get_mut(&id).unwrap();
            if u.at.distance(at) < DECK {
                self.units.remove(&id);
                let s = self.units.get_mut(&ship).unwrap();
                s.vitals.ammo = s.vitals.ammo.map(|n| n + 1);
            } else if u.goal != Some(hex) {
                u.go([hex]);
            }
        }
    }

    /// Infantry in a nest that has what it takes gets well again.
    fn nurse(&mut self, dt: f32) {
        for u in self.units.values_mut().filter(|u| u.kind.hides() && u.path.is_empty() && u.vitals.health > 0.0) {
            let tech = &self.players[u.owner as usize].tech;
            let nest = self.occupied.get(&u.hex).and_then(|b| self.buildings.get(b)).filter(|b| b.owner == u.owner && b.site.is_none());
            let heals = nest.and_then(|b| tech.building(&b.def)).map_or(0.0, |d| d.heals);
            if heals > 0.0 {
                let full = tech.unit(&u.def).map_or(0.0, |d| d.health);
                u.vitals.health = (u.vitals.health + heals * dt).min(full.max(u.vitals.health));
            }
        }
    }

    /// A mine for one of the units to lay there, or for each to lay where it is.
    fn order_lay(&mut self, who: u8, ids: &[Id], to: Option<Hex>) -> Result<Done, String> {
        let tech = &self.players[who as usize].tech;
        let able: Vec<Id> = ids.iter().copied().filter(|id| tech.unit(&self.units[id].def).is_some_and(|d| d.lays.is_some())).collect();
        if able.is_empty() {
            return Err(text("answers.nothing_selected_can_lay").into());
        }
        let left = |u: &Unit| u.vitals.ammo.unwrap_or(0) as usize > u.laying.len();
        let mut ready: Vec<Id> = able.into_iter().filter(|id| left(&self.units[id])).collect();
        if ready.is_empty() {
            return Err(text("answers.no_mines_left_there").into());
        }
        if let Some(to) = to {
            let end = |id: &Id| self.units[id].laying.back().copied().unwrap_or(self.units[id].hex);
            ready.sort_by_key(|id| (self.units[id].laying.len() as i32 * 2 + end(id).distance(to), *id));
            ready.truncate(1);
        }
        let mut placed = 0;
        let mut why = "";
        for id in ready {
            let at = to.unwrap_or(self.units[&id].hex);
            match self.can_mine(who, at) {
                Err(e) => why = e,
                Ok(()) => {
                    let u = self.units.get_mut(&id).unwrap();
                    if u.laying.is_empty() {
                        u.halt();
                        u.work = 0.0;
                    }
                    (u.attack, u.resume, u.beyond, u.boarding) = (None, None, None, None);
                    u.laying.push_back(at);
                    placed += 1;
                }
            }
        }
        if placed == 0 { Err(why.into()) } else { Ok(text("answers.laying_mines").to_string().into()) }
    }

    /// Is there room for another mine of this player's?
    fn can_mine(&self, who: u8, at: Hex) -> Result<(), &'static str> {
        if self.map.get(at).is_none_or(|t| Kind::Vehicle.cost(t.terrain).is_none()) {
            return Err(text("answers.no_mine_can_be"));
        }
        if self.occupied.contains_key(&at) {
            return Err(text("answers.there_building_way"));
        }
        let there = self.units.values().any(|u| u.owner == who && (u.kind == Kind::Mine && u.hex == at || u.laying.contains(&at)));
        if there { Err(text("answers.there_mine_already")) } else { Ok(()) }
    }

    /// Those with mines to lay go from place to place and do.
    fn lay_mines(&mut self, dt: f32) {
        let busy: Vec<Id> = self.units.values().filter(|u| !u.stunned() && !u.laying.is_empty() && u.path.is_empty() && u.fleeing.is_none()).map(|u| u.id).collect();
        for id in busy {
            let u = &self.units[&id];
            let (owner, kind, hex, at) = (u.owner, u.kind, u.hex, u.laying[0]);
            if hex != at {
                let way = find_path(&self.map, kind, &self.blocked(owner, kind), hex, at).filter(|w| w.last() == Some(&at));
                let u = self.units.get_mut(&id).unwrap();
                u.work = 0.0;
                if let Some(way) = way {
                    u.go(way);
                    u.marching = true;
                } else {
                    u.laying.pop_front();
                    self.players[owner as usize].tell(Notice::Stuck, say!("news.there_no_way_lay", q = at.q, r = at.r));
                }
                continue;
            }
            let u = self.units.get_mut(&id).unwrap();
            u.work += dt;
            if u.work < DIG {
                continue;
            }
            u.work = 0.0;
            u.laying.pop_front();
            let what = self.players[owner as usize].tech.unit(&u.def).and_then(|d| d.lays.clone());
            let Some(what) = what.filter(|_| self.can_mine(owner, at).is_ok()) else { continue };
            let u = self.units.get_mut(&id).unwrap();
            if let Some(n) = u.vitals.ammo.filter(|n| *n > 0) {
                u.vitals.ammo = Some(n - 1);
                let mine = self.spawn_unit(owner, &what, at);
                self.units.get_mut(&mine).unwrap().cooldown = LIVE;
            }
        }
    }

    /// Mines go off under the first enemy who comes along.
    fn trip_mines(&mut self, dt: f32) {
        let mines: Vec<Id> = self.units.values().filter(|u| u.kind == Kind::Mine).map(|u| u.id).collect();
        for id in mines {
            let Some(m) = self.units.get_mut(&id) else { continue };
            m.cooldown = (m.cooldown - dt).max(0.0);
            let (owner, hex, live) = (m.owner, m.hex, m.cooldown <= 0.0);
            let treads = |u: &&Unit| self.hostile(owner, u.owner) && u.hex == hex && !matches!(u.kind, Kind::Flying | Kind::Mine);
            let Some((victim, at)) = self.units.values().filter(|_| live).find(treads).map(|u| (u.id, u.at)) else { continue };
            let Some(arms) = self.base.unit(&self.units[&id].def).and_then(|d| d.blast.clone()) else { continue };
            self.burst(id, Target::Unit(victim), at, &arms);
        }
    }

    /// Those who can take mines away that are near, while they stand still.
    fn defuse(&mut self, dt: f32) {
        let able = self.units.values().filter(|u| !u.stunned()).filter_map(|u| Some((u.id, self.base.unit(&u.def)?.defuses?)));
        let able: Vec<(Id, Defuses)> = able.collect();
        for (id, how) in able {
            let u = &self.units[&id];
            let (owner, at, hex) = (u.owner, u.at, u.hex);
            let heard = &self.players[owner as usize].heard;
            let near = |m: &&Unit| m.kind == Kind::Mine && !self.allied(m.owner, owner) && heard.contains(&m.id) && m.hex.distance(hex) <= how.range;
            let next = self.units.values().filter(|_| u.path.is_empty()).filter(near).min_by_key(|m| (m.hex.distance(hex), m.id)).map(|m| (m.id, m.at));
            let u = self.units.get_mut(&id).unwrap();
            u.mending = next.map(|n| Target::Unit(n.0));
            let Some((mine, there)) = next else {
                u.work = 0.0;
                continue;
            };
            if there.distance(at) > 0.1 {
                u.face(yaw(there - at), dt, 5.0);
            }
            u.work += dt;
            if u.work >= how.seconds {
                (u.work, u.mending) = (0.0, None);
                self.units.remove(&mine);
                self.players[owner as usize].tell(Notice::Info, text("news.mine_defused"));
            }
        }
    }

    /// Suppressors turn to the nearest of those they work on, and pay for it.
    fn hum(&mut self, dt: f32) {
        let cost = self.base.suppression.energy;
        for (who, by, at, far) in self.waves.clone() {
            let felt = |u: &&Unit| self.hostile(who, u.owner) && wavers(u.kind) && u.hex.distance(at) <= far;
            let here = at.to_plane();
            let any = self.units.values().any(|u| felt(&u));
            let goal = self.units.values().filter(felt).filter(|u| self.spots(who, u)).min_by(|a, b| a.at.distance(here).total_cmp(&b.at.distance(here))).map(|u| u.at);
            match by {
                Target::Unit(id) => {
                    let Some(u) = self.units.get_mut(&id) else { continue };
                    u.aim = goal;
                    if any {
                        u.vitals.energy = (u.vitals.energy - cost * dt).max(0.0);
                    }
                }
                Target::Building(id) => {
                    if let Some(b) = self.buildings.get_mut(&id) {
                        b.wave = goal;
                    }
                }
                Target::Ground(_) => {}
            }
        }
    }

    /// Is it in the sound waves of an enemy's suppressor?
    fn suppressed(&self, u: &Unit) -> bool {
        wavers(u.kind) && self.waves.iter().any(|(o, _, at, far)| !self.allied(*o, u.owner) && at.distance(u.hex) <= *far)
    }

    fn order_stance(&mut self, ids: &[Id], stance: Stance) -> Result<Done, String> {
        let mut any = false;
        for id in ids {
            let u = self.units.get_mut(id).unwrap();
            if !u.armed {
                continue;
            }
            (any, u.stance) = (true, stance);
            let own_idea = u.attack.is_some_and(|a| a.auto);
            if stance == Stance::CeaseFire || stance == Stance::ReturnFire && own_idea {
                u.give_up();
            }
        }
        if any { Ok(say!("answers.stance", stance = stance.name()).into()) } else { Err(text("answers.nothing_selected_can_fire").into()) }
    }

    fn order_make(&mut self, who: u8, at: Id, item: &str) -> Result<Done, String> {
        let b = self.buildings.get(&at).filter(|b| b.owner == who).ok_or(text("answers.have_no_such_building"))?;
        let tech = &self.players[who as usize].tech;
        let (name, cost, _) = tech.item(item).ok_or(text("answers.unknown_unit_or_research"))?;
        let name = name.to_string();
        let def = tech.building(&b.def).unwrap();
        if let Some(r) = tech.research(item) {
            if !def.researches {
                return Err(say!("answers.cant_research", def = def.name));
            }
            let going = self.buildings.values().any(|b| b.owner == who && b.queue.iter().any(|q| q == item));
            if tech.done.contains(item) || going {
                return Err(say!("answers.already_researched_or_its", name = name));
            }
            let first = tech.research_first(r);
            if !first.is_empty() {
                return Err(say!("answers.requires", first = first.join(", ")));
            }
        } else {
            if !def.produces.iter().any(|u| u == item) {
                return Err(say!("answers.cant_make", def = def.name, name = name));
            }
            if let Some(r) = tech.locked_by(item) {
                return Err(say!("building.research_at_an_academy", r = r.name));
            }
        }
        if b.site.is_some() {
            return Err(say!("answers.not_finished_yet", def = def.name));
        }
        if b.queue.len() >= QUEUE {
            return Err(text("answers.queue_full").into());
        }
        if tech.unit(item).is_some_and(|d| d.builds) {
            self.scene(who).can_guide()?;
        }
        let p = &mut self.players[who as usize];
        can_afford(p.economy.stock, cost)?;
        p.economy.stock = p.economy.stock.minus(cost);
        let b = self.buildings.get_mut(&at).unwrap();
        b.queue.push_back(item.into());
        Ok(say!("answers.queued", name = name, off = if b.off { text("answers.but_building_shut_down") } else { "" }).into())
    }

    fn order_deploy(&mut self, who: u8, unit: Id) -> Result<Done, String> {
        let u = self.units.get(&unit).filter(|u| u.owner == who).ok_or(text("answers.no_such_unit"))?;
        let tech = &self.players[who as usize].tech;
        let into = tech.unit(&u.def).and_then(|d| tech.building(d.deploys_into.as_ref()?)).ok_or(text("answers.select_an_mcv_deploy"))?;
        if !u.path.is_empty() {
            return Err(text("answers.cant_deploy_while_moving").into());
        }
        if u.stunned() {
            return Err(say!("answers.an_emp_has_stopped", stun: ".0" = u.stun.ceil()));
        }
        let (at, def) = (u.hex, into.clone());
        // Its own tile is not in the way, unless someone else shares it.
        let shared = self.units.values().any(|o| o.id != unit && o.kind != Kind::Flying && o.hex == at);
        let ignore = (!shared).then_some(at);
        let tiles = self.scene(who).placement(&def, at, ignore).map_err(|e| say!("answers.cant_deploy_here", e = e))?;
        self.units.remove(&unit);
        let id = self.spawn_building(who, &def, at, tiles, true);
        Ok(Done { text: say!("answers.deploying", def = def.name), id: Some(id) })
    }

    // --- time -----------------------------------------------------------------

    /// Let `dt` seconds of play go by.
    pub fn advance(&mut self, dt: f32) {
        if self.over.is_some() {
            // What the losers have left still goes.
            return self.perish(dt);
        }
        if dt <= 0.0 {
            return;
        }
        let steps = (dt / STEP).ceil().max(1.0);
        for _ in 0..steps as u32 {
            self.step(dt / steps);
        }
    }

    fn step(&mut self, dt: f32) {
        self.time += dt;
        self.wake(dt);
        self.move_units(dt);
        self.drive(dt);
        self.dodge(dt);
        self.lay_mines(dt);
        self.trip_mines(dt);
        self.defuse(dt);
        self.hum(dt);
        self.fight(dt);
        self.man_guns(dt);
        self.fire_guns(dt);
        self.fire_from_deck(dt);
        self.launch_drones(dt);
        self.land_troops(dt);
        self.assign_drones();
        self.hover(dt);
        self.fly(dt);
        self.day += dt / self.base.day_length;
        if self.day >= 1.0 {
            self.day -= 1.0;
            self.days += 1;
        }
        if let Some(storm) = self.sky.tick(&self.base.storm, dt) {
            let text = if storm { text("news.lightning_storm_more_energy") } else { text("news.storm_has_passed") };
            self.tell_all(Notice::Info, text.into());
        }
        if self.rewire {
            self.update_network();
        }
        self.update_economy(dt);
        self.recharge(dt);
        self.resupply(dt);
        self.mend(dt);
        self.nurse(dt);
        self.recover(dt);
        self.purge();
        self.rally();
        self.salvage(dt);
        self.charge(dt);
        self.construct(dt);
        self.produce(dt);
        self.land_shots(dt);
        self.land_strikes(dt);
        self.burn(dt);
        self.irradiate(dt);
        self.perish(dt);
        self.score(dt);
        self.look -= dt;
        if self.look <= 0.0 {
            self.look = LOOK;
            self.look_around();
            self.seek();
            self.call_drones();
            self.rearm();
            self.embark();
            self.spread();
            self.mind_traffic();
            self.capture();
            self.settle();
        }
        for p in &mut self.players {
            p.alarm -= dt;
            p.hub_alarm -= dt;
        }
    }

    fn move_units(&mut self, dt: f32) {
        let mut held = self.held();
        let mined: Vec<HashSet<Hex>> = (0..self.players.len() as u8).map(|who| self.mines_known(who).collect()).collect();
        for u in self.units.values_mut().filter(|u| u.kind != Kind::Flying && u.gear.is_none() && !u.stunned()) {
            let Some(&next) = u.path.front() else { continue };
            let house = u.kind.on_foot() && self.map.get(next).is_some_and(|t| t.terrain == Terrain::House);
            let taken = |h: &Hex| held.get(h).is_some_and(|o| *o != u.owner);
            if house && u.hex != next && taken(&next) {
                // Somebody else is in there: round it, or up to it.
                let mut blocked: HashSet<Hex> = self.occupied.keys().filter(|h| bars(&self.occupied, &self.buildings, **h, u.owner, u.team, u.kind)).copied().collect();
                blocked.insert(next);
                let goal = u.goal.unwrap_or(next);
                u.path = find_path(&self.map, u.kind, &blocked, u.hex, goal).unwrap_or_default().into();
                continue;
            }
            // Something got built on our route: re-plan.
            let barred = |h: &Hex| bars(&self.occupied, &self.buildings, *h, u.owner, u.team, u.kind);
            let mined = &mined[u.owner as usize];
            if barred(&next) || u.hex != next && mined.contains(&next) {
                let blocked: HashSet<Hex> = self.occupied.keys().filter(|h| barred(h)).chain(mined).copied().collect();
                let goal = u.goal.unwrap_or(next);
                u.path = find_path(&self.map, u.kind, &blocked, u.hex, goal).unwrap_or_default().into();
                continue;
            }
            let Some(tile) = self.map.get(next) else {
                u.path.clear();
                continue;
            };
            let nest = self.occupied.get(&next).and_then(|b| self.buildings.get(b)).filter(|b| b.shelters > 0 && u.path.len() == 1);
            let last = u.path.len() == 1;
            let target = next.to_plane() + nest.map_or(if last { stand(u.seat) } else { Vec2::ZERO }, |b| seat(u.seat, b.shelters));
            let to = target - u.at;
            let dist = to.length();
            let cost = u.kind.cost(tile.terrain).unwrap_or(1.0);
            let felt = wavers(u.kind) && self.waves.iter().any(|(o, _, at, far)| self.players[*o as usize].team != u.team && at.distance(u.hex) <= *far);
            let pace = if felt { self.base.suppression.infantry } else { 1.0 };
            let step = u.top(&self.base.veterans) * pace * HEX_WIDTH / cost * dt;
            u.vitals.travel(step.min(dist) / HEX_WIDTH);
            u.at = if dist <= step { target } else { u.at + to / dist * step };
            if dist > 1e-3 {
                u.heading = turn(u.heading, yaw(to), dt * 5.0);
            }
            if (target - u.at).length() < HEX_WIDTH * 0.5 {
                u.hex = next;
                if house {
                    held.insert(next, u.owner);
                }
            }
            if dist <= step {
                u.path.pop_front();
                if u.path.is_empty() {
                    (u.goal, u.shifting) = (None, false);
                }
            }
        }
    }

    /// Where to aim from `from`; `None` if the target is gone.
    fn point(&self, target: Target, from: Vec2) -> Option<Vec2> {
        match target {
            Target::Ground(h) => Some(h.to_plane()),
            Target::Unit(id) => self.units.get(&id).map(|u| u.at),
            Target::Building(id) => self.buildings.get(&id).map(|b| nearest_tile(&b.tiles, from)),
        }
    }

    /// Does the player know about this target? Units have to be in sight right
    /// now; buildings don't move, so it is enough to have seen them.
    fn in_view(&self, who: u8, target: Target) -> bool {
        let p = &self.players[who as usize];
        match target {
            Target::Ground(h) => self.map.contains(h),
            Target::Unit(id) => self.units.get(&id).is_some_and(|u| self.spots(who, u)),
            Target::Building(id) => self.buildings.get(&id).is_some_and(|b| b.owner == who) || p.known.contains_key(&id),
        }
    }

    fn fight(&mut self, dt: f32) {
        let armed: Vec<Id> = self.units.values().filter(|u| u.armed && !u.stunned() && !self.players[u.owner as usize].ended).map(|u| u.id).collect();
        for id in armed {
            // One of the others may just have blown it up.
            let Some(u) = self.units.get(&id) else { continue };
            let (owner, at, kind) = (u.owner, u.at, u.kind);
            let there = u.attack.filter(|a| self.arms(id, a.target).is_some()).and_then(|a| self.point(a.target, at));
            let seen = there.filter(|_| u.attack.is_some_and(|a| self.in_view(owner, a.target)));
            let tech = &self.players[owner as usize].tech;
            let def = tech.unit(&u.def).unwrap();
            let arms = u.attack.and_then(|a| self.arms(id, a.target)).or_else(|| self.weapons(id).next()).unwrap().clone();
            let by_riders = def.by_riders();
            let name = def.name.clone();
            let submerged = self.submerged(u);
            let launched = u.home.is_some();
            let has_turret = def.turret;
            let by_gunner = def.gunner && u.attack.is_some_and(|a| def.weapon.as_ref().is_some_and(|w| !self.can_hit(w, a.target)));
            // Right up to whoever it is, or beside them if they are where nobody can follow.
            let open = |h: Hex| self.map.get(h).is_some_and(|t| t.terrain != Terrain::House && kind.cost(t.terrain).is_some());
            let touch = |t: Target| kind == Kind::Flying || matches!(t, Target::Unit(o) if self.units.get(&o).is_some_and(|o| open(o.hex)));
            // Vehicles don't drive into each other, so beside it is near enough.
            let range = if arms.suicide && (kind == Kind::Vehicle || !u.attack.is_some_and(|a| touch(a.target))) { arms.range.max(1.0) } else { self.range(u, &arms) };
            // Near enough for everybody on board.
            let range = match u.attack.filter(|_| by_riders) {
                Some(a) => self.weapons(id).filter(|w| self.can_hit(w, a.target)).map(|w| self.range(u, w)).fold(range, f32::min),
                None => range,
            };
            let range = range + match (u.attack, seen) {
                (Some(a), Some(p)) if !arms.by_hand() && !arms.suicide => self.lift(u.footing(), a.target, p),
                _ => 0.0,
            };
            // A gun is no use under water, so first ashore; and torpedoes don't run over land.
            let useless = submerged && matches!(arms.round, Round::Bullet | Round::Autocannon) || arms.afloat && seen.is_some_and(|p| !self.water_between(at, p));
            let u = self.units.get_mut(&id).unwrap();
            u.cooldown = (u.cooldown - dt).max(0.0);
            (u.aim, u.run) = (None, None);
            u.marching &= !u.path.is_empty();
            if u.fleeing.is_some_and(|until| self.time > until || u.path.is_empty()) {
                u.fleeing = None;
                u.nerve = self.time + self.base.morale.within;
            }
            let Some(mut attack) = u.attack else {
                u.turret = turn(u.turret, 0.0, dt * 2.0);
                continue;
            };
            // On its own account it leaves its place only if its stance says so.
            let chases = !attack.auto || u.stance != Stance::ReturnFire && !u.marching && !u.unloading;
            let goal = match (seen, attack.last) {
                (Some(p), _) => {
                    attack.last = Some(Hex::from_plane(p));
                    Some(p)
                }
                // Out of sight: go and look where it was last.
                (None, Some(h)) if there.is_some() && chases => {
                    let looked = u.path.is_empty() && attack.planned.is_some_and(|p| p.distance(h) <= 1);
                    (!looked && u.hex.distance(h) > 1).then(|| h.to_plane())
                }
                _ => None,
            };
            let Some(goal) = goal else {
                // The wall is down: on to what is behind it.
                let next = u.beyond.take();
                u.give_up();
                u.attack = next;
                continue;
            };
            u.attack = Some(attack);
            let to = goal - at;
            if u.plane && seen.is_some() {
                self.bomb(id, goal, &arms);
                continue;
            }
            if arms.suicide && kind == Kind::Flying && to.length() < DIVE * HEX_WIDTH {
                // Down it goes.
                u.aim = Some(goal);
            }
            if seen.is_none() || to.length() > in_hexes(range) || useless {
                if !chases {
                    u.give_up();
                    continue;
                }
                if arms.fuse > 0.0 {
                    u.cooldown = u.cooldown.max(PLANTING);
                }
                // Close in. A path to somewhere out of reach ends as near as it gets.
                let hex = Hex::from_plane(goal);
                if attack.planned.is_none_or(|p| p.distance(hex) > i32::from(!arms.suicide && !arms.drops && !arms.melee)) {
                    attack.planned = Some(hex);
                    u.attack = Some(attack);
                    if kind == Kind::Flying {
                        u.go([hex]);
                    } else {
                        let from = u.hex;
                        let steps = find_path(&self.map, kind, &self.blocked(owner, kind), from, hex).unwrap_or_default();
                        let u = self.units.get_mut(&id).unwrap();
                        u.go(steps);
                        u.go_ahead();
                    }
                } else if let Some(wall) = self.wall_before(id, hex) {
                    let u = self.units.get_mut(&id).unwrap();
                    u.beyond = Some(Attack { planned: None, ..attack });
                    u.attack = Some(Attack { target: Target::Building(wall), planned: None, auto: attack.auto, last: None });
                } else if self.units[&id].path.is_empty() {
                    let u = self.units.get_mut(&id).unwrap();
                    (u.attack, u.beyond) = (None, None);
                    u.wary = self.time + WARY;
                    if !attack.auto {
                        self.players[owner as usize].tell(Notice::Stuck, say!("news.cant_get_range", name = name));
                    }
                }
                continue;
            }

            // Too close for this weapon: get away from it, if told to fight it.
            if to.length() < arms.least * HEX_WIDTH {
                if attack.auto {
                    u.give_up();
                } else if u.path.is_empty() {
                    let spot = self.step_back(id, goal, &arms);
                    let u = self.units.get_mut(&id).unwrap();
                    if let Some((way, seat)) = spot {
                        u.go(way);
                        (u.seat, u.shifting) = (seat, true);
                    } else {
                        u.give_up();
                        self.players[owner as usize].tell(Notice::Stuck, say!("news.too_close_hit", name = name));
                    }
                }
                continue;
            }

            // In range: take up position, aim and fire.
            self.take_position(id, goal, range);
            let u = self.units.get_mut(&id).unwrap();
            u.attack = Some(Attack { planned: None, ..attack });
            u.aim = Some(goal);
            // What leaves a ship upwards finds its own way: nobody has to turn for it.
            let upwards = matches!(kind, Kind::Boat | Kind::Submarine) && matches!(arms.round, Round::Drone | Round::Cruise | Round::Warhead);
            let facing = if has_turret {
                u.turret = turn(u.turret, yaw(to) - u.heading, dt * 7.0);
                u.heading + u.turret
            } else {
                if kind != Kind::Flying && u.path.is_empty() && !upwards && !by_riders {
                    u.face(yaw(to), dt, 7.0);
                }
                u.heading
            };
            // That is for the gunner to do, or for those on board.
            if by_gunner || by_riders {
                continue;
            }
            if u.cooldown > 0.0 || wrap(facing - yaw(to)).abs() > 0.15 && to.length() > 0.1 && !arms.drops && !upwards {
                continue;
            }
            if let Err(empty) = u.vitals.spend_shot(&arms) {
                // Its drones come back, or it builds new ones.
                if arms.round == Round::Drone && empty == Empty::Ammo {
                    continue;
                }
                u.give_up();
                let text = match empty {
                    Empty::Ammo => say!("news.out_ammo", name = name),
                    Empty::Energy => say!("news.has_no_energy_fire", name = name),
                };
                if !launched {
                    self.players[owner as usize].tell(Notice::Stuck, text);
                }
                continue;
            }
            u.fired += 1;
            u.cooldown = arms.pause(u.fired);
            if submerged {
                u.loud = self.time + LOUD;
            }
            if arms.round == Round::Drone {
                self.launch(id, attack.target);
                continue;
            }
            if arms.suicide {
                self.burst(id, attack.target, goal, &arms);
                continue;
            }
            if arms.drops {
                self.shoot(Target::Unit(id), owner, at, Target::Ground(Hex::from_plane(goal)), goal, &arms);
                continue;
            }
            self.shoot(Target::Unit(id), owner, at, attack.target, goal, &arms);
            if arms.fuse > 0.0 {
                // Now to get away from there.
                let u = self.units.get_mut(&id).unwrap();
                (u.attack, u.resume, u.beyond) = (None, None, None);
                u.halt();
                if let Some(way) = self.way_from(id, Hex::from_plane(goal), CLEAR) {
                    let u = self.units.get_mut(&id).unwrap();
                    u.go(way);
                    u.marching = true;
                }
            }
        }
    }

    /// A plane flies over its target, and drops one bomb after the other on the
    /// way across. It comes round again for as long as it has some left.
    fn bomb(&mut self, id: Id, goal: Vec2, arms: &WeaponDef) {
        let u = self.units.get_mut(&id).unwrap();
        u.path.clear();
        (u.goal, u.run, u.aim) = (None, Some(goal), Some(goal));
        // They keep some of its speed on the way down.
        let spot = u.at + u.velocity * FALL * 0.7;
        let far = spot.distance(goal);
        let wide = arms.carpet * HEX_WIDTH;
        if far > wide && u.vitals.ammo != Some(0) {
            u.dropping = false;
            return;
        }
        // Not before it is on course.
        let off = wrap(yaw(goal - u.at) - u.heading).abs();
        let spent = u.vitals.ammo == Some(0);
        if !spent && (!u.dropping && (off > 0.35 || goal.distance(u.at) < 1.0) || u.cooldown > 0.0) {
            return;
        }
        u.dropping = true;
        let (owner, at) = (u.owner, u.at);
        if let Err(empty) = u.vitals.spend_shot(arms) {
            u.give_up();
            (u.run, u.aim, u.dropping) = (None, None, false);
            let name = self.base.unit(&u.def).map_or(String::new(), |d| d.name.clone());
            let text = match empty {
                Empty::Ammo => say!("news.has_dropped_all_its", name = name),
                Empty::Energy => say!("news.has_no_energy_attack", name = name),
            };
            self.players[owner as usize].tell(Notice::Stuck, text);
            return;
        }
        u.fired += 1;
        u.cooldown = arms.pause(u.fired);
        let aside = Vec2::from_angle(-u.heading).rotate(Vec2::X) * self.luck.random_range(-0.7..0.7);
        self.shoot(Target::Unit(id), owner, at, Target::Ground(Hex::from_plane(spot + aside)), spot + aside, arms);
    }

    /// Bombers with nothing left to drop go where there is more, by themselves.
    fn rearm(&mut self) {
        let empty = |u: &&Unit| u.kind == Kind::Flying && u.vitals.ammo == Some(0) && u.attack.is_none() && u.path.is_empty();
        let empty: Vec<Id> = self.units.values().filter(empty).filter(|u| self.weapons(u.id).any(|w| w.drops)).map(|u| u.id).collect();
        for id in empty {
            let u = &self.units[&id];
            let tech = &self.players[u.owner as usize].tech;
            let has = |b: &&Building| b.owner == u.owner && b.online && !b.idle() && tech.building(&b.def).is_some_and(|d| d.supply.is_some());
            let near = self.buildings.values().filter(has).map(|b| b.at).min_by_key(|h| h.distance(u.hex));
            // A plane that circles over it is there.
            let here = u.hold.map_or(u.hex, Hex::from_plane);
            if let Some(at) = near.filter(|h| h.distance(here) > if u.plane { 0 } else { 2 }) {
                self.units.get_mut(&id).unwrap().go([at]);
            }
        }
    }

    /// Fires hurt the enemies who stand in them; two don't hurt more than one.
    fn burn(&mut self, dt: f32) {
        self.fires.retain(|f| f.until > self.time);
        self.scorch -= dt;
        if self.scorch > 0.0 || self.fires.is_empty() {
            return;
        }
        self.scorch = SCORCH;
        let mut burnt: HashMap<Id, Shot> = HashMap::new();
        for f in &self.fires {
            let wide = f.arms.splash * HEX_WIDTH;
            let enemy = |o: u8| self.hostile(f.owner, o);
            let units = self.units.values().filter(|u| enemy(u.owner)).map(|u| (u.id, Target::Unit(u.id)));
            let buildings = self.buildings.values().filter(|b| enemy(b.owner)).map(|b| (b.id, Target::Building(b.id)));
            for (id, t) in units.chain(buildings).filter(|(_, t)| self.can_hit(&f.arms, *t)) {
                if self.point(t, f.at).is_none_or(|p| p.distance(f.at) > wide) {
                    continue;
                }
                let more = self.class(t).and_then(|c| f.arms.bonus.get(&c).copied()).unwrap_or(1.0);
                let damage = f.arms.burns.map_or(0.0, |b| b.damage) * SCORCH * more;
                if burnt.get(&id).is_none_or(|s| s.damage < damage) {
                    let from = Hex::from_plane(f.at);
                    burnt.insert(id, Shot { left: 0.0, owner: f.owner, by: f.by, from, target: t, damage, round: Round::Flame, spot: f.at, splash: None });
                }
            }
        }
        let mut burnt: Vec<(Id, Shot)> = burnt.into_iter().collect();
        burnt.sort_by_key(|b| b.0);
        for (_, s) in burnt {
            self.hurt(&s);
        }
    }

    /// Whoever carries it blows up, and with it every enemy on the hex of the target.
    fn burst(&mut self, id: Id, target: Target, goal: Vec2, arms: &WeaponDef) {
        let u = self.units.remove(&id).unwrap();
        let hex = match target {
            Target::Unit(t) => self.units.get(&t).map_or(u.hex, |t| t.hex),
            Target::Building(_) => Hex::from_plane(goal),
            Target::Ground(h) => h,
        };
        let shot = Event::Shot { by: Some(id), from: u.at.into(), to: goal.into(), target, damage: arms.damage, round: arms.round, flight: 0.0 };
        let gone = Event::Destroyed { id, tiles: vec![], at: u.at.into(), building: false, round: arms.round, from: goal.into() };
        let hit = self.owner(target);
        for (i, p) in self.players.iter_mut().enumerate() {
            if i as u8 == u.owner || p.sight.shows(u.hex, u.kind == Kind::Flying) || p.sight.sees(hex) || hit == Some(i as u8) {
                p.events.extend([shot.clone(), gone.clone()]);
            }
        }
        self.note(shot);
        self.note(gone);
        let enemy = |o: u8| self.hostile(u.owner, o);
        let units = self.units.values().filter(|o| enemy(o.owner) && o.hex == hex && self.can_hit(arms, Target::Unit(o.id))).map(|o| Target::Unit(o.id));
        let building = self.occupied.get(&hex).filter(|b| self.buildings.get(b).is_some_and(|b| enemy(b.owner))).map(|b| Target::Building(*b));
        // What it was sent at goes even if it is one's own.
        let mut all: Vec<Target> = units.chain(building).collect();
        if !all.contains(&target) {
            all.push(target);
        }
        // Those further away get less of it.
        let wide = arms.splash * HEX_WIDTH;
        let far = |t: Target| self.point(t, goal).map_or(f32::MAX, |p| p.distance(goal));
        let units = self.units.values().filter(|o| enemy(o.owner)).map(|o| Target::Unit(o.id));
        let buildings = self.buildings.values().filter(|b| enemy(b.owner)).map(|b| Target::Building(b.id));
        let near: Vec<(Target, f32)> = units
            .chain(buildings)
            .filter(|t| !all.contains(t) && self.can_hit(arms, *t) && far(*t) < wide)
            .filter_map(|t| Some((t, arms.hit(self.class(t)?) * (1.0 - 0.6 * far(t) / wide))))
            .collect();
        for (t, damage) in near {
            self.hurt(&Shot { left: 0.0, owner: u.owner, by: Target::Unit(id), from: u.hex, target: t, damage, round: arms.round, spot: goal, splash: None });
        }
        self.shell_around(goal, wide, &Shot { left: 0.0, owner: u.owner, by: Target::Unit(id), from: u.hex, target, damage: arms.hit(Class::Building), round: arms.round, spot: goal, splash: None });
        for t in all {
            let damage = self.harm(t, arms);
            self.hurt(&Shot { left: 0.0, owner: u.owner, by: Target::Unit(id), from: u.hex, target: t, damage, round: arms.round, spot: goal, splash: None });
        }
    }

    /// What a hit does to this target.
    fn harm(&self, target: Target, arms: &WeaponDef) -> f32 {
        let Some(class) = self.class(target) else { return arms.damage };
        let damage = arms.hit(class);
        if !arms.fells.contains(&class) {
            return damage;
        }
        match target {
            Target::Unit(id) if self.units[&id].kind == Kind::Heavy && !arms.round.bursts() => damage,
            Target::Building(id) if self.buildings[&id].node.hub => {
                let b = &self.buildings[&id];
                let full = self.players[b.owner as usize].tech.building(&b.def).map_or(b.health, |d| d.health);
                damage.max(full * self.base.hub_loss)
            }
            _ => ALL,
        }
    }

    /// Somewhere to use a weapon from that can't be used so close to its target.
    fn step_back(&self, id: Id, target: Vec2, arms: &WeaponDef) -> Option<(Vec<Hex>, u32)> {
        let u = &self.units[&id];
        let blocked = self.blocked(u.owner, u.kind);
        let far = |h: &Hex| h.to_plane().distance(target);
        let fits = |h: &Hex| far(h) > (arms.least + 0.5) * HEX_WIDTH && far(h) < in_hexes(self.range(u, arms) + if self.map.overlooks(*h, Hex::from_plane(target)) { 1.0 } else { 0.0 }) - 0.5;
        let stands = |h: &Hex| self.map.get(*h).is_some_and(|t| u.kind.cost(t.terrain).is_some()) && !blocked.contains(h);
        let open = u.hex.spiral(arms.least as i32 * 2 + 2).into_iter().filter(|h| fits(h) && stands(h)).filter_map(|h| Some((h, self.free_seat(id, h)?)));
        open.take(8).find_map(|(h, seat)| find_path(&self.map, u.kind, &blocked, u.hex, h).filter(|w| w.last() == Some(&h)).map(|w| (w, seat)))
    }

    /// Second guns with a gunner of their own: first at what the whole unit is told to
    /// attack, then at whatever comes near. They fire on the move, too.
    fn man_guns(&mut self, dt: f32) {
        let manned: Vec<Id> = self.units.values().filter(|u| u.gunner.is_some() && !u.stunned()).map(|u| u.id).collect();
        for id in manned {
            let u = &self.units[&id];
            let (owner, at, mut gun) = (u.owner, u.at, u.gunner.unwrap());
            let Some(arms) = self.players[owner as usize].tech.unit(&u.def).and_then(|d| d.also.clone()) else { continue };
            let range = self.range(u, &arms);
            let stand = u.footing();
            let calm = u.stance == Stance::CeaseFire || u.fleeing.is_some() || !u.vitals.can_fight(&arms);
            gun.cooldown = (gun.cooldown - dt).max(0.0);
            gun.scan -= dt;
            let fits = |t: &Target| self.can_hit(&arms, *t) && self.within(owner, at, *t, range, stand);
            let told = u.attack.filter(|_| !calm).map(|a| a.target).filter(fits);
            let held = gun.target.filter(fits);
            gun.target = if told.is_some() {
                told
            } else if calm {
                None
            } else if gun.scan <= 0.0 {
                gun.scan = LOOK;
                held.filter(|t| self.armed(*t)).or_else(|| self.best_target(owner, at, &[(&arms, range)], stand))
            } else {
                held
            };
            gun.aim = gun.target.and_then(|t| self.point(t, at));
            let mut fires = None;
            if let (Some(target), Some(goal)) = (gun.target, gun.aim) {
                let want = yaw(goal - at);
                gun.heading = turn(gun.heading, want, dt * 9.0);
                if gun.cooldown <= 0.0 && wrap(gun.heading - want).abs() <= 0.15 {
                    fires = Some((target, goal));
                }
            }
            let u = self.units.get_mut(&id).unwrap();
            if fires.is_some() && u.vitals.spend_shot(&arms).is_ok() {
                gun.fired += 1;
                gun.cooldown = arms.pause(gun.fired);
            } else {
                fires = None;
            }
            u.gunner = Some(gun);
            if let Some((target, goal)) = fires {
                self.shoot(Target::Unit(id), owner, at, target, goal, &arms);
            }
        }
    }

    /// Buildings with a gun fire at whatever comes into range. They need their
    /// relay link, and slow down when the base is short of energy.
    fn fire_guns(&mut self, dt: f32) {
        let guns: Vec<Id> = self.buildings.values().filter(|b| b.gun.is_some() && !self.players[b.owner as usize].ended).map(|b| b.id).collect();
        for id in guns {
            let b = &self.buildings[&id];
            let (owner, at, mut gun) = (b.owner, b.at.to_plane(), b.gun.unwrap());
            let stand = Some(b.at);
            let p = &self.players[owner as usize];
            let power = if b.online && !b.idle() { p.economy.power } else { 0.0 };
            let arms = p.tech.building(&b.def).and_then(|d| d.weapon.clone()).unwrap();
            gun.cooldown = (gun.cooldown - dt * power).max(0.0);
            gun.scan -= dt;
            let fits = |t: &Target| self.can_hit(&arms, *t) && self.within(owner, at, *t, arms.range, stand) && self.point(*t, at).is_some_and(|p| p.distance(at) >= arms.least * HEX_WIDTH);
            gun.order = gun.order.filter(|t| self.point(*t, at).is_some());
            let held = gun.target.filter(fits);
            if let Some(told) = gun.order.filter(fits) {
                gun.target = Some(told);
            } else if gun.scan <= 0.0 {
                gun.scan = LOOK;
                gun.target = held.filter(|t| self.armed(*t)).or_else(|| self.best_target(owner, at, &[(&arms, arms.range)], stand));
            } else {
                gun.target = held;
            }
            gun.aim = gun.target.filter(|_| power > 0.05).and_then(|t| self.point(t, at));
            let mut fires = None;
            if let (Some(target), Some(goal)) = (gun.target, gun.aim) {
                let want = yaw(goal - at);
                gun.heading = turn(gun.heading, want, dt * 7.0);
                if gun.cooldown <= 0.0 && wrap(gun.heading - want).abs() <= 0.15 {
                    gun.fired += 1;
                    gun.cooldown = arms.pause(gun.fired);
                    fires = Some((target, goal));
                }
            }
            self.buildings.get_mut(&id).unwrap().gun = Some(gun);
            if let Some((target, goal)) = fires {
                self.shoot(Target::Building(id), owner, at, target, goal, &arms);
            }
        }
    }

    /// Send a shot on its way, and let everyone know who can notice.
    fn shoot(&mut self, by: Target, owner: u8, at: Vec2, target: Target, goal: Vec2, arms: &WeaponDef) {
        let better = matches!(by, Target::Unit(id) if self.units.get(&id).is_some_and(|u| u.level >= 2)).then(|| self.drilled(by, arms));
        let arms = better.as_ref().unwrap_or(arms);
        let class = self.class(target);
        let damage = class.map_or(arms.damage, |c| arms.hit(c));
        let shaken = matches!(by, Target::Unit(id) if self.units.get(&id).is_some_and(|u| self.suppressed(u)));
        let odds = self.base.miss + if shaken { self.base.suppression.miss } else { 0.0 };
        let missed = class.is_some() && !arms.by_hand() && self.luck.random::<f32>() < odds;
        // A miss does no harm, but whoever it was meant for knows about it.
        let harm = if missed { 0.0 } else { self.harm(target, arms) };
        let flight = if arms.fuse > 0.0 { arms.fuse } else if arms.drops { FALL } else { at.distance(goal) / arms.speed };
        let (here, there) = (Hex::from_plane(at), Hex::from_plane(goal));
        let hit = self.owner(target);
        let (Target::Unit(id) | Target::Building(id)) = by else { return };
        let meant = target;
        // It is seen to hit the ground: beside a unit, or short of a building.
        let (goal, target) = if missed {
            let ahead = (goal - at).normalize_or(Vec2::Y);
            let wide = ahead.perp() * self.luck.random_range(0.45..0.8) * if self.luck.random() { 1.0 } else { -1.0 };
            let goal = goal + wide + ahead * if class == Some(Class::Building) { -1.0 } else { 0.4 };
            (goal, Target::Ground(Hex::from_plane(goal)))
        } else {
            (goal, target)
        };
        let splash = (arms.splash > 0.0).then(|| Box::new(arms.clone()));
        self.shots.push(Shot { left: flight, owner, by, from: here, target: meant, damage: harm, round: arms.round, spot: goal, splash });
        let shot = |by: Option<Id>| Event::Shot { by, from: at.into(), to: goal.into(), target, damage, round: arms.round, flight };
        self.note(shot(Some(id)));
        let noticed: Vec<bool> = (0..self.players.len() as u8).map(|i| match by {
            Target::Unit(id) => self.units.get(&id).is_some_and(|u| self.spots(i, u)),
            _ => i == owner || self.players[i as usize].sight.sees(here),
        }).collect();
        for (i, p) in self.players.iter_mut().enumerate() {
            let sees = noticed[i];
            if sees || p.sight.sees(there) || hit == Some(i as u8) {
                p.events.push(shot(sees.then_some(id)));
            }
        }
    }

    fn class(&self, target: Target) -> Option<Class> {
        match target {
            Target::Unit(id) => self.units.get(&id).map(|u| Class::from(u.kind)),
            Target::Building(_) => Some(Class::Building),
            Target::Ground(_) => None,
        }
    }

    /// Of a unit, as improved by research.
    fn weapons(&self, id: Id) -> impl Iterator<Item = &WeaponDef> {
        let u = self.units.get(&id);
        let def = u.and_then(|u| self.players[u.owner as usize].tech.unit(&u.def));
        // A carrier without a gun has those of the passengers.
        let riders = u.filter(|_| def.is_some_and(UnitDef::by_riders)).into_iter().flat_map(|u| u.cargo.iter().filter_map(|c| self.players[u.owner as usize].tech.unit(&c.def)));
        def.into_iter().flat_map(|d| d.weapons()).chain(riders.flat_map(|d| d.weapons()).filter(|w| !w.by_hand() && w.least == 0.0))
    }

    /// Somebody got in or out: can it still fight?
    fn count_riders(&mut self, id: Id) {
        let u = &self.units[&id];
        if self.players[u.owner as usize].tech.unit(&u.def).is_some_and(UnitDef::by_riders) {
            let armed = self.weapons(id).next().is_some();
            let u = self.units.get_mut(&id).unwrap();
            u.armed = armed;
            if !armed {
                u.give_up();
            }
        }
    }

    /// The one it would use against this.
    fn arms(&self, id: Id, target: Target) -> Option<&WeaponDef> {
        self.weapons(id).find(|w| self.can_hit(w, target))
    }

    /// How far a unit's weapon reaches where it is, in this weather. Turrets mind neither.
    fn range(&self, u: &Unit, arms: &WeaponDef) -> f32 {
        let jammed = if self.jammed(u) { self.base.jamming.range } else { 1.0 };
        if arms.by_hand() { arms.range } else { arms.range * self.sky.now.range(&self.base.storm) * jammed }
    }

    /// Is an enemy's jammer near?
    fn jammed(&self, u: &Unit) -> bool {
        self.jams.iter().any(|(o, at, far)| !self.allied(*o, u.owner) && at.distance(u.hex) <= *far)
    }

    /// A jammer gives itself away: it hides others, not itself.
    fn hums(&self, u: &Unit) -> bool {
        self.base.unit(&u.def).is_some_and(|d| d.jams > 0)
    }

    fn can_hit(&self, arms: &WeaponDef, target: Target) -> bool {
        let wet = |h: Hex| self.map.get(h).is_some_and(|t| t.terrain.is_water());
        match target {
            Target::Unit(id) => {
                let Some(u) = self.units.get(&id) else { return false };
                arms.can_hit(u.kind.into()) && (arms.under || !self.submerged(u)) && (!arms.afloat || u.kind != Kind::Flying && wet(u.hex))
            }
            Target::Building(_) => arms.can_hit(Class::Building),
            Target::Ground(h) => !arms.afloat || wet(h),
        }
    }

    /// Out of sight below the surface?
    fn submerged(&self, u: &Unit) -> bool {
        self.map.get(u.hex).is_some_and(|t| u.kind.under(t.terrain))
    }

    /// Does the player know where this unit is right now?
    fn spots(&self, who: u8, u: &Unit) -> bool {
        let p = &self.players[who as usize];
        u.owner == who || self.allied(u.owner, who) && !self.beaten(who) || p.open.shows(u.hex, u.kind == Kind::Flying) && self.hums(u) || p.heard.contains(&u.id) || p.sight.shows(u.hex, u.kind == Kind::Flying) && (self.revealed || !self.submerged(u) && u.kind != Kind::Mine || u.loud > self.time)
    }

    /// Nothing but water on the straight line between two places.
    fn water_between(&self, a: Vec2, b: Vec2) -> bool {
        let n = (a.distance(b) / (HEX_WIDTH * 0.3)).ceil().max(1.0) as i32;
        (0..=n).all(|i| self.map.get(Hex::from_plane(a.lerp(b, i as f32 / n as f32))).is_some_and(|t| t.terrain.is_water()))
    }

    /// The enemy wall that keeps a unit, which has come to the end of its way, from
    /// getting to `to`.
    fn wall_before(&self, id: Id, to: Hex) -> Option<Id> {
        let u = &self.units[&id];
        if !u.path.is_empty() || u.beyond.is_some() || !self.weapons(id).any(|w| w.can_hit(Class::Building)) {
            return None;
        }
        let wall = |h: &Hex| self.occupied.get(h).copied().filter(|b| self.buildings.get(b).is_some_and(|b| b.wall && b.team != u.team));
        let mut blocked = self.blocked(u.owner, u.kind);
        blocked.retain(|h| wall(h).is_none());
        find_path(&self.map, u.kind, &blocked, u.hex, to)?.iter().find_map(wall)
    }

    /// Can it shoot?
    fn armed(&self, target: Target) -> bool {
        match target {
            Target::Unit(id) => self.units.get(&id).is_some_and(|u| u.armed),
            Target::Building(id) => self.buildings.get(&id).is_some_and(|b| b.gun.is_some() && b.site.is_none()),
            Target::Ground(_) => false,
        }
    }

    /// In sight, and at most `range` hexes away. `stand` is for those on the ground,
    /// who reach further from high up.
    fn within(&self, who: u8, at: Vec2, target: Target, range: f32, stand: Option<Hex>) -> bool {
        self.in_view(who, target) && self.point(target, at).is_some_and(|p| p.distance(at) <= in_hexes(range + self.lift(stand, target, p)))
    }

    /// How many hexes further one reaches from up there.
    fn lift(&self, stand: Option<Hex>, target: Target, at: Vec2) -> f32 {
        let flies = matches!(target, Target::Unit(id) if self.units.get(&id).is_some_and(|u| u.kind == Kind::Flying));
        if stand.is_some_and(|h| !flies && self.map.overlooks(h, Hex::from_plane(at))) { 1.0 } else { 0.0 }
    }

    /// The enemy in range to shoot at first: whatever can shoot, then other
    /// units, then buildings, and the nearest of those.
    fn best_target(&self, who: u8, at: Vec2, arms: &[(&WeaponDef, f32)], stand: Option<Hex>) -> Option<Target> {
        let enemy = |o: u8| self.hostile(who, o);
        let units = self.units.values().filter(|u| enemy(u.owner)).map(|u| Target::Unit(u.id));
        // Nobody wastes shots on walls unless told to.
        let buildings = self.buildings.values().filter(|b| enemy(b.owner) && !b.wall).map(|b| Target::Building(b.id));
        let rank = |t: &Target| match t {
            Target::Unit(id) if self.units[id].kind == Kind::Mine => 3,
            _ if self.armed(*t) => 0,
            Target::Unit(_) => 1,
            _ => 2,
        };
        let far = |t: &Target| self.point(*t, at).map_or(f32::MAX, |p| p.distance(at));
        let fits = |t: &Target| {
            let far = far(t);
            let lift = self.point(*t, at).map_or(0.0, |p| self.lift(stand, *t, p));
            arms.iter().any(|(w, range)| far <= in_hexes(*range + if w.by_hand() { 0.0 } else { lift }) && far >= w.least * HEX_WIDTH && self.can_hit(w, *t))
        };
        let near = units.chain(buildings).filter(|t| fits(t) && self.in_view(who, *t));
        near.min_by(|a, b| rank(a).cmp(&rank(b)).then(far(a).total_cmp(&far(b))))
    }

    /// Units told to attack look for enemies, and go on their way after a fight.
    fn seek(&mut self) {
        let idle = |u: &&Unit| u.fleeing.is_none() && (u.stance == Stance::Attack || u.resume.is_some()) && u.attack.is_none_or(|a| a.auto);
        let looking: Vec<Id> = self.units.values().filter(|u| u.armed).filter(idle).map(|u| u.id).collect();
        for id in looking {
            let u = &self.units[&id];
            // Fanatics go for whatever they see near them.
            let all: Vec<(&WeaponDef, f32)> = self.weapons(id).map(|w| (w, if w.suicide || w.drops || w.melee { SCENT } else { self.range(u, w) })).collect();
            let able = u.stance == Stance::Attack && (!u.cargo.is_empty() && u.vitals.ammo.is_none() || all.iter().any(|w| u.vitals.can_fight(w.0)));
            let found = if able { self.best_target(u.owner, u.at, &all, u.footing()) } else { None };
            let busy = u.attack.is_some_and(|a| self.armed(a.target) || !found.is_some_and(|t| self.armed(t)));
            if let Some(target) = found.filter(|_| !busy) {
                self.engage(id, target, None);
            } else if let Some(goal) = u.resume.filter(|_| u.attack.is_none()) {
                let steps = match u.kind {
                    Kind::Flying => vec![goal],
                    k => find_path(&self.map, k, &self.blocked(u.owner, k), u.hex, goal).unwrap_or_default(),
                };
                let u = self.units.get_mut(&id).unwrap();
                u.resume = None;
                u.go(steps);
                u.marching = !u.path.is_empty();
            }
        }
    }

    /// Take on a target without having been told to.
    fn engage(&mut self, id: Id, target: Target, last: Option<Hex>) {
        let u = self.units.get_mut(&id).unwrap();
        if u.marching && !u.unloading && u.stance == Stance::Attack {
            // Fight first, then go on.
            u.resume = u.goal;
            u.marching = false;
            u.path.truncate(1);
            u.goal = u.path.back().copied();
        }
        u.attack = Some(Attack { target, planned: None, auto: true, last });
        u.beyond = None;
    }

    /// A unit was hit by an enemy: that concerns it and those of its side nearby,
    /// even if it was the end of it.
    fn rouse(&mut self, hit: Id, by: Target, from: Hex) {
        let (owner, at) = (self.units[&hit].owner, self.units[&hit].hex);
        let near = |u: &&Unit| u.owner == owner && u.vitals.health > 0.0 && u.armed && u.hex.distance(at) <= self.base.support;
        let near: Vec<Id> = self.units.values().filter(near).map(|u| u.id).collect();
        for id in near {
            self.provoke(id, by, from);
        }
    }

    /// A unit fell: those around it may lose their nerve if it is one too many.
    fn shake(&mut self, owner: u8, at: Hex, from: Hex) {
        let rules = self.base.morale.clone();
        let time = self.time;
        self.losses.retain(|l| time - l.when <= rules.within);
        self.losses.push(Loss { owner, at, when: time });
        let fights = |u: &&Unit| u.owner == owner && u.home.is_none() && u.armed && u.vitals.health > 0.0 && u.fleeing.is_none();
        let left: Vec<(Id, Hex)> = self.units.values().filter(fights).map(|u| (u.id, u.hex)).collect();
        let heartened = self.holds(owner, Landmark::Propaganda);
        let mut fled = vec![];
        for (id, hex) in left.iter().filter(|(_, h)| h.distance(at) <= rules.range) {
            let near = |h: Hex| h.distance(*hex) <= rules.range;
            let lost = self.losses.iter().filter(|l| l.owner == owner && near(l.at)).count();
            let still = left.iter().filter(|(_, h)| near(*h)).count();
            let u = &self.units[id];
            if self.steadied(u) {
                continue;
            }
            if lost < rules.losses || (lost as f32) < rules.share * (lost + still) as f32 || time < u.nerve {
                continue;
            }
            let chance = if self.in_cover(u) { rules.chance / 2.0 } else { rules.chance };
            let chance = if heartened { chance * self.base.landmarks.nerve } else { chance };
            if self.luck.random::<f32>() < chance && self.flee(*id, from, rules.flight) {
                fled.push((*id, *hex));
            }
        }
        // They count as lost as well, for the next time.
        self.losses.extend(fled.iter().map(|(_, at)| Loss { owner, at: *at, when: time }));
        let Some((first, hex)) = fled.first() else { return };
        let p = &mut self.players[owner as usize];
        let name = p.tech.unit(&self.units[first].def).map_or(text("news.unit"), |d| d.name.as_str()).to_string();
        let (who, verb, runs) = if fled.len() == 1 { (name, text("news.has_lost_its_nerve"), text("words.flees")) } else { (say!("news.units", fled = fled.len()), text("news.have_lost_their_nerve"), text("words.flee")) };
        p.tell(Notice::Stuck, say!("news.from", who = who, verb = verb, flees = runs, q = hex.q, r = hex.r));
        let text = say!("news.from_of", name = p.name, who = who, flees = runs, q = hex.q, r = hex.r);
        self.note(Event::Notice { kind: Notice::Stuck, text });
    }

    /// Someone near keeps it from running.
    fn steadied(&self, u: &Unit) -> bool {
        let tech = &self.players[u.owner as usize].tech;
        // Whoever shoots those who run does not run.
        if tech.unit(&u.def).is_some_and(|d| d.purges > 0) {
            return true;
        }
        let steadies = |o: &Unit| tech.unit(&o.def).map_or(0, |d| d.steadies);
        self.units.values().filter(|o| o.owner == u.owner && o.vitals.health > 0.0).any(|o| {
            let range = steadies(o);
            range > 0 && o.hex.distance(u.hex) <= range
        })
    }

    /// Commissars shoot one of those who flee, and the rest think again.
    fn purge(&mut self) {
        if self.units.values().all(|u| u.fleeing.is_none()) {
            return;
        }
        let reach = |u: &Unit| self.players[u.owner as usize].tech.unit(&u.def).map_or(0, |d| d.purges);
        let able: Vec<(Id, i32)> = self.units.values().map(|u| (u.id, reach(u))).filter(|c| c.1 > 0).collect();
        for (id, range) in able {
            let c = &self.units[&id];
            let (owner, at, hex) = (c.owner, c.at, c.hex);
            let near = |u: &&Unit| u.owner == owner && u.id != id && u.hex.distance(hex) <= range;
            let runs = self.units.values().filter(|u| u.fleeing.is_some()).filter(near);
            let Some((victim, there)) = runs.min_by(|a, b| a.vitals.health.total_cmp(&b.vitals.health)).map(|u| (u.id, u.at)) else { continue };
            let until = self.time + CALM;
            let rest: Vec<Id> = self.units.values().filter(|u| u.armed).filter(near).map(|u| u.id).collect();
            for r in rest {
                let u = self.units.get_mut(&r).unwrap();
                if u.fleeing.take().is_some() {
                    u.halt();
                }
                u.nerve = until;
            }
            let arms = self.weapons(id).next().unwrap().clone();
            let c = self.units.get_mut(&id).unwrap();
            c.heading = yaw(there - at);
            c.cooldown = arms.every;
            let flight = at.distance(there) / arms.speed;
            self.shots.push(Shot { left: flight, owner, by: Target::Unit(id), from: hex, target: Target::Unit(victim), damage: ALL, round: arms.round, spot: there, splash: None });
            let shot = Event::Shot { by: Some(id), from: at.into(), to: there.into(), target: Target::Unit(victim), damage: arms.damage, round: arms.round, flight };
            let p = &self.players[owner as usize];
            let name = |id: Id| p.tech.unit(&self.units[&id].def).map_or("", |d| d.name.as_str());
            let text = say!("news.shot_who_fled_others", id = name(id), victim = crate::tech::a(name(victim)));
            self.players[owner as usize].tell(Notice::Info, text);
            for p in self.players.iter_mut().enumerate().filter(|(i, p)| *i as u8 == owner || p.sight.sees(hex)).map(|p| p.1) {
                p.events.push(shot.clone());
            }
            self.note(shot);
        }
    }

    /// Those who flee come to their senses near someone who steadies them.
    fn rally(&mut self) {
        let turned: Vec<Id> = self.units.values().filter(|u| u.fleeing.is_some() && self.steadied(u)).map(|u| u.id).collect();
        for id in turned {
            let u = self.units.get_mut(&id).unwrap();
            u.halt();
            (u.fleeing, u.nerve) = (None, self.time + self.base.morale.within);
        }
    }

    /// Engineers and the like see to whatever is worst off near them, and only one
    /// of them at a time to each soldier, vehicle or building.
    fn mend(&mut self, dt: f32) {
        let mut able: Vec<Id> = self.units.values().filter(|u| !u.stunned() && self.players[u.owner as usize].tech.unit(&u.def).is_some_and(|d| d.mends.is_some())).map(|u| u.id).collect();
        // Who is at it already goes first, so that nobody takes their patient.
        able.sort_by_key(|id| self.units[id].mending.is_none());
        let mut taken: Vec<Target> = Vec::new();
        for id in able {
            let u = &self.units[&id];
            let (owner, at) = (u.owner, u.at);
            let p = &self.players[owner as usize];
            let how = p.tech.unit(&u.def).and_then(|d| d.mends.clone()).unwrap();
            // What it lacks, as a share, and where it is.
            let lacks = |t: Target| -> Option<(f32, f32, Vec2)> {
                if taken.contains(&t) {
                    return None;
                }
                let (health, full, near) = match t {
                    Target::Unit(o) => {
                        let o = self.units.get(&o).filter(|o| o.owner == owner && o.id != id && how.what.contains(&Class::from(o.kind)))?;
                        (o.vitals.health, p.tech.unit(&o.def)?.health, o.at)
                    }
                    Target::Building(b) => {
                        let b = self.buildings.get(&b).filter(|b| b.owner == owner && b.site.is_none() && how.what.contains(&Class::Building))?;
                        (b.health, p.tech.building(&b.def)?.health, nearest_tile(&b.tiles, at))
                    }
                    Target::Ground(_) => return None,
                };
                (health > 0.0 && health < full && near.distance(at) <= reach(how.range)).then_some((full - health, health / full, near))
            };
            let idle = u.path.is_empty() && u.fleeing.is_none() && u.vitals.health > 0.0;
            // It finishes what it has begun.
            let now = u.mending.filter(|t| lacks(*t).is_some());
            let all = self.units.keys().map(|i| Target::Unit(*i)).chain(self.buildings.keys().map(|i| Target::Building(*i)));
            let worst = || all.filter_map(|t| Some((t, lacks(t)?.1))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|t| t.0);
            let target = if idle { now.or_else(worst) } else { None };
            let job = target.and_then(|t| lacks(t).map(|(gap, _, near)| (t, gap, near)));
            let steel = p.economy.stock.steel;
            let given = job.map_or(0.0, |(_, gap, _)| {
                let affordable = if how.steel > 0.0 { steel / how.steel } else { f32::MAX };
                (how.rate * dt).min(gap).min(affordable)
            });
            let u = self.units.get_mut(&id).unwrap();
            u.mending = target.filter(|_| given > 0.0);
            let Some((t, _, near)) = job.filter(|_| given > 0.0) else { continue };
            taken.push(t);
            if near.distance(at) > 0.1 {
                u.face(yaw(near - at), dt, 7.0);
            }
            match t {
                Target::Unit(o) => self.units.get_mut(&o).unwrap().vitals.health += given,
                Target::Building(b) => self.buildings.get_mut(&b).unwrap().health += given,
                Target::Ground(_) => {}
            }
            let paid = given * how.steel;
            let e = &mut self.players[owner as usize].economy;
            e.stock.steel -= paid;
            e.net.steel -= paid / dt;
        }
    }

    /// Run from an enemy at `from`, if there is anywhere to go.
    fn flee(&mut self, id: Id, from: Hex, flight: i32) -> bool {
        let Some(way) = self.way_from(id, from, flight) else { return false };
        let u = self.units.get_mut(&id).unwrap();
        u.halt();
        (u.attack, u.resume, u.beyond, u.boarding) = (None, None, None, None);
        u.laying.clear();
        u.go(way);
        u.fleeing = Some(self.time + FLIGHT);
        true
    }

    /// A way to get about `flight` hexes from something, by chance.
    fn way_from(&mut self, id: Id, from: Hex, flight: i32) -> Option<Vec<Hex>> {
        let u = &self.units[&id];
        let (owner, kind, at, hex) = (u.owner, u.kind, u.at, u.hex);
        // Somewhere on the far side of it that it can get to without a long way round.
        let away = (at - from.to_plane()).normalize_or(Vec2::Y);
        let blocked = self.blocked(owner, kind);
        (0..8).find_map(|_| {
            let turn = Vec2::from_angle(self.luck.random_range(-1.1..1.1));
            let to = Hex::from_plane(at + turn.rotate(away) * flight as f32 * HEX_WIDTH);
            let fits = |h: &Hex| self.map.get(*h).is_some_and(|t| kind.cost(t.terrain).is_some()) && (kind == Kind::Flying || !blocked.contains(h));
            let to = to.spiral(2).into_iter().find(fits).filter(|h| h.distance(from) > hex.distance(from))?;
            if kind == Kind::Flying {
                return Some(vec![to]);
            }
            find_path(&self.map, kind, &blocked, hex, to).filter(|p| p.last() == Some(&to) && p.len() as i32 <= flight * 2)
        })
    }

    /// An enemy attacked a unit: what it does about that is up to its stance.
    fn provoke(&mut self, id: Id, by: Target, from: Hex) {
        let Some(u) = self.units.get(&id).filter(|u| u.stance != Stance::CeaseFire && u.fleeing.is_none()) else { return };
        let Some(def) = self.players[u.owner as usize].tech.unit(&u.def) else { return };
        let Some(arms) = self.arms(id, by).filter(|w| u.vitals.can_fight(w)) else { return };
        // Artillery can do nothing about someone right beside it.
        if self.point(by, u.at).is_none_or(|p| p.distance(u.at) < arms.least * HEX_WIDTH) {
            return;
        }
        let near = |t: Target| self.within(u.owner, u.at, t, self.range(u, arms), u.footing().filter(|_| !arms.by_hand()));
        let close = near(by);
        match u.attack {
            Some(a) if !a.auto => return,
            Some(a) if a.target == by => {
                self.units.get_mut(&id).unwrap().attack = Some(Attack { last: Some(from), ..a });
                return;
            }
            // Only turn to someone who is the more pressing problem.
            Some(a) if !close || near(a.target) && self.armed(a.target) => return,
            _ => {}
        }
        let stops = u.stance == Stance::Attack;
        let chases = u.stance != Stance::ReturnFire && (!u.marching || stops);
        // On the march, only those who can aim while moving shoot back.
        let able = !u.marching || stops || def.turret || def.by_riders() || u.kind == Kind::Flying;
        if able && (close || chases && self.time >= u.wary) {
            self.engage(id, by, Some(from));
        }
    }

    fn owner(&self, target: Target) -> Option<u8> {
        match target {
            Target::Unit(id) => self.units.get(&id).map(|u| u.owner),
            Target::Building(id) => self.buildings.get(&id).map(|b| b.owner),
            Target::Ground(_) => None,
        }
    }

    /// Whatever a shot was fired at takes the damage when it arrives.
    fn land_shots(&mut self, dt: f32) {
        self.shots.iter_mut().for_each(|s| s.left -= dt);
        let landed: Vec<Shot> = self.shots.extract_if(.., |s| s.left <= 0.0).collect();
        for mut s in landed {
            let Some(arms) = s.splash.take() else {
                self.hurt(&s);
                continue;
            };
            // Whoever is near where it comes down gets some of it too.
            let spot = match s.target {
                Target::Unit(id) if s.damage > 0.0 => self.units.get(&id).map_or(s.spot, |u| u.at),
                _ => s.spot,
            };
            if let Some(b) = arms.burns {
                self.fires.push(Fire { owner: s.owner, by: s.by, at: spot, until: self.time + b.seconds, arms: arms.clone() });
            }
            if let Some(how) = arms.fallout {
                self.contaminate(s.owner, s.by, spot, how);
            }
            let wide = arms.splash * HEX_WIDTH;
            let enemy = |o: u8| self.hostile(s.owner, o);
            let units = self.units.values().filter(|u| enemy(u.owner)).map(|u| Target::Unit(u.id));
            let buildings = self.buildings.values().filter(|b| enemy(b.owner)).map(|b| Target::Building(b.id));
            let near: Vec<(Target, f32)> = units
                .chain(buildings)
                .filter(|t| *t != s.target && self.can_hit(&arms, *t))
                .filter_map(|t| {
                    let far = self.point(t, spot)?.distance(spot) / wide;
                    (far <= 1.0).then(|| (t, self.class(t).map_or(0.0, |c| arms.hit(c)) * (1.0 - 0.6 * far)))
                })
                .collect();
            // Houses suffer as well, and are hit already if they were meant.
            let meant = matches!(s.target, Target::Ground(h) if self.map.is_house(h));
            self.hurt(&s);
            if !meant {
                self.shell_around(spot, wide, &Shot { damage: arms.hit(Class::Building), splash: None, ..s });
            }
            for (target, damage) in near {
                self.hurt(&Shot { target, damage, spot, from: Hex::from_plane(spot), splash: None, ..s });
            }
        }
    }

    /// Something takes the damage of a shot, and may be gone after that.
    fn hurt(&mut self, s: &Shot) {
        let (owner, at, name, health) = match s.target {
            Target::Unit(id) => {
                let Some(u) = self.units.get(&id) else { return };
                let kept = 1.0 - self.cover(u);
                let u = self.units.get_mut(&id).unwrap();
                u.vitals.health = (u.vitals.health - s.damage * kept).max(0.0);
                if s.damage > 0.0 {
                    u.hit = self.time;
                }
                (u.owner, u.hex, self.base.unit(&u.def).map(|d| d.name.clone()), u.vitals.health)
            }
            Target::Building(id) => {
                let Some(b) = self.buildings.get_mut(&id) else { return };
                b.health = (b.health - s.damage).max(0.0);
                (b.owner, b.at, self.base.building(&b.def).map(|d| d.name.clone()), b.health)
            }
            Target::Ground(h) => {
                self.batter(h, s.damage);
                return self.shell_house(h, s);
            }
        };
        let name = name.unwrap_or_default();
        if let Target::Unit(id) = s.target
            && !self.allied(owner, s.owner)
            // Nobody runs across the map after whoever pressed the button.
            && !matches!(s.round, Round::Orbital | Round::Nuclear | Round::Radiation | Round::Emp)
        {
            self.rouse(id, self.carrier(s.by), s.from);
        }
        if health > 0.0 {
            let hub = matches!(s.target, Target::Building(id) if self.buildings[&id].node.hub);
            let launched = matches!(s.target, Target::Unit(id) if self.units[&id].home.is_some());
            let p = &mut self.players[owner as usize];
            let alarm = if hub { &mut p.hub_alarm } else { &mut p.alarm };
            if owner != s.owner && *alarm <= 0.0 && !launched && !p.ended {
                *alarm = ALARM;
                p.tell(Notice::Attack, say!("news.under_attack_at", name = name, q = at.q, r = at.r));
                let text = say!("news.under_attack_of", who = p.name, name = name, q = at.q, r = at.r);
                self.note(Event::Notice { kind: Notice::Attack, text });
            }
            return;
        }
        let (mut small, mut aboard) = (false, 0);
        let scores = match s.target {
            Target::Unit(id) => Self::counts(&self.units[&id]),
            Target::Building(id) => !self.buildings[&id].wall,
            Target::Ground(_) => false,
        };
        if scores && !self.allied(owner, s.owner) {
            self.credit(s.by);
        }
        let (id, tiles, spot) = match s.target {
            Target::Unit(id) => {
                let u = self.units.remove(&id).unwrap();
                small = u.home.is_some();
                self.wreck_unit(&u);
                if !self.allied(owner, s.owner) && u.armed && !small {
                    self.shake(owner, u.hex, s.from);
                }
                // Whoever can swim gets away, or fly if it was in the air; the others
                // go down with it.
                for (i, mut c) in u.cargo.into_iter().enumerate() {
                    if u.kind == Kind::Vehicle {
                        // Out of the wreck, worse for wear.
                        (c.at, c.hex, c.seat) = (u.at + stand(i as u32 + 1), u.hex, i as u32);
                        c.vitals.health *= WRECKED;
                        self.units.insert(c.id, c);
                    } else if let Some(how) = c.flies.filter(|_| u.kind == Kind::Flying) {
                        (c.at, c.hex, c.kind, c.speed) = (u.at, u.hex, Kind::Flying, how.speed);
                        self.units.insert(c.id, c);
                    } else if c.kind.swims() && u.kind != Kind::Flying {
                        (c.at, c.hex) = (u.at, u.hex);
                        self.units.insert(c.id, c);
                    } else {
                        aboard += 1;
                    }
                }
                (id, vec![], u.at)
            }
            Target::Building(id) => {
                let b = self.buildings.remove(&id).unwrap();
                self.wreck_building(&b);
                for h in &b.tiles {
                    self.occupied.remove(h);
                }
                self.rewire = true;
                // It may have decided the match: say so in the same breath.
                self.look = 0.0;
                (id, b.tiles, b.at.to_plane())
            }
            Target::Ground(_) => unreachable!(),
        };
        // Nobody needs to hear about each of the things of someone who is out.
        small |= self.players[owner as usize].ended;
        let loser = &self.players[owner as usize].name;
        let with = if aboard > 0 { say!("news.with_board", who = aboard) } else { String::new() };
        let lost = say!("news.lost", who = loser, what = crate::tech::a(&name), with = with);
        self.note(Event::Destroyed { id, tiles: tiles.clone(), at: spot.into(), building: !tiles.is_empty(), round: s.round, from: s.from.to_plane().into() });
        if !small {
            self.note(Event::Notice { kind: Notice::Kill, text: lost });
        }
        let team = self.players[owner as usize].team;
        for (i, p) in self.players.iter_mut().enumerate() {
            let mine = i as u8 == owner;
            if mine || p.sight.sees(at) || s.owner == i as u8 {
                p.known.remove(&id);
                let building = !tiles.is_empty();
                p.events.push(Event::Destroyed { id, tiles: tiles.clone(), at: spot.into(), building, round: s.round, from: s.from.to_plane().into() });
                let whose = if mine { "" } else if p.team == team { text("news.allied") } else { text("news.enemy") };
                if !small {
                    p.tell(if mine { Notice::Lost } else if p.team == team { Notice::Info } else { Notice::Kill }, say!("news.destroyed", whose = whose, name = name, with = with));
                }
            }
        }
    }

    fn assign_drones(&mut self) {
        for who in 0..self.players.len() as u8 {
            let tech = &self.players[who as usize].tech;
            let mut taken = HashSet::new();
            let mut idle = vec![];
            for u in self.units.values_mut().filter(|u| u.owner == who && tech.unit(&u.def).is_some_and(|d| d.builds)) {
                if u.job.is_some_and(|j| self.buildings.get(&j).is_none_or(|b| b.site.is_none())) {
                    u.job = None;
                }
                match u.job {
                    Some(j) => drop(taken.insert(j)),
                    None if u.path.is_empty() => idle.push((u.id, u.at)),
                    None => {}
                }
            }
            if idle.is_empty() {
                continue;
            }
            let open = |b: &&Building| b.owner == who && b.site.is_some_and(|s| !s.unaided) && !taken.contains(&b.id);
            let mut waiting: Vec<_> = self.buildings.values().filter(open).collect();
            waiting.sort_by(|a, b| a.placed.total_cmp(&b.placed));
            let waiting: Vec<_> = waiting.iter().map(|b| (b.id, b.at.to_plane())).collect();
            for (drone, site) in assign(&waiting, &idle) {
                self.units.get_mut(&drone).unwrap().job = Some(site);
            }
        }
    }

    /// Planes go straight on or bend their course, but never stop.
    fn glide(&mut self, dt: f32) {
        for u in self.units.values_mut().filter(|u| u.plane) {
            let ahead = |h: f32| Vec2::from_angle(-h).rotate(Vec2::NEG_Y);
            let edge = !self.map.contains(u.hex);
            let middle = Hex::from_offset(self.map.width / 2, self.map.height / 2).to_plane();
            let goal = if edge { Some(middle) } else { u.run.or(u.path.back().map(|h| h.to_plane())) };
            let top = u.top(&self.base.veterans) * HEX_WIDTH;
            let pace = u.velocity.length();
            let pace = pace + (if goal.is_some() { top } else { top * LOITER } - pace) * (1.0 - (-dt * 2.0).exp());
            let dir = ahead(u.heading);
            if let Some(goal) = goal {
                let to = goal - u.at;
                let round = pace / BANK;
                let side = if dir.perp_dot(to) > 0.0 { dir.perp() } else { -dir.perp() };
                // What is inside the bend can't be reached by it: go on a little first.
                let inside = (u.at + side * round).distance(goal) < round;
                let far = if u.run.is_some() { 3.0 } else { 1.6 };
                u.away = to.length() < round * far && (u.away || dir.dot(to) < 0.0);
                if !inside && !u.away {
                    u.heading = turn(u.heading, yaw(to), dt * BANK);
                }
                u.hold = None;
                if u.run.is_none() && !edge && to.length() < pace * dt + HEX_WIDTH {
                    u.halt();
                    u.hold = Some(goal);
                }
            } else {
                // Round and round, always by the left.
                let off = u.at - *u.hold.get_or_insert(u.at);
                let out = off.normalize_or(-dir.perp());
                let bend = ((off.length() - ROUND) / ROUND).clamp(-1.0, 1.0);
                u.heading = turn(u.heading, yaw(-out.perp() - out * bend), dt * 3.0 * BANK);
            }
            u.velocity = ahead(u.heading) * pace;
            let moved = u.velocity * dt;
            if goal.is_some() {
                u.vitals.travel(moved.length() / HEX_WIDTH);
            }
            u.at += moved;
            u.hex = Hex::from_plane(u.at);
        }
    }

    fn fly(&mut self, dt: f32) {
        self.glide(dt);
        // Whoever crashes into something keeps clear of nobody.
        let rams = |u: &Unit| u.attack.is_some() && self.weapons(u.id).any(|w| w.suicide);
        let ramming: HashSet<Id> = self.units.values().filter(|u| u.kind == Kind::Flying && rams(u)).map(|u| u.id).collect();
        let others: Vec<(Id, Vec2, f32)> =
            self.units.values().filter(|u| u.kind == Kind::Flying && !u.plane && !ramming.contains(&u.id)).map(|u| (u.id, u.at, room(u))).collect();
        for u in self.units.values_mut().filter(|u| u.kind == Kind::Flying && !u.plane) {
            let here = u.at;
            let site = u.job.and_then(|j| self.buildings.get(&j));
            u.working = false;
            let mut look = u.aim.map(|a| a - here);
            let target = if let Some(b) = site {
                // Circle the site slowly, facing it.
                let centre = b.at.to_plane();
                let ring = orbit(b.node.footprint);
                let away = (here - centre).normalize_or(Vec2::Y);
                u.working = here.distance(centre) < ring + 0.5;
                if u.working {
                    look = Some(centre - here);
                }
                centre + Vec2::from_angle(if u.working { 0.35 } else { 0.0 }).rotate(away) * ring
            } else {
                u.path.back().map_or(here, |h| h.to_plane())
            };

            // Fly there, slowing down on arrival; long steps must not overshoot.
            let to = target - here;
            let top = u.top(&self.base.veterans) * HEX_WIDTH * if u.working { 0.3 } else { 1.0 };
            let want = (to * 2.5).clamp_length_max(top);
            u.velocity = u.velocity.lerp(want, 1.0 - (-dt * 4.0).exp());
            let mut moved = (u.velocity * dt).clamp_length_max(to.length().max(1e-4));
            // Hovering and circling a site are free; travelling is not.
            if !u.working {
                u.vitals.travel(moved.length() / HEX_WIDTH);
            }
            // Keep clear of other flyers.
            let mine = room(u);
            for (_, p, room) in others.iter().filter(|o| o.0 != u.id && !ramming.contains(&u.id)) {
                let (gap, clear) = (here - *p, room + mine);
                if gap.length() < clear {
                    let push = gap.normalize_or(Vec2::from_angle(u.id as f32));
                    moved += push * (clear - gap.length()) * (dt * 2.5).min(0.5);
                }
            }
            u.at = here + moved;
            let look = look.unwrap_or(u.velocity);
            if look.length() > 0.15 {
                u.heading = turn(u.heading, yaw(look), dt * 5.0);
            }
            u.hex = Hex::from_plane(u.at);
            if site.is_none() && !u.path.is_empty() && u.at.distance(target) < 0.12 {
                u.halt();
            }
        }
    }

    /// Work out who is linked to a hub, whenever a building is finished or destroyed.
    fn update_network(&mut self) {
        self.rewire = false;
        for who in 0..self.players.len() as u8 {
            let p = &mut self.players[who as usize];
            let mine = || self.buildings.values().filter(|b| b.owner == who && b.site.is_none() && !b.stunned());
            let (ids, nodes): (Vec<Id>, Vec<Node>) = mine().filter(|b| b.linked).map(|b| (b.id, b.node)).unzip();
            for (id, link) in ids.iter().zip(relay::network(&nodes, p.tech.relay_range)) {
                let b = self.buildings.get_mut(id).unwrap();
                b.online = link != Link::Offline;
                b.link = if let Link::To(i) = link { Some(nodes[i].lens) } else { None };
            }
        }
        for b in self.buildings.values_mut().filter(|b| b.stun > 0.0) {
            (b.online, b.link) = (false, None);
        }
        for b in self.buildings.values_mut().filter(|b| !b.linked) {
            b.online = b.site.is_none();
        }
    }

    fn update_economy(&mut self, dt: f32) {
        let power = self.sky.now.power(&self.base.storm);
        let mut dug = vec![];
        for (who, p) in self.players.iter_mut().enumerate() {
            let mut owned: BTreeMap<String, u32> = BTreeMap::new();
            let (mut plants, mut mines) = (vec![], vec![]);
            for b in self.buildings.values().filter(|b| b.owner == who as u8 && b.online) {
                let Some(def) = p.tech.building(&b.def) else { continue };
                // An empty mine has nothing to do, and costs nothing.
                if !b.idle() && (def.site != Site::Ore || b.ore_tiles > 0) {
                    if def.per_ore > 0.0 {
                        mines.push((plants.len(), b.id));
                    }
                    plants.push(Plant { def, ore_tiles: b.ore_tiles });
                }
                *owned.entry(b.def.clone()).or_default() += 1;
            }
            p.economy.owned = owned;
            let rates = p.economy.tick(&plants, power, dt);
            dug.extend(mines.into_iter().map(|(i, id)| (id, rates[i] * dt)));
            if p.economy.power < 0.995 {
                if self.time - p.short > FORGET {
                    p.tell(Notice::Info, text("news.energy_has_run_short"));
                }
                p.short = self.time;
            }
            if p.economy.full(Stock::STEEL) && self.time - p.full > FULL {
                p.full = self.time;
                p.tell(Notice::Info, text("news.there_no_room_for_more"));
            }
        }
        for (id, work) in dug {
            self.dig(id, work);
        }
    }

    /// A mine takes ore out of the ground, evenly from all the tiles it reaches, as much
    /// as it makes in so many seconds. Better drills get more out of the same ore.
    fn dig(&mut self, mine: Id, work: f32) {
        let b = &self.buildings[&mine];
        let (at, owner, told) = (b.at, b.owner as usize, b.low);
        let Some(def) = self.base.building(&b.def) else { return };
        let reach = at.spiral(1);
        let full: Vec<Hex> = reach.into_iter().filter(|h| self.ore.get(h).is_some_and(|o| o.1 > 0.0)).collect();
        if full.is_empty() {
            return;
        }
        let pace = def.makes.ore + def.per_ore * full.len() as f32;
        let each = pace * work / full.len() as f32;
        let (name, mut left, mut emptied) = (def.name.clone(), 0.0, vec![]);
        for h in full {
            let o = self.ore.get_mut(&h).unwrap();
            o.1 = (o.1 - each).max(0.0);
            left += o.1;
            if o.1 == 0.0 {
                emptied.push(h);
            }
        }
        if !told && left > 0.0 && left < pace * self.base.ore.low {
            self.buildings.get_mut(&mine).unwrap().low = true;
            self.players[owner].tell(Notice::Info, say!("news.at_running_out_ore", name = name, q = at.q, r = at.r));
        }
        // The map has it no more, and all mines around notice.
        for h in emptied {
            if let Some(t) = self.map.get_mut(h) {
                t.ore = false;
            }
            for b in self.buildings.values_mut().filter(|b| b.ore_tiles > 0 && b.at.distance(h) <= 1) {
                b.ore_tiles = ore_near(&self.map, b.at);
                if b.ore_tiles == 0
                    && b.site.is_none()
                    && let Some(def) = self.base.building(&b.def).filter(|d| d.site == Site::Ore)
                {
                    self.players[b.owner as usize].tell(Notice::Info, say!("news.at_has_no_ore", def = def.name, q = b.at.q, r = b.at.r));
                }
            }
        }
    }

    /// What is left on a tile, in percent. Nothing only if it is all gone.
    fn ore_views(&self) -> impl Iterator<Item = (Hex, u8)> {
        self.ore.iter().filter(|(_, (all, left))| left < all).map(|(h, (all, left))| (*h, (left / all * 100.0).ceil() as u8))
    }

    /// Units charge near a linked relay post of their side (every building has
    /// one), from the base's energy. There is no other way to get energy back.
    fn recharge(&mut self, dt: f32) {
        everybody(&mut self.units, |u, at| {
            u.charging = false;
            let p = &mut self.players[u.owner as usize];
            let Some(def) = p.tech.unit(&u.def).filter(|d| u.vitals.energy < d.energy) else { return };
            let near = reach(p.tech.recharge.range);
            let mut posts = self.buildings.values().filter(|b| b.owner == u.owner && b.online && b.linked && !b.stunned());
            if !posts.any(|b| b.node.lens.xz().distance(at) <= near) {
                return;
            }
            let given = (p.tech.recharge.rate * dt).min(def.energy - u.vitals.energy).min(p.economy.spare_energy());
            if given > 0.0 {
                u.charging = true;
                u.vitals.energy += given;
                p.economy.stock.energy -= given;
                p.economy.net.energy -= given / dt;
            }
        });
    }

    /// Supply depots reload the units around them, for steel. A depot needs its
    /// relay link, and slows down when the base is short of energy or water.
    fn resupply(&mut self, dt: f32) {
        // Those that drive along, too.
        let carts = self.units.values().filter(|u| !u.stunned()).filter_map(|u| Some((u.owner, u.at, self.base.unit(&u.def)?.supply.clone()?)));
        let carts: Vec<(u8, Vec2, Supply)> = carts.collect();
        everybody(&mut self.units, |u, at| {
            u.loading = false;
            let p = &mut self.players[u.owner as usize];
            let Some((def, max)) = p.tech.unit(&u.def).filter(|d| d.launches.is_none() && u.home.is_none()).and_then(|d| Some((d, d.ammo?))) else { return };
            if u.vitals.ammo.is_none_or(|n| n >= max) {
                return;
            }
            // For a round, or for a mine.
            let price = def.weapon.as_ref().map(|w| w.steel).or_else(|| Some(p.tech.unit(def.lays.as_ref()?)?.cost.steel)).unwrap_or(0.0);
            let supply = self.buildings.values().filter(|b| b.owner == u.owner && b.online && !b.idle()).find_map(|b| {
                let s = p.tech.building(&b.def)?.supply.as_ref().filter(|s| s.serves(u.kind))?;
                (b.at.to_plane().distance(at) <= reach(s.range)).then_some(p.economy.power * p.economy.flow / s.full_load)
            });
            let cart = carts.iter().find(|(o, c, s)| *o == u.owner && s.serves(u.kind) && c.distance(at) <= reach(s.range)).map(|c| 1.0 / c.2.full_load);
            let Some(rate) = supply.into_iter().chain(cart).reduce(f32::max) else { return };
            let rounds = max as f32 * rate * dt;
            let paid = u.vitals.load(rounds, max, price, p.economy.stock.steel);
            if paid > 0.0 {
                u.loading = true;
                p.economy.stock.steel -= paid;
                p.economy.net.steel -= paid / dt;
            }
        });
    }

    fn construct(&mut self, dt: f32) {
        let mut finished = vec![];
        for b in self.buildings.values_mut().filter(|b| b.stun <= 0.0) {
            let Some(site) = &mut b.site else { continue };
            site.builders = self.units.values().filter(|u| u.working && u.job == Some(b.id)).count() as u32;
            let speed = if site.unaided { 1.0 } else { site.builders as f32 };
            let step = (dt * speed).min(site.total - site.progress);
            site.progress += step;
            let max = self.players[b.owner as usize].tech.building(&b.def).unwrap().health;
            b.health = (b.health + max * (1.0 - FRAME) * step / site.total).min(max);
            if site.progress >= site.total {
                b.site = None;
                finished.push(b.id);
            }
        }
        if finished.is_empty() {
            return;
        }
        self.update_network();
        for id in finished {
            let b = &self.buildings[&id];
            let drones = self.scene(b.owner).drones;
            if self.base.building(&b.def).is_some_and(|d| d.strike.is_some()) {
                self.warn_of(id);
            }
            let b = &self.buildings[&id];
            let p = &mut self.players[b.owner as usize];
            let name = p.tech.building(&b.def).unwrap().name.clone();
            if !b.online {
                p.tell(Notice::Built, say!("news.out_relay_range_offline", name = name));
                continue;
            }
            // Announce what this unlocks.
            let mut owned = p.economy.owned.clone();
            *owned.entry(b.def.clone()).or_default() += 1;
            let news: Vec<&str> = p
                .tech
                .buildings
                .iter()
                .filter(|d| d.placeable && d.requires.contains(&b.def) && p.tech.building_locked_by(&d.id).is_none())
                .filter(|d| !p.tech.missing(d, &p.economy.owned).is_empty() && p.tech.missing(d, &owned).is_empty())
                .map(|d| d.name.as_str())
                .collect();
            let text = if drones == 0 {
                say!("news.ready_build_builder_drone", name = name)
            } else if news.is_empty() {
                say!("news.complete", name = name)
            } else {
                say!("news.complete_unlocked", name = name, news = news.join(", "))
            };
            p.tell(Notice::Built, text);
        }
    }

    fn produce(&mut self, dt: f32) {
        let busy: Vec<Id> = self.buildings.values().filter(|b| b.online && !b.idle() && !b.queue.is_empty()).map(|b| b.id).collect();
        for id in busy {
            let b = self.buildings.get_mut(&id).unwrap();
            let p = &mut self.players[b.owner as usize];
            let item = b.queue[0].clone();
            let Some((name, _, total)) = p.tech.item(&item) else {
                b.queue.pop_front();
                continue;
            };
            let name = name.to_string();
            b.progress = (b.progress + dt * p.economy.power).min(total);
            if b.progress < total {
                continue;
            }
            if p.tech.research(&item).is_some() {
                b.queue.pop_front();
                b.progress = 0.0;
                let owner = b.owner;
                self.finish_research(owner, &item);
                continue;
            }
            // Out of the door, down the slipway or off the pad.
            let b = &self.buildings[&id];
            let (owner, base) = (b.owner, b.at.to_plane());
            let def = p.tech.building(&b.def).unwrap().clone();
            let kind = p.tech.unit(&item).unwrap().kind;
            let turned = facing(&self.map, &def, b.at);
            let taken: HashSet<Hex> = self.units.values().map(|u| u.hex).collect();
            let free = |h: Hex| !self.occupied.contains_key(&h) && !taken.contains(&h);
            // Without room outside it waits.
            let Some(h) = rollout_spot(&self.map, kind, &def, b.at, free) else { continue };
            let from = base + (turned * Vec3::from(def.exit)).xz();
            let unit = self.spawn_unit(owner, &item, h);
            let u = self.units.get_mut(&unit).unwrap();
            u.at = from;
            u.heading = yaw(h.to_plane() - from);
            u.go([h]);
            // On from there, unless it is one that looks for work by itself.
            if let Some(to) = self.buildings[&id].rally.filter(|_| !self.base.unit(&item).is_some_and(|d| d.builds)) {
                let sent = self.order_move(owner, &[unit], to).is_ok();
                let u = self.units.get_mut(&unit).unwrap();
                if !sent || u.path.is_empty() {
                    u.go([h]);
                } else if u.path.front() != Some(&h) {
                    u.path.push_front(h);
                }
            }
            let b = self.buildings.get_mut(&id).unwrap();
            b.queue.pop_front();
            b.progress = 0.0;
            self.players[owner as usize].tell(Notice::Ready, say!("news.ready", name = name));
        }
    }

    /// New units come out improved; those already in the field get the
    /// difference here.
    fn finish_research(&mut self, who: u8, id: &str) {
        let p = &mut self.players[who as usize];
        let before = p.tech.units.clone();
        p.tech.complete(id);
        everybody(&mut self.units, |u, _| {
            if u.owner != who {
                return;
            }
            let old = before.iter().find(|d| d.id == u.def);
            let (Some(old), Some(new)) = (old, p.tech.unit(&u.def)) else { return };
            u.vitals.upgrade(old, new);
            u.speed = u.flies.filter(|_| u.kind == Kind::Flying).map_or(new.speed, |f| f.speed);
        });
        let def = p.tech.research(id).unwrap();
        let text = say!("news.researched", def = def.name, effect = p.tech.effect(def));
        p.tell(Notice::Research, text);
    }

    /// Without buildings and without an MCV to start over, a player is out.
    /// The last one left wins.
    fn settle(&mut self) {
        if self.over.is_some() {
            return;
        }
        for (who, p) in self.players.iter_mut().enumerate() {
            // The hub decides, or the MCV that will become one.
            let can_deploy = |u: &Unit| p.tech.unit(&u.def).is_some_and(|d| d.deploys_into.is_some());
            let hub = |b: &Building| p.tech.building(&b.def).is_some_and(|d| d.hub);
            let alive = self.buildings.values().any(|b| b.owner == who as u8 && hub(b))
                || self.units.values().any(|u| u.owner == who as u8 && can_deploy(u));
            p.out |= !alive;
        }
        if self.players.len() < 2 {
            return;
        }
        let gone: Vec<u8> = (0..self.players.len() as u8).filter(|i| self.players[*i as usize].out && !self.players[*i as usize].ended).collect();
        for who in &gone {
            self.players[*who as usize].ended = true;
            self.let_go(*who);
            self.doom(*who);
        }
        let mut left: Vec<u8> = self.players.iter().filter(|p| !p.out).map(|p| p.team).collect();
        left.sort();
        left.dedup();
        let scored = self.scored().filter(|t| left.contains(t));
        if left.len() > 1 {
            for who in gone {
                let name = self.players[who as usize].name.clone();
                for (i, p) in self.players.iter_mut().enumerate() {
                    if i as u8 == who {
                        p.tell(Notice::Match, text("news.are_out_match_can"));
                    } else {
                        p.tell(Notice::Match, say!("news.out_match", name = name));
                    }
                }
                self.note(Event::Notice { kind: Notice::Match, text: say!("news.out_match", name = name) });
            }
            if scored.is_none() {
                return;
            }
        }
        let winner = scored.or(left.first().copied());
        self.over = Some(winner);
        for p in &mut self.players {
            p.tell(Notice::Match, if Some(p.team) == winner { if scored.is_some() { text("news.victory_hold_ground") } else { text("news.victory_enemy_beaten") } } else { text("news.defeat") });
        }
        let names: Vec<&str> = self.players.iter().filter(|p| Some(p.team) == winner).map(|p| p.name.as_str()).collect();
        let text = if names.is_empty() { text("news.draw").into() } else { say!("news.won_match", names = names.join(text("words.and"))) };
        self.note(Event::Notice { kind: Notice::Match, text });
    }

    /// Everything that such a player has left is going to blow up, one after the other.
    fn doom(&mut self, who: u8) {
        for u in self.units.values_mut().filter(|u| u.owner == who) {
            u.give_up();
            u.halt();
            u.aim = None;
        }
        for b in self.buildings.values_mut().filter(|b| b.owner == who) {
            b.queue.clear();
            if let Some(g) = &mut b.gun {
                (g.target, g.aim, g.order) = (None, None, None);
            }
        }
        let units = self.units.values().filter(|u| u.owner == who).map(|u| Target::Unit(u.id));
        let all: Vec<Target> = units.chain(self.buildings.values().filter(|b| b.owner == who).map(|b| Target::Building(b.id))).collect();
        for t in all {
            self.doomed.push((self.luck.random_range(0.15..3.2), t));
        }
    }

    /// Blow up what is due of it.
    fn perish(&mut self, dt: f32) {
        if self.doomed.is_empty() {
            return;
        }
        self.doomed.iter_mut().for_each(|d| d.0 -= dt);
        let due: Vec<Target> = self.doomed.extract_if(.., |d| d.0 <= 0.0).map(|d| d.1).collect();
        for target in due {
            let (Some(owner), Some(at)) = (self.owner(target), self.point(target, Vec2::ZERO)) else { continue };
            let from = Hex::from_plane(at);
            self.hurt(&Shot { left: 0.0, owner, by: target, from, target, damage: ALL, round: Round::Bomb, spot: at, splash: None });
        }
        if self.doomed.is_empty() {
            // Whoever got out of something, or was still on the way.
            let ended = |o: u8| self.players[o as usize].ended;
            let units = self.units.values().filter(|u| ended(u.owner)).map(|u| (0.3, Target::Unit(u.id)));
            self.doomed = units.chain(self.buildings.values().filter(|b| ended(b.owner)).map(|b| (0.3, Target::Building(b.id)))).collect();
        }
    }

    /// Its whole team is out.
    fn beaten(&self, who: u8) -> bool {
        self.players.len() > 1 && self.players.iter().all(|p| p.out || p.team != self.players[who as usize].team)
    }

    // --- what players see -------------------------------------------------------

    fn look_around(&mut self) {
        let jams = self.units.values().filter(|u| !u.stunned()).filter_map(|u| Some((u.owner, u.hex, self.base.unit(&u.def)?.jams)));
        self.jams = jams.filter(|j| j.2 > 0 && !self.players[j.0 as usize].out).collect();
        let loud = |o: u8| !self.players[o as usize].out;
        let units = self.units.values().filter(|u| u.vitals.energy > 0.0 && !u.stunned()).filter_map(|u| Some((u.owner, Target::Unit(u.id), u.hex, self.base.unit(&u.def)?.suppresses)));
        let on = |b: &&Building| b.online && !b.idle() && self.players[b.owner as usize].economy.power > 0.05;
        let turrets = self.buildings.values().filter(on).filter_map(|b| Some((b.owner, Target::Building(b.id), b.at, self.base.building(&b.def)?.suppresses)));
        self.waves = units.chain(turrets).filter(|w| w.3 > 0 && loud(w.0)).collect();
        for b in self.buildings.values_mut().filter(|b| !b.online || b.idle()) {
            b.wave = None;
        }
        for who in 0..self.players.len() {
            let own = who as u8;
            let p = &self.players[who];
            // Allies see the same, and nothing else is shared.
            let ours = |o: u8| self.allied(o, own) && (o == own || !self.players[o as usize].out);
            let tech = |o: u8| &self.players[o as usize].tech;
            let eyes = self.units.values().filter(|u| ours(u.owner)).map(|u| (u.hex, tech(u.owner).unit(&u.def).map_or(0, |d| d.sight), u.kind == Kind::Flying));
            let posts = self.buildings.values().filter(|b| ours(b.owner));
            let posts = posts.map(|b| (b.at, building_sight(tech(b.owner), &b.def, b.site.is_none()), false));
            let eyes: Vec<Eye> = eyes.chain(posts).map(|(at, far, flies)| Eye { at, far: self.sky.now.sight(&self.base.storm, far), flies }).collect();
            let all = self.revealed || self.beaten(own);
            let surveyed = self.surveyed(own);
            let open = if all || surveyed { Sight::all(&self.map) } else { Sight::new(&self.map, eyes.iter().copied()) };
            // Where an enemy jams, one sees only what is close by.
            let (mut sight, mut jammed) = (open.clone(), vec![]);
            if !all && self.jams.iter().any(|j| !self.allied(j.0, own)) {
                let near = Sight::new(&self.map, eyes.iter().map(|e| Eye { far: e.far.min(self.base.jamming.sight), ..*e }));
                let zones = self.jams.iter().filter(|j| !self.allied(j.0, own)).flat_map(|j| j.1.spiral(j.2));
                jammed = sight.hide(zones.filter(|h| !near.sees(*h)));
            }

            let deep: Vec<&Unit> = self.units.values().filter(|u| !self.allied(u.owner, own) && (u.kind == Kind::Mine || self.submerged(u))).collect();
            let hears = |u: &&&Unit| {
                let near = |at: Hex, far: i32| at.distance(u.hex) <= far;
                if u.kind == Kind::Mine {
                    // Once found, it isn't lost again.
                    return p.heard.contains(&u.id) || self.units.values().any(|o| ours(o.owner) && near(o.hex, tech(o.owner).unit(&o.def).map_or(-1, |d| if d.detects > 0 { d.detects } else { -1 })));
                }
                self.units.values().any(|o| ours(o.owner) && !o.stunned() && near(o.hex, tech(o.owner).unit(&o.def).map_or(1, |d| d.sonar.max(1))))
                    || self.buildings.values().any(|b| ours(b.owner) && b.site.is_none() && !b.stunned() && near(b.at, tech(b.owner).building(&b.def).map_or(0, |d| d.sonar)))
            };
            let heard: HashSet<Id> = deep.iter().filter(hears).map(|u| u.id).collect();
            let under: HashSet<Id> = deep.iter().filter(|u| !all && u.loud <= self.time && !heard.contains(&u.id)).map(|u| u.id).collect();

            // Remember enemy buildings; forget those that turn out to be gone.
            let mut known = std::mem::take(&mut self.players[who].known);
            // Super weapons show up on every map, from when they are finished.
            let grave = |b: &str| self.base.building(b).is_some_and(|d| d.strike.is_some());
            known.retain(|id, b| self.buildings.contains_key(id) || !grave(&b.def) && !b.tiles.iter().any(|h| sight.sees(*h)));
            for b in self.buildings.values().filter(|b| b.owner != own && b.site.is_none() && grave(&b.def)) {
                known.entry(b.id).or_insert_with(|| self.building_view(b, false));
            }
            known.values_mut().for_each(|b| (b.seen, b.aim) = (false, None));
            let mut news = vec![];
            for b in self.buildings.values().filter(|b| b.owner != own && b.tiles.iter().any(|h| sight.sees(*h))) {
                let first = known.insert(b.id, self.building_view(b, false)).is_none();
                if first && b.tiles.len() > 1 && !all && !surveyed && !self.allied(b.owner, own) {
                    news.push((self.base.building(&b.def).map(|d| d.name.clone()), b.at));
                }
            }
            let now = self.time;
            let mut watched = std::mem::take(&mut self.players[who].watched);
            watched.retain(|id, seen| now - *seen < FORGET && self.units.contains_key(id));
            for u in self.units.values().filter(|u| !all && !self.allied(u.owner, own) && u.home.is_none() && { let flies = u.kind == Kind::Flying; sight.shows(u.hex, flies) || open.shows(u.hex, flies) && self.hums(u) } && !under.contains(&u.id)) {
                if watched.insert(u.id, now).is_none() && !surveyed {
                    news.push((self.base.unit(&u.def).map(|d| d.name.clone()), u.hex));
                }
            }
            let left: Vec<(Hex, u8)> = self.ore_views().filter(|(h, _)| sight.sees(*h)).collect();
            let p = &mut self.players[who];
            p.ore.extend(left);
            p.felled.extend(self.felled.iter().filter(|h| sight.sees(**h)));
            p.ruined.extend(self.ruined.iter().filter(|h| sight.sees(**h)));
            if let Some((name, at)) = news.first() {
                let more = if news.len() > 1 { say!("news.more", news = news.len() - 1) } else { String::new() };
                p.tell(Notice::Spotted, say!("news.enemy_spotted_at", name = name.as_deref().unwrap_or(text("words.unit")), more = more, q = at.q, r = at.r));
            }
            (p.sight, p.known, p.watched, p.heard) = (sight, known, watched, heard);
            (p.open, p.jammed) = (open, jammed);
        }
    }

    fn building_view(&self, b: &Building, own: bool) -> BuildingView {
        BuildingView {
            id: b.id,
            owner: b.owner,
            def: b.def.clone(),
            at: b.at,
            tiles: b.tiles.clone(),
            ground: b.ground,
            health: b.health,
            online: b.online,
            off: b.off,
            stunned: b.stun > 0.0,
            lens: b.node.lens.into(),
            link: b.link.map(Into::into),
            aim: b.gun.and_then(|g| g.aim).or(b.wave).map(Into::into),
            site: b.site,
            work: own.then(|| WorkView { queue: b.queue.iter().cloned().collect(), progress: b.progress, rally: b.rally }),
            charge: own.then_some(b.charge).filter(|_| b.site.is_none() && self.base.building(&b.def).is_some_and(|d| d.strike.is_some())),
            seen: true,
        }
    }

    /// Is somebody about to go on board?
    fn boarded(&self, id: Id) -> bool {
        self.units.values().any(|u| u.boarding == Some(id))
    }

    fn unit_view(&self, u: &Unit, own: bool) -> UnitView {
        UnitView {
            id: u.id,
            owner: u.owner,
            def: u.def.clone(),
            kind: u.kind,
            hex: u.hex,
            at: u.at.into(),
            heading: u.heading,
            health: u.vitals.health,
            whole: self.players[u.owner as usize].tech.unit(&u.def).map_or(u.vitals.health, |d| d.health),
            moving: !u.path.is_empty() || u.job.is_some() && !u.working,
            aim: u.aim.or_else(|| self.point(u.mending.filter(|_| u.scrap.is_some())?, u.at)).map(Into::into),
            gunner: u.gunner.and_then(|g| g.aim).map(Into::into),
            under: self.submerged(u),
            low: u.kind == Kind::Flying && u.path.is_empty() && (u.unloading || self.boarded(u.id)),
            pinned: self.suppressed(u),
            stunned: u.stunned(),
            cover: self.in_cover(u),
            level: u.level,
            building: u.job.filter(|_| u.working),
            mending: u.mending.and_then(|t| self.point(t, u.at)).map(Into::into),
            own: own.then(|| Orders {
                energy: u.vitals.energy,
                ammo: u.vitals.ammo,
                path: u.path.iter().copied().collect(),
                attack: u.attack.map(|a| a.target),
                stance: u.stance,
                fleeing: u.fleeing.is_some(),
                job: u.job,
                charging: u.charging,
                loading: u.loading,
                cargo: u.cargo.iter().map(|c| Passenger { def: c.def.clone(), health: c.vitals.health, ammo: c.vitals.ammo }).collect(),
                boarding: u.boarding,
                laying: u.laying.iter().copied().collect(),
                jammed: self.jammed(u),
                scrap: u.scrap,
                kills: u.kills,
            }),
        }
    }

    /// Everything `who` may know. Once the match is over, that is everything.
    pub fn view(&self, who: u8) -> View {
        let p = &self.players[who as usize];
        let all = self.over.is_some() || self.beaten(who);
        let units = self.units.values().filter(|u| all || self.spots(who, u));
        let mut buildings: Vec<BuildingView> =
            self.buildings.values().filter(|b| all || b.owner == who).map(|b| self.building_view(b, b.owner == who)).collect();
        if !all {
            buildings.extend(p.known.values().cloned());
            buildings.sort_by_key(|b| b.id);
        }
        let mut done: Vec<String> = p.tech.done.iter().cloned().collect();
        done.sort();
        View {
            you: who,
            players: self.players.iter().map(Player::info).collect(),
            time: self.time,
            speed: self.speed,
            revealed: self.revealed || all || self.beaten(who),
            surveyed: self.surveyed(who),
            outcome: self.over.map(|winner| match winner {
                Some(w) if w == p.team => Outcome::Won,
                Some(_) => Outcome::Lost,
                None => Outcome::Draw,
            }),
            day: self.day,
            days: self.days,
            weather: self.sky.now,
            economy: p.economy.clone(),
            economies: vec![],
            done,
            units: units.map(|u| self.unit_view(u, u.owner == who)).collect(),
            buildings,
            wrecks: self.wreck_views(|h| all || p.sight.sees(h)),
            fallout: self.fallout_views(),
            posts: self.post_views(),
            points: self.score_views(),
            ore: if all { self.ore_views().collect() } else { p.ore.iter().map(|(h, left)| (*h, *left)).collect() },
            felled: if all { &self.felled } else { &p.felled }.iter().copied().collect(),
            ruined: if all { &self.ruined } else { &p.ruined }.iter().copied().collect(),
            battered: self.battered(|h| all || p.sight.sees(h)),
            jammed: if all { vec![] } else { p.jammed.clone() },
        }
    }

    /// Everything, for someone who only watches.
    pub fn view_all(&self) -> View {
        View {
            you: WATCHER,
            players: self.players.iter().map(Player::info).collect(),
            time: self.time,
            speed: self.speed,
            revealed: true,
            surveyed: false,
            outcome: self.over.map(|winner| winner.map_or(Outcome::Draw, Outcome::WonBy)),
            day: self.day,
            days: self.days,
            weather: self.sky.now,
            economy: Economy { power: 1.0, flow: 1.0, ..Default::default() },
            economies: self.players.iter().map(|p| p.economy.clone()).collect(),
            done: vec![],
            units: self.units.values().map(|u| self.unit_view(u, true)).collect(),
            buildings: self.buildings.values().map(|b| self.building_view(b, true)).collect(),
            wrecks: self.wreck_views(|_| true),
            fallout: self.fallout_views(),
            posts: self.post_views(),
            points: self.score_views(),
            ore: self.ore_views().collect(),
            felled: self.felled.iter().copied().collect(),
            ruined: self.ruined.iter().copied().collect(),
            battered: self.battered(|_| true),
            jammed: vec![],
        }
    }

    /// What happened since the last time this was asked, for those who watch.
    pub fn take_record(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.record)
    }

    /// What happened since the last time this was asked.
    pub fn take_events(&mut self, who: u8) -> Vec<Event> {
        std::mem::take(&mut self.players[who as usize].events)
    }
}

/// Every unit and whoever is on board of it, and where that is.
fn everybody(units: &mut BTreeMap<Id, Unit>, mut f: impl FnMut(&mut Unit, Vec2)) {
    for u in units.values_mut() {
        let at = u.at;
        f(u, at);
        u.cargo.iter_mut().for_each(|c| f(c, at));
    }
}

/// Is the tile closed to such a unit of this player? Buildings are, except that
/// infantry can go into its own nests, and everybody through the walls of their team.
fn bars(occupied: &HashMap<Hex, Id>, buildings: &BTreeMap<Id, Building>, h: Hex, who: u8, team: u8, kind: Kind) -> bool {
    let nest = |b: &Building| kind.hides() && b.shelters > 0 && b.site.is_none();
    let open = |b: &Building| b.team == team && b.wall || b.owner == who && nest(b);
    occupied.get(&h).is_some_and(|b| !buildings.get(b).is_some_and(open))
}

/// Do sound waves get to them?
fn wavers(kind: Kind) -> bool {
    kind.on_foot() || kind == Kind::Vehicle
}

/// Do these share the places on a hex?
fn alike(a: Kind, b: Kind) -> bool {
    a == b || a.on_foot() && b.on_foot() || a.is_ship() && b.is_ship()
}

/// Where in a nest one of its places is, from the middle.
fn seat(i: u32, of: u32) -> Vec2 {
    Vec2::from_angle((i as f32 + 0.5) / of.max(1) as f32 * std::f32::consts::TAU) * 0.3
}

/// Where on an open hex one of the places is: the first has the middle.
fn stand(i: u32) -> Vec2 {
    if i == 0 { Vec2::ZERO } else { Vec2::from_angle(i as f32 * 2.4 + 0.4) * 0.5 }
}

/// Can a unit standing anywhere on this hex reach the target?
fn in_reach(h: Hex, target: Vec2, range: f32) -> bool {
    h.to_plane().distance(target) <= in_hexes(range) - 0.5
}

/// Weapons reach this far over the ground.
fn in_hexes(range: f32) -> f32 {
    (range + 0.3) * HEX_WIDTH
}

impl Unit {
    /// Where it stands. Aircraft get nothing from that.
    fn footing(&self) -> Option<Hex> {
        (self.kind != Kind::Flying).then_some(self.hex)
    }

    /// An EMP has stopped it.
    fn stunned(&self) -> bool {
        self.stun > 0.0
    }

    fn halt(&mut self) {
        self.path.clear();
        self.goal = None;
        self.marching = false;
        self.driving.reset();
    }

    /// Stop attacking, but not a march the player ordered.
    fn give_up(&mut self) {
        self.beyond = None;
        if self.attack.take().is_some() && !self.marching {
            self.halt();
        }
    }

    fn go(&mut self, steps: impl IntoIterator<Item = Hex>) {
        self.path = steps.into_iter().collect();
        self.goal = self.path.back().copied();
        self.shifting = false;
        self.driving.reset();
        self.choose_gear(None);
    }

    /// Where it stands, or will once it has arrived.
    fn stop(&self) -> Hex {
        self.path.back().copied().unwrap_or(self.hex)
    }
}

#[cfg(test)]
mod tests {
    mod beasts;
    mod driving;
    mod fights;
    mod crowds;
    mod heights;
    mod houses;
    mod posts;
    mod teams;
    mod veterans;
    use super::*;
    use crate::map::MapSettings;

    fn duel(seed: u64) -> Match {
        let map = GameMap::generate(MapSettings::new(seed));
        let players = ["Ann", "Bob"].iter().zip(&map.starts).map(|(n, s)| (n.to_string(), Faction::NeoAlliance, *s)).collect();
        Match::new(map, TechTree::embedded(), players)
    }

    /// A map with narrow places.
    fn canyon() -> GameMap {
        GameMap::drawn(include_str!("../testdata/canyon.txt"), vec![Hex::new(44, 16), Hex::new(0, 23)])
    }

    fn run(m: &mut Match, seconds: f32) {
        for _ in 0..(seconds * 10.0) as i32 {
            m.advance(0.1);
        }
    }

    fn unit(m: &Match, who: u8, def: &str) -> Id {
        m.units.values().find(|u| u.owner == who && u.def == def).unwrap_or_else(|| panic!("no {def}")).id
    }

    fn building(m: &Match, who: u8, def: &str) -> Id {
        m.buildings.values().find(|b| b.owner == who && b.def == def).unwrap_or_else(|| panic!("no {def}")).id
    }

    /// A finished hub for `who`, and plenty of everything.
    fn settled(m: &mut Match, who: u8) -> Id {
        let hub = m.order(who, &Command::Deploy { unit: unit(m, who, "mcv") }).unwrap().id.unwrap();
        run(m, 8.0);
        m.players[who as usize].economy.stock = Stock { water: 500.0, energy: 100.0, ore: 100.0, steel: 5000.0 };
        hub
    }

    fn notices(m: &mut Match, who: u8) -> Vec<(Notice, String)> {
        let events = m.take_events(who);
        events.into_iter().filter_map(|e| if let Event::Notice { kind, text } = e { Some((kind, text)) } else { None }).collect()
    }

    fn sites(m: &Match, who: u8, def: &str) -> Vec<Hex> {
        let at = m.buildings.values().find(|b| b.owner == who).unwrap().at;
        let scene = m.scene(who);
        let ok = |h: &Hex| scene.placement_from_menu(def, *h).is_ok() && scene.link_at(m.base.building(def).unwrap(), *h).is_some();
        at.spiral(16).into_iter().filter(ok).collect()
    }

    /// The whole opening for both players, each from their own start.
    #[test]
    fn both_players_can_build_up_to_steel() {
        for seed in [1, 2, 3] {
            let mut m = duel(seed);
            for who in [0, 1] {
                let hub = settled(&mut m, who);
                assert!(m.buildings[&hub].online && m.players[who as usize].economy.owned["hq"] == 1);
                let refused = m.order(who, &Command::Build { building: "windmill".into(), at: m.map.starts[who as usize], drones: vec![] });
                assert!(refused.unwrap_err().contains("Builder Drone"));
                m.order(who, &Command::Make { at: hub, item: "drone".into() }).unwrap();
                run(&mut m, 11.0);
                for def in ["pump", "mine", "steelworks"] {
                    let at = *sites(&m, who, def).first().unwrap_or_else(|| {
                        let scene = m.scene(who);
                        let mut why: BTreeMap<String, u32> = BTreeMap::new();
                        for h in m.map.starts[who as usize].spiral(16) {
                            *why.entry(scene.placement_from_menu(def, h).err().unwrap_or("no link".into())).or_default() += 1;
                        }
                        panic!("seed {seed}: nowhere for player {who}'s {def}: {why:?}")
                    });
                    let id = m.order(who, &Command::Build { building: def.into(), at, drones: vec![] }).unwrap().id.unwrap();
                    let mut left = 60;
                    while m.buildings[&id].site.is_some() && left > 0 {
                        m.players[who as usize].economy.stock.energy = 100.0;
                        run(&mut m, 1.0);
                        left -= 1;
                    }
                    assert!(m.buildings[&id].online, "seed {seed}: {def} should be up");
                }
            }
            // Neither pays for the other.
            m.players[0].economy.stock.energy = 100.0;
            let stock = m.players[1].economy.stock;
            m.order(0, &Command::Make { at: building(&m, 0, "hq"), item: "drone".into() }).unwrap();
            assert_eq!(m.players[1].economy.stock, stock);
        }
    }

    #[test]
    fn players_only_command_their_own() {
        let mut m = duel(4);
        let theirs = unit(&m, 1, "mcv");
        let to = m.map.starts[1].neighbor(0);
        assert!(m.order(0, &Command::Move { units: vec![theirs], to }).is_err());
        assert!(m.order(0, &Command::Deploy { unit: theirs }).is_err());
        let hub = settled(&mut m, 1);
        assert!(m.order(0, &Command::Make { at: hub, item: "drone".into() }).is_err());
        assert!(m.order(0, &Command::Cancel { at: hub }).is_err());
        assert!(m.order(1, &Command::Make { at: hub, item: "tank".into() }).is_err(), "a hub makes no tanks");
        assert!(m.order(1, &Command::Make { at: hub, item: "drone".into() }).is_ok());
    }

    #[test]
    fn mines_use_up_the_ore_around_them() {
        let mut m = duel(5);
        settled(&mut m, 0);
        m.spawn_unit(0, "drone", m.map.starts[0]);
        let at = sites(&m, 0, "mine")[0];
        let mine = m.put_up(0, "mine", at).unwrap();
        run(&mut m, 9.0);
        assert!(m.buildings[&mine].online);
        let around: Vec<Hex> = at.spiral(1).into_iter().filter(|h| m.ore.contains_key(h)).collect();
        assert_eq!(m.buildings[&mine].ore_tiles as usize, around.len());
        let sum = |m: &Match| around.iter().map(|h| m.ore[h].1).sum::<f32>();
        // Better drills make more of it.
        let plenty = |m: &mut Match| m.players[0].economy.stock = Stock { water: 500.0, energy: 400.0, ore: 0.0, steel: 500.0 };
        let mut dug = vec![];
        for drills in [false, true] {
            if drills {
                m.players[0].tech.complete("drills");
            }
            plenty(&mut m);
            let before = sum(&m);
            run(&mut m, 5.0);
            dug.push((before - sum(&m), m.players[0].economy.stock.ore));
        }
        assert!((dug[0].0 - dug[0].1).abs() < 0.5 && (dug[1].0 - dug[0].0).abs() < 0.5 && dug[1].1 > dug[0].1 * 1.25, "{dug:?}");
        // Without room for it, it stays in the ground.
        m.players[0].economy.stock.ore = m.players[0].economy.room.ore;
        run(&mut m, 0.5);
        let before = sum(&m);
        run(&mut m, 3.0);
        assert!(before - sum(&m) < 0.5);
        // Nearly the last of it.
        plenty(&mut m);
        around.iter().for_each(|h| m.ore.get_mut(h).unwrap().1 = 10.0);
        notices(&mut m, 0);
        run(&mut m, 60.0);
        let told = notices(&mut m, 0);
        assert!(told.iter().any(|n| n.1.contains("is running out of ore")) && told.iter().any(|n| n.1.contains("has no ore left")), "{told:?}");
        assert_eq!((sum(&m), m.buildings[&mine].ore_tiles), (0.0, 0));
        assert!(m.view(0).ore.iter().filter(|o| o.1 == 0).count() == around.len());
        assert!(m.view(1).ore.is_empty(), "nobody else has seen it");
        // It costs nothing now, and can go; but there is nothing for another.
        let hub = |m: &Match| m.base.buildings.iter().find(|b| b.hub).unwrap().makes.water;
        assert!(m.players[0].economy.net.water > hub(&m) - 0.1, "{:?}", m.players[0].economy.net);
        assert!(m.order(0, &Command::Cancel { at: mine }).unwrap().text.contains("taken down"));
        assert!(!m.buildings.contains_key(&mine) && !m.occupied.contains_key(&at));
        assert!(m.order(0, &Command::Build { building: "mine".into(), at, drones: vec![] }).is_err());
    }

    #[test]
    fn two_mines_share_what_is_between_them() {
        let mut m = duel(5);
        settled(&mut m, 0);
        m.spawn_unit(0, "drone", m.map.starts[0]);
        let all = sites(&m, 0, "mine");
        let (a, b) = all.iter().flat_map(|a| all.iter().map(move |b| (*a, *b))).find(|(a, b)| a.distance(*b) == 1).unwrap();
        for at in [a, b] {
            m.put_up(0, "mine", at).unwrap();
        }
        run(&mut m, 9.0);
        m.players[0].economy.stock = Stock { water: 500.0, energy: 400.0, ore: 0.0, steel: 500.0 };
        let sum = |m: &Match| m.ore.values().map(|o| o.1).sum::<f32>();
        let before = sum(&m);
        run(&mut m, 5.0);
        let (dug, got) = (before - sum(&m), m.players[0].economy.stock.ore);
        assert!((dug - got).abs() < 1.0, "{dug} {got}");
    }

    #[test]
    fn enemies_are_hidden_until_something_sees_them() {
        let mut m = duel(5);
        let hub = settled(&mut m, 1);
        let v = m.view(0);
        assert!(v.units.iter().all(|u| u.owner == 0) && v.buildings.is_empty(), "nothing in sight yet");
        assert!(notices(&mut m, 0).is_empty(), "no word of what can't be seen");
        assert!(m.order(0, &Command::Attack { units: vec![unit(&m, 0, "mcv")], target: Target::Building(hub) }).unwrap_err().contains("see"));

        // Put a scout beside it.
        let near = m.map.starts[1] + crate::hex::DIRECTIONS[0] * 4;
        let scout = m.spawn_unit(0, "gatling_drone", near);
        run(&mut m, 0.5);
        let v = m.view(0);
        let seen = v.buildings.iter().find(|b| b.id == hub).expect("the hub is in sight");
        assert!(seen.seen && seen.owner == 1 && seen.work.is_none(), "its queue is the enemy's business");
        assert!(notices(&mut m, 0).iter().any(|n| n.0 == Notice::Spotted));

        // Out of sight it is remembered; units are not.
        let drone = m.spawn_unit(1, "drone", near);
        run(&mut m, 0.5);
        assert!(m.view(0).units.iter().any(|u| u.id == drone && u.own.is_none()));
        m.units.remove(&scout);
        run(&mut m, 0.5);
        let v = m.view(0);
        assert!(v.buildings.iter().any(|b| b.id == hub && !b.seen) && !v.units.iter().any(|u| u.id == drone));

        // Destroyed meanwhile: only noticed on the next visit.
        let b = m.buildings.remove(&hub).unwrap();
        b.tiles.iter().for_each(|h| {
            m.occupied.remove(h);
        });
        m.spawn_unit(1, "mcv", near);
        run(&mut m, 0.5);
        assert!(m.view(0).buildings.iter().any(|b| b.id == hub));
        m.spawn_unit(0, "gatling_drone", near);
        run(&mut m, 0.5);
        assert!(!m.view(0).buildings.iter().any(|b| b.id == hub));
    }

    #[test]
    fn losing_everything_loses_the_match() {
        let mut m = duel(6);
        let hub = settled(&mut m, 1);
        let near = m.map.starts[1] + crate::hex::DIRECTIONS[0] * 3;
        let tanks: Vec<Id> = (0..3).map(|i| m.spawn_unit(0, "tank", near.neighbor(i))).collect();
        run(&mut m, 0.5);
        // A whole one takes an army.
        m.buildings.get_mut(&hub).unwrap().health = 1500.0;
        m.order(0, &Command::Attack { units: tanks, target: Target::Building(hub) }).unwrap();
        run(&mut m, 40.0);
        assert_eq!(m.over, Some(Some(0)));
        assert_eq!((m.view(0).outcome, m.view(1).outcome), (Some(Outcome::Won), Some(Outcome::Lost)));
        let told = notices(&mut m, 1);
        for kind in [Notice::Attack, Notice::Lost, Notice::Match] {
            assert!(told.iter().any(|n| n.0 == kind), "{kind:?} missing from {told:?}");
        }
        assert!(m.order(0, &Command::Deploy { unit: 1 }).unwrap_err().contains("over"));
        let time = m.time;
        run(&mut m, 1.0);
        assert_eq!(m.time, time, "nothing moves any more");
    }

    #[test]
    fn answers_warn_of_what_may_be_a_mistake() {
        let mut m = duel(5);
        let hub = settled(&mut m, 0);
        let at = m.map.starts[0] + crate::hex::DIRECTIONS[0] * 4;
        let tank = m.spawn_unit(0, "tank", at);
        let mut say = |target| m.order(0, &Command::Attack { units: vec![tank], target }).unwrap().text;
        assert_eq!(say(Target::Ground(at.neighbor(0))), "Attacking");
        assert_eq!(say(Target::Building(hub)), "Attacking your own");
        m.units.get_mut(&tank).unwrap().vitals.ammo = Some(0);
        let text = m.order(0, &Command::Attack { units: vec![tank], target: Target::Ground(at) }).unwrap().text;
        assert_eq!(text, "Attacking, but 1 out of ammo");

        m.spawn_unit(0, "drone", at);
        // A bad place comes before the price, or people save up for nothing.
        m.players[0].economy.stock = Stock::default();
        let build = |m: &mut Match, at| m.order(0, &Command::Build { building: "windmill".into(), at, drones: vec![] });
        let start = m.map.starts[0];
        let taken = build(&mut m, start).unwrap_err();
        assert!(!taken.contains("Need"), "{taken}");
        let free = |m: &Match, linked: bool| {
            let scene = m.scene(0);
            let def = m.base.building("windmill").unwrap();
            start.spiral(20).into_iter().find(|h| scene.legal(def, *h).is_ok() && scene.link_at(def, *h).is_some() == linked).unwrap()
        };
        let (near, far) = (free(&m, true), free(&m, false));
        assert!(build(&mut m, near).unwrap_err().contains("Need"));
        m.players[0].economy.stock = Stock { water: 500.0, energy: 100.0, ore: 0.0, steel: 500.0 };
        assert!(!build(&mut m, near).unwrap().text.contains("offline"));
        assert!(build(&mut m, far).unwrap().text.contains("offline"));
    }

    /// The base of an AI player whose riflemen could only shoot their way out.
    #[test]
    fn players_are_warned_before_they_shut_units_in() {
        let (start, other) = (Hex::new(0, 23), Hex::new(44, 16));
        let map = canyon();
        let mut m = Match::new(map, TechTree::embedded(), vec![("Blue".into(), Faction::StarFederation, start), ("Red".into(), Faction::NeoAlliance, other)]);
        settled(&mut m, 0);
        let mut put = |id: &str, at: &[(i32, i32)]| {
            let def = m.base.building(id).unwrap().clone();
            for (q, r) in at {
                let tiles = check_site(&m.map, &m.occupied, &def, Hex::new(*q, *r)).unwrap_or_else(|e| panic!("{id} at {q},{r}: {e}"));
                m.spawn_building(0, &def, Hex::new(*q, *r), tiles, true);
            }
        };
        put("windmill", &[(0, 21), (-2, 25), (1, 21), (-2, 24), (2, 21), (-3, 25), (-3, 26), (2, 22), (-5, 25)]);
        put("pump", &[(-3, 23), (-4, 25), (-4, 24), (-4, 26), (-3, 22)]);
        put("steelworks", &[(2, 19), (5, 18)]);
        put("windmill", &[(-1, 22), (-2, 23), (-2, 22), (-3, 24), (-1, 21), (0, 20), (-2, 21), (0, 19)]);
        // There was still a way out along the water.
        let barracks = m.base.building("barracks").unwrap().clone();
        assert_eq!(m.scene(0).shuts_in(&barracks, Hex::new(-1, 20)), None);
        put_one(&mut m, "barracks", Hex::new(-1, 20));
        let rifleman = m.spawn_unit(0, "marine", Hex::new(-1, 19));
        m.spawn_unit(0, "drone", Hex::new(-1, 19));
        let pump = m.base.building("pump").unwrap().clone();
        let what = m.scene(0).shuts_in(&pump, Hex::new(0, 18)).expect("the pump closes it");
        // The barracks has another side, where its men get away.
        assert!(what.contains("1 unit") && !what.contains("Barracks"), "{what}");
        // Elsewhere there is nothing to say.
        assert_eq!(m.scene(0).shuts_in(&pump, Hex::new(3, 17)), None);

        // It is a warning only: a wall can be what the player wants.
        run(&mut m, 1.0);
        m.players[0].economy.stock = Stock { water: 500.0, energy: 100.0, ore: 0.0, steel: 500.0 };
        let done = m.order(0, &Command::Build { building: "pump".into(), at: Hex::new(0, 18), drones: vec![] }).unwrap();
        assert!(done.text.contains("Careful"), "{}", done.text);
        // Once shut in, other buildings are not to blame, but another barracks there makes no sense.
        assert_eq!(m.scene(0).shuts_in(&pump, Hex::new(3, 17)), None);
        assert!(m.scene(0).shuts_in(&barracks, Hex::new(-2, 20)).is_some_and(|w| w.contains("made here")));
        // And the rifleman can indeed not leave.
        m.order(0, &Command::Move { units: vec![rifleman], to: other }).ok();
        run(&mut m, 20.0);
        assert!(m.units[&rifleman].hex.distance(Hex::new(-1, 20)) < 6);
        let made = rollout_spot(&m.map, Kind::Infantry, &barracks, Hex::new(-1, 20), |h| !m.occupied.contains_key(&h)).unwrap();
        let away = find_path(&m.map, Kind::Infantry, &m.blocked(0, Kind::Infantry), made, other).unwrap();
        assert!(away.last().is_some_and(|h| h.distance(other) <= 2), "from {made:?} they get to {:?}", away.last());
    }

    fn put_one(m: &mut Match, id: &str, at: Hex) {
        let def = m.base.building(id).unwrap().clone();
        let tiles = check_site(&m.map, &m.occupied, &def, at).unwrap();
        m.spawn_building(0, &def, at, tiles, true);
    }

    #[test]
    fn new_units_go_to_the_rally_point() {
        let mut m = duel(5);
        let hub = settled(&mut m, 0);
        let at = m.buildings[&hub].at;
        let def = m.base.building("barracks").unwrap().clone();
        let site = at.spiral(5).into_iter().find(|h| check_site(&m.map, &m.occupied, &def, *h).is_ok()).unwrap();
        put_one(&mut m, "barracks", site);
        run(&mut m, 9.0);
        let barracks = building(&m, 0, "barracks");
        let to = site.spiral(9).into_iter().filter(|h| h.distance(site) > 6 && h.distance(at) > 4).find(|h| {
            m.map.get(*h).is_some_and(|t| t.terrain == Terrain::Plains) && find_path(&m.map, Kind::Infantry, &m.blocked(0, Kind::Infantry), site.neighbor(0), *h).is_some_and(|p| p.last() == Some(h))
        });
        let to = to.expect("somewhere to go");
        assert!(m.order(0, &Command::Rally { at: hub, to: Some(to) }).is_err(), "drones look for work");
        assert!(m.order(1, &Command::Rally { at: barracks, to: Some(to) }).is_err(), "not theirs");
        assert!(m.order(0, &Command::Rally { at: barracks, to: Some(Hex::new(-500, 0)) }).is_err());
        m.order(0, &Command::Rally { at: barracks, to: Some(to) }).unwrap();
        assert_eq!(m.view(0).buildings.iter().find(|b| b.id == barracks).unwrap().work.as_ref().unwrap().rally, Some(to));
        let train = |m: &mut Match| {
            m.players[0].economy.stock = Stock { water: 500.0, energy: 200.0, ore: 0.0, steel: 1000.0 };
            m.order(0, &Command::Make { at: barracks, item: "marine".into() }).unwrap();
            run(m, 25.0);
            m.units.values().filter(|u| u.def == "marine").max_by_key(|u| u.id).unwrap().hex
        };
        assert_eq!(train(&mut m), to);
        assert!(train(&mut m).distance(to) <= 1);
        m.order(0, &Command::Rally { at: barracks, to: None }).unwrap();
        assert!(train(&mut m).distance(site) <= 2, "outside, as before");
    }

    #[test]
    fn a_building_that_is_going_up_can_be_cancelled() {
        let mut m = duel(5);
        let hub = settled(&mut m, 0);
        m.order(0, &Command::Make { at: hub, item: "drone".into() }).unwrap();
        run(&mut m, 11.0);
        m.players[0].economy.stock = Stock { water: 500.0, energy: 200.0, ore: 0.0, steel: 1000.0 };
        let at = *sites(&m, 0, "barracks").first().unwrap();
        let build = Command::Build { building: "barracks".into(), at, drones: vec![] };
        let id = m.order(0, &build).unwrap().id.unwrap();
        assert_eq!(m.players[0].economy.stock.steel, 900.0);
        assert!(m.order(1, &Command::Cancel { at: id }).is_err());
        m.order(0, &Command::Cancel { at: id }).unwrap();
        assert_eq!(m.players[0].economy.stock.steel, 1000.0, "all of it, before anybody has begun");
        assert!(!m.buildings.contains_key(&id) && !m.occupied.contains_key(&at));

        // Half of it is lost once half of it stands.
        let id = m.order(0, &build).unwrap().id.unwrap();
        while m.buildings[&id].site.unwrap().progress < 3.5 {
            run(&mut m, 0.1);
        }
        let (steel, left) = (m.players[0].economy.stock.steel, 1.0 - m.buildings[&id].site.unwrap().progress / 7.0);
        m.order(0, &Command::Cancel { at: id }).unwrap();
        assert!((m.players[0].economy.stock.steel - steel - 100.0 * left).abs() < 0.1);
        run(&mut m, 1.0);
        assert!(m.units.values().all(|u| u.job.is_none()), "the drone is free again");
        assert!(m.order(0, &Command::Cancel { at: hub }).is_err(), "a finished one stays");
    }

    #[test]
    fn a_mechanic_repairs_one_vehicle_at_a_time() {
        let (mut m, at) = skies();
        m.players[1].economy.stock.steel = 500.0;
        let tanks = [1, -1].map(|i| m.spawn_unit(1, "heavy_tank", east(at, i)));
        m.spawn_unit(1, "mechanic", at);
        for (id, health) in tanks.into_iter().zip([400.0, 500.0]) {
            m.units.get_mut(&id).unwrap().vitals.health = health;
        }
        run(&mut m, 5.0);
        let health = tanks.map(|id| m.units[&id].vitals.health);
        assert!((health[0] - 470.0).abs() < 3.0 && health[1] == 500.0, "{health:?}");
        run(&mut m, 40.0);
        assert!(m.units[&tanks[0]].vitals.health == 780.0 && m.units[&tanks[1]].vitals.health > 500.0, "then the other");
    }

    #[test]
    fn a_building_has_one_engineer_at_a_time() {
        let (mut m, at) = arena();
        m.players[0].economy.stock.steel = 500.0;
        let site = at.spiral(8).into_iter().find(|h| h.distance(at) == 2 && check_site(&m.map, &m.occupied, m.base.building("relay").unwrap(), *h).is_ok());
        put_one(&mut m, "relay", site.expect("room for a relay post"));
        run(&mut m, 9.0);
        let post = building(&m, 0, "relay");
        assert!(m.buildings[&post].site.is_none(), "it is finished");
        let full = m.buildings[&post].health;
        m.buildings.get_mut(&post).unwrap().health = full / 2.0;
        let men = [0, 0, 0].map(|_| m.spawn_unit(0, "engineer", at));
        run(&mut m, 5.0);
        let rate = m.base.unit("engineer").unwrap().mends.as_ref().unwrap().rate;
        let given = m.buildings[&post].health - full / 2.0;
        assert!((given - 5.0 * rate).abs() < rate * 0.2, "as much as one can do, not {given}");
        assert_eq!(men.iter().filter(|u| m.units[u].mending.is_some()).count(), 1);
    }

    #[test]
    fn a_unit_has_one_medic_or_mechanic_at_a_time() {
        for (who, helper, patient, rate) in [(0, "medic", "marine", 7.0), (1, "mechanic", "heavy_tank", 14.0)] {
            let (mut m, at) = skies();
            m.players[1].economy.stock.steel = 500.0;
            let first = m.spawn_unit(who, patient, east(at, 1));
            m.units.get_mut(&first).unwrap().vitals.health = 10.0;
            let helpers = [0, 0].map(|_| m.spawn_unit(who, helper, at));
            // The one who came second is at it already, and keeps it.
            m.units.get_mut(&helpers[1]).unwrap().mending = Some(Target::Unit(first));
            let mending = |m: &Match| helpers.map(|h| m.units[&h].mending);
            run(&mut m, 2.0);
            let health = m.units[&first].vitals.health;
            assert!((health - 10.0 - 2.0 * rate).abs() < rate * 0.2, "{helper}: {health}");
            assert_eq!(mending(&m), [None, Some(Target::Unit(first))]);

            // There is work for both once somebody else is hurt.
            let second = m.spawn_unit(who, patient, east(at, -1));
            m.units.get_mut(&second).unwrap().vitals.health = 10.0;
            run(&mut m, 1.0);
            assert_eq!(mending(&m), [Some(Target::Unit(second)), Some(Target::Unit(first))]);

            // And whoever is left takes over when one is gone.
            m.units.remove(&second);
            m.units.remove(&helpers[1]);
            run(&mut m, 0.5);
            assert_eq!(m.units[&helpers[0]].mending, Some(Target::Unit(first)));
        }
    }

    #[test]
    fn everybody_sees_how_much_health_a_unit_can_have() {
        let mut m = duel(5);
        let hub = settled(&mut m, 0);
        let near = m.buildings[&hub].at + crate::hex::DIRECTIONS[0] * 4;
        let apc = m.spawn_unit(1, "apc", near);
        let whole = |m: &mut Match, who: u8| m.view(who).units.iter().find(|u| u.id == apc).map(|u| (u.health, u.whole)).unwrap();
        run(&mut m, 0.2);
        let (health, before) = whole(&mut m, 0);
        assert_eq!(health, before);
        m.finish_research(1, "armour");
        run(&mut m, 0.2);
        let (health, after) = whole(&mut m, 0);
        assert!(after > before && health == after, "{health}/{after}");
        assert_eq!(whole(&mut m, 1), (health, after));
    }

    #[test]
    fn news_is_only_told_once() {
        let mut m = duel(5);
        let hub = settled(&mut m, 0);
        let near = m.buildings[&hub].at + crate::hex::DIRECTIONS[0] * 4;
        let count = |m: &mut Match, kind: Notice, word: &str| notices(m, 0).iter().filter(|n| n.0 == kind && n.1.contains(word)).count();
        // An enemy in and out of sight.
        let scout = m.spawn_unit(1, "gatling_drone", near);
        let (here, away) = (m.units[&scout].hex, m.map.starts[1]);
        let mut told = 0;
        for i in 0..10 {
            m.units.get_mut(&scout).unwrap().hex = if i % 2 == 0 { here } else { away };
            m.look_around();
            m.time += 1.0;
            told += count(&mut m, Notice::Spotted, "Gatling Drone");
        }
        assert_eq!(told, 1);
        m.time += FORGET;
        m.units.get_mut(&scout).unwrap().hex = here;
        m.look_around();
        assert_eq!(count(&mut m, Notice::Spotted, "Gatling Drone"), 1, "after a while it is news again");
        // The first storm.
        notices(&mut m, 0);
        m.sky.turn_in(1.0);
        m.players[0].economy.stock.energy = 0.0;
        // A hub alone makes more than it needs.
        m.players[0].tech.buildings.iter_mut().find(|b| b.id == "hq").unwrap().uses.energy = 9.0;
        run(&mut m, 5.0);
        let told = notices(&mut m, 0);
        assert_eq!(told.iter().filter(|n| n.1.starts_with("A lightning storm")).count(), 1, "{told:?}");
        assert_eq!(told.iter().filter(|n| n.1.starts_with("Energy has run short")).count(), 1, "{told:?}");
    }

    #[test]
    fn losing_the_hub_loses_the_match() {
        let mut m = duel(5);
        let hub = m.order(1, &Command::Deploy { unit: unit(&m, 1, "mcv") }).unwrap().id.unwrap();
        run(&mut m, 0.5);
        assert!(m.over.is_none() && m.buildings[&hub].site.is_some(), "one going up counts");
        run(&mut m, 8.0);
        let at = m.map.starts[1] + crate::hex::DIRECTIONS[0] * 4;
        let def = m.base.building("windmill").unwrap().clone();
        let mill = m.spawn_building(1, &def, at, vec![at], true);
        m.spawn_unit(1, "drone", at + crate::hex::DIRECTIONS[0]);
        // Any other building may go.
        m.spawn_unit(0, "tank", at + crate::hex::DIRECTIONS[1] * 2);
        let tank = unit(&m, 0, "tank");
        run(&mut m, 0.5);
        m.buildings.get_mut(&mill).unwrap().health = 1.0;
        m.order(0, &Command::Attack { units: vec![tank], target: Target::Building(mill) }).unwrap();
        run(&mut m, 10.0);
        assert!(!m.buildings.contains_key(&mill) && m.over.is_none());
        let mill = m.spawn_building(1, &def, at, vec![at], true);
        m.buildings.get_mut(&hub).unwrap().health = 1.0;
        m.order(0, &Command::Attack { units: vec![tank], target: Target::Building(hub) }).unwrap();
        while m.over.is_none() && m.time < 200.0 {
            run(&mut m, 0.1);
        }
        assert!(m.buildings.contains_key(&mill), "something is left standing");
        assert_eq!(m.over, Some(Some(0)), "and yet it is over");
        run(&mut m, 5.0);
        assert!(m.buildings.values().all(|b| b.owner == 0) && m.units.values().all(|u| u.owner == 0), "that blows up too");
    }

    #[test]
    fn surrender_ends_the_match() {
        let mut m = duel(7);
        run(&mut m, 1.0);
        assert!(m.over.is_none());
        m.order(1, &Command::Surrender).unwrap();
        assert_eq!(m.over, Some(Some(0)));
    }

    #[test]
    fn playing_alone_never_ends() {
        let map = GameMap::generate(MapSettings::new(8));
        let start = map.start();
        let mut m = Match::new(map, TechTree::embedded(), vec![("Ann".into(), Faction::NeoAlliance, start)]);
        m.units.clear();
        run(&mut m, 1.0);
        assert!(m.over.is_none());
    }

    /// Open plains, with a hub for each side out of the way.
    fn arena() -> (Match, Hex) {
        let mut map = GameMap::generate(MapSettings::new(7));
        map.flatten_all();
        let middle = Hex::from_offset(map.width / 2, map.height / 2);
        map.starts = vec![Hex::from_offset(5, 5), Hex::from_offset(map.width - 6, map.height - 6)];
        let players = ["Ann", "Bob"].iter().zip(&map.starts).map(|(n, s)| (n.to_string(), Faction::NeoAlliance, *s)).collect();
        let mut m = Match::new(map, TechTree::embedded(), players);
        // Luck has a test of its own.
        m.base.miss = 0.0;
        m.base.morale.chance = 0.0;
        settled(&mut m, 0);
        settled(&mut m, 1);
        (m, middle)
    }

    fn east(h: Hex, n: i32) -> Hex {
        h + crate::hex::DIRECTIONS[0] * n
    }

    fn stance(m: &mut Match, who: u8, u: Id, stance: Stance) {
        m.order(who, &Command::Stance { units: vec![u], stance }).unwrap();
    }

    /// Ann's rifleman in the given stance, hit by an APC of Bob's that then drives off.
    fn hit_and_run(how: Option<Stance>) -> (Match, Id, Id, Hex) {
        let (mut m, at) = arena();
        let mine = m.spawn_unit(0, "marine", at);
        let apc = m.spawn_unit(1, "gatling_tank", east(at, 3));
        m.units.get_mut(&mine).unwrap().vitals.health = 1000.0;
        stance(&mut m, 1, apc, Stance::CeaseFire);
        run(&mut m, 0.3);
        if let Some(s) = how {
            stance(&mut m, 0, mine, s);
        }
        (m, mine, apc, at)
    }

    fn shoot_at(m: &mut Match, who: u8, by: Id, at: Id, seconds: f32) {
        stance(m, who, by, Stance::Pursue);
        m.order(who, &Command::Attack { units: vec![by], target: Target::Unit(at) }).unwrap();
        run(m, seconds);
    }

    #[test]
    fn stances_decide_who_shoots_back() {
        for how in [None, Some(Stance::CeaseFire), Some(Stance::ReturnFire), Some(Stance::Pursue), Some(Stance::Attack)] {
            let (mut m, mine, apc, at) = hit_and_run(how);
            let full = m.units[&apc].vitals.health;
            run(&mut m, 3.0);
            let begun = m.units[&apc].vitals.health < full;
            assert_eq!(begun, how == Some(Stance::Attack), "{how:?} should not start it, but attack should");

            shoot_at(&mut m, 1, apc, mine, 3.0);
            let answered = m.units[&apc].vitals.health < full;
            assert_eq!(answered, how != Some(Stance::CeaseFire), "{how:?}");
            assert_eq!(m.units[&mine].hex, at, "in range there is no need to move");

            // It drives off.
            m.units.get_mut(&apc).unwrap().vitals.health = 1e6;
            m.order(1, &Command::Move { units: vec![apc], to: east(at, 12) }).unwrap();
            run(&mut m, 12.0);
            let gone = m.units[&mine].hex.distance(at);
            let follows = !matches!(how, Some(Stance::CeaseFire | Stance::ReturnFire));
            assert_eq!(gone >= 7, follows, "{how:?} went {gone}");
            assert!(follows || gone == 0);
            if follows {
                // Until it is dead, and then it stays there.
                m.units.get_mut(&apc).unwrap().vitals.health = 1.0;
                run(&mut m, 3.0);
                assert!(!m.units.contains_key(&apc));
                let u = &m.units[&mine];
                assert!(u.attack.is_none() && u.path.is_empty());
            }
        }
    }

    #[test]
    fn units_told_to_cease_fire_never_shoot() {
        let (mut m, mine, apc, _) = hit_and_run(Some(Stance::CeaseFire));
        let attack = Command::Attack { units: vec![mine], target: Target::Unit(apc) };
        assert!(m.order(0, &attack).unwrap_err().contains("cease fire"));
        let other = m.spawn_unit(0, "tank", m.units[&mine].hex.neighbor(3));
        let both = Command::Attack { units: vec![mine, other], target: Target::Unit(apc) };
        assert_eq!(m.order(0, &both).unwrap().text, "Attacking, but 1 told to cease fire");
        // In the middle of a fight, too.
        stance(&mut m, 0, mine, Stance::Pursue);
        m.order(0, &attack).unwrap();
        run(&mut m, 1.0);
        stance(&mut m, 0, mine, Stance::CeaseFire);
        stance(&mut m, 0, other, Stance::CeaseFire);
        let ammo = m.units[&mine].vitals.ammo;
        run(&mut m, 2.0);
        assert_eq!(m.units[&mine].vitals.ammo, ammo);
        let drone = m.spawn_unit(0, "drone", m.units[&mine].hex);
        assert!(m.order(0, &Command::Stance { units: vec![drone], stance: Stance::Attack }).is_err(), "it has nothing to shoot with");
    }

    #[test]
    fn orders_come_before_a_units_own_ideas() {
        // On the march it does not turn back for whoever shoots at it...
        let (mut m, mine, apc, at) = hit_and_run(None);
        let to = east(at, -8);
        shoot_at(&mut m, 1, apc, mine, 1.0);
        m.order(0, &Command::Move { units: vec![mine], to }).unwrap();
        run(&mut m, 2.0);
        assert!(m.units[&mine].attack.is_none() && m.units[&mine].goal == Some(to));
        run(&mut m, 5.0);
        assert!(m.units[&mine].hex.distance(at) >= 7, "it should get there: {:?}", m.units[&mine].hex);

        // ...though a turret can shoot on the way.
        let (mut m, mine, apc, at) = hit_and_run(None);
        let tank = m.spawn_unit(0, "tank", at.neighbor(1));
        let full = m.units[&apc].vitals.health;
        m.order(0, &Command::Move { units: vec![tank], to }).unwrap();
        shoot_at(&mut m, 1, apc, tank, 2.0);
        assert!(m.units[&apc].vitals.health < full && m.units[&tank].marching);

        // An attack that was ordered goes on, whoever else is shooting.
        let drone = m.spawn_unit(1, "gatling_drone", at.neighbor(2));
        run(&mut m, 0.3);
        stance(&mut m, 0, mine, Stance::Attack);
        m.order(0, &Command::Attack { units: vec![mine], target: Target::Unit(apc) }).unwrap();
        shoot_at(&mut m, 1, drone, mine, 1.0);
        assert_eq!(m.units[&mine].attack.unwrap().target, Target::Unit(apc));
    }

    #[test]
    fn storms_shorten_sight_and_the_reach_of_units() {
        let (mut m, at) = arena();
        let tank = m.spawn_unit(0, "tank", at);
        let range = m.base.unit("tank").unwrap().weapon.as_ref().unwrap().range;
        let far = m.spawn_unit(1, "tank", east(at, range as i32));
        m.look_around();
        let sees = |m: &Match, d: i32| m.players[0].sight.sees(east(at, d));
        let sight = m.base.unit("tank").unwrap().sight;
        let hits = |m: &Match| m.within(0, m.units[&tank].at, Target::Unit(far), m.range(&m.units[&tank], m.weapons(tank).next().unwrap()), None);
        assert!(sees(&m, sight) && hits(&m));

        m.sky.now.storm = true;
        m.look_around();
        let less = (sight as f32 * m.base.storm.range).round() as i32;
        assert!(less < sight && sees(&m, less) && !sees(&m, less + 1));
        assert!(!hits(&m), "out of reach until it is over");
        // The client works out the same from what it is sent.
        let own = m.view(0).sight(&m.map, &m.players[0].tech);
        assert_eq!(own.tiles(), m.players[0].sight.tiles());
        // Neither side can hide in it for good, and it changes no numbers of theirs.
        m.sky.now.storm = false;
        m.look_around();
        assert!(sees(&m, sight) && hits(&m));
    }

    #[test]
    fn weapons_leave_alone_what_they_cannot_hit() {
        let (mut m, at) = arena();
        let flak = m.spawn_unit(0, "flak", at);
        let tank = m.spawn_unit(0, "tank", east(at, -1));
        let men = m.spawn_unit(1, "conscript", east(at, 3));
        m.units.get_mut(&men).unwrap().vitals.health = 5000.0;
        [(0, flak), (0, tank), (1, men)].into_iter().for_each(|(who, u)| stance(&mut m, who, u, Stance::Attack));
        run(&mut m, 2.0);
        assert!(m.units[&flak].attack.is_none() && m.units[&tank].attack.is_some());
        let e = m.order(0, &Command::Attack { units: vec![flak], target: Target::Unit(men) }).err().unwrap();
        assert!(e.contains("can hit infantry"), "{e}");

        // Now one in the air: the other way round.
        m.units.remove(&men);
        let foe = m.spawn_unit(1, "gatling_drone", east(at, 4));
        stance(&mut m, 1, foe, Stance::CeaseFire);
        run(&mut m, 1.5);
        assert!(m.units[&tank].attack.is_none() && m.units[&flak].attack.is_some());
        let full = m.base.unit("gatling_drone").unwrap().health;
        assert!(m.units[&foe].vitals.health < full);
        // Both told to: the one that can does, and the player hears about the other.
        let done = m.order(0, &Command::Attack { units: vec![flak, tank], target: Target::Unit(foe) }).unwrap();
        assert!(done.text.contains("1 can't hit aircraft"), "{}", done.text);
        // Being shot at from the air does not make a tank try either.
        shoot_at(&mut m, 1, foe, tank, 1.0);
        assert!(m.units[&tank].attack.is_none());
    }

    #[test]
    fn grenades_hurt_enemies_close_by_and_nobody_else() {
        let (mut m, at) = arena();
        let thrower = m.spawn_unit(0, "grenadier", at);
        let goal = east(at, 3);
        let hit = m.spawn_unit(1, "tank", goal);
        let near = m.spawn_unit(1, "marine", goal);
        m.units.get_mut(&near).unwrap().at += Vec2::new(0.5, 0.0);
        let far = m.spawn_unit(1, "marine", east(goal, 3));
        let (friend, above) = (m.spawn_unit(0, "marine", goal), m.spawn_unit(1, "gatling_drone", goal));
        let before: BTreeMap<Id, f32> = m.units.iter().map(|(i, u)| (*i, u.vitals.health)).collect();
        let arms = m.base.unit("grenadier").unwrap().weapon.clone().unwrap();
        m.shoot(Target::Unit(thrower), 0, at.to_plane(), Target::Unit(hit), goal.to_plane(), &arms);
        m.land_shots(10.0);
        let lost = |id: Id| before[&id] - m.units[&id].vitals.health;
        assert!((lost(hit) - arms.damage * 1.3).abs() < 1e-3);
        assert!(lost(near) > arms.damage * 0.4 && lost(near) < arms.damage, "{}", lost(near));
        assert_eq!([lost(far), lost(friend), lost(above), lost(thrower)], [0.0; 4]);
    }

    #[test]
    fn engineers_repair_what_is_near_for_steel() {
        let (mut m, at) = arena();
        let hub = |m: &Match, who: u8| m.buildings.values().find(|b| b.owner == who && b.node.hub).unwrap().id;
        let (mine, theirs) = (hub(&m, 0), hub(&m, 1));
        for b in [mine, theirs] {
            m.buildings.get_mut(&b).unwrap().health = 1000.0;
        }
        let beside = m.buildings[&mine].at.ring(3).into_iter().find(|h| m.map.contains(*h) && !m.occupied.contains_key(h)).unwrap();
        let man = m.spawn_unit(0, "engineer", at);
        run(&mut m, 1.0);
        assert!(m.buildings[&mine].health == 1000.0 && m.units[&man].mending.is_none(), "too far away");

        let u = m.units.get_mut(&man).unwrap();
        (u.at, u.hex) = (beside.to_plane(), beside);
        // The hub makes a little steel of its own; not here.
        m.players[0].tech.buildings.iter_mut().for_each(|b| b.makes.steel = 0.0);
        m.players[0].economy.stock.steel = 100.0;
        run(&mut m, 5.0);
        let how = m.base.unit("engineer").unwrap().mends.clone().unwrap();
        let gained = m.buildings[&mine].health - 1000.0;
        assert!((gained - how.rate * 5.0).abs() < 1.0, "{gained}");
        assert!((100.0 - m.players[0].economy.stock.steel - gained * how.steel).abs() < 0.1);
        assert!(m.view(0).units.iter().any(|u| u.id == man && u.mending.is_some()));
        assert_eq!(m.buildings[&theirs].health, 1000.0);

        // Not without steel, nor on the move, nor more than there is to do.
        m.players[0].economy.stock.steel = 0.0;
        let so_far = m.buildings[&mine].health;
        run(&mut m, 1.0);
        assert!(m.buildings[&mine].health == so_far && m.units[&man].mending.is_none());
        m.players[0].economy.stock.steel = 100.0;
        let full = m.base.building("hq").unwrap().health;
        m.buildings.get_mut(&mine).unwrap().health = full - 3.0;
        run(&mut m, 2.0);
        assert_eq!(m.buildings[&mine].health, full);
        assert!(m.units[&man].mending.is_none());
    }

    #[test]
    fn nobody_flees_from_a_sergeant() {
        let (mut m, men, at, from) = squad(5, 1.0);
        let sergeant = m.spawn_unit(0, "sergeant", at);
        fell(&mut m, &men[..3], from);
        assert_eq!(fleeing(&m), 0);
        // Without him the next one is too many, and he brings them back.
        let u = m.units.get_mut(&sergeant).unwrap();
        (u.hex, u.at) = (east(at, -9), east(at, -9).to_plane());
        fell(&mut m, &men[3..4], from);
        assert_eq!(fleeing(&m), 1);
        let u = m.units.get_mut(&sergeant).unwrap();
        (u.hex, u.at) = (at, at.to_plane());
        run(&mut m, 0.1);
        assert_eq!(fleeing(&m), 0);
        // One of the enemy's is no help.
        let (mut m, men, at, from) = squad(4, 1.0);
        m.spawn_unit(1, "sergeant", at);
        fell(&mut m, &men[..2], from);
        assert_eq!(fleeing(&m), 2);
    }

    /// Ann's riflemen in a row, and the enemy far enough away to be left alone.
    fn squad(n: i32, chance: f32) -> (Match, Vec<Id>, Hex, Hex) {
        let (mut m, at) = arena();
        m.base.morale.chance = chance;
        let men = (0..n).map(|i| m.spawn_unit(0, "marine", at.spiral(1)[i as usize % 7])).collect();
        run(&mut m, 0.3);
        (m, men, at, east(at, 5))
    }

    /// Some of them are shot dead from there.
    fn fell(m: &mut Match, who: &[Id], from: Hex) {
        for id in who {
            let by = Target::Ground(from);
            m.shots.push(Shot { left: 0.0, owner: 1, by, from, target: Target::Unit(*id), damage: 1e6, round: Round::Bullet, spot: Vec2::ZERO, splash: None });
            m.land_shots(0.0);
        }
    }

    fn fleeing(m: &Match) -> usize {
        m.units.values().filter(|u| u.fleeing.is_some()).count()
    }

    #[test]
    fn losing_too_many_at_once_breaks_the_rest() {
        // One is not enough, nor are two out of many.
        for (n, dead, runs) in [(2, 1, 0), (7, 2, 0), (7, 3, 4), (4, 2, 2), (3, 2, 1)] {
            let (mut m, men, _, from) = squad(n, 1.0);
            fell(&mut m, &men[..dead], from);
            assert_eq!(fleeing(&m), runs, "{dead} of {n} dead");
        }
        // Nor if it takes them longer, or happens elsewhere.
        let (mut m, men, _, from) = squad(4, 1.0);
        fell(&mut m, &men[..1], from);
        run(&mut m, 11.0);
        fell(&mut m, &men[1..2], from);
        assert_eq!(fleeing(&m), 0);
        let far = m.spawn_unit(0, "marine", east(from, -14));
        fell(&mut m, &[far], from);
        assert_eq!(fleeing(&m), 0);
        // Drones are not missed.
        let (mut m, _, at, from) = squad(3, 1.0);
        let drones: Vec<Id> = (0..4).map(|_| m.spawn_unit(0, "drone", at)).collect();
        fell(&mut m, &drones, from);
        assert_eq!(fleeing(&m), 0);
    }

    #[test]
    fn those_who_flee_get_away_and_rally() {
        let (mut m, men, at, from) = squad(4, 1.0);
        fell(&mut m, &men[..2], from);
        let (a, b) = (men[2], men[3]);
        assert!(notices(&mut m, 0).iter().any(|n| n.1.contains("2 units have lost their nerve and flee from")));
        assert!(m.view(0).units.iter().any(|u| u.id == a && u.own.as_ref().unwrap().fleeing));
        // They don't listen, though others do.
        let to = |units| Command::Move { units, to: from };
        assert!(m.order(0, &to(vec![a])).unwrap_err().contains("nerve"));
        let other = m.spawn_unit(0, "tank", east(at, -1));
        assert_eq!(m.order(0, &to(vec![a, other])).unwrap().text, "Moving out, but 1 fleeing");
        run(&mut m, 12.0);
        for id in [a, b] {
            let u = &m.units[&id];
            assert!(u.fleeing.is_none() && u.path.is_empty());
            assert!(u.hex.distance(from) >= 9, "it got {} hexes away", u.hex.distance(from));
        }
        assert!(m.order(0, &to(vec![a])).is_ok(), "now it listens again");
        // They have pulled themselves together, for a while.
        let (hex, time) = (m.units[&a].hex, m.time);
        m.units.get_mut(&a).unwrap().nerve = time + 5.0;
        let more: Vec<Id> = (0..3).map(|i| m.spawn_unit(0, "marine", hex.neighbor(i))).collect();
        fell(&mut m, &more, from);
        assert!(m.units[&a].fleeing.is_none());
    }

    #[test]
    fn whether_and_where_they_flee_is_a_matter_of_luck() {
        let mut ends = HashSet::new();
        let share = |cover: bool, ends: &mut HashSet<Hex>| {
            let (mut m, men, at, from) = squad(3, TechTree::embedded().morale.chance);
            if cover {
                m.map.plant(at.spiral(1)[2]);
            }
            let u = m.units[&men[2]].hex;
            let fled = (0..1000).filter(|_| {
                m.losses.clear();
                m.losses.push(Loss { owner: 0, at, when: m.time });
                m.units.get_mut(&men[2]).unwrap().nerve = 0.0;
                m.units.retain(|id, u| *id == men[2] || u.owner == 1);
                m.shake(0, at, from);
                let u2 = m.units.get_mut(&men[2]).unwrap();
                ends.extend(u2.path.back().copied());
                u2.halt();
                u2.hex = u;
                u2.fleeing.take().is_some()
            });
            fled.count() as f32 / 1000.0
        };
        let chance = TechTree::embedded().morale.chance;
        let open = share(false, &mut ends);
        assert!((open - chance).abs() < 0.05, "{open}");
        let cover = share(true, &mut ends);
        assert!((cover - chance / 2.0).abs() < 0.05, "{cover}");
        assert!(ends.len() > 5, "{ends:?}");
    }

    /// Most units of a kind that stand on one hex.
    fn thickest(m: &Match, kind: Kind) -> usize {
        let mut on: HashMap<Hex, usize> = HashMap::new();
        for u in m.units.values().filter(|u| u.kind == kind && u.path.is_empty()) {
            *on.entry(u.hex).or_default() += 1;
        }
        on.values().copied().max().unwrap_or(0)
    }

    #[test]
    fn attackers_spread_out() {
        let most = TechTree::embedded().crowd as usize;
        assert_eq!(most, 5);
        for (def, n, kind, limit) in [("marine", 30, Kind::Infantry, most), ("gatling_tank", 8, Kind::Vehicle, 1)] {
            let (mut m, at) = arena();
            // In single file from one side, which is how they used to pile up.
            let men: Vec<Id> = (0..n).map(|i| m.spawn_unit(0, def, east(at, -7 - i / 3))).collect();
            let foe = m.spawn_unit(1, "tank", at);
            m.units.get_mut(&foe).unwrap().vitals.health = 1e6;
            stance(&mut m, 1, foe, Stance::CeaseFire);
            m.spawn_unit(0, "gatling_drone", east(at, -2));
            run(&mut m, 0.3);
            m.order(0, &Command::Attack { units: men.clone(), target: Target::Unit(foe) }).unwrap();
            run(&mut m, 25.0);
            assert!(thickest(&m, kind) <= limit, "{} {def} on one hex", thickest(&m, kind));
            let busy = men.iter().filter(|u| m.units[u].aim.is_some() && m.units[u].path.is_empty()).count();
            assert_eq!(busy, men.len(), "all should have found a place to shoot from");
            // Nobody stands on anyone's feet.
            let all: Vec<Vec2> = men.iter().map(|u| m.units[u].at).collect();
            for (i, a) in all.iter().enumerate() {
                assert!(all[i + 1..].iter().all(|b| a.distance(*b) > 0.3));
            }
        }
    }

    #[test]
    fn hexes_take_only_so_many() {
        let (mut m, at) = arena();
        // Put down on top of each other, they sort themselves out.
        for _ in 0..12 {
            m.spawn_unit(0, "marine", at);
        }
        let tanks: Vec<Id> = (0..3).map(|_| m.spawn_unit(0, "tank", at)).collect();
        run(&mut m, 6.0);
        assert_eq!((thickest(&m, Kind::Infantry), thickest(&m, Kind::Vehicle)), (5, 1));
        // One after the other to the same place: a tile each as long as there are any.
        for u in tanks {
            m.order(0, &Command::Move { units: vec![u], to: east(at, 6) }).unwrap();
        }
        run(&mut m, 14.0);
        assert_eq!(thickest(&m, Kind::Vehicle), 1);
        let men: Vec<Id> = m.units.values().filter(|u| u.kind == Kind::Infantry && u.owner == 0).map(|u| u.id).collect();
        m.order(0, &Command::Move { units: men.clone(), to: east(at, -8) }).unwrap();
        run(&mut m, 14.0);
        assert_eq!(thickest(&m, Kind::Infantry), 1);
        assert!(men.iter().all(|u| m.units[u].hex.distance(east(at, -8)) <= 3));
    }

    /// The base of a player whose army could not get to a fight five hexes away.
    #[test]
    fn building_warns_about_closing_a_way_through() {
        let (start, other) = (Hex::new(44, 16), Hex::new(0, 23));
        let map = canyon();
        let mut m = Match::new(map, TechTree::embedded(), vec![("Red".into(), Faction::NeoAlliance, start), ("Blue".into(), Faction::NeoAlliance, other)]);
        settled(&mut m, 0);
        for (id, q, r) in [("barracks", 42, 17), ("gatling", 42, 15), ("windmill", 44, 12), ("windmill", 44, 13), ("pump", 40, 19)] {
            let def = m.base.building(id).unwrap().clone();
            assert_eq!(m.scene(0).blocks_way(&def, Hex::new(q, r)), None, "{id}");
            put_one(&mut m, id, Hex::new(q, r));
        }
        let steps = |m: &Match| find_path(&m.map, Kind::Infantry, &m.blocked(0, Kind::Infantry), Hex::new(42, 18), Hex::new(37, 18)).unwrap().len();
        let open = steps(&m);
        let works = m.base.building("steelworks").unwrap().clone();
        let what = m.scene(0).blocks_way(&works, Hex::new(40, 17)).expect("that closes the west side");
        assert!(what.contains("closes a way through"), "{what}");
        m.spawn_unit(0, "drone", start);
        m.map.get_mut(Hex::new(49, 10)).unwrap().ore = true;
        put_one(&mut m, "mine", Hex::new(49, 10));
        run(&mut m, 12.0);
        m.players[0].economy.stock = Stock { water: 500.0, energy: 100.0, ore: 0.0, steel: 5000.0 };
        let done = m.order(0, &Command::Build { building: "steelworks".into(), at: Hex::new(40, 17), drones: vec![] }).unwrap();
        assert!(done.text.contains("Careful: this closes a way through"), "{}", done.text);
        assert!(steps(&m) > open + 8);
    }

    #[test]
    fn a_building_shut_down_uses_and_does_nothing() {
        let (mut m, _) = arena();
        let hub = building(&m, 0, "hq");
        let spot = east(m.buildings[&hub].at, 4);
        put_one(&mut m, "barracks", spot);
        let barracks = building(&m, 0, "barracks");
        assert!(m.order(0, &Command::Power { at: barracks, on: false }).unwrap_err().contains("not finished"));
        run(&mut m, 30.0);
        let power = |m: &mut Match, at, on| m.order(0, &Command::Power { at, on });
        let use_of = |m: &mut Match| {
            m.players[0].economy.stock = Stock { water: 500.0, energy: 100.0, ore: 0.0, steel: 500.0 };
            run(m, 0.1);
            m.players[0].economy.net
        };
        let on = use_of(&mut m);
        assert!(power(&mut m, barracks, false).unwrap().text.contains("shut down"));
        let off = use_of(&mut m);
        let def = m.base.building("barracks").unwrap().uses;
        assert!((off.energy - on.energy - def.energy).abs() < 0.01 && (off.water - on.water - def.water).abs() < 0.01, "{on:?} {off:?}");
        // It counts and links as before, and keeps its queue for later.
        assert!(m.buildings[&barracks].online && m.players[0].economy.owned["barracks"] == 1);
        assert!(m.view(0).buildings.iter().any(|b| b.id == barracks && b.off));
        let made = m.order(0, &Command::Make { at: barracks, item: "marine".into() }).unwrap();
        assert!(made.text.contains("shut down"), "{}", made.text);
        let men = |m: &Match| m.units.values().filter(|u| u.owner == 0 && u.def == "marine").count();
        let before = men(&m);
        run(&mut m, 15.0);
        assert!(men(&m) == before && m.buildings[&barracks].progress == 0.0);
        power(&mut m, barracks, true).unwrap();
        run(&mut m, 15.0);
        assert_eq!(men(&m), before + 1);
        // The hub runs always, and so does what costs nothing.
        assert!(power(&mut m, hub, false).is_err());
        assert!(m.order(1, &Command::Power { at: barracks, on: false }).is_err(), "only the owner's");
    }

    #[test]
    fn a_turret_shut_down_holds_its_fire() {
        let (mut m, _) = arena();
        let spot = east(m.buildings[&building(&m, 0, "hq")].at, 4);
        put_one(&mut m, "gatling", spot);
        let gun = building(&m, 0, "gatling");
        run(&mut m, 30.0);
        m.order(0, &Command::Power { at: gun, on: false }).unwrap();
        let near = spot.ring(3).into_iter().find(|h| !m.occupied.contains_key(h) && m.map.get(*h).is_some_and(|t| t.terrain.buildable())).unwrap();
        let foe = m.spawn_unit(1, "tank", near);
        m.units.get_mut(&foe).unwrap().vitals.ammo = Some(0);
        m.players[0].economy.stock = Stock { water: 500.0, energy: 150.0, ore: 0.0, steel: 500.0 };
        let health = |m: &Match| m.units.get(&foe).map_or(0.0, |u| u.vitals.health);
        let full = health(&m);
        run(&mut m, 3.0);
        assert_eq!(health(&m), full);
        m.order(0, &Command::Power { at: gun, on: true }).unwrap();
        run(&mut m, 5.0);
        assert!(health(&m) < full);
    }

    #[test]
    fn the_hub_has_its_own_alarm() {
        let (mut m, at) = arena();
        let hub = building(&m, 0, "hq");
        let other = m.spawn_unit(0, "marine", at);
        m.take_events(0);
        let hit = |m: &mut Match, target| {
            m.shots.push(Shot { left: 0.0, owner: 1, by: Target::Ground(at), from: at, target, damage: 1.0, round: Round::Bullet, spot: Vec2::ZERO, splash: None });
            m.land_shots(0.0);
            notices(m, 0).iter().filter(|n| n.0 == Notice::Attack).count()
        };
        assert_eq!(hit(&mut m, Target::Unit(other)), 1);
        assert_eq!(hit(&mut m, Target::Building(hub)), 1, "at once, whatever else was reported");
        assert_eq!(hit(&mut m, Target::Building(hub)), 0, "but not with every shot");
    }

    #[test]
    fn some_shots_miss() {
        let (mut m, at) = arena();
        m.base.miss = TechTree::embedded().miss;
        assert!((0.01..0.3).contains(&m.base.miss));
        let mine = m.spawn_unit(0, "marine", at);
        let foe = m.spawn_unit(1, "tank", east(at, 3));
        m.units.get_mut(&foe).unwrap().vitals.health = 1e6;
        run(&mut m, 0.3);
        m.take_events(0);
        let arms = m.base.unit("marine").unwrap().weapon.clone().unwrap();
        let (goal, n) = (m.units[&foe].at, 4000);
        for _ in 0..n {
            m.shoot(Target::Unit(mine), 0, at.to_plane(), Target::Unit(foe), goal, &arms);
        }
        m.land_shots(1.0);
        let hits = ((1e6 - m.units[&foe].vitals.health) / arms.damage).round() as i32;
        let share = 1.0 - hits as f32 / n as f32;
        assert!((share - m.base.miss).abs() < 0.02, "{share} missed");
        // Those are seen to go wide.
        let wide = |e: &Event| matches!(e, Event::Shot { target: Target::Ground(_), to, .. } if (0.4..1.2).contains(&Vec2::from(*to).distance(goal)));
        assert_eq!(m.take_events(0).iter().filter(|e| wide(e)).count() as i32, n - hits);

        // Being shot at is enough to shoot back.
        m.base.miss = 1.0;
        let (health, full) = (m.units[&mine].vitals.health, 1e6);
        m.units.get_mut(&foe).unwrap().vitals.health = full;
        m.units.get_mut(&foe).unwrap().attack = None;
        m.shoot(Target::Unit(mine), 0, at.to_plane(), Target::Unit(foe), goal, &arms);
        m.land_shots(1.0);
        assert_eq!((m.units[&foe].vitals.health, m.units[&mine].vitals.health), (full, health));
        assert_eq!(m.units[&foe].attack.map(|a| a.target), Some(Target::Unit(mine)));
    }

    #[test]
    fn units_stand_up_for_those_nearby() {
        // Two hexes behind the drone that gets shot; the APC is out of their range.
        for (how, helps, follows) in [(Stance::CeaseFire, false, false), (Stance::ReturnFire, false, false), (Stance::Pursue, true, true), (Stance::Attack, true, true)] {
            let (mut m, at) = arena();
            let victim = m.spawn_unit(0, "drone", at);
            m.units.get_mut(&victim).unwrap().vitals.health = 1e4;
            let near = m.spawn_unit(0, "marine", east(at, -2));
            let far = m.spawn_unit(0, "marine", east(at, -6));
            let apc = m.spawn_unit(1, "atv", east(at, 4));
            m.units.get_mut(&apc).unwrap().vitals.health = 1e4;
            for u in [near, far] {
                stance(&mut m, 0, u, how);
            }
            run(&mut m, 0.3);
            shoot_at(&mut m, 1, apc, victim, 6.0);
            assert_eq!(m.units[&apc].vitals.health < 1e4, helps, "{how:?}");
            assert_eq!(m.units[&near].hex != east(at, -2), follows, "{how:?}");
            assert_eq!(m.units[&far].hex, east(at, -6), "too far away to care");
        }

        // With the attacker in range they shoot back from where they are.
        let (mut m, at) = arena();
        let victim = m.spawn_unit(0, "marine", at);
        let near = m.spawn_unit(0, "marine", at.neighbor(1));
        let ordered = m.spawn_unit(0, "marine", at.neighbor(2));
        let apc = m.spawn_unit(1, "atv", east(at, 3));
        stance(&mut m, 0, near, Stance::ReturnFire);
        run(&mut m, 0.3);
        let to = east(at, -9);
        m.order(0, &Command::Move { units: vec![ordered], to }).unwrap();
        // One hit is the end of the first: the other takes it up.
        m.units.get_mut(&victim).unwrap().vitals.health = 1.0;
        shoot_at(&mut m, 1, apc, victim, 1.0);
        assert!(!m.units.contains_key(&victim));
        assert_eq!(m.units[&near].attack.map(|a| a.target), Some(Target::Unit(apc)));
        assert_eq!(m.units[&near].hex, at.neighbor(1));
        assert_eq!(m.units[&ordered].goal, Some(to), "orders still come first");
    }

    #[test]
    fn those_told_to_attack_fight_on_the_way_and_go_on() {
        let (mut m, at) = arena();
        let tank = m.spawn_unit(0, "tank", at);
        stance(&mut m, 0, tank, Stance::Attack);
        let foe = m.spawn_unit(1, "marine", east(at, 10) + crate::hex::DIRECTIONS[1] * 2);
        stance(&mut m, 1, foe, Stance::CeaseFire);
        let to = east(at, 16);
        m.order(0, &Command::Move { units: vec![tank], to }).unwrap();
        run(&mut m, 25.0);
        assert!(!m.units.contains_key(&foe));
        assert_eq!(m.units[&tank].hex, to);
    }

    #[test]
    fn whoever_can_shoot_is_the_first_target() {
        let (mut m, at) = arena();
        let mill = m.base.building("windmill").unwrap().clone();
        let site = east(at, 1);
        m.spawn_building(1, &mill, site, vec![site], true);
        let drone = m.spawn_unit(1, "drone", east(at, 2));
        let foe = m.spawn_unit(1, "marine", east(at, 4));
        run(&mut m, 0.3);
        let look = |m: &Match| m.best_target(0, at.to_plane(), &[(m.base.unit("gatling_drone").unwrap().weapon.as_ref().unwrap(), 6.0)], None);
        // Bob's things are only targets once seen.
        assert_eq!(look(&m), None);
        m.spawn_unit(0, "marine", at);
        run(&mut m, 0.3);
        assert_eq!(look(&m), Some(Target::Unit(foe)));
        m.units.remove(&foe);
        assert_eq!(look(&m), Some(Target::Unit(drone)));
        m.units.remove(&drone);
        assert!(matches!(look(&m), Some(Target::Building(_))));
    }

    #[test]
    fn turrets_guard_by_themselves_while_linked() {
        let (mut m, _) = arena();
        let hub = m.map.starts[0];
        let gun = m.order(0, &Command::Build { building: "gatling".into(), at: east(hub, 4), drones: vec![] });
        assert!(gun.unwrap_err().contains("Only the StarFederation"));
        let nest = m.order(0, &Command::Build { building: "wall".into(), at: east(hub, 4), drones: vec![] });
        assert!(nest.unwrap_err().contains("Drone"), "it takes a drone like everything else");
        let def = m.base.building("gatling").unwrap().clone();
        let at = east(hub, 4);
        let id = m.spawn_building(0, &def, at, vec![at], true);
        // Far from any relay.
        let lone = east(hub, 30);
        let off = m.spawn_building(0, &def, lone, vec![lone], true);
        run(&mut m, 7.0);
        assert!(m.buildings[&id].online && !m.buildings[&off].online);

        let foes = [at, lone].map(|h| m.spawn_unit(1, "tank", h + crate::hex::DIRECTIONS[1] * 4));
        for f in foes {
            stance(&mut m, 1, f, Stance::CeaseFire);
        }
        let full = m.units[&foes[0]].vitals.health;
        run(&mut m, 4.0);
        assert!(m.units[&foes[0]].vitals.health < full - 80.0, "it should fire");
        assert_eq!(m.units[&foes[1]].vitals.health, full, "without a link it should not");
        assert!(m.view(0).buildings.iter().any(|b| b.id == id && b.aim.is_some()));

        // Without energy it stops as well.
        m.players[0].economy.stock.energy = 0.0;
        m.players[0].economy.power = 0.0;
        let left = m.units[&foes[0]].vitals.health;
        m.fire_guns(1.0);
        m.land_shots(1.0);
        let after = m.units[&foes[0]].vitals.health;
        m.fire_guns(1.0);
        m.land_shots(1.0);
        assert!(after <= left && m.units[&foes[0]].vitals.health == after);

        // It can be shot back at.
        stance(&mut m, 1, foes[0], Stance::Pursue);
        m.units.get_mut(&foes[0]).unwrap().vitals.health = 1e5;
        run(&mut m, 20.0);
        assert!(!m.buildings.contains_key(&id), "a tank outdoes a turret");
    }

    #[test]
    fn infantry_in_cover_takes_less_damage() {
        let hurt = |place: &str| {
            let (mut m, at) = arena();
            if place == "forest" {
                m.map.plant(at);
            }
            if place == "nest" {
                let def = m.base.building("nest").unwrap().clone();
                m.spawn_building(0, &def, at, vec![at], true);
                run(&mut m, 5.0);
            }
            let kind = if place == "tank" { "tank" } else { "marine" };
            if place == "tank" {
                m.map.plant(at);
            }
            let u = m.spawn_unit(0, kind, at);
            assert_eq!(m.view(0).units.iter().find(|v| v.id == u).unwrap().cover, ["forest", "nest"].contains(&place));
            let before = m.units[&u].vitals.health;
            m.shots.push(Shot { left: 0.0, owner: 1, by: Target::Unit(0), from: at, target: Target::Unit(u), damage: 50.0, round: Round::Bullet, spot: Vec2::ZERO, splash: None });
            m.land_shots(0.1);
            before - m.units[&u].vitals.health
        };
        assert_eq!(["open", "forest", "nest", "tank"].map(hurt), [50.0, 40.0, 40.0, 50.0]);
    }

    #[test]
    fn houses_shelter_the_infantry_that_got_there_first() {
        let (mut m, at) = arena();
        m.map.house(at);
        let men: Vec<Id> = (0..7).map(|i| m.spawn_unit(0, "marine", east(at, -4).spiral(1)[i])).collect();
        let tank = m.spawn_unit(0, "tank", east(at, -6));
        let foe = m.spawn_unit(1, "conscript", east(at, 9));
        stance(&mut m, 1, foe, Stance::CeaseFire);
        men.iter().for_each(|u| stance(&mut m, 0, *u, Stance::CeaseFire));
        m.order(0, &Command::Move { units: men.iter().copied().chain([tank]).collect(), to: at }).unwrap();
        run(&mut m, 8.0);
        let inside: Vec<Id> = m.units.values().filter(|u| u.hex == at).map(|u| u.id).collect();
        assert_eq!(inside.len(), 5, "as many as on any hex");
        assert!(!inside.contains(&tank) && inside.iter().all(|u| m.in_cover(&m.units[u])));

        // It counts as cover, by a number of its own.
        m.base.urban = 0.5;
        let before = m.units[&inside[0]].vitals.health;
        m.hurt(&Shot { left: 0.0, owner: 1, by: Target::Unit(foe), from: at, target: Target::Unit(inside[0]), damage: 20.0, round: Round::Bullet, spot: Vec2::ZERO, splash: None });
        assert_eq!(before - m.units[&inside[0]].vitals.health, 10.0);

        // The enemy has to stay outside, and gets in once they have left.
        m.order(1, &Command::Move { units: vec![foe], to: at }).unwrap();
        run(&mut m, 12.0);
        assert!(m.units[&foe].hex.distance(at) == 1 && m.units[&foe].path.is_empty(), "{:?}", m.units[&foe].hex);
        m.order(0, &Command::Move { units: men, to: east(at, -5) }).unwrap();
        run(&mut m, 5.0);
        m.order(1, &Command::Move { units: vec![foe], to: at }).unwrap();
        run(&mut m, 4.0);
        assert_eq!(m.units[&foe].hex, at);
        // Nobody can build on it.
        let nest = m.base.building("nest").unwrap().clone();
        assert!(check_site(&m.map, &m.occupied, &nest, at).is_err());
    }

    #[test]
    fn nests_hold_four_of_their_owners_infantry() {
        let (mut m, at) = arena();
        let def = m.base.building("nest").unwrap().clone();
        let nest = m.spawn_building(0, &def, at, vec![at], true);
        run(&mut m, 5.0);
        assert!(m.buildings[&nest].online, "it needs no link, however far out it is");
        let from = east(at, -5);
        let men: Vec<Id> = (0..6).map(|i| m.spawn_unit(0, "marine", from.neighbor(i))).collect();
        let tank = m.spawn_unit(0, "tank", from);
        let foe = m.spawn_unit(1, "marine", east(at, 5));
        stance(&mut m, 1, foe, Stance::CeaseFire);
        for u in [men.clone(), vec![tank]] {
            m.order(0, &Command::Move { units: u, to: at }).unwrap();
        }
        m.order(1, &Command::Move { units: vec![foe], to: at }).unwrap();
        run(&mut m, 8.0);
        let inside: Vec<&Unit> = m.units.values().filter(|u| u.hex == at).collect();
        assert_eq!(inside.len(), 4);
        assert!(inside.iter().all(|u| men.contains(&u.id) && m.in_cover(u)));
        for (i, a) in inside.iter().enumerate() {
            assert!(inside[i + 1..].iter().all(|b| a.at.distance(b.at) > 0.2), "each has a place of their own");
        }
        // Full: one more finds a place beside it. If one leaves, there is room.
        let out = *men.iter().find(|u| m.units[u].hex != at).unwrap();
        let first = inside[0].id;
        m.order(0, &Command::Move { units: vec![out], to: at }).unwrap();
        run(&mut m, 3.0);
        assert_ne!(m.units[&out].hex, at);
        m.order(0, &Command::Move { units: vec![first], to: east(at, -4) }).unwrap();
        run(&mut m, 4.0);
        m.order(0, &Command::Move { units: vec![out], to: at }).unwrap();
        run(&mut m, 4.0);
        assert_eq!(m.units[&out].hex, at);
        // Nobody links through it or charges at it.
        assert!(m.scene(0).posts.iter().all(|p| p.at != at));
    }

    #[test]
    fn some_weapons_are_better_against_some_targets() {
        let (mut m, at) = arena();
        let mill = m.base.building("windmill").unwrap().clone();
        let site = east(at, 4);
        let b = m.spawn_building(1, &mill, site, vec![site], true);
        run(&mut m, 6.0);
        let tank = m.spawn_unit(0, "tank", at);
        let arms = m.base.unit("tank").unwrap().weapon.clone().unwrap();
        assert_eq!(arms.hit(Class::Building), arms.damage * 1.5);
        assert_eq!(arms.hit(Class::Vehicle), arms.damage);
        run(&mut m, 0.3);
        let full = m.buildings[&b].health;
        m.order(0, &Command::Attack { units: vec![tank], target: Target::Building(b) }).unwrap();
        while m.buildings.get(&b).is_some_and(|b| b.health == full) {
            run(&mut m, 0.1);
        }
        assert!((full - m.buildings[&b].health - arms.damage * 1.5).abs() < 0.01);
    }

    /// A shot by hand, for what does not depend on aiming.
    fn attack(m: &mut Match, who: u8, by: Id, target: Target) {
        m.order(who, &Command::Attack { units: vec![by], target }).unwrap();
    }

    #[test]
    fn snipers_need_one_shot_but_not_for_heavy_infantry() {
        for (def, dies) in [("conscript", true), ("commando", true), ("cyborg", false), ("mech", false)] {
            let (mut m, at) = arena();
            m.base.miss = 0.0;
            let sniper = m.spawn_unit(0, "sniper", at);
            let foe = m.spawn_unit(1, def, east(at, 7));
            m.map.plant(east(at, 7));
            stance(&mut m, 1, foe, Stance::CeaseFire);
            run(&mut m, 0.3);
            attack(&mut m, 0, sniper, Target::Unit(foe));
            run(&mut m, 2.0);
            assert_eq!(!m.units.contains_key(&foe), dies, "{def}, whatever the cover");
            assert_eq!(m.units[&sniper].vitals.ammo, Some(19));
        }
        let (mut m, at) = arena();
        let sniper = m.spawn_unit(0, "sniper", at);
        let tank = m.spawn_unit(1, "tank", east(at, 5));
        run(&mut m, 0.3);
        assert!(m.order(0, &Command::Attack { units: vec![sniper], target: Target::Unit(tank) }).unwrap_err().contains("vehicles"));
    }

    #[test]
    fn medics_heal_and_mechanics_repair() {
        let (mut m, at) = arena();
        let steel = m.players[0].economy.stock.steel;
        let medic = m.spawn_unit(0, "medic", at);
        let man = m.spawn_unit(0, "marine", at.neighbor(0));
        let suit = m.spawn_unit(0, "mech", at.neighbor(2));
        let tank = m.spawn_unit(0, "tank", at.neighbor(3));
        for u in [man, suit, tank] {
            m.units.get_mut(&u).unwrap().vitals.health = 30.0;
        }
        run(&mut m, 4.0);
        assert!(m.units[&man].vitals.health + m.units[&suit].vitals.health > 80.0);
        assert!(m.units[&tank].vitals.health == 30.0 && m.players[0].economy.stock.steel >= steel, "healing is free");
        m.units.remove(&medic);
        m.spawn_unit(0, "mechanic", at);
        run(&mut m, 4.0);
        assert!(m.units[&tank].vitals.health > 80.0);
    }

    #[test]
    fn jet_troopers_cross_water_and_come_down_on_land() {
        let mut m = duel(3);
        let wet = |m: &Match, h: Hex| m.map.get(h).is_some_and(|t| t.terrain.is_water());
        // Somewhere with water between here and there.
        let shore = m.map.iter().map(|t| t.0).find(|h| m.map.can_step(Kind::Infantry, *h, *h) && h.ring(3).into_iter().any(|r| wet(&m, r) && r.spiral(1).into_iter().all(|n| wet(&m, n)))).unwrap();
        let lake = shore.ring(3).into_iter().find(|r| r.spiral(1).into_iter().all(|n| wet(&m, n))).unwrap();
        let jet = m.spawn_unit(0, "jet", shore);
        let marine = m.spawn_unit(0, "marine", shore);
        assert!(m.order(0, &Command::Fly { units: vec![marine], on: true }).is_err());
        let full = m.units[&jet].vitals.energy;
        m.order(0, &Command::Fly { units: vec![jet, marine], on: true }).unwrap();
        assert_eq!((m.class(Target::Unit(jet)), m.view(0).units.iter().find(|u| u.id == jet).unwrap().kind), (Some(Class::Flying), Kind::Flying));
        m.order(0, &Command::Move { units: vec![jet], to: lake }).unwrap();
        run(&mut m, 4.0);
        assert_eq!(m.units[&jet].hex, lake);
        assert!(m.units[&jet].vitals.energy < full - 5.0, "staying up is not free");
        // It can't stand there: it lands beside the water.
        m.order(0, &Command::Fly { units: vec![jet], on: false }).unwrap();
        run(&mut m, 6.0);
        let u = &m.units[&jet];
        assert!(u.kind == Kind::Infantry && !wet(&m, u.hex) && u.path.is_empty(), "{:?} at {:?}", u.kind, u.hex);
        assert_eq!(u.speed, m.base.unit("jet").unwrap().speed);
        // Out of energy, it comes down by itself.
        m.order(0, &Command::Fly { units: vec![jet], on: true }).unwrap();
        m.units.get_mut(&jet).unwrap().vitals.energy = 1.5;
        run(&mut m, 4.0);
        assert_eq!(m.units[&jet].kind, Kind::Infantry);
        assert!(notices(&mut m, 0).iter().any(|n| n.1.contains("low on energy")));
        assert!(m.order(0, &Command::Fly { units: vec![jet], on: true }).unwrap_err().contains("energy"));
    }

    #[test]
    fn what_flies_is_hit_only_by_what_reaches_it() {
        let (mut m, at) = arena();
        let jet = m.spawn_unit(0, "jet", at);
        let flak = m.spawn_unit(1, "flak", east(at, 3));
        let grenadier = m.spawn_unit(1, "grenadier", east(at, 2));
        run(&mut m, 0.3);
        let shoot = |by| Command::Attack { units: vec![by], target: Target::Unit(jet) };
        assert!(m.order(1, &shoot(flak)).is_err() && m.order(1, &shoot(grenadier)).is_ok());
        m.order(0, &Command::Fly { units: vec![jet], on: true }).unwrap();
        assert!(m.order(1, &shoot(flak)).is_ok() && m.order(1, &shoot(grenadier)).is_err());
        run(&mut m, 0.2);
        assert!(m.units[&grenadier].attack.is_none(), "it is out of reach now");
    }

    #[test]
    fn commissars_shoot_one_and_the_rest_fight_on() {
        let (mut m, at) = arena();
        let men: Vec<Id> = (0..4).map(|i| m.spawn_unit(0, "conscript", at.neighbor(i))).collect();
        let boss = m.spawn_unit(0, "commissar", at);
        m.units.get_mut(&men[2]).unwrap().vitals.health = 20.0;
        for u in &men[1..] {
            assert!(m.flee(*u, east(at, 5), 9));
        }
        run(&mut m, 0.5);
        assert!(!m.units.contains_key(&men[2]), "the weakest of them");
        for u in [men[0], men[1], men[3], boss] {
            let u = &m.units[&u];
            assert!(u.fleeing.is_none() && (u.nerve > m.time + 10.0 || u.id == boss));
        }
        assert!(m.steadied(&m.units[&boss]), "and they never run themself");
        let told = notices(&mut m, 0);
        assert!(told.iter().any(|n| n.1 == "Commissar shot a Conscript who fled: the others fight on"), "{told:?}");
    }

    #[test]
    fn flames_burn_those_who_stand_together() {
        let (mut m, at) = arena();
        m.base.miss = 0.0;
        let flamer = m.spawn_unit(0, "flamer", at);
        let men: Vec<Id> = (0..3).map(|_| m.spawn_unit(1, "marine", east(at, 2))).collect();
        men.iter().for_each(|u| stance(&mut m, 1, *u, Stance::CeaseFire));
        run(&mut m, 1.0);
        attack(&mut m, 0, flamer, Target::Unit(men[0]));
        run(&mut m, 4.0);
        assert!(!m.units.contains_key(&men[0]));
        assert!(men[1..].iter().all(|u| m.units.get(u).is_none_or(|u| u.vitals.health < 60.0)));
    }

    #[test]
    fn artillery_needs_someone_to_see_the_target_and_room() {
        for (def, least, range) in [("mortar", 3, 9), ("cruise", 4, 11)] {
            let (mut m, at) = arena();
            m.base.miss = 0.0;
            let gun = m.spawn_unit(0, def, at);
            let mill = m.base.building("windmill").unwrap().clone();
            let site = east(at, range - 1);
            let b = m.spawn_building(1, &mill, site, vec![site], true);
            run(&mut m, 0.5);
            assert!(m.order(0, &Command::Attack { units: vec![gun], target: Target::Building(b) }).is_err(), "nobody sees it");
            m.spawn_unit(0, "marine", site.neighbor(1));
            run(&mut m, 7.0);
            attack(&mut m, 0, gun, Target::Building(b));
            run(&mut m, 9.0);
            assert!(m.units[&gun].hex.distance(at) <= 1, "it can stay where it is");
            let full = mill.health;
            assert!(m.buildings.get(&b).is_none_or(|b| b.health < full), "{def}");
            // An enemy beside it: it has to back off first.
            m.buildings.remove(&b);
            let here = m.units[&gun].hex;
            let foe = m.spawn_unit(1, "mcv", here.neighbor(0));
            run(&mut m, 0.3);
            attack(&mut m, 0, gun, Target::Unit(foe));
            run(&mut m, 9.0);
            assert!(m.units[&gun].hex.distance(here.neighbor(0)) > least, "{def} is at {:?}", m.units[&gun].hex);
            assert!(m.units[&foe].vitals.health < 400.0);
        }
    }

    #[test]
    fn commandos_swim_and_blow_up_buildings() {
        let (mut m, at) = arena();
        let mill = m.base.building("windmill").unwrap().clone();
        let site = east(at, 4);
        let b = m.spawn_building(1, &mill, site, vec![site], true);
        run(&mut m, 7.0);
        let commando = m.spawn_unit(0, "commando", at);
        run(&mut m, 0.3);
        attack(&mut m, 0, commando, Target::Building(b));
        while m.units[&commando].vitals.ammo == Some(150) {
            run(&mut m, 0.1);
            assert!(m.time < 60.0, "never got there");
        }
        assert_eq!(m.units[&commando].vitals.ammo, Some(125));
        run(&mut m, 3.0);
        assert!(m.buildings.contains_key(&b), "it takes a while");
        run(&mut m, 1.5);
        assert!(!m.buildings.contains_key(&b));
        assert!(m.units[&commando].hex.distance(site) >= 3, "and is gone by then");
        // On open water, where no other infantry goes.
        let m = duel(3);
        let wet = m.map.iter().find(|(_, t)| t.terrain == Terrain::DeepWater).unwrap().0;
        let blocked = HashSet::new();
        let end = |kind| find_path(&m.map, kind, &blocked, m.map.starts[0], wet).unwrap().last().copied();
        assert!(end(Kind::Swimmer) == Some(wet) && end(Kind::Infantry) != Some(wet));
    }

    #[test]
    fn a_hub_survives_more_than_one_charge() {
        for def in ["commando", "fanatic"] {
            let mut m = duel(9);
            let hub = settled(&mut m, 1);
            let full = m.buildings[&hub].health;
            let near = m.buildings[&hub].at.ring(3).into_iter().find(|h| m.map.can_step(Kind::Infantry, *h, *h)).unwrap();
            let u = m.spawn_unit(0, def, near);
            run(&mut m, 0.3);
            attack(&mut m, 0, u, Target::Building(hub));
            run(&mut m, 9.0);
            assert!((m.buildings[&hub].health - full * (1.0 - m.base.hub_loss)).abs() < 1.0, "{def}");
        }
    }

    #[test]
    fn fanatics_take_everyone_there_with_them() {
        let (mut m, at) = arena();
        let fanatic = m.spawn_unit(0, "fanatic", at);
        let friend = m.spawn_unit(0, "conscript", east(at, 5));
        let foes: Vec<Id> = ["marine", "mech", "tank"].iter().map(|d| m.spawn_unit(1, d, east(at, 5))).collect();
        let beside = m.spawn_unit(1, "marine", east(at, 7));
        for u in foes.iter().chain([&beside]) {
            stance(&mut m, 1, *u, Stance::CeaseFire);
        }
        run(&mut m, 0.2);
        // They have all found a place on that hex.
        for u in &foes {
            m.units.get_mut(u).unwrap().hex = east(at, 5);
        }
        attack(&mut m, 0, fanatic, Target::Unit(foes[2]));
        run(&mut m, 4.0);
        assert!(!m.units.contains_key(&fanatic));
        let left: Vec<&str> = foes.iter().filter_map(|u| m.units.get(u)).map(|u| u.def.as_str()).collect();
        assert!(left.is_empty(), "{left:?}");
        assert!(m.units.contains_key(&friend) && m.units.contains_key(&beside));
        let events = m.take_events(1);
        assert!(events.iter().any(|e| matches!(e, Event::Destroyed { id, round: Round::Charge, .. } if *id == fanatic)));
    }

    #[test]
    fn two_weapons_each_have_their_targets() {
        let (mut m, at) = arena();
        m.base.miss = 0.0;
        let cyborg = m.spawn_unit(0, "cyborg", at);
        let rounds = |m: &mut Match| -> Vec<Round> {
            let events = m.take_events(0);
            events.into_iter().filter_map(|e| if let Event::Shot { round, by: Some(b), .. } = e { (b == cyborg).then_some(round) } else { None }).collect()
        };
        for (def, round) in [("tank", Round::Shell), ("marine", Round::Bullet), ("gatling_drone", Round::Bullet)] {
            let foe = m.spawn_unit(1, def, east(at, 4));
            stance(&mut m, 1, foe, Stance::CeaseFire);
            run(&mut m, 0.3);
            attack(&mut m, 0, cyborg, Target::Unit(foe));
            run(&mut m, 1.0);
            let seen = rounds(&mut m);
            assert!(!seen.is_empty() && seen.iter().all(|r| *r == round), "{def}: {seen:?}");
            m.units.remove(&foe);
            run(&mut m, 0.3);
        }
        // By itself it takes on whatever comes, too.
        stance(&mut m, 0, cyborg, Stance::Attack);
        m.spawn_unit(1, "gatling_drone", east(at, 4));
        run(&mut m, 1.0);
        assert!(!rounds(&mut m).is_empty());
        // Too large for a nest, and only two fit on a hex.
        assert!(bars(&HashMap::from([(at, 1)]), &m.buildings, at, 0, 0, Kind::Heavy));
        assert_eq!(m.limit(0, Kind::Heavy, at), 2);
    }

    #[test]
    fn attackers_close_in_fire_and_run_dry() {
        let mut m = duel(9);
        settled(&mut m, 0);
        let from = m.map.starts[0].ring(3).into_iter().find(|h| m.map.can_step(Kind::Vehicle, *h, *h)).unwrap();
        let apc = m.spawn_unit(0, "gatling_tank", from);
        let reachable = m.map.reachable(from);
        let spot = *reachable.iter().find(|h| h.distance(from) == 9).unwrap();
        m.order(0, &Command::Attack { units: vec![apc], target: Target::Ground(spot) }).unwrap();
        run(&mut m, 6.0);
        let u = &m.units[&apc];
        assert!(u.hex.distance(spot) <= 6 && u.vitals.ammo.unwrap() < 320, "at {:?}, {:?}", u.hex, u.vitals);
        assert!(m.take_events(0).iter().any(|e| matches!(e, Event::Shot { by: Some(id), .. } if *id == apc)));
        m.units.get_mut(&apc).unwrap().vitals.ammo = Some(2);
        run(&mut m, 3.0);
        assert!(m.units[&apc].attack.is_none() && notices(&mut m, 0).iter().any(|n| n.1.contains("out of ammo")));
    }

    #[test]
    fn nearest_idle_drone_takes_the_oldest_site() {
        let at = |x: f32| Vec2::new(x, 0.0);
        let sites = [("old", at(10.0)), ("new", at(0.0))];
        assert_eq!(assign(&sites, &[("a", at(1.0)), ("b", at(9.0))]), [("b", "old"), ("a", "new")]);
        assert_eq!(assign(&sites, &[("a", at(1.0))]), [("a", "old")]);
        assert!(assign::<_, &str>(&sites, &[]).is_empty());
    }

    #[test]
    fn headings_turn_the_short_way() {
        for to in [Vec2::X, Vec2::Y, Vec2::new(-0.6, 0.8)] {
            assert!((glam::Quat::from_rotation_y(yaw(to)) * Vec3::NEG_Z).xz().distance(to) < 1e-5);
        }
        assert!((turn(3.0, -3.0, 1.0) + 3.0).abs() < 1e-5);
        assert!(turn(3.0, -3.0, 0.5).abs() > 3.0, "through pi, not through 0");
    }

    /// Land, with a sea ten hexes wide from `at` eastwards, and StarFederation for Bob.
    fn seaside() -> (Match, Hex) {
        let (mut m, middle) = arena();
        m.players[1].faction = Faction::StarFederation;
        m.players[1].tech = TechTree::embedded().side(Faction::StarFederation);
        let wet: Vec<Hex> = m.map.iter().map(|(h, _)| h).filter(|h| (0..10).contains(&(h.to_offset().0 - middle.to_offset().0))).collect();
        wet.into_iter().for_each(|h| m.map.flood(h));
        (m, middle)
    }

    fn sees(m: &Match, who: u8, id: Id) -> bool {
        m.view(who).units.iter().any(|u| u.id == id)
    }

    #[test]
    fn walls_let_only_their_owner_through() {
        let (mut m, at) = arena();
        // Right across the map, two thick in no place.
        let (column, height) = (at.to_offset().0, m.map.height);
        for row in 0..height {
            put_one(&mut m, "wall", Hex::from_offset(column, row));
        }
        run(&mut m, 2.0);
        assert!(m.scene(0).works_at(m.base.building("wall").unwrap(), at), "needs no link");
        let mine = [m.spawn_unit(0, "tank", east(at, -4)), m.spawn_unit(0, "marine", east(at, -3))];
        let theirs = m.spawn_unit(1, "tank", east(at, 5));
        m.order(0, &Command::Move { units: mine.to_vec(), to: east(at, 3) }).unwrap();
        let there = m.order(1, &Command::Move { units: vec![theirs], to: east(at, -8) }).unwrap();
        assert!(there.text.contains("no way"), "{}", there.text);
        for u in mine.iter().chain([&theirs]) {
            stance_any(&mut m, *u, Stance::CeaseFire);
        }
        run(&mut m, 9.0);
        assert!(mine.iter().all(|u| m.units[u].hex.to_offset().0 > column), "their owner goes through");
        assert!(m.units[&theirs].hex.to_offset().0 > column, "nobody else does");
        // Nobody stops on one.
        m.order(0, &Command::Move { units: mine.to_vec(), to: at }).unwrap();
        run(&mut m, 9.0);
        assert!(mine.iter().all(|u| !m.occupied.contains_key(&m.units[u].hex)));

        // Whoever has to get behind it takes it down, but wastes no shots on it otherwise.
        mine.iter().for_each(|u| drop(m.units.remove(u)));
        assert_eq!(m.best_target(1, at.to_plane(), &[(&m.base.unit("tank").unwrap().weapon.clone().unwrap(), 6.0)], None), None);
        let depot = m.base.building("depot").unwrap().clone();
        let goal = east(at, -9);
        let depot = m.spawn_building(0, &depot, goal, vec![goal], true);
        let scout = m.spawn_unit(1, "gatling_drone", east(goal, -3));
        stance_any(&mut m, scout, Stance::CeaseFire);
        m.units.get_mut(&scout).unwrap().vitals.health = 1e6;
        run(&mut m, 8.0);
        stance_any(&mut m, theirs, Stance::Pursue);
        let walls = |m: &Match| m.buildings.values().filter(|b| b.wall).count();
        m.order(1, &Command::Attack { units: vec![theirs], target: Target::Building(depot) }).unwrap();
        run(&mut m, 40.0);
        assert_eq!(walls(&m), height as usize - 1, "one is enough");
        assert!(!m.buildings.contains_key(&depot), "and then to what it was sent for");
    }

    fn stance_any(m: &mut Match, u: Id, how: Stance) {
        let who = m.units[&u].owner;
        stance(m, who, u, how);
    }

    #[test]
    fn nests_heal_and_open_ground_does_not() {
        let (mut m, at) = arena();
        put_one(&mut m, "nest", at);
        run(&mut m, 5.0);
        let (inside, outside) = (m.spawn_unit(0, "marine", at), m.spawn_unit(0, "marine", east(at, 2)));
        for u in [inside, outside] {
            m.units.get_mut(&u).unwrap().vitals.health = 20.0;
        }
        run(&mut m, 5.0);
        assert!((m.units[&inside].vitals.health - 35.0).abs() < 1.0 && m.units[&outside].vitals.health == 20.0);
        run(&mut m, 30.0);
        assert_eq!(m.units[&inside].vitals.health, 80.0, "no better than new");
    }

    /// Rockets come four at a time, and artillery goes where it is told, but not near.
    #[test]
    fn turrets_of_the_higher_tiers() {
        let (mut m, at) = arena();
        put_one(&mut m, "launcher", at);
        put_one(&mut m, "artillery", east(at, 1));
        let (rockets, howitzer) = (building(&m, 0, "launcher"), building(&m, 0, "artillery"));
        for id in [rockets, howitzer] {
            let b = m.buildings.get_mut(&id).unwrap();
            (b.site, b.online, b.linked) = (None, true, false);
        }
        let foe = m.spawn_unit(1, "mcv", east(at, 5));
        m.units.get_mut(&foe).unwrap().vitals.health = 1e6;
        m.watched = true;
        run(&mut m, 3.0);
        let shots = |m: &mut Match, round: Round| m.take_record().iter().filter(|e| matches!(e, Event::Shot { round: r, .. } if *r == round)).count();
        assert_eq!(shots(&mut m, Round::Rocket), 4, "and then it reloads");
        run(&mut m, 4.0);
        assert_eq!(shots(&mut m, Round::Howitzer), 0, "too close for that");

        let mut fire = |target| m.order(0, &Command::Attack { units: vec![howitzer], target });
        assert!(fire(Target::Unit(foe)).unwrap_err().contains("Too close"));
        assert!(fire(Target::Ground(east(at, 20))).unwrap_err().contains("Out of range"));
        assert!(fire(Target::Ground(east(at, 12))).is_ok());
        let far = m.spawn_unit(1, "mcv", east(at, 12));
        let full = m.units[&far].vitals.health;
        assert!(!sees(&m, 0, far));
        run(&mut m, 14.0);
        assert!(m.units[&far].vitals.health < full, "it fires at the place, whoever is there");
        m.order(0, &Command::Stop { units: vec![howitzer] }).unwrap();
        m.take_record();
        run(&mut m, 14.0);
        assert_eq!(shots(&mut m, Round::Howitzer), 0, "by itself only at what somebody sees");
        m.spawn_unit(0, "marine", east(at, 15));
        run(&mut m, 14.0);
        assert!(shots(&mut m, Round::Howitzer) > 0);
    }

    #[test]
    fn submarines_are_heard_by_few() {
        let (mut m, at) = seaside();
        let sub = m.spawn_unit(1, "submarine", east(at, 7));
        stance(&mut m, 1, sub, Stance::CeaseFire);
        let ship = m.spawn_unit(0, "destroyer", east(at, 3));
        run(&mut m, 0.5);
        assert!(!sees(&m, 0, sub) && sees(&m, 1, ship), "in sight, but under water");
        assert!(m.order(0, &Command::Attack { units: vec![ship], target: Target::Unit(sub) }).unwrap_err().contains("see"));

        // Sonar finds it, and only torpedoes hit it.
        let frigate = m.spawn_unit(0, "frigate", east(at, 2));
        run(&mut m, 0.5);
        assert!(sees(&m, 0, sub) && m.view(0).units.iter().any(|u| u.id == sub && u.under));
        assert!(m.order(0, &Command::Attack { units: vec![ship], target: Target::Unit(sub) }).unwrap_err().contains("under water"));
        let full = m.units[&sub].vitals.health;
        m.order(0, &Command::Attack { units: vec![frigate], target: Target::Unit(sub) }).unwrap();
        run(&mut m, 5.0);
        assert!(m.units[&sub].vitals.health <= full - 100.0);
        m.units.remove(&frigate);
        run(&mut m, 0.5);
        assert!(!sees(&m, 0, sub));

        // Firing gives it away for a while, but it can't fire at the land.
        stance(&mut m, 1, sub, Stance::Pursue);
        let marine = m.spawn_unit(0, "marine", east(at, -1));
        assert!(m.order(1, &Command::Attack { units: vec![sub], target: Target::Unit(marine) }).is_err());
        let full = m.units[&ship].vitals.health;
        m.order(1, &Command::Attack { units: vec![sub], target: Target::Unit(ship) }).unwrap();
        run(&mut m, 1.0);
        assert!(sees(&m, 0, sub));
        run(&mut m, 2.0);
        assert!(m.units[&ship].vitals.health < full - 100.0);
        m.order(1, &Command::Stop { units: vec![sub] }).unwrap();
        stance(&mut m, 1, sub, Stance::CeaseFire);
        run(&mut m, 5.0);
        assert!(!sees(&m, 0, sub), "quiet again");
    }

    #[test]
    fn infantry_boards_fires_from_the_deck_and_lands() {
        let (mut m, at) = seaside();
        let ship = m.spawn_unit(0, "frigate", east(at, 8));
        let men: Vec<Id> = (0..7).map(|i| m.spawn_unit(0, if i == 0 { "rocketeer" } else { "marine" }, east(at, -3 - i % 2))).collect();
        assert!(m.order(0, &Command::Board { units: vec![ship], ship }).is_err());
        let done = m.order(0, &Command::Board { units: men.clone(), ship }).unwrap();
        assert!(done.text.contains("no room for 1"), "{}", done.text);
        run(&mut m, 12.0);
        assert_eq!(m.units[&ship].cargo.len(), 6, "the ship comes to the shore for them");
        assert_eq!(m.view(0).units.iter().filter(|u| u.def == "marine").count(), 1);
        let v = m.view(0);
        assert_eq!(v.units.iter().find(|u| u.id == ship).unwrap().own.as_ref().unwrap().cargo.len(), 6);

        // To the other side, past something to shoot at.
        let foe = m.spawn_unit(1, "mcv", east(at, 13));
        m.units.get_mut(&foe).unwrap().vitals.health = 1e6;
        m.order(0, &Command::Move { units: vec![ship], to: east(at, 9) }).unwrap();
        run(&mut m, 10.0);
        m.watched = true;
        m.order(0, &Command::Attack { units: vec![ship], target: Target::Unit(foe) }).unwrap();
        run(&mut m, 4.0);
        let rounds: HashSet<String> = m.take_record().iter().filter_map(|e| if let Event::Shot { round, .. } = e { Some(format!("{round:?}")) } else { None }).collect();
        assert!(rounds.contains("Rocket") && rounds.contains("Bullet"), "{rounds:?}");

        m.order(0, &Command::Unload { units: vec![ship], to: Some(east(at, 12)) }).unwrap();
        run(&mut m, 8.0);
        assert!(m.units[&ship].cargo.is_empty());
        for id in &men[..6] {
            let u = &m.units[id];
            assert!(u.hex.distance(m.units[&ship].hex) <= 2 && !m.map.get(u.hex).unwrap().terrain.is_water(), "{:?}", u.hex);
        }
        assert!(m.order(0, &Command::Unload { units: vec![ship], to: None }).unwrap_err().contains("nobody"));
    }

    #[test]
    fn boarding_goes_round_a_cliff() {
        let (mut m, at) = seaside();
        let ship = m.spawn_unit(0, "frigate", at);
        // Straight ahead it goes up a slope, from where they could only look down on the ship.
        m.map.get_mut(east(at, -2)).unwrap().level += 1;
        m.map.get_mut(east(at, -1)).unwrap().level += 2;
        let man = m.spawn_unit(0, "marine", east(at, -3));
        m.order(0, &Command::Board { units: vec![man], ship }).unwrap();
        run(&mut m, 8.0);
        assert_eq!(m.units[&ship].cargo.len(), 1, "{:?}", notices(&mut m, 0));
    }

    #[test]
    fn passengers_sink_with_their_ship_unless_they_swim() {
        let (mut m, at) = seaside();
        let ship = m.spawn_unit(0, "frigate", at);
        let men = ["marine", "marine", "commando"].map(|d| m.spawn_unit(0, d, east(at, -1)));
        m.order(0, &Command::Board { units: men.to_vec(), ship }).unwrap();
        run(&mut m, 2.0);
        assert_eq!(m.units[&ship].cargo.len(), 3);
        m.order(0, &Command::Move { units: vec![ship], to: east(at, 5) }).unwrap();
        run(&mut m, 5.0);
        let sub = m.spawn_unit(1, "submarine", east(at, 9));
        m.units.get_mut(&ship).unwrap().vitals.health = 10.0;
        run(&mut m, 0.3);
        m.order(1, &Command::Attack { units: vec![sub], target: Target::Unit(ship) }).unwrap();
        run(&mut m, 4.0);
        assert!(!m.units.contains_key(&ship) && m.units.contains_key(&men[2]) && !m.units.contains_key(&men[0]));
        assert!(notices(&mut m, 0).iter().any(|n| n.0 == Notice::Lost && n.1.contains("with 2 on board")));
    }

    #[test]
    fn carriers_send_drones_and_build_new_ones() {
        let (mut m, at) = seaside();
        let ship = m.spawn_unit(0, "carrier", at);
        let foe = m.spawn_unit(1, "mcv", east(at, 12));
        m.units.get_mut(&foe).unwrap().vitals.health = 1e6;
        assert!(m.order(0, &Command::Attack { units: vec![ship], target: Target::Unit(foe) }).is_err(), "somebody has to see it");
        m.spawn_unit(0, "marine", east(at, 11));
        run(&mut m, 0.5);
        m.order(0, &Command::Attack { units: vec![ship], target: Target::Unit(foe) }).unwrap();
        run(&mut m, 5.0);
        let drones = |m: &Match| m.units.values().filter(|u| u.home == Some(ship)).map(|u| u.id).collect::<Vec<_>>();
        let out = drones(&m);
        assert!(out.len() >= 3, "{out:?}");
        assert!(m.order(0, &Command::Move { units: out.clone(), to: at }).is_err(), "nobody else commands them");
        assert!(m.units[&foe].vitals.health < 1e6);
        let steel = m.players[0].economy.stock.steel;
        m.order(0, &Command::Stop { units: vec![ship] }).unwrap();
        run(&mut m, 25.0);
        assert!(m.units[&ship].vitals.ammo == Some(6) && drones(&m).is_empty(), "they come back");
        assert!(m.players[0].economy.stock.steel >= steel, "so none had to be built");
        m.order(0, &Command::Attack { units: vec![ship], target: Target::Unit(foe) }).unwrap();
        run(&mut m, 5.0);

        // Shot down, and built again for steel.
        m.order(0, &Command::Stop { units: vec![ship] }).unwrap();
        drones(&m).iter().for_each(|d| drop(m.units.remove(d)));
        m.units.get_mut(&ship).unwrap().vitals.ammo = Some(0);
        m.players[0].economy.stock = Stock { steel: 60.0, energy: 100.0, water: 100.0, ore: 0.0 };
        m.buildings.values_mut().for_each(|b| b.off = true);
        run(&mut m, 40.0);
        assert_eq!(m.units[&ship].vitals.ammo, Some(2), "as many as there is steel for");
        // Without their ship they fall down.
        m.order(0, &Command::Attack { units: vec![ship], target: Target::Unit(foe) }).unwrap();
        run(&mut m, 2.0);
        assert!(!drones(&m).is_empty());
        m.units.remove(&ship);
        run(&mut m, 25.0);
        assert!(drones(&m).is_empty());
    }

    /// The NeoAlliance against the StarFederation, on open ground.
    fn skies() -> (Match, Hex) {
        let (mut m, at) = arena();
        m.players[1].faction = Faction::StarFederation;
        m.players[1].tech = TechTree::embedded().side(Faction::StarFederation);
        (m, at)
    }

    #[test]
    fn aircraft_pick_up_infantry_and_set_it_down_anywhere() {
        let (mut m, at) = seaside();
        let helix = m.spawn_unit(0, "helix", east(at, -8));
        let mut men: Vec<Id> = (0..5).map(|i| m.spawn_unit(0, "marine", east(at, -2 - i % 2))).collect();
        men.push(m.spawn_unit(0, "jet", east(at, -2)));
        m.order(0, &Command::Board { units: men.clone(), ship: helix }).unwrap();
        run(&mut m, 1.0);
        assert!(m.units[&helix].cargo.is_empty(), "it has to get there first");
        run(&mut m, 9.0);
        assert_eq!(m.units[&helix].cargo.len(), 6, "{:?}", notices(&mut m, 0));
        assert!(!m.view(0).units.iter().find(|u| u.id == helix).unwrap().low);

        // Over the water, to what is on the other side; they fire on the way.
        let foe = m.spawn_unit(1, "mcv", east(at, 13));
        m.units.get_mut(&foe).unwrap().vitals.health = 1e6;
        (m.watched, m.revealed) = (true, true);
        run(&mut m, 0.3);
        m.order(0, &Command::Attack { units: vec![helix], target: Target::Unit(foe) }).unwrap();
        run(&mut m, 8.0);
        let from_board = m.take_record().iter().filter(|e| matches!(e, Event::Shot { damage, .. } if *damage == 4.0)).count();
        assert!(from_board > 5, "{from_board}");
        m.order(0, &Command::Unload { units: vec![helix], to: Some(east(at, 12)) }).unwrap();
        run(&mut m, 1.5);
        assert!(m.view(0).units.iter().find(|u| u.id == helix).unwrap().low);
        run(&mut m, 5.0);
        assert!(m.units[&helix].cargo.is_empty());
        assert!(men.iter().all(|id| m.units[id].hex.distance(east(at, 12)) <= 3 && !m.map.get(m.units[id].hex).unwrap().terrain.is_water()));

        // Shot down, only those with a jetpack get away.
        m.order(0, &Command::Board { units: men.clone(), ship: helix }).unwrap();
        run(&mut m, 6.0);
        assert_eq!(m.units[&helix].cargo.len(), 6);
        let at = m.units[&helix].hex;
        m.hurt(&Shot { left: 0.0, owner: 1, by: Target::Unit(foe), from: at, target: Target::Unit(helix), damage: 1e6, round: Round::Flak, spot: Vec2::ZERO, splash: None });
        assert_eq!(men.iter().filter(|id| m.units.contains_key(id)).count(), 1);
        assert_eq!(m.units[&men[5]].kind, Kind::Flying);
    }

    #[test]
    fn aircraft_on_their_way_to_unload_do_not_stop_to_fight() {
        let (mut m, at) = seaside();
        let helix = m.spawn_unit(0, "helix", east(at, -8));
        let men: Vec<Id> = (0..4).map(|_| m.spawn_unit(0, "marine", east(at, -7))).collect();
        m.order(0, &Command::Board { units: men.clone(), ship: helix }).unwrap();
        run(&mut m, 9.0);
        assert_eq!(m.units[&helix].cargo.len(), 4);
        // One in the way, and one near where they are going that is just too far off.
        for h in [east(at, -2), east(at, 12) + crate::hex::DIRECTIONS[1] * 7] {
            let foe = m.spawn_unit(1, "mcv", h);
            m.units.get_mut(&foe).unwrap().vitals.health = 1e6;
        }
        (m.watched, m.revealed) = (true, true);
        stance(&mut m, 0, helix, Stance::Attack);
        let there = east(at, 12);
        m.order(0, &Command::Unload { units: vec![helix], to: Some(there) }).unwrap();
        run(&mut m, 9.0);
        assert!(m.take_record().iter().any(|e| matches!(e, Event::Shot { by: Some(id), .. } if *id == helix)), "it fires as it passes");
        assert!(m.units[&helix].cargo.is_empty());
        assert!(men.iter().all(|id| m.units[id].hex.distance(there) <= 3), "{:?}", men.iter().map(|id| m.units[id].hex.distance(there)).collect::<Vec<_>>());
    }

    fn ammo(m: &Match, id: Id) -> u32 {
        m.units[&id].vitals.ammo.unwrap()
    }

    #[test]
    fn vehicles_carry_infantry_who_get_out_of_the_wreck() {
        let (mut m, at) = skies();
        let apc = m.spawn_unit(0, "apc", east(at, -8));
        let mut men: Vec<Id> = (0..5).map(|i| m.spawn_unit(0, "marine", east(at, -2 - i % 2))).collect();
        men.push(m.spawn_unit(0, "marine", east(at, -2)));
        m.order(0, &Command::Board { units: men.clone(), ship: apc }).unwrap();
        run(&mut m, 9.0);
        assert_eq!(m.units[&apc].cargo.len(), 6, "{:?}", notices(&mut m, 0));
        let more = m.spawn_unit(0, "marine", m.units[&apc].hex);
        assert!(m.order(0, &Command::Board { units: vec![more], ship: apc }).is_err_and(|e| e.contains("full")));

        // It has no gun itself, but they fire out of it, on the move as well.
        assert!(m.base.unit("apc").unwrap().weapon.is_none());
        let foe = m.spawn_unit(1, "mcv", east(m.units[&apc].hex, 4));
        m.units.get_mut(&foe).unwrap().vitals.health = 1e6;
        (m.watched, m.revealed) = (true, true);
        run(&mut m, 0.3);
        m.order(0, &Command::Attack { units: vec![apc], target: Target::Unit(foe) }).unwrap();
        run(&mut m, 6.0);
        let small = m.base.unit("marine").unwrap().weapon.as_ref().unwrap().damage;
        let shots = m.take_record().iter().filter(|e| matches!(e, Event::Shot { damage, .. } if *damage == small)).count();
        assert!(shots > 5, "{shots}");

        // Driven somewhere and let out there.
        let to = east(m.units[&apc].hex, -5);
        m.order(0, &Command::Unload { units: vec![apc], to: Some(to) }).unwrap();
        run(&mut m, 8.0);
        assert!(m.units[&apc].cargo.is_empty() && m.units[&apc].hex == to);
        let alone = m.order(0, &Command::Attack { units: vec![apc], target: Target::Unit(foe) });
        assert!(alone.is_err_and(|e| e.contains("can fire")) && m.units[&apc].attack.is_none());
        assert!(men.iter().all(|id| m.units[id].hex.distance(to) <= 2));

        // On open ground they get out of the wreck, but not unhurt.
        m.order(0, &Command::Board { units: men.clone(), ship: apc }).unwrap();
        run(&mut m, 5.0);
        assert_eq!(m.units[&apc].cargo.len(), 6);
        m.hurt(&Shot { left: 0.0, owner: 1, by: Target::Unit(foe), from: at, target: Target::Unit(apc), damage: 1e6, round: Round::Shell, spot: Vec2::ZERO, splash: None });
        assert!(!m.units.contains_key(&apc));
        assert!(men.iter().all(|id| m.units[id].vitals.health == 40.0));
        run(&mut m, 3.0);
        for h in men.iter().map(|id| m.units[id].hex).collect::<HashSet<_>>() {
            assert!(m.units.values().filter(|u| u.hex == h && u.owner == 0).count() <= 5);
        }

        // Nobody fires from a flak truck.
        let truck = m.spawn_unit(1, "flak_truck", east(at, 9));
        assert!(!m.base.unit("flak_truck").unwrap().ports && m.order(1, &Command::Attack { units: vec![truck], target: Target::Unit(men[0]) }).is_err());
    }

    #[test]
    fn an_apc_brings_its_riders_into_range() {
        let (mut m, at) = skies();
        m.revealed = true;
        let apc = m.spawn_unit(0, "apc", east(at, -9));
        // Nobody to fire, whatever else they are good for.
        let medic = m.spawn_unit(0, "medic", east(at, -8));
        m.order(0, &Command::Board { units: vec![medic], ship: apc }).unwrap();
        run(&mut m, 4.0);
        assert!(m.units[&apc].cargo.len() == 1 && !m.units[&apc].armed);
        let men: Vec<Id> = ["marine", "rocketeer"].map(|d| m.spawn_unit(0, d, east(at, -8))).to_vec();
        m.order(0, &Command::Board { units: men, ship: apc }).unwrap();
        run(&mut m, 4.0);
        assert!(m.units[&apc].cargo.len() == 3 && m.units[&apc].armed);
        let foe = m.spawn_unit(1, "mcv", east(at, 6));
        m.units.get_mut(&foe).unwrap().vitals.health = 1e6;
        m.watched = true;
        run(&mut m, 0.3);
        // By itself, told to attack whatever it meets.
        stance(&mut m, 0, apc, Stance::Attack);
        m.order(0, &Command::Move { units: vec![apc], to: east(at, 3) }).unwrap();
        run(&mut m, 12.0);
        let mut rounds: Vec<String> = m.take_record().iter().filter_map(|e| if let Event::Shot { by, round, .. } = e { (*by == Some(apc)).then(|| format!("{round:?}")) } else { None }).collect();
        rounds.sort();
        rounds.dedup();
        assert_eq!(rounds, ["Bullet", "Rocket"]);
    }

    #[test]
    fn a_biker_takes_the_target_along_and_hurts_those_beside_it() {
        let (mut m, at) = skies();
        m.revealed = true;
        let biker = m.spawn_unit(1, "biker", east(at, 5));
        let tank = m.spawn_unit(0, "plasma_tank", at);
        let (beside, away, own) = (m.spawn_unit(0, "tank", east(at, -1)), m.spawn_unit(0, "tank", east(at, -4)), m.spawn_unit(1, "tank", east(at, 1)));
        for u in [tank, beside, away, own] {
            stance_any(&mut m, u, Stance::CeaseFire);
        }
        run(&mut m, 0.3);
        let full = m.units[&beside].vitals.health;
        m.order(1, &Command::Attack { units: vec![biker], target: Target::Unit(tank) }).unwrap();
        run(&mut m, 5.0);
        assert!(!m.units.contains_key(&biker) && !m.units.contains_key(&tank));
        let now = |u: Id| m.units[&u].vitals.health;
        assert!(now(beside) < full - 90.0 && now(beside) > 0.0, "{}", now(beside));
        assert_eq!((now(away), now(own)), (full, full));
    }

    #[test]
    fn mines_wait_unseen_for_whoever_comes_along() {
        let (mut m, at) = skies();
        let layer = m.spawn_unit(1, "mine_drone", east(at, 6));
        for i in [2, 0] {
            m.order(1, &Command::Lay { units: vec![layer], to: Some(east(at, i)) }).unwrap();
        }
        assert!(m.order(1, &Command::Lay { units: vec![layer], to: Some(at) }).is_err(), "one is enough");
        let hub = building(&m, 0, "hq");
        m.revealed = true;
        run(&mut m, 0.3);
        assert!(m.order(1, &Command::Attack { units: vec![layer], target: Target::Building(hub) }).is_err_and(|e| e.contains("Nothing selected that can fire")), "it only lays mines");
        m.revealed = false;
        run(&mut m, 9.0);
        assert_eq!((m.units.values().filter(|u| u.kind == Kind::Mine).count(), ammo(&m, layer)), (2, 4));
        m.order(1, &Command::Move { units: vec![layer], to: east(at, 12) }).unwrap();
        run(&mut m, 5.0);
        let sees = |m: &Match| m.view(0).units.iter().filter(|u| u.kind == Kind::Mine).count();

        // Its own side walks over them; the enemy knows nothing, until it is too late.
        let friend = m.spawn_unit(1, "conscript", east(at, 1));
        m.order(1, &Command::Move { units: vec![friend], to: east(at, -1) }).unwrap();
        run(&mut m, 4.0);
        assert!(m.units[&friend].vitals.health > 0.0);
        m.units.remove(&friend);
        let atv = m.spawn_unit(0, "apc", east(at, -3));
        run(&mut m, 0.5);
        assert_eq!(sees(&m), 0);
        m.order(0, &Command::Move { units: vec![atv], to: east(at, 1) }).unwrap();
        run(&mut m, 3.0);
        assert!((m.units[&atv].vitals.health - 60.0).abs() < 0.01);
        assert_eq!(m.units.values().filter(|u| u.kind == Kind::Mine).count(), 1);
        m.units.remove(&atv);

        // Aircraft don't set them off.
        let helix = m.spawn_unit(0, "helix", east(at, 2));
        run(&mut m, 1.0);
        m.units.remove(&helix);

        // A supply drone finds the other one, units go round it, and infantry shoots it.
        let finder = m.spawn_unit(0, "supply_drone", east(at, -2));
        let man = m.spawn_unit(0, "marine", east(at, -1));
        run(&mut m, 0.5);
        assert_eq!(sees(&m), 1);
        m.units.remove(&finder);
        run(&mut m, 0.5);
        assert_eq!(sees(&m), 1, "what was found stays found");
        m.order(0, &Command::Move { units: vec![man], to: east(at, 5) }).unwrap();
        run(&mut m, 8.0);
        assert_eq!((m.units[&man].hex, m.units[&man].vitals.health), (east(at, 5), 80.0));
        let mine = m.units.values().find(|u| u.kind == Kind::Mine).unwrap().id;
        let tank = m.spawn_unit(0, "tank", east(at, -3));
        assert!(m.order(0, &Command::Attack { units: vec![tank], target: Target::Unit(mine) }).is_err_and(|e| e.contains("mines")));
        m.order(0, &Command::Attack { units: vec![man], target: Target::Unit(mine) }).unwrap();
        run(&mut m, 6.0);
        assert!(!m.units.contains_key(&mine));
        assert_eq!(m.units[&man].vitals.health, 80.0);
    }

    #[test]
    fn supply_drones_defuse_mines_and_reload_vehicles() {
        let (mut m, at) = skies();
        let layer = m.spawn_unit(1, "mine_drone", at);
        m.order(1, &Command::Lay { units: vec![layer], to: None }).unwrap();
        run(&mut m, 4.0);
        m.units.remove(&layer);
        let drone = m.spawn_unit(0, "supply_drone", east(at, -5));
        run(&mut m, 1.0);
        let mine = m.units.values().find(|u| u.kind == Kind::Mine).unwrap().id;
        m.order(0, &Command::Attack { units: vec![drone], target: Target::Unit(mine) }).unwrap();
        run(&mut m, 7.0);
        assert!(!m.units.contains_key(&mine) && m.units[&drone].vitals.health == 160.0, "{:?}", notices(&mut m, 0));

        m.players[0].economy.stock.steel = 100.0;
        let (tank, man) = (m.spawn_unit(0, "tank", east(m.units[&drone].hex, 1)), m.spawn_unit(0, "marine", m.units[&drone].hex));
        for id in [tank, man] {
            m.units.get_mut(&id).unwrap().vitals.ammo = Some(0);
        }
        run(&mut m, 10.0);
        assert!(ammo(&m, tank) >= 8 && ammo(&m, man) == 0, "vehicles only");
        assert!(m.players[0].economy.stock.steel < 95.0);
    }

    #[test]
    fn suppressors_slow_the_enemy_down_and_spoil_their_aim() {
        let far = |def: &str, by: Option<&str>| {
            let (mut m, at) = skies();
            if let Some(by) = by {
                m.spawn_unit(0, by, east(at, -1) + crate::hex::DIRECTIONS[1] * 2);
                m.spawn_unit(0, by, east(at, -2) + crate::hex::DIRECTIONS[1] * 2);
            }
            let u = m.spawn_unit(1, def, at);
            stance(&mut m, 1, u, Stance::CeaseFire);
            run(&mut m, 0.5);
            let from = m.units[&u].at;
            m.order(1, &Command::Move { units: vec![u], to: east(at, -8) }).unwrap();
            run(&mut m, 1.5);
            let view = m.view(1).units.into_iter().find(|v| v.id == u).unwrap();
            assert_eq!(view.pinned, by.is_some() && def != "gatling_drone", "{def}");
            (from.distance(m.units[&u].at), m)
        };
        for (def, share) in [("conscript", 0.4), ("heavy_tank", 0.5), ("gatling_drone", 1.0)] {
            let (free, _) = far(def, None);
            let (held, m) = far(def, Some("suppressor"));
            assert!((held / free - share).abs() < 0.08, "{def}: {held} of {free}");
            let s = m.units.values().find(|u| u.def == "suppressor").unwrap();
            assert_eq!(s.vitals.energy < 260.0 && s.aim.is_some(), share < 1.0, "it only works on those it is for");
        }

        // The turret does the same, for as long as it has a link and power.
        let (mut m, _) = skies();
        let at = east(m.buildings[&building(&m, 0, "hq")].at, 4);
        put_one(&mut m, "suppressor_turret", at);
        run(&mut m, 8.0);
        let foe = m.spawn_unit(1, "conscript", east(at, 4));
        run(&mut m, 0.5);
        let turret = building(&m, 0, "suppressor_turret");
        let pinned = |m: &Match| m.view(1).units.iter().find(|u| u.id == foe).unwrap().pinned;
        assert!(pinned(&m) && m.building_view(&m.buildings[&turret], true).aim.is_some());
        m.order(0, &Command::Power { at: turret, on: false }).unwrap();
        run(&mut m, 0.5);
        assert!(!pinned(&m) && m.building_view(&m.buildings[&turret], true).aim.is_none());
    }

    #[test]
    fn a_player_with_another_hub_plays_on() {
        let (mut m, at) = skies();
        for who in [0, 1] {
            for i in [0, 1] {
                let mcv = m.spawn_unit(who, "mcv", east(at, if who == 0 { -14 } else { 6 }) + crate::hex::DIRECTIONS[1] * (i * 5));
                m.order(who, &Command::Deploy { unit: mcv }).unwrap();
            }
        }
        m.units.clear();
        run(&mut m, 8.0);
        // One of each player's was there already.
        assert_eq!(m.players[0].economy.owned["hq"], 3);
        assert_eq!(m.players[0].economy.room.energy, 1500.0);
        let hubs: Vec<Id> = m.buildings.values().filter(|b| b.owner == 0).map(|b| b.id).collect();
        for (i, id) in hubs.iter().enumerate() {
            assert!(m.over.is_none(), "{i}");
            m.hurt(&Shot { left: 0.0, owner: 1, by: Target::Ground(at), from: at, target: Target::Building(*id), damage: 1e9, round: Round::Shell, spot: Vec2::ZERO, splash: None });
            run(&mut m, 0.5);
        }
        assert_eq!(m.over, Some(Some(1)));
    }

    #[test]
    fn shells_leave_radiation_and_a_gunner_minds_the_sky() {
        let (mut m, at) = skies();
        m.revealed = true;
        // No unit has both, but any could.
        let mut gun = m.base.unit("gatling_tank").unwrap().weapon.clone();
        gun.as_mut().unwrap().only = vec![Class::Infantry, Class::Flying];
        let how = m.base.unit("artillery_tank").unwrap().weapon.clone().unwrap().fallout;
        let change = |t: &mut TechTree| {
            let d = t.units.iter_mut().find(|d| d.id == "heavy_tank").unwrap();
            (d.gunner, d.also) = (true, gun.clone());
            let w = d.weapon.as_mut().unwrap();
            (w.fallout, w.splash, w.round, w.range) = (how, 0.9, Round::Uranium, 7.0);
        };
        change(&mut m.base);
        m.players.iter_mut().for_each(|p| change(&mut p.tech));
        let nuke = m.spawn_unit(1, "heavy_tank", at);
        let foe = m.spawn_unit(0, "tank", east(at, 5));
        let own = m.spawn_unit(1, "conscript", east(at, 6));
        let helix = m.spawn_unit(0, "helix", east(at, -4));
        for u in [foe, own, helix] {
            stance_any(&mut m, u, Stance::CeaseFire);
        }
        m.watched = true;
        run(&mut m, 0.2);
        let fresh = [foe, own, helix].map(|u| m.units[&u].vitals.health);
        m.order(1, &Command::Attack { units: vec![nuke], target: Target::Unit(foe) }).unwrap();
        run(&mut m, 5.0);
        let now = |m: &Match, u: Id| m.units.get(&u).map_or(0.0, |u| u.vitals.health);
        assert!(now(&m, foe) < fresh[0] && now(&m, helix) < fresh[2], "both guns at once");
        // The shell spares its own side, but what it leaves behind does not.
        assert!(!m.view(0).fallout.is_empty());
        assert!(now(&m, own) < fresh[1], "radiation spares nobody");
        let rounds: HashSet<String> = m.take_record().iter().filter_map(|e| if let Event::Shot { by, round, .. } = e { (*by == Some(nuke)).then(|| format!("{round:?}")) } else { None }).collect();
        assert_eq!(rounds, HashSet::from(["Uranium".into(), "Bullet".into()]));

        // Told to leave it, nobody fires, and the cloud blows away.
        m.units.remove(&foe);
        stance(&mut m, 1, nuke, Stance::CeaseFire);
        run(&mut m, 1.0);
        let left = now(&m, helix);
        assert!(left > 0.0, "it is still there");
        run(&mut m, 12.0);
        assert_eq!(now(&m, helix), left);
        assert!(m.view(0).fallout.is_empty());
        // An order to attack an aircraft is for the gunner, and the tank goes there.
        m.units.get_mut(&helix).unwrap().at += Vec2::new(-12.0, 0.0);
        run(&mut m, 0.3);
        stance(&mut m, 1, nuke, Stance::Pursue);
        m.order(1, &Command::Attack { units: vec![nuke], target: Target::Unit(helix) }).unwrap();
        run(&mut m, 9.0);
        assert!(now(&m, helix) < left && m.units[&nuke].at.distance(at.to_plane()) > 1.0);
    }

    #[test]
    fn tank_hunters_outrange_tanks_but_have_to_turn() {
        let (mut m, at) = arena();
        m.revealed = true;
        let hunter = m.spawn_unit(1, "tank_hunter", at);
        let foe = m.spawn_unit(0, "plasma_tank", east(at, 8));
        stance(&mut m, 0, foe, Stance::ReturnFire);
        m.units.get_mut(&hunter).unwrap().heading = std::f32::consts::FRAC_PI_2;
        run(&mut m, 0.3);
        let full = m.units[&foe].vitals.health;
        m.order(1, &Command::Attack { units: vec![hunter], target: Target::Unit(foe) }).unwrap();
        run(&mut m, 1.5);
        assert_eq!(m.units[&foe].vitals.health, full, "it faces the other way still");
        run(&mut m, 1.5);
        assert!(m.units[&foe].vitals.health < full - 200.0);
        assert_eq!(m.units[&hunter].hex, at, "from where it stood");
    }

    #[test]
    fn sonic_bombers_make_a_run_and_come_back_for_more() {
        let (mut m, at) = skies();
        for (id, at) in [("hq", east(at, -17)), ("aircraft_factory", east(at, -12))] {
            put_one(&mut m, id, at);
        }
        m.buildings.values_mut().filter_map(|b| b.site.as_mut()).for_each(|s| s.progress = s.total);
        let bomber = m.spawn_unit(0, "bomber", east(at, -10));
        let tanks: Vec<Id> = [6, 7, 8].map(|i| m.spawn_unit(1, "tank", east(at, i))).to_vec();
        let away = m.spawn_unit(1, "tank", east(at, 7) + Hex::new(-3, 6));
        for t in tanks.iter().chain([&away]) {
            stance_any(&mut m, *t, Stance::CeaseFire);
        }
        m.revealed = true;
        run(&mut m, 0.5);
        let full = m.units[&away].vitals.health;
        m.watched = true;
        m.order(0, &Command::Attack { units: vec![bomber], target: Target::Unit(tanks[1]) }).unwrap();
        let mut slowest = f32::MAX;
        for i in 0..100 {
            run(&mut m, 0.1);
            if i > 20 {
                slowest = slowest.min(m.units[&bomber].velocity.length());
            }
        }
        assert!(slowest > 3.0, "it never stops: {slowest}");
        let left = |m: &Match, id: &Id| m.units.get(id).map_or(0.0, |u| u.vitals.health);
        assert!(tanks.iter().all(|t| left(&m, t) < full * 0.75), "{:?}", tanks.iter().map(|t| left(&m, t)).collect::<Vec<_>>());
        assert_eq!(left(&m, &away), full);
        let bombs: Vec<f32> = m.take_record().iter().filter_map(|e| if let Event::Shot { to, round: Round::Bomb, .. } = e { Some(to[0]) } else { None }).collect();
        let wide = bombs.iter().copied().fold(f32::MIN, f32::max) - bombs.iter().copied().fold(f32::MAX, f32::min);
        assert!(bombs.len() >= 6 && wide > 5.0, "{bombs:?}");

        // It goes on until it has none left, and then home.
        run(&mut m, 25.0);
        assert!(notices(&mut m, 0).iter().any(|n| n.1.contains("dropped all its bombs")));
        assert!(m.units[&bomber].vitals.ammo.unwrap() > 0);
        assert!(m.units[&bomber].hex.distance(east(at, -12)) < 7);
    }

    #[test]
    fn napalm_burns_on_the_ground_but_not_those_above_or_ones_own() {
        let (mut m, at) = skies();
        let zeppelin = m.spawn_unit(1, "zeppelin", east(at, -2));
        let target = m.spawn_unit(0, "tank", at);
        let own = m.spawn_unit(1, "conscript", at);
        let above = m.spawn_unit(0, "recon_drone", at);
        stance_any(&mut m, target, Stance::CeaseFire);
        run(&mut m, 0.5);
        m.order(1, &Command::Attack { units: vec![zeppelin], target: Target::Unit(target) }).unwrap();
        run(&mut m, 1.0);
        let full = m.units[&target].vitals.health;
        while m.fires.is_empty() {
            run(&mut m, 0.1);
            assert!(m.time < 20.0, "nothing dropped");
        }
        assert!(m.units[&zeppelin].hex.distance(at) <= 1, "from right above");
        m.units.remove(&zeppelin);
        let hit = m.units[&target].vitals.health;
        assert!(hit < full);
        let walker = m.spawn_unit(0, "marine", at);
        run(&mut m, 3.0);
        assert!(m.units[&target].vitals.health < hit - 30.0 && m.units.get(&walker).is_none_or(|u| u.vitals.health < 40.0));
        run(&mut m, 5.0);
        assert!(m.fires.is_empty());
        for id in [own, above] {
            let u = &m.units[&id];
            assert_eq!(u.vitals.health, m.base.unit(&u.def).unwrap().health);
        }
    }

    #[test]
    fn suicide_drones_hit_the_ground_and_the_air() {
        for target in ["tank", "rocket_drone", "frigate"] {
            let (mut m, at) = if target == "frigate" { seaside() } else { skies() };
            let foe = m.spawn_unit(0, target, east(at, 3));
            stance_any(&mut m, foe, Stance::CeaseFire);
            let full = m.units[&foe].vitals.health;
            let drone = m.spawn_unit(1, "suicide_drone", east(at, -3));
            run(&mut m, 0.5);
            m.order(1, &Command::Attack { units: vec![drone], target: Target::Unit(foe) }).unwrap();
            run(&mut m, 4.0);
            assert!(!m.units.contains_key(&drone), "{target}");
            assert!(m.units.get(&foe).is_none_or(|u| u.vitals.health <= full - 200.0), "{target}");
        }
    }

    #[test]
    fn jammers_hide_their_side_and_shorten_the_enemys_reach() {
        let (mut m, at) = skies();
        let tank = m.spawn_unit(0, "tank", at);
        let hidden = m.spawn_unit(1, "tank", east(at, 5));
        for u in [tank, hidden] {
            stance_any(&mut m, u, Stance::CeaseFire);
        }
        let reach = |m: &Match, id: Id| m.range(&m.units[&id], m.weapons(id).next().unwrap());
        run(&mut m, 0.5);
        assert!(sees(&m, 0, hidden) && m.view(0).jammed.is_empty());
        let (before, theirs) = (reach(&m, tank), reach(&m, hidden));

        let jammer = m.spawn_unit(1, "jammer", east(at, 4));
        run(&mut m, 0.5);
        assert!(!sees(&m, 0, hidden) && sees(&m, 0, jammer), "it hides others, not itself");
        let v = m.view(0);
        assert!(v.jammed.contains(&east(at, 5)) && !v.sight(&m.map, &m.base).sees(east(at, 5)) && v.sight(&m.map, &m.base).sees(at));
        assert!(m.view(1).jammed.is_empty() && sees(&m, 1, tank));
        assert!((reach(&m, tank) - before * 0.65).abs() < 1e-3 && reach(&m, hidden) == theirs);
        assert!(v.units.iter().find(|u| u.id == tank).unwrap().own.as_ref().unwrap().jammed);
        // A second one makes it no worse, and right beside them they are seen.
        m.spawn_unit(1, "jammer", east(at, 3));
        m.spawn_unit(0, "marine", east(at, 6));
        run(&mut m, 0.5);
        assert!((reach(&m, tank) - before * 0.65).abs() < 1e-3 && sees(&m, 0, hidden));
        m.units.retain(|_, u| u.def != "jammer");
        run(&mut m, 0.5);
        assert!(reach(&m, tank) == before && m.view(0).jammed.is_empty());
    }

    #[test]
    fn reconnaissance_drones_see_furthest_of_all() {
        let tree = TechTree::embedded();
        let recon = tree.unit("recon_drone").unwrap();
        assert!(recon.weapon.is_none() && tree.units.iter().all(|u| u.id == recon.id || u.sight < recon.sight));
        for (side, second, third) in [
            (Faction::NeoAlliance, vec!["helix", "rocket_drone", "recon_drone"], "Unlocks Sonic Bomber, Plasma Drone"),
            (Faction::StarFederation, vec!["gatling_drone", "chinnuk", "suicide_drone"], "Unlocks Zeppelin, Jammer Drone"),
        ] {
            let tree = TechTree::embedded().side(side);
            let made = &tree.building("aircraft_factory").unwrap().produces;
            assert_eq!(made.iter().filter(|u| tree.locked_by(u).is_none()).collect::<Vec<_>>(), second);
            assert_eq!(tree.effect(tree.research("air_power").unwrap()), third);
        }
    }

    #[test]
    fn divers_are_quick_under_water_and_deadly_to_ships() {
        let (mut m, at) = seaside();
        let seal = m.spawn_unit(0, "seal", at);
        run(&mut m, 0.1);
        assert!(!sees(&m, 1, seal) && m.view(0).units.iter().any(|u| u.id == seal && u.under));
        m.order(0, &Command::Move { units: vec![seal], to: east(at, 9) }).unwrap();
        run(&mut m, 3.5);
        assert_eq!(m.units[&seal].hex, east(at, 9), "nine hexes in no time");
        // A bomb on a submarine.
        let sub = m.spawn_unit(1, "submarine", east(at, 5));
        stance(&mut m, 1, sub, Stance::CeaseFire);
        run(&mut m, 0.5);
        m.order(0, &Command::Attack { units: vec![seal], target: Target::Unit(sub) }).unwrap();
        run(&mut m, 9.0);
        assert!(!m.units.contains_key(&sub) && m.units.contains_key(&seal));
        // The gun only ashore: they go there for it.
        let foe = m.spawn_unit(1, "conscript", east(at, 14));
        stance(&mut m, 1, foe, Stance::CeaseFire);
        m.spawn_unit(0, "drone", east(at, 14));
        run(&mut m, 0.5);
        m.order(0, &Command::Attack { units: vec![seal], target: Target::Unit(foe) }).unwrap();
        run(&mut m, 8.0);
        assert!(!m.units.contains_key(&foe) && !m.map.get(m.units[&seal].hex).unwrap().terrain.is_water());

        // And the other side's way.
        m.units.remove(&seal);
        let ship = m.spawn_unit(0, "destroyer", east(at, 4));
        stance(&mut m, 0, ship, Stance::CeaseFire);
        let scuba = m.spawn_unit(1, "scuba", east(at, 8));
        run(&mut m, 0.5);
        assert!(!sees(&m, 0, scuba));
        m.order(1, &Command::Attack { units: vec![scuba], target: Target::Unit(ship) }).unwrap();
        run(&mut m, 4.0);
        assert!(!m.units.contains_key(&scuba) && !m.units.contains_key(&ship));
    }

    #[test]
    fn missile_submarines_shell_the_land_and_sink_ships() {
        let (mut m, at) = seaside();
        let sub = m.spawn_unit(1, "missile_sub", east(at, 5));
        let mcv = m.spawn_unit(0, "mcv", east(at, -5));
        let ship = m.spawn_unit(0, "frigate", east(at, 9));
        stance(&mut m, 0, ship, Stance::CeaseFire);
        m.spawn_unit(1, "gatling_drone", east(at, -3));
        m.watched = true;
        run(&mut m, 0.5);
        for (target, round) in [(mcv, Round::Warhead), (ship, Round::Torpedo)] {
            // Missiles go up out of their hatches, whichever way it lies.
            m.units.get_mut(&sub).unwrap().heading = 0.0;
            let full = m.units[&target].vitals.health;
            m.order(1, &Command::Attack { units: vec![sub], target: Target::Unit(target) }).unwrap();
            m.take_record();
            run(&mut m, 5.0);
            assert!(m.units[&target].vitals.health < full);
            assert!(m.take_record().iter().any(|e| matches!(e, Event::Shot { by: Some(b), round: r, .. } if *b == sub && *r == round)));
            assert_eq!(m.units[&sub].heading == 0.0, round == Round::Warhead);
            assert_eq!(m.view(0).fallout.is_empty(), round == Round::Torpedo, "only the missiles leave radiation");
            m.zones.clear();
        }
    }

    #[test]
    fn a_hub_guides_three_drones_with_three_sites_each() {
        let (mut m, at) = arena();
        let hub = building(&m, 0, "hq");
        m.units.retain(|_, u| u.def != "drone");
        let make = |m: &mut Match, at: Id| {
            m.players[0].economy.stock = m.players[0].economy.room;
            m.order(0, &Command::Make { at, item: "drone".into() })
        };
        for _ in 0..2 {
            make(&mut m, hub).unwrap();
        }
        let first = m.spawn_unit(0, "drone", at);
        assert!(make(&mut m, hub).unwrap_err().starts_with("3 Builder Drones"), "those in the queue count");
        // Nine sites for three drones; walls don't matter.
        run(&mut m, 30.0);
        assert_eq!(m.scene(0).drones, 3);
        let put = |m: &mut Match, what: &str, i: i32| {
            m.players[0].economy.stock = m.players[0].economy.room;
            let to = east(m.buildings[&hub].at, 6) + Hex::new(0, 2) * (i % 6) + Hex::new(2, 0) * (i / 6);
            m.order(0, &Command::Build { building: what.into(), at: to, drones: vec![] })
        };
        for i in 0..9 {
            put(&mut m, "windmill", i).unwrap();
        }
        assert_eq!((m.scene(0).backlog, m.scene(0).most_sites()), (9, 9));
        let full = put(&mut m, "windmill", 9).unwrap_err();
        assert_eq!(full, "Your 3 drones have 9 buildings to do already");
        put(&mut m, "wall", 10).unwrap();
        // One less drone, and it is six; what is there stays.
        m.units.remove(&first);
        assert_eq!((m.scene(0).backlog, m.scene(0).most_sites()), (9, 6));
        make(&mut m, hub).unwrap();
        // A second hub guides three more.
        let mcv = m.spawn_unit(0, "mcv", at);
        m.order(0, &Command::Deploy { unit: mcv }).unwrap();
        run(&mut m, 8.0);
        assert_eq!(m.scene(0).most_drones(), 6);
        make(&mut m, hub).unwrap();
    }

    #[test]
    fn scrap_collectors_live_off_wrecks() {
        let (mut m, at) = skies();
        m.players[1].economy.stock.steel = 100.0;
        let kill = |m: &mut Match, target: Target| {
            m.hurt(&Shot { left: 0.0, owner: 0, by: Target::Ground(at), from: at, target, damage: 1e9, round: Round::Shell, spot: Vec2::ZERO, splash: None });
        };
        let tanks: Vec<Id> = [3, 5].map(|i| m.spawn_unit(0, "tank", east(at, i))).to_vec();
        let man = m.spawn_unit(0, "marine", east(at, 4));
        let price = m.base.unit("tank").unwrap().cost.steel;
        run(&mut m, 0.2);
        tanks.iter().chain([&man]).for_each(|t| kill(&mut m, Target::Unit(*t)));
        assert_eq!(m.wrecks.len(), 2, "soldiers leave none");
        assert_eq!(m.wrecks[&tanks[0]].steel, price * 0.25);

        let truck = m.spawn_unit(1, "scrapper", at);
        run(&mut m, 0.5);
        assert_eq!(m.view(1).wrecks.len(), 2);
        // It finds both of them by itself.
        run(&mut m, 44.0);
        assert!(m.wrecks.is_empty(), "{:?}", m.wrecks.values().map(|w| w.steel).collect::<Vec<_>>());
        let salvage = m.base.building("hq").unwrap().makes.steel * 44.7;
        let got = m.players[1].economy.stock.steel - 100.0 - salvage;
        assert!((got - price * 0.5).abs() < 1.0, "{got}");
        // After a stop it leaves them alone, until it is told which one.
        let tank = m.spawn_unit(0, "tank", east(m.units[&truck].hex, 4));
        m.order(1, &Command::Stop { units: vec![truck] }).unwrap();
        run(&mut m, 0.2);
        kill(&mut m, Target::Unit(tank));
        run(&mut m, 4.0);
        assert!(m.units[&truck].scrap.is_none());
        m.order(1, &Command::Salvage { units: vec![truck], wreck: tank }).unwrap();
        run(&mut m, 4.0);
        assert!(m.wrecks[&tank].steel < price * 0.25 - 1.0);
        assert!(m.view(1).units.iter().find(|u| u.id == truck).unwrap().aim.is_some());
        // With no room for more steel it waits, and the wreck does too.
        m.players[1].economy.stock.steel = 5000.0;
        run(&mut m, 0.5);
        let left = m.wrecks[&tank].steel;
        run(&mut m, 5.0);
        assert_eq!(m.wrecks[&tank].steel, left);
        // Shots at the ground destroy it, and what is left alone goes by itself.
        let hex = m.wrecks[&tank].hex;
        m.batter(hex, 1000.0);
        let house = building(&m, 0, "hq");
        kill(&mut m, Target::Building(house));
        assert!(m.wrecks[&house].steel > 50.0, "the MCV cost something");
        run(&mut m, 1.0);
        assert!(!m.wrecks.contains_key(&tank));
    }

    #[test]
    fn super_weapons_strike_anywhere_and_spare_no_one() {
        for (who, id, enemy) in [(0u8, "uplink", 1u8), (1, "silo", 0)] {
            let (mut m, at) = skies();
            let mut def = m.base.building(id).unwrap().clone();
            let how = def.strike.unwrap();
            def.requires.clear();
            let home = m.buildings.values().find(|b| b.owner == who).unwrap().at;
            let site = home.spiral(7).into_iter().find(|h| check_site(&m.map, &m.occupied, &def, *h).is_ok()).unwrap();
            let tiles = check_site(&m.map, &m.occupied, &def, site).unwrap();
            let weapon = m.spawn_building(who, &def, site, tiles, true);
            m.players[who as usize].economy.stock = m.players[who as usize].economy.room;
            run(&mut m, 1.0);
            assert!(!m.view(enemy).buildings.iter().any(|b| b.id == weapon));
            m.buildings.get_mut(&weapon).unwrap().site.as_mut().unwrap().progress = 1e6;
            run(&mut m, 1.0);
            // Everybody knows of it, but not how long it still takes.
            let theirs = m.view(enemy).buildings.into_iter().find(|b| b.id == weapon).unwrap();
            assert!(!theirs.seen && theirs.charge.is_none());
            assert!(notices(&mut m, enemy).iter().any(|n| n.0 == Notice::Spotted && n.1.contains(&def.name)));
            m.spawn_unit(who, "drone", home);
            m.players[who as usize].tech.complete("super_weapons");
            assert!(m.scene(who).has_what_it_takes(&def).unwrap_err().contains("only have one"));
            let fire = Command::Strike { at: weapon, to: at };
            assert!(m.order(who, &fire).unwrap_err().contains("more seconds"));
            assert!(m.order(enemy, &fire).is_err());
            m.buildings.get_mut(&weapon).unwrap().charge = how.charge - 1.0;
            run(&mut m, 1.5);
            assert!(notices(&mut m, who).iter().any(|n| n.1.contains("ready to fire")));

            let near = m.spawn_unit(enemy, "tank", at);
            let own = m.spawn_unit(who, if who == 0 { "tank" } else { "heavy_tank" }, east(at, 1));
            let far = m.spawn_unit(enemy, "tank", east(at, 6));
            m.order(who, &fire).unwrap();
            assert!(m.order(who, &fire).is_err(), "it has to charge again");
            assert!(m.take_events(enemy).iter().any(|e| matches!(e, Event::Strike { to, .. } if *to == <[f32; 2]>::from(at.to_plane()))));
            run(&mut m, how.delay - 0.5);
            assert!(m.units.contains_key(&near));
            run(&mut m, 1.0);
            assert!(!m.units.contains_key(&near) && !m.units.contains_key(&own) && m.units.contains_key(&far), "{id}");
            // Radiation, for as long as it lasts.
            let man = m.spawn_unit(who, if who == 0 { "marine" } else { "conscript" }, at);
            let full = m.units[&man].vitals.health;
            run(&mut m, 3.0);
            assert_eq!(m.units.get(&man).is_none_or(|u| u.vitals.health < full), how.fallout.is_some());
            assert_eq!(m.view(enemy).fallout.is_empty(), how.fallout.is_none());
            run(&mut m, how.fallout.map_or(0.0, |f| f.seconds));
            assert!(m.view(who).fallout.is_empty());
            // A hub in full health survives, and is the worse for it.
            let hub = building(&m, enemy, "hq");
            let (whole, to) = (m.buildings[&hub].health, m.buildings[&hub].at);
            m.buildings.get_mut(&weapon).unwrap().charge = how.charge;
            m.order(who, &Command::Strike { at: weapon, to }).unwrap();
            run(&mut m, how.delay + 0.5);
            assert!((m.buildings[&hub].health - whole * (1.0 - how.hub)).abs() < whole * 0.02, "{}", m.buildings[&hub].health);
            assert!(m.over.is_none());
        }
    }
}
