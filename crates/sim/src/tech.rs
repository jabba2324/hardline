//! Buildings and units, loaded from `assets/data/tech.ron`.

use crate::{say, texts::text};
use crate::economy::Stock;
use crate::faction::Faction;
use crate::units::Kind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// The tree compiled into the program.
pub const EMBEDDED: &str = include_str!("../../../assets/data/tech.ron");

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Footprint {
    Small,
    Large,
}

impl Footprint {
    pub fn radius(self) -> i32 {
        match self {
            Footprint::Small => 0,
            Footprint::Large => 1,
        }
    }
}

/// Where a building may stand, beyond flat clear ground.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum Site {
    #[default]
    Any,
    /// Next to water.
    Shore,
    /// On an iron ore deposit.
    Ore,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub cost: Stock,
    pub build_time: f32,
    pub health: f32,
    pub footprint: Footprint,
    #[serde(default)]
    pub makes: Stock,
    #[serde(default)]
    pub uses: Stock,
    /// Extra ore per second for each ore tile under or next to the building.
    #[serde(default)]
    pub per_ore: f32,
    /// How much of everything it has room for.
    #[serde(default)]
    pub storage: Stock,
    /// A player can only have one at a time.
    #[serde(default)]
    pub single: bool,
    /// Charges up, and then strikes anywhere on the map.
    #[serde(default)]
    pub strike: Option<StrikeDef>,
    /// Makes more during a storm.
    #[serde(default)]
    pub stormy: bool,
    /// The only side that has it, unless both do.
    #[serde(default)]
    pub side: Option<Faction>,
    /// Reloads units nearby.
    #[serde(default)]
    pub supply: Option<Supply>,
    /// Fires at enemies in range by itself, without running out of ammo.
    #[serde(default)]
    pub weapon: Option<WeaponDef>,
    /// The player's own infantry can go in and is in cover there: this many.
    #[serde(default)]
    pub shelters: u32,
    /// Health per second for those inside.
    #[serde(default)]
    pub heals: f32,
    /// Lets its owner's units through and nobody else, and joins up with walls
    /// and defences beside it.
    #[serde(default)]
    pub wall: bool,
    /// Belongs with the defences on the menu.
    #[serde(default)]
    pub defence: bool,
    /// How far it notices what is under water, in hexes.
    #[serde(default)]
    pub sonar: i32,
    /// How far its sound waves reach, in hexes.
    #[serde(default)]
    pub suppresses: i32,
    /// Needs a link to work, through the relay mast on it.
    #[serde(default = "yes")]
    pub linked: bool,
    /// Relay chains have to lead back to one of these.
    #[serde(default)]
    pub hub: bool,
    /// Where on the model its relay mast holds the lens: right, up, back.
    #[serde(default)]
    pub lens: Option<(f32, f32, f32)>,
    /// It is only there to pass the link on, so it is best far out.
    #[serde(default)]
    pub relay: bool,
    #[serde(default)]
    pub site: Site,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default = "yes")]
    pub placeable: bool,
    #[serde(default)]
    pub produces: Vec<String>,
    /// Where the `research` in the tree is done.
    #[serde(default)]
    pub researches: bool,
    /// Where finished units come out, in the model's space (front = -Z).
    #[serde(default)]
    pub exit: (f32, f32, f32),
    /// How far it sees, in hexes.
    #[serde(default = "building_sight")]
    pub sight: i32,
    pub model: String,
}

/// What a super weapon does once it is charged.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StrikeDef {
    /// Seconds to charge it, each time.
    pub charge: f32,
    /// From the order to the hit.
    pub delay: f32,
    /// How far from the middle it hurts, in hexes, and how much right there. It
    /// makes no difference between friend and foe.
    pub wide: f32,
    pub damage: f32,
    /// The part of its health that a Command Hub loses in the middle of it, 0..1.
    pub hub: f32,
    pub round: Round,
    /// Seconds for which it stops everything that runs on electricity.
    #[serde(default)]
    pub stun: f32,
    #[serde(default)]
    pub fallout: Option<Fallout>,
}

impl StrikeDef {
    pub fn describe(&self) -> String {
        if self.stun > 0.0 {
            return say!("units.takes_seconds_reload_get", charge: ".0" = self.charge, delay: ".0" = self.delay, hexes = self.wide, stun: ".0" = self.stun);
        }
        let left = self.fallout.map_or(String::new(), |f| say!("units.radiation_for_seconds", seconds: ".0" = f.seconds));
        say!("units.charges_for_seconds_hits", charge: ".0" = self.charge, delay: ".0" = self.delay, damage: ".0" = self.damage, hexes = self.wide, hub: ".0" = self.hub * 100.0, left = left)
    }
}

/// Radiation that stays where it hit, and fades. Buildings and aircraft don't mind it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fallout {
    pub seconds: f32,
    /// Damage a second at first.
    pub infantry: f32,
    pub vehicles: f32,
    /// In hexes from the middle; for a super weapon as far as the strike goes.
    #[serde(default)]
    pub wide: f32,
}

fn building_sight() -> i32 {
    6
}

fn unit_sight() -> i32 {
    7
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub cost: Stock,
    pub build_time: f32,
    /// Hexes per second on cost-1 terrain.
    pub speed: f32,
    pub kind: Kind,
    pub health: f32,
    pub energy: f32,
    /// Energy to move one hex.
    pub move_energy: f32,
    /// `None` for units that don't fight.
    #[serde(default)]
    pub ammo: Option<u32>,
    #[serde(default)]
    pub weapon: Option<WeaponDef>,
    /// A second one, for what the first can't hit. Both use the same ammo.
    #[serde(default)]
    pub also: Option<WeaponDef>,
    /// The second one has a gunner of its own: it aims by itself at whatever comes
    /// near, whatever the first is doing, unless told to cease fire.
    #[serde(default)]
    pub gunner: bool,
    /// Aims without turning the whole unit.
    #[serde(default)]
    pub turret: bool,
    /// Height above the ground, for flying units.
    #[serde(default)]
    pub hover: f32,
    /// How it drives; every vehicle and boat has this.
    #[serde(default)]
    pub gear: Option<Gear>,
    /// An animal: it captures nothing, and no EMP stops it.
    #[serde(default)]
    pub beast: bool,
    /// Goes on foot, but can take off when told to.
    #[serde(default)]
    pub flies: Option<Flies>,
    /// Constructs buildings. Only flying units can.
    #[serde(default)]
    pub builds: bool,
    #[serde(default)]
    pub deploys_into: Option<String>,
    /// How far it sees, in hexes.
    #[serde(default = "unit_sight")]
    pub sight: i32,
    /// How far it notices what is under water, in hexes. Everybody notices what
    /// is right beside them.
    #[serde(default)]
    pub sonar: i32,
    /// Room for so much infantry; heavy ones take up two places.
    #[serde(default)]
    pub carries: u32,
    /// Those on board can fire from there.
    #[serde(default)]
    pub ports: bool,
    /// Flies like a plane: it can't stop in the air, and circles where it has nothing to do.
    #[serde(default)]
    pub plane: bool,
    /// Hides what is within so many hexes from the enemy, whose units don't shoot far there.
    #[serde(default)]
    pub jams: i32,
    /// Throws enemy infantry to the ground and slows vehicles within so many hexes.
    #[serde(default)]
    pub suppresses: i32,
    /// Reloads units nearby, as a depot does.
    #[serde(default)]
    pub supply: Option<Supply>,
    /// Its ammo are mines of this kind.
    #[serde(default)]
    pub lays: Option<String>,
    /// Takes wrecks apart for the steel in them.
    #[serde(default)]
    pub salvages: Option<Salvages>,
    /// How far it finds enemy mines, in hexes.
    #[serde(default)]
    pub detects: i32,
    /// Takes away the mines it knows of nearby, while it stands still.
    #[serde(default)]
    pub defuses: Option<Defuses>,
    /// What a mine does to every enemy on its hex.
    #[serde(default)]
    pub blast: Option<WeaponDef>,
    /// Half the gap a flying unit keeps from others; 0 stands for the usual. For a
    /// vehicle, how large it is beside a medium tank.
    #[serde(default)]
    pub bulk: f32,
    /// Its ammo is a kind of drone, which it builds and sends out by itself.
    #[serde(default)]
    pub launches: Option<Launches>,
    /// The only side that has it, unless both do.
    #[serde(default)]
    pub side: Option<Faction>,
    /// Repairs or heals what is near, while it stands still.
    #[serde(default)]
    pub mends: Option<Mends>,
    /// Units of its side within this many hexes don't lose their nerve.
    #[serde(default)]
    pub steadies: i32,
    /// Shoots one of its side who is fleeing within this many hexes, so that
    /// the others stop.
    #[serde(default)]
    pub purges: i32,
    pub model: String,
}

/// What a vehicle or a boat gets about on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum On {
    /// Turns on the spot.
    Tracks,
    /// Drives in curves, or turns in several moves.
    Wheels,
    /// Two wheels: in curves, and never backwards.
    Cycle,
    /// A boat: in wide curves.
    Hull,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gear {
    pub on: On,
    /// How fast it turns at most, in radians per second.
    pub turn: f32,
    /// Radius of its tightest curve; tracks have none.
    #[serde(default)]
    pub circle: f32,
    /// The side whose model has tracks nevertheless.
    #[serde(default)]
    pub tracked: Option<Faction>,
}

impl Gear {
    pub fn reverses(self) -> bool {
        self.on != On::Cycle
    }
}

/// How a unit that otherwise walks gets about in the air.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flies {
    pub speed: f32,
    /// Energy per second just to stay up.
    pub energy: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Defuses {
    /// In hexes.
    pub range: i32,
    /// How long each takes.
    pub seconds: f32,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Salvages {
    /// How close it has to be, and how far it looks for the next by itself, in hexes.
    pub range: i32,
    pub seeks: i32,
    /// Steel a second.
    pub rate: f32,
}

/// The drones a ship sends out in place of shells.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Launches {
    pub unit: String,
    /// Seconds to build another, and what that costs.
    pub every: f32,
    pub cost: Stock,
}

impl UnitDef {
    pub fn weapons(&self) -> impl Iterator<Item = &WeaponDef> {
        self.weapon.iter().chain(&self.also)
    }

    /// Without a gun of its own, but those on board fire out of it.
    pub fn by_riders(&self) -> bool {
        self.ports && self.weapon.is_none()
    }

    /// What it uses against such a target; `None` stands for the ground.
    pub fn arms(&self, class: Option<Class>) -> Option<&WeaponDef> {
        self.weapons().find(|w| class.is_none_or(|c| w.can_hit(c)))
    }

    /// What it does for others: "Repairs buildings within 2 hexes: 8 a second".
    pub fn gifts(&self) -> impl Iterator<Item = String> {
        let mends = self.mends.as_ref().map(|m| {
            let what: Vec<&str> = m.what.iter().map(|c| c.plural()).collect();
            let verb = if m.what.contains(&Class::Infantry) { text("units.heals") } else { text("units.repairs") };
            let price = if m.steel > 0.0 { say!("units.steel_each", steel = m.steel) } else { String::new() };
            say!("units.within_hexes_health_second", verb = verb, what = what.join(text("words.and")), range = m.range, rate = m.rate, price = price)
        });
        let steadies = (self.steadies > 0).then(|| say!("units.nobody_within_hexes_flees", steadies = self.steadies));
        let purges = (self.purges > 0).then(|| say!("units.shoots_one_who_flees", purges = self.purges));
        let flies = self.flies.map(|f| say!("units.can_fly_for_energy", energy = f.energy));
        let carries = (self.carries > 0).then(|| {
            let ports = if self.ports { text("units.who_can_fire_from") } else { text("units.who_cant_fire_from") };
            say!("units.carries_infantry", carries = self.carries, ports = ports)
        });
        let sonar = (self.sonar > 0).then(|| say!("units.notices_what_under_water", sonar = self.sonar));
        let launches = self.launches.as_ref().map(|l| say!("units.builds_new_drone_every", every = l.every, cost = l.cost.describe()));
        let jams = (self.jams > 0).then(|| say!("units.hides_whoever_within_hexes", jams = self.jams));
        let supply = self.supply.as_ref().map(|s| say!("units.reloads_within_hexes_for", vehicles = if s.vehicles { text("words.vehicles") } else { text("words.units") }, range = s.range));
        let suppresses = (self.suppresses > 0).then(|| say!("units.enemy_infantry_within_hexes", suppresses = self.suppresses));
        let lays = self.lays.as_ref().map(|_| text("units.each_mine_takes_one").to_string());
        let detects = (self.detects > 0).then(|| {
            let how = self.defuses.map_or(text("units.finds_mines").into(), |d| say!("units.defuses_mines_within_hexes", range = d.range));
            say!("units.within_hexes", finds = how, detects = self.detects)
        });
        let blast = self.blast.as_ref().map(|b| say!("units.damage_vehicles_infantry", vehicles: ".0" = b.hit(Class::Vehicle), infantry: ".0" = b.hit(Class::Infantry)));
        let plane = self.plane.then(|| text("units.cant_stop_air").to_string());
        let salvages = self.salvages.map(|s| say!("units.takes_wrecks_apart_for", rate = s.rate, seeks = s.seeks));
        let beast = self.beast.then(|| text("units.an_animal_needs_energy").to_string());
        mends.into_iter().chain(beast).chain(salvages).chain(steadies).chain(purges).chain(flies).chain(carries).chain(launches).chain(sonar).chain(jams).chain(plane).chain(supply).chain(suppresses).chain(lays).chain(detects).chain(blast)
    }
}

/// How a unit repairs or heals others.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mends {
    pub what: Vec<Class>,
    /// In hexes.
    pub range: i32,
    /// Health per second, and what each point of it costs.
    pub rate: f32,
    #[serde(default)]
    pub steel: f32,
}

/// What a weapon fires. The rules treat all alike; it decides what a shot looks
/// like, and what becomes of those it kills.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Round {
    #[default]
    Bullet,
    /// Small shells that go through light armour, a few at a time.
    Autocannon,
    Shell,
    Rocket,
    Grenade,
    Flak,
    /// A single shot from a sniper's rifle.
    Slug,
    Flame,
    Plasma,
    Mortar,
    /// Climbs, and comes down on its target from above.
    Cruise,
    /// Not fired at all: put there, or carried there.
    Charge,
    /// From a gun far away: up, and down on its target.
    Howitzer,
    /// Runs under the water.
    Torpedo,
    /// Not a round, but a drone that fires its own.
    Drone,
    /// Falls from an aircraft, one of many.
    Bomb,
    /// Falls as well, and sets the ground on fire.
    Napalm,
    /// Plasma from orbit.
    Orbital,
    /// A shell of uranium.
    Uranium,
    /// A nuclear missile small enough for a submarine.
    Warhead,
    /// A nuclear missile, and what it leaves behind.
    Nuclear,
    Radiation,
    /// Hurts nobody, but stops all that runs on electricity.
    Emp,
    /// Teeth and claws.
    Bite,
    /// The arms of something large under water.
    Crush,
}

impl Round {
    /// What fires it.
    pub fn name(self) -> &'static str {
        match self {
            Round::Bullet => text("units.gun"),
            Round::Autocannon => text("units.autocannon"),
            Round::Shell => text("units.cannon"),
            Round::Rocket => text("units.rockets"),
            Round::Grenade => text("units.grenades"),
            Round::Flak => text("units.flak_gun"),
            Round::Slug => text("units.sniper_rifle"),
            Round::Flame => text("units.flamethrower"),
            Round::Plasma => text("units.plasma_gun"),
            Round::Mortar => text("units.mortar"),
            Round::Cruise => text("units.cruise_missiles"),
            Round::Charge => text("units.explosives"),
            Round::Bite => text("units.teeth_claws"),
            Round::Crush => text("units.tentacles"),
            Round::Howitzer => text("units.howitzer"),
            Round::Torpedo => text("units.torpedoes"),
            Round::Drone => text("units.drones"),
            Round::Bomb => text("units.bombs"),
            Round::Napalm => text("units.napalm"),
            Round::Orbital => text("units.orbital_plasma_cannon"),
            Round::Uranium => text("units.uranium_howitzer"),
            Round::Warhead => text("units.small_nuclear_missiles"),
            Round::Nuclear => text("units.nuclear_missile"),
            Round::Radiation => text("units.radiation"),
            Round::Emp => text("units.emp_bomb"),
        }
    }

    /// Blows up where it lands.
    pub fn bursts(self) -> bool {
        matches!(self, Round::Shell | Round::Uranium | Round::Rocket | Round::Grenade | Round::Mortar | Round::Cruise | Round::Charge | Round::Howitzer | Round::Torpedo | Round::Bomb | Round::Orbital | Round::Warhead | Round::Nuclear)
    }
}

/// Kinds of target.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Infantry,
    Vehicle,
    Boat,
    Flying,
    Building,
    /// Only infantry can shoot at those.
    Mine,
}

impl From<Kind> for Class {
    fn from(k: Kind) -> Self {
        match k {
            Kind::Infantry | Kind::Swimmer | Kind::Diver | Kind::Heavy => Class::Infantry,
            Kind::Vehicle => Class::Vehicle,
            Kind::Boat | Kind::Submarine => Class::Boat,
            Kind::Flying => Class::Flying,
            Kind::Mine => Class::Mine,
        }
    }
}

impl Class {
    /// Those that weapons are for or against. Mines are a matter of their own.
    pub const ALL: [Class; 5] = [Class::Infantry, Class::Vehicle, Class::Boat, Class::Flying, Class::Building];

    pub fn plural(self) -> &'static str {
        match self {
            Class::Infantry => text("words.infantry"),
            Class::Vehicle => text("words.vehicles"),
            Class::Boat => text("words.boats"),
            Class::Flying => text("words.aircraft"),
            Class::Building => text("words.buildings"),
            Class::Mine => text("words.mines"),
        }
    }
}

impl WeaponDef {
    /// "Rocket: damage 38, range 7".
    pub fn headline(&self) -> String {
        let least = if self.least > 0.0 { say!("units.to", least = self.least) } else { String::new() };
        if self.drops {
            return say!("units.damage_each", name = self.round.name(), damage: ".0" = self.damage);
        }
        say!("units.damage_range", name = self.round.name(), damage: ".0" = self.damage, least = least, range = self.range)
    }

    /// What a hit does to such a target, before cover.
    pub fn hit(&self, class: Class) -> f32 {
        self.damage * self.bonus.get(&class).copied().unwrap_or(1.0)
    }

    /// Can it be fired at such a target?
    pub fn can_hit(&self, class: Class) -> bool {
        if class == Class::Mine {
            return self.clears;
        }
        match self.only[..] {
            // Torpedoes: ships, and those who swim.
            [] if self.afloat => matches!(class, Class::Boat | Class::Infantry),
            [] => true,
            _ => self.only.contains(&class),
        }
    }

    /// What is special about it: "+50% against buildings" and so on.
    pub fn bonuses(&self) -> impl Iterator<Item = String> {
        let odds = self.bonus.iter().map(|(c, k)| say!("units.against", percent: "+.0" = (k - 1.0) * 100.0, what = c.plural()));
        let not: Vec<&str> = Class::ALL.into_iter().filter(|c| !self.can_hit(*c)).map(Class::plural).collect();
        let limits = match (&self.only[..], &not[..]) {
            (_, []) => None,
            ([one], _) => Some(say!("units.only_hits", what = one.plural())),
            _ => Some(say!("units.cant_hit", what = not.join(text("words.or")))),
        };
        let splash = (self.splash > 0.0).then(|| text("units.hurts_everything_near_where").to_string());
        let fells = (!self.fells.is_empty()).then(|| {
            let what: Vec<&str> = self.fells.iter().map(|c| c.plural()).collect();
            let but = if self.fells.contains(&Class::Building) { text("units.but_command_hub_loses") } else { text("units.other_than_heavy_infantry") };
            if self.fells.iter().all(|c| *c == Class::Infantry) { say!("units.kills_infantry", but = but) } else { say!("units.destroys_at_one_go", what = what.join(", "), but = but) }
        });
        let least = (self.least > 0.0).then(|| say!("units.cant_hit_anything_closer", least = self.least));
        let fuse = (self.fuse > 0.0).then(|| say!("units.planted_right_beside_target", fuse = self.fuse));
        let suicide = self.suicide.then(|| text("units.runs_up_target_blows").to_string());
        let limits = if self.afloat { Some(text("units.only_hits_what_or").to_string()) } else { limits };
        let under = (self.under && !self.afloat).then(|| text("units.also_hits_what_under").to_string());
        let salvo = (self.salvo > 1).then(|| say!("units.fires_at_time_then", salvo = self.salvo, reload = self.reload));
        let melee = self.melee.then(|| text("units.fights_right_beside_its").to_string());
        let drops = self.drops.then(|| if self.carpet > 0.0 { text("units.dropped_one_after_other") } else { text("units.dropped_what_right_below") }.to_string());
        let burns = self.burns.map(|b| say!("units.ground_burns_for_seconds", seconds = b.seconds));
        let fallout = self.fallout.map(|f| say!("units.leaves_radiation_for_seconds", seconds = f.seconds, hexes: ".0" = f.wide.ceil(), infantry = f.infantry, vehicles = f.vehicles));
        odds.chain(drops).chain(burns).chain(fallout).chain(limits).chain(under).chain(salvo).chain(splash).chain(fells).chain(least).chain(fuse).chain(suicide).chain(melee)
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponDef {
    /// In hexes.
    pub range: f32,
    pub damage: f32,
    /// Seconds between shots.
    pub every: f32,
    /// Energy per shot, from the unit's own.
    #[serde(default)]
    pub energy: f32,
    /// What a depot charges per round.
    #[serde(default)]
    pub steel: f32,
    /// Factors on the damage to some kinds of target.
    #[serde(default)]
    pub bonus: BTreeMap<Class, f32>,
    /// The only kinds of target it can be fired at; none named means all.
    #[serde(default)]
    pub only: Vec<Class>,
    /// Enemies within this many hexes of where it lands are hurt as well, less
    /// the further away they are.
    #[serde(default)]
    pub splash: f32,
    /// Targets of these kinds are destroyed by one hit. A Command Hub loses
    /// `hub_loss` of its health, and heavy infantry only minds explosives.
    #[serde(default)]
    pub fells: Vec<Class>,
    /// Can't be fired at anything closer than this, in hexes.
    #[serde(default)]
    pub least: f32,
    /// It is planted on the target, and goes off so many seconds later.
    #[serde(default)]
    pub fuse: f32,
    /// Whoever uses it goes with it, and so does every enemy on that hex.
    #[serde(default)]
    pub suicide: bool,
    /// With teeth or claws, right beside the target. That takes energy, but no ammo.
    #[serde(default)]
    pub melee: bool,
    /// Dropped from right above the target.
    #[serde(default)]
    pub drops: bool,
    /// Bombs fall from so many hexes before the target to as many behind it.
    #[serde(default)]
    pub carpet: f32,
    /// The ground where it lands burns, and everybody of the enemy's on it.
    #[serde(default)]
    pub burns: Option<Burns>,
    /// It leaves radiation, which spares nobody on the ground.
    #[serde(default)]
    pub fallout: Option<Fallout>,
    /// It can be used on what is under water.
    #[serde(default)]
    pub under: bool,
    /// It can only be used on what is in or under the water.
    #[serde(default)]
    pub afloat: bool,
    /// After so many shots it takes `reload` seconds to the next.
    #[serde(default = "one_round")]
    pub salvo: u32,
    #[serde(default)]
    pub reload: f32,
    /// How much ammo one shot takes.
    #[serde(default = "one_round")]
    pub rounds: u32,
    #[serde(default)]
    pub round: Round,
    /// How fast shots fly, in tiles or so per second.
    #[serde(default = "bullet_speed")]
    pub speed: f32,
    /// Can be used on mines: what infantry carries and shoots straight with.
    #[serde(skip)]
    pub clears: bool,
    /// Where shots leave the turret, or the unit if it has none.
    pub muzzle: (f32, f32, f32),
}

/// A fire on the ground.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Burns {
    pub seconds: f32,
    /// Per second, before what the weapon does more or less to some targets.
    pub damage: f32,
}

impl WeaponDef {
    /// Used right beside the target; no weather or wind comes between.
    pub fn by_hand(&self) -> bool {
        self.fuse > 0.0 || self.suicide || self.drops || self.melee
    }

    /// Seconds to the next shot after the `fired`th.
    pub fn pause(&self, fired: u32) -> f32 {
        if self.salvo > 1 && fired.is_multiple_of(self.salvo) { self.reload } else { self.every }
    }

    /// Damage per second against nothing in particular, with the reloading.
    pub fn rate(&self) -> f32 {
        let n = self.salvo.max(1) as f32;
        self.damage * n / if self.salvo > 1 { self.every * (n - 1.0) + self.reload } else { self.every }
    }
}

fn one_round() -> u32 {
    1
}

impl BuildingDef {
    /// Has running costs to save by shutting it down. The hub never is.
    pub fn can_shut_down(&self) -> bool {
        !self.hub && self.uses != Stock::default()
    }
}

fn bullet_speed() -> f32 {
    85.0
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResearchDef {
    pub id: String,
    pub name: String,
    pub cost: Stock,
    pub time: f32,
    /// Other research that has to come first.
    #[serde(default)]
    pub requires: Vec<String>,
    /// The units and buildings this unlocks.
    #[serde(default)]
    pub units: Vec<String>,
    #[serde(default)]
    pub buildings: Vec<String>,
    #[serde(default)]
    pub upgrades: Vec<Upgrade>,
    #[serde(default)]
    pub improves: Vec<Improvement>,
}

impl ResearchDef {
    fn is_empty(&self) -> bool {
        self.units.is_empty() && self.buildings.is_empty() && self.upgrades.is_empty() && self.improves.is_empty()
    }
}

/// Factors on what some buildings give, while they use as much as before.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Improvement {
    pub buildings: Vec<String>,
    #[serde(default = "one")]
    pub output: f32,
    #[serde(default = "one")]
    pub storage: f32,
}

fn one() -> f32 {
    1.0
}

/// Factors on the stats of some units, or of all if none are named.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Upgrade {
    pub units: Vec<String>,
    pub health: f32,
    pub energy: f32,
    pub ammo: f32,
    pub speed: f32,
    pub damage: f32,
    /// Extra hexes.
    pub range: f32,
}

impl Default for Upgrade {
    fn default() -> Self {
        Self { units: vec![], health: 1.0, energy: 1.0, ammo: 1.0, speed: 1.0, damage: 1.0, range: 0.0 }
    }
}

impl Upgrade {
    fn apply(&self, u: &mut UnitDef) {
        u.health *= self.health;
        u.energy *= self.energy;
        u.speed *= self.speed;
        u.ammo = u.ammo.map(|n| (n as f32 * self.ammo).round() as u32);
        for w in u.weapon.iter_mut().chain(&mut u.also) {
            w.damage *= self.damage;
            w.range += self.range;
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Supply {
    pub range: i32,
    /// Seconds to fill an empty unit.
    pub full_load: f32,
    /// Has rounds for aircraft and nobody else.
    #[serde(default)]
    pub aircraft: bool,
    /// The same for vehicles.
    #[serde(default)]
    pub vehicles: bool,
}

impl Supply {
    pub fn serves(&self, kind: Kind) -> bool {
        match (self.aircraft, self.vehicles) {
            (false, false) => true,
            (air, land) => air && kind == Kind::Flying || land && kind == Kind::Vehicle,
        }
    }
}

/// What is left of vehicles, aircraft and buildings.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wrecks {
    /// The part of the steel it cost that is still in there.
    pub share: f32,
    /// Seconds until it is gone by itself.
    pub lasts: f32,
}

/// What an enemy's suppressor does to those near it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suppression {
    /// Factors on their speed.
    pub infantry: f32,
    pub vehicles: f32,
    /// How much more often they miss, 0..1.
    pub miss: f32,
    /// What a unit uses for it a second.
    pub energy: f32,
}

/// What an enemy's jammer does to those near it.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Jamming {
    /// Units shoot only this much of their usual range.
    pub range: f32,
    /// Whatever is further away than this, in hexes, can't be seen there.
    pub sight: i32,
}

/// When units lose their nerve and run.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Morale {
    /// So many of its side have to be lost, killed or fled...
    pub losses: usize,
    /// ...and this share of those who were there...
    pub share: f32,
    /// ...within so many hexes of it...
    pub range: i32,
    /// ...and so many seconds.
    pub within: f32,
    /// Then this is the chance of it every time one more falls; half in cover.
    pub chance: f32,
    /// How many hexes it runs.
    pub flight: i32,
}

/// Lightning storms; see weather.rs. All times are in seconds.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Storms {
    /// From the end of one to the next: at least and at most.
    pub every: (f32, f32),
    pub lasts: (f32, f32),
    /// Factor on what buildings that are `stormy` make.
    pub energy: f32,
    /// Factor on the range of units' weapons and on how far everything sees.
    pub range: f32,
}

/// How relay posts charge units; see units.rs.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recharge {
    pub range: i32,
    pub rate: f32,
}

/// What units get for what they destroy.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Veterans {
    /// How many kills each level takes.
    pub kills: u32,
    /// The first level: times as fast.
    pub speed: f32,
    /// The second: times the damage.
    pub damage: f32,
    /// The third: heals by itself up to this part of its health, at this part of it
    /// a second, once nobody has hit it for `rest` seconds.
    pub heals: f32,
    pub rate: f32,
    pub rest: f32,
}

impl Veterans {
    /// What a level adds to the one before.
    pub fn gains(&self, level: u8) -> String {
        match level {
            1 => say!("units.faster", percent: ".0" = (self.speed - 1.0) * 100.0),
            2 => say!("units.more_damage", damage: ".0" = (self.damage - 1.0) * 100.0),
            3 => say!("units.heals_by_itself_up", heals: ".0" = self.heals * 100.0),
            _ => String::new(),
        }
    }
}

/// Objectives and tech buildings.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Landmarks {
    /// Seconds it takes infantry to capture one.
    pub capture: f32,
    /// Victory points a second for each objective, and how many win.
    pub points: f32,
    pub goal: f32,
    /// The part of the chance of fleeing that the propaganda centre leaves.
    pub nerve: f32,
    /// The part of their steel that vehicles cost with the scrap yard.
    pub scrap: f32,
    /// The stealth bomber.
    pub airfield: StrikeDef,
}

#[cfg_attr(feature = "bevy", derive(bevy_ecs::prelude::Resource))]
#[derive(Clone, Debug, Deserialize)]
pub struct TechTree {
    pub start: Stock,
    pub day_length: f32,
    pub storm: Storms,
    pub build_radius: i32,
    /// Most builder drones for each Command Hub.
    pub guides: usize,
    /// Most building sites for each of those drones. Walls don't count.
    pub backlog: usize,
    pub wrecks: Wrecks,
    pub ore: crate::ore::Ore,
    pub relay_range: i32,
    pub recharge: Recharge,
    /// How much less damage infantry in cover takes, 0..1.
    pub cover: f32,
    /// The same in the houses of a town.
    pub urban: f32,
    /// What those inside lose when one comes down, as a part of their full health.
    pub collapse: f32,
    /// Units take an attack on another within this many hexes as one on themselves.
    pub support: i32,
    /// The chance that a shot misses, 0..1.
    pub miss: f32,
    /// The part of its health that a Command Hub loses to what destroys any
    /// other building at one go, 0..1.
    pub hub_loss: f32,
    pub jamming: Jamming,
    pub suppression: Suppression,
    pub morale: Morale,
    /// Most infantry of one player that can stand on a hex. Vehicles and boats stand alone.
    pub crowd: u32,
    pub veterans: Veterans,
    pub landmarks: Landmarks,
    pub buildings: Vec<BuildingDef>,
    pub units: Vec<UnitDef>,
    #[serde(default)]
    pub research: Vec<ResearchDef>,
    /// Whose tree this is, if not everyone's.
    #[serde(skip)]
    pub side: Option<Faction>,
    /// Research finished in this game; the unit stats already include it.
    #[serde(skip)]
    pub done: HashSet<String>,
    /// What vehicles cost without a scrap yard, for someone who has one.
    #[serde(skip)]
    pub full: Vec<(String, f32)>,
}

impl TechTree {
    pub fn embedded() -> TechTree {
        Self::parse(EMBEDDED).expect("embedded tech.ron is valid")
    }

    pub fn parse(text: &str) -> Result<TechTree, String> {
        let mut tree: TechTree = ron::from_str(text).map_err(|e| e.to_string())?;
        for u in tree.units.iter_mut().filter(|u| u.kind.on_foot()) {
            u.weapon.iter_mut().chain(&mut u.also).for_each(|w| w.clears = !w.by_hand() && w.least == 0.0 && w.round != Round::Flak);
        }
        tree.validate()?;
        Ok(tree)
    }

    fn validate(&self) -> Result<(), String> {
        let s = &self.storm;
        if s.every.0 <= 0.0 || s.lasts.0 <= 0.0 || s.every.0 > s.every.1 || s.lasts.0 > s.lasts.1 {
            return Err("storm: `every` and `lasts` go from the shortest to the longest time".into());
        }
        if self.ore.hex <= 0.0 || self.ore.start <= 0.0 || !(0.0..1.0).contains(&self.ore.spread) {
            return Err("ore: `hex` and `start` must be more than 0, and `spread` less than 1".into());
        }
        let ids: Vec<&str> = self.buildings.iter().map(|b| b.id.as_str()).collect();
        for u in &self.units {
            let drives = u.kind == Kind::Vehicle || u.kind.is_ship();
            let ok = match u.gear {
                Some(g) => drives && g.turn > 0.0 && (g.on == On::Tracks || g.circle > 0.0),
                None => !drives,
            };
            if !ok {
                return Err(format!("unit '{}': vehicles and boats, and nobody else, need a `gear` with `turn`, and a `circle` unless on tracks", u.id));
            }
        }
        for b in &self.buildings {
            if b.health <= 0.0 {
                return Err(format!("building '{}' needs health", b.id));
            }
            if !b.linked && (b.hub || b.relay || !b.produces.is_empty()) {
                return Err(format!("building '{}' can't do without a relay link", b.id));
            }
            if b.strike.is_some_and(|s| s.charge <= 0.0 || s.wide <= 0.0 || !(0.0..1.0).contains(&s.hub)) {
                return Err(format!("building '{}': its strike needs a time to charge and a width, and must leave something of a hub", b.id));
            }
            if b.linked != b.lens.is_some() {
                return Err(format!("building '{}' needs a lens exactly if it is linked", b.id));
            }
            for r in &b.requires {
                if !ids.contains(&r.as_str()) {
                    return Err(format!("building '{}' requires unknown building '{r}'", b.id));
                }
            }
            for u in &b.produces {
                if self.unit(u).is_none() {
                    return Err(format!("building '{}' produces unknown unit '{u}'", b.id));
                }
            }
        }
        for r in &self.research {
            if r.is_empty() {
                return Err(format!("research '{}' does nothing", r.id));
            }
            if self.unit(&r.id).is_some() || self.building(&r.id).is_some() {
                return Err(format!("research '{}' has the same id as a unit or building", r.id));
            }
            if let Some(q) = r.requires.iter().find(|q| self.research(q).is_none()) {
                return Err(format!("research '{}' requires unknown research '{q}'", r.id));
            }
            let units = r.units.iter().chain(r.upgrades.iter().flat_map(|u| &u.units));
            if let Some(u) = units.into_iter().find(|u| self.unit(u).is_none()) {
                return Err(format!("research '{}' names unknown unit '{u}'", r.id));
            }
            if let Some(b) = r.improves.iter().flat_map(|i| &i.buildings).chain(&r.buildings).find(|b| self.building(b).is_none()) {
                return Err(format!("research '{}' names unknown building '{b}'", r.id));
            }
        }
        for u in &self.units {
            if u.builds && u.kind != Kind::Flying {
                return Err(format!("unit '{}': only flying units can build for now", u.id));
            }
            if u.also.is_some() && u.weapon.is_none() {
                return Err(format!("unit '{}': a second weapon needs a first", u.id));
            }
            if u.gunner && (u.kind != Kind::Vehicle || u.also.as_ref().is_none_or(|w| w.by_hand())) {
                return Err(format!("unit '{}': only vehicles have a gunner, for a second gun", u.id));
            }
            if u.weapons().any(|w| w.fallout.is_some_and(|f| f.wide <= 0.0 || f.seconds <= 0.0 || w.splash <= 0.0)) {
                return Err(format!("unit '{}': radiation needs a width and a time, and a weapon with a splash", u.id));
            }
            if u.flies.is_some() && !(u.kind.on_foot() && u.hover > 0.0) {
                return Err(format!("unit '{}': only infantry can take off, and needs a height to hover at", u.id));
            }
            if u.weapons().any(|w| w.least >= w.range || w.rounds == 0) {
                return Err(format!("unit '{}': its weapon can never be fired", u.id));
            }
            if let Some(l) = &u.launches
                && self.unit(&l.unit).is_none_or(|d| d.kind != Kind::Flying || d.weapon.is_none())
            {
                return Err(format!("unit '{}': launches '{}', which is no armed aircraft", u.id, l.unit));
            }
            if u.weapons().any(|w| w.salvo > 1 && w.reload <= 0.0) {
                return Err(format!("unit '{}': a salvo needs a time to `reload`", u.id));
            }
            if (u.plane || u.jams > 0 || u.weapons().any(|w| w.drops)) && u.kind != Kind::Flying {
                return Err(format!("unit '{}': only aircraft are planes, jam and drop bombs", u.id));
            }
            if u.plane && u.weapons().any(|w| w.carpet <= 0.0) {
                return Err(format!("unit '{}': planes only drop bombs in a row, with a `carpet`", u.id));
            }
            if (u.kind == Kind::Mine) != u.blast.is_some() {
                return Err(format!("unit '{}': mines have a `blast`, and nothing else does", u.id));
            }
            if let Some(m) = &u.lays
                && (u.ammo.is_none() || self.unit(m).is_none_or(|d| d.kind != Kind::Mine))
            {
                return Err(format!("unit '{}': lays '{m}', which is no mine, or has no ammo for them", u.id));
            }
            if u.mends.is_some() && u.weapon.is_some() {
                return Err(format!("unit '{}': can't both fight and mend for now", u.id));
            }
            let shoots = u.weapons().any(|w| !w.melee);
            if shoots && u.weapons().any(|w| w.melee) {
                return Err(format!("unit '{}': can't both shoot and bite for now", u.id));
            }
            if u.ammo.is_some() != (shoots || u.lays.is_some()) {
                return Err(format!("unit '{}': ammo is for a weapon that shoots or for mines", u.id));
            }
            if let Some(d) = &u.deploys_into
                && self.building(d).is_none()
            {
                return Err(format!("unit '{}' deploys into unknown building '{d}'", u.id));
            }
        }
        Ok(())
    }

    /// The tree as one side has it: only its own units are made, unlocked and
    /// improved. The others' are still known, as they are what it meets.
    pub fn side(mut self, side: Faction) -> TechTree {
        self.side = Some(side);
        let others: HashSet<String> = self.units.iter().filter(|u| u.side.is_some_and(|s| s != side)).map(|u| u.id.clone()).collect();
        let ours = |ids: &mut Vec<String>| ids.retain(|id| !others.contains(id));
        let foreign: HashSet<String> = self.buildings.iter().filter(|b| b.side.is_some_and(|s| s != side)).map(|b| b.id.clone()).collect();
        for b in &mut self.buildings {
            ours(&mut b.produces);
            b.placeable &= !foreign.contains(&b.id);
        }
        for r in &mut self.research {
            ours(&mut r.units);
            r.buildings.retain(|b| !foreign.contains(b));
            // Without names it is for all units: that must not come about here.
            r.upgrades.retain_mut(|u| {
                let all = u.units.is_empty();
                ours(&mut u.units);
                all || !u.units.is_empty()
            });
            r.improves.retain_mut(|i| {
                i.buildings.retain(|b| !foreign.contains(b));
                !i.buildings.is_empty()
            });
        }
        self.research.retain(|r| !r.is_empty());
        self
    }

    /// Does it make units that go where they are told? Builder drones look for work instead.
    pub fn sends_out(&self, def: &BuildingDef) -> bool {
        def.produces.iter().filter_map(|u| self.unit(u)).any(|u| !u.builds)
    }

    pub fn building(&self, id: &str) -> Option<&BuildingDef> {
        self.buildings.iter().find(|b| b.id == id)
    }

    /// A building that this side can put up, or why it can't.
    pub fn buildable(&self, id: &str) -> Result<&BuildingDef, String> {
        let def = self.building(id).ok_or(text("units.there_no_such_building"))?;
        match def.side {
            Some(side) if self.side.is_some_and(|s| s != side) => Err(say!("units.only_can_build", side = side.name(), def = a(&def.name))),
            _ if !def.placeable => Err(say!("units.cant_be_placed", def = def.name)),
            _ => Ok(def),
        }
    }

    pub fn unit(&self, id: &str) -> Option<&UnitDef> {
        self.units.iter().find(|u| u.id == id)
    }

    pub fn research(&self, id: &str) -> Option<&ResearchDef> {
        self.research.iter().find(|r| r.id == id)
    }

    /// Name, cost and time of something that can be queued: a unit or research.
    pub fn item(&self, id: &str) -> Option<(&str, Stock, f32)> {
        let unit = self.unit(id).map(|u| (u.name.as_str(), u.cost, u.build_time));
        unit.or_else(|| self.research(id).map(|r| (r.name.as_str(), r.cost, r.time)))
    }

    /// The research a unit is still waiting for.
    pub fn locked_by(&self, unit: &str) -> Option<&ResearchDef> {
        self.research.iter().find(|r| r.units.iter().any(|u| u == unit) && !self.done.contains(&r.id))
    }

    /// The research a building is still waiting for.
    pub fn building_locked_by(&self, building: &str) -> Option<&ResearchDef> {
        self.research.iter().find(|r| r.buildings.iter().any(|b| b == building) && !self.done.contains(&r.id))
    }

    /// Drones that a ship sends out: nobody else commands them.
    pub fn is_launched(&self, unit: &str) -> bool {
        self.units.iter().any(|u| u.launches.as_ref().is_some_and(|l| l.unit == unit))
    }

    /// Names of the research that has to come before `def`.
    pub fn research_first<'a>(&'a self, def: &'a ResearchDef) -> Vec<&'a str> {
        let open = def.requires.iter().filter(|r| !self.done.contains(*r));
        open.map(|r| self.research(r).map_or(r.as_str(), |d| d.name.as_str())).collect()
    }

    /// Vehicles cost less for whoever holds the scrap yard, and only for them.
    pub fn cheapen(&mut self, on: bool) {
        if on != self.full.is_empty() {
            return;
        }
        let part = self.landmarks.scrap;
        for (id, steel) in std::mem::take(&mut self.full) {
            self.units.iter_mut().filter(|u| u.id == id).for_each(|u| u.cost.steel = steel);
        }
        if on {
            for u in self.units.iter_mut().filter(|u| u.kind == Kind::Vehicle) {
                self.full.push((u.id.clone(), u.cost.steel));
                u.cost.steel = (u.cost.steel * part).round();
            }
        }
    }

    /// Finish some research: units and buildings get their new stats. Counts only once.
    pub fn complete(&mut self, id: &str) {
        let Some(def) = self.research(id).cloned() else { return };
        if !self.done.insert(def.id) {
            return;
        }
        for up in &def.upgrades {
            for u in self.units.iter_mut().filter(|u| up.units.is_empty() || up.units.contains(&u.id)) {
                up.apply(u);
            }
        }
        for up in &def.improves {
            for b in self.buildings.iter_mut().filter(|b| up.buildings.contains(&b.id)) {
                b.makes = b.makes.times(up.output);
                b.per_ore *= up.output;
                b.storage = b.storage.times(up.storage);
            }
        }
    }

    /// What some research does, in words.
    pub fn effect(&self, def: &ResearchDef) -> String {
        let name = |id: &String| self.unit(id).map_or(id.clone(), |u| u.name.clone());
        let built = def.buildings.iter().map(|id| self.building(id).map_or(id.clone(), |b| b.name.clone()));
        let news: Vec<String> = built.chain(def.units.iter().map(name)).collect();
        let mut out: Vec<String> = (!news.is_empty()).then(|| say!("units.unlocks", news = news.join(", "))).into_iter().collect();
        for up in &def.upgrades {
            let factors = [("words.health", up.health), ("words.energy", up.energy), ("words.ammo", up.ammo), ("words.speed", up.speed), ("words.damage", up.damage)];
            let mut what: Vec<String> =
                factors.iter().filter(|(_, f)| *f != 1.0).map(|(n, f)| say!("units.change", percent: "+.0" = (f - 1.0) * 100.0, what = text(n))).collect();
            if up.range > 0.0 {
                what.push(say!("units.more_range", range = up.range));
            }
            let who = if up.units.is_empty() { text("units.all_units").into() } else { up.units.iter().map(name).collect::<Vec<_>>().join(", ") };
            out.push(format!("{}: {who}", what.join(", ")));
        }
        for up in &def.improves {
            let factors = [("words.output", up.output), ("words.storage", up.storage)];
            let what: Vec<String> = factors.iter().filter(|(_, f)| *f != 1.0).map(|(n, f)| say!("units.change", percent: "+.0" = (f - 1.0) * 100.0, what = text(n))).collect();
            let who: Vec<&str> = up.buildings.iter().map(|id| self.building(id).map_or(id.as_str(), |b| b.name.as_str())).collect();
            out.push(format!("{}: {}", what.join(", "), who.join(", ")));
        }
        out.join(". ")
    }

    /// Requirements of `def` not yet met, given how many finished buildings
    /// of each id the player owns.
    pub fn missing<'a>(&'a self, def: &'a BuildingDef, owned: &BTreeMap<String, u32>) -> Vec<&'a str> {
        def.requires
            .iter()
            .filter(|r| owned.get(*r).copied().unwrap_or(0) == 0)
            .map(|r| self.building(r).map_or(r.as_str(), |b| b.name.as_str()))
            .collect()
    }
}

/// A name with its article.
pub fn a(name: &str) -> String {
    format!("{} {name}", if name.starts_with(['A', 'E', 'I', 'O', 'U']) { text("words.an") } else { text("words.a") })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_tree_parses() {
        let tree = TechTree::parse(EMBEDDED).unwrap();
        assert!(tree.building("hq").is_some());
        assert_eq!(tree.unit("mcv").unwrap().deploys_into.as_deref(), Some("hq"));
    }

    #[test]
    fn unlocks_follow_requirements() {
        let tree = TechTree::embedded();
        let works = tree.building("steelworks").unwrap();
        let mut owned = BTreeMap::new();
        assert_eq!(tree.missing(works, &owned).len(), 2);
        owned.insert("mine".to_string(), 1);
        assert_eq!(tree.missing(works, &owned), vec!["Pumping Station"]);
        owned.insert("pump".to_string(), 1);
        assert!(tree.missing(works, &owned).is_empty());
    }

    #[test]
    fn hub_builds_the_drones_that_build_everything_else() {
        let tree = TechTree::embedded();
        let hub = tree.building("hq").unwrap();
        assert!(hub.produces.iter().any(|u| tree.unit(u).unwrap().builds));
        let drone = tree.unit("drone").unwrap();
        assert!(tree.start.covers(drone.cost) && hub.storage.covers(drone.cost));
    }

    /// Following the unlocks from a hub, everything can be reached.
    #[test]
    fn whole_tree_is_reachable() {
        let tree = TechTree::embedded();
        let mut owned = BTreeMap::from([("hq".to_string(), 1)]);
        for _ in 0..tree.buildings.len() {
            for b in &tree.buildings {
                if tree.missing(b, &owned).is_empty() {
                    owned.insert(b.id.clone(), 1);
                }
            }
        }
        assert_eq!(owned.len(), tree.buildings.len());
    }

    /// One building for each unit type, building units of that type.
    #[test]
    fn every_type_has_its_factory() {
        let tree = TechTree::embedded();
        for (id, unit, kind) in [
            ("barracks", "marine", Kind::Infantry),
            ("factory", "atv", Kind::Vehicle),
            ("aircraft_factory", "gatling_drone", Kind::Flying),
            ("shipyard", "frigate", Kind::Boat),
        ] {
            let b = tree.building(id).unwrap();
            let same = |k: Kind| k == kind || kind.on_foot() && k.on_foot() || kind.is_ship() && k.swims();
            assert!(b.produces.iter().all(|u| same(tree.unit(u).unwrap().kind)));
            for side in Faction::ALL {
                assert!(!tree.clone().side(side).building(id).unwrap().produces.is_empty(), "{side:?} makes nothing in its {id}");
            }
            assert!(b.produces.contains(&unit.to_string()) && tree.locked_by(unit).is_none(), "{unit} should need no research");
            let u = tree.unit(unit).unwrap();
            assert!(u.kind == kind && u.ammo.is_some() && !u.builds);
        }
    }

    /// All research can be reached, one way or another, and unlocks what it says.
    #[test]
    fn research_unlocks_units_and_improves_them() {
        let mut tree = TechTree::embedded();
        assert!(tree.buildings.iter().any(|b| b.researches));
        assert!(tree.locked_by("tank").is_some() && tree.locked_by("rocketeer").is_none());
        let design = tree.research("tank_design").unwrap().clone();
        assert_eq!(tree.research_first(&design), ["Composite Armour"]);

        let apc = tree.unit("apc").unwrap().clone();
        tree.complete("armour");
        tree.complete("armour");
        assert_eq!(tree.unit("apc").unwrap().health, apc.health * 1.25, "counts once");
        assert_eq!(tree.unit("marine").unwrap().health, TechTree::embedded().unit("marine").unwrap().health);
        assert!(tree.research_first(&design).is_empty());

        for _ in 0..tree.research.len() {
            let open: Vec<String> =
                tree.research.iter().filter(|r| tree.research_first(r).is_empty()).map(|r| r.id.clone()).collect();
            open.iter().for_each(|id| tree.complete(id));
        }
        assert_eq!(tree.done.len(), tree.research.len());
        for b in &tree.buildings {
            assert!(b.produces.iter().all(|u| tree.locked_by(u).is_none()));
        }
        assert_eq!(tree.unit("destroyer").unwrap().weapon.as_ref().unwrap().range, 8.0);
        assert!(tree.buildings.iter().all(|b| tree.building_locked_by(&b.id).is_none()));
        assert!((tree.unit("drone").unwrap().energy - 130.0).abs() < 1e-3, "named no units, so applies to all");
    }

    #[test]
    fn every_economy_building_can_be_improved() {
        let before = TechTree::embedded();
        let mut tree = before.clone();
        for r in before.research.iter().filter(|r| !r.improves.is_empty()) {
            assert!(before.research_first(r).is_empty());
            tree.complete(&r.id);
            tree.complete(&r.id);
        }
        let mut improved = vec![];
        for (old, new) in before.buildings.iter().zip(&tree.buildings) {
            assert_eq!(old.uses, new.uses, "{} should use no more", old.id);
            let gives = |b: &BuildingDef| b.makes.array().iter().sum::<f32>() + b.per_ore + b.storage.array().iter().sum::<f32>();
            if gives(new) > gives(old) {
                improved.push(old.id.as_str());
            }
        }
        improved.sort();
        assert_eq!(improved, ["mine", "pump", "steelworks", "tesla", "windmill"]);
        let ore = |t: &TechTree| t.building("mine").map(|b| b.makes.ore + 4.0 * b.per_ore).unwrap();
        assert!((ore(&tree) / ore(&before) - 1.3).abs() < 1e-3, "counts once, and with the ore around it");
        assert_eq!(before.unit("tank").unwrap().health, tree.unit("tank").unwrap().health, "units have their own");
    }

    #[test]
    fn research_says_what_it_does() {
        let tree = TechTree::embedded();
        let effect = |id| tree.effect(tree.research(id).unwrap());
        assert_eq!(effect("tank_design"), "Unlocks Medium Tank, Suppressor, Flak Truck, Heavy Tank, Flame Tank");
        assert!(effect("armour").starts_with("+25% health: APC, Rocket ATV, "));
        assert_eq!(effect("cells"), "+30% energy: all units");
        assert_eq!(effect("gunnery"), "+1 range: Medium Tank, Heavy Tank, Destroyer, Flak Boat");
        assert_eq!(effect("drills"), "+30% output: Ore Mine");
        assert_eq!(effect("generators"), "+30% output: Windmill, Tesla Coil");
    }

    #[test]
    fn each_side_has_its_own_infantry() {
        let made = |side| TechTree::embedded().side(side).building("barracks").unwrap().produces.clone();
        assert_eq!(made(Faction::NeoAlliance), ["marine", "rocketeer", "engineer", "sergeant", "dog", "sniper", "medic", "jet", "cruise", "commando", "mech"]);
        assert_eq!(made(Faction::StarFederation), ["conscript", "grenadier", "flak", "engineer", "mechanic", "commissar", "flamer", "bear", "mortar", "cyborg", "fanatic"]);
        // Research names only the side's own, and improves nobody it does not name.
        let before = TechTree::embedded().side(Faction::StarFederation);
        let mut tree = before.clone();
        assert_eq!(tree.effect(tree.research("rounds").unwrap()), "+25% damage: Conscript, Commissar, Gatling Tank, Gatling Drone");
        tree.complete("rounds");
        let damage = |t: &TechTree, id| t.unit(id).unwrap().weapon.as_ref().unwrap().damage;
        assert!(damage(&tree, "conscript") > damage(&before, "conscript"));
        assert_eq!(damage(&tree, "tank"), damage(&before, "tank"));
        assert!(tree.unit("marine").is_some(), "still knows what it fights");
    }

    #[test]
    fn vehicles_come_in_three_tiers() {
        for (side, first, second, third) in [
            (Faction::NeoAlliance, vec!["apc", "atv", "supply_drone"], "Unlocks Medium Tank, Suppressor", "Unlocks Plasma Tank, Cruise Missile Platform, MCV"),
            (Faction::StarFederation, vec!["gatling_tank", "buggy", "scrapper", "mine_drone"], "Unlocks Flak Truck, Heavy Tank, Flame Tank", "Unlocks Nuclear Artillery, Tank Hunter, Biker Fanatic, MCV"),
        ] {
            let tree = TechTree::embedded().side(side);
            let made = &tree.building("factory").unwrap().produces;
            assert_eq!(made.iter().filter(|u| tree.locked_by(u).is_none()).collect::<Vec<_>>(), first.iter().collect::<Vec<_>>());
            assert_eq!(tree.effect(tree.research("tank_design").unwrap()), second);
            assert_eq!(tree.effect(tree.research("war_machines").unwrap()), third);
        }
        // Only infantry can shoot at mines, and not with everything.
        let tree = TechTree::embedded();
        let clears = |id: &str| tree.unit(id).unwrap().arms(Some(Class::Mine)).is_some();
        assert!(clears("marine") && clears("conscript") && clears("cyborg") && clears("grenadier"));
        assert!(!clears("tank") && !clears("gatling_tank") && !clears("mortar") && !clears("flak") && !clears("fanatic") && !clears("bomber"));
    }

    #[test]
    fn infantry_comes_in_three_tiers() {
        for (side, second, third) in [
            (Faction::NeoAlliance, "Unlocks Sniper, Medic, Jet Trooper", "Unlocks Cruise Missile Trooper, Commando, Mech Suit"),
            (Faction::StarFederation, "Unlocks Mechanic, Commissar, Flamethrower, War Bear", "Unlocks Mortar Trooper, Cyborg, Fanatic"),
        ] {
            let tree = TechTree::embedded().side(side);
            let (veterans, elites) = (tree.research("veterans").unwrap(), tree.research("elites").unwrap());
            assert_eq!((tree.effect(veterans).as_str(), tree.effect(elites).as_str()), (second, third));
            assert_eq!(tree.research_first(elites), ["Veteran Infantry"]);
        }
        let tree = TechTree::embedded();
        let words = |id: &str| tree.unit(id).unwrap().weapons().flat_map(|w| w.bonuses()).collect::<Vec<_>>().join("; ");
        assert_eq!(words("sniper"), "Only hits infantry; Kills infantry with one hit, other than heavy infantry");
        assert!(words("commando").contains("Destroys buildings, boats at one go, but a Command Hub"), "{}", words("commando"));
        assert!(words("mortar").contains("closer than 3 hexes"));
        // Every weapon has its target, and nothing on foot is defenceless against what it is for.
        for u in &tree.units {
            for c in Class::ALL {
                assert!(u.arms(Some(c)).is_none_or(|w| w.can_hit(c)));
            }
        }
        assert_eq!(tree.unit("cyborg").unwrap().arms(Some(Class::Flying)).unwrap().round, Round::Bullet);
        assert_eq!(tree.unit("mech").unwrap().arms(Some(Class::Flying)).unwrap().round, Round::Rocket);
    }

    /// Three tiers, a research project for each but the first, and walls for both.
    #[test]
    fn defences_come_in_three_tiers() {
        for (side, first, second, third) in [
            (Faction::NeoAlliance, vec!["autocannon_turret", "suppressor_turret", "nest", "wall"], "Unlocks Rocket Launcher", "Unlocks Plasma Cannon"),
            (Faction::StarFederation, vec!["gatling", "wall"], "Unlocks Flame Turret, Flak Cannon", "Unlocks Heavy Artillery"),
        ] {
            let tree = TechTree::embedded().side(side);
            let (two, three) = (tree.research("defences").unwrap(), tree.research("heavy_defences").unwrap());
            assert_eq!((tree.effect(two).as_str(), tree.effect(three).as_str()), (second, third));
            assert_eq!(tree.research_first(three), ["Fortifications"]);
            let open: Vec<&str> = tree.buildings.iter().filter(|b| b.placeable && b.defence && tree.building_locked_by(&b.id).is_none()).map(|b| b.id.as_str()).collect();
            assert_eq!(open, first);
            // Whatever defends is on that page, and nothing else.
            assert!(tree.buildings.iter().all(|b| b.defence == (b.weapon.is_some() || b.wall || b.shelters > 0 || b.suppresses > 0)));
        }
    }

    #[test]
    fn shipyards_and_aircraft_factories_take_research() {
        for side in Faction::ALL {
            let mut tree = TechTree::embedded().side(side);
            for (id, by) in [("shipyard", "naval"), ("aircraft_factory", "aviation")] {
                assert_eq!(tree.building_locked_by(id).unwrap().id, by);
                assert!(tree.building_locked_by("factory").is_none());
                tree.complete(by);
                assert!(tree.building_locked_by(id).is_none());
            }
        }
        let ships = |side| TechTree::embedded().side(side).building("shipyard").unwrap().produces.clone();
        assert_eq!(ships(Faction::NeoAlliance), ["frigate", "destroyer", "carrier", "seal", "stingray"]);
        assert_eq!(ships(Faction::StarFederation), ["flak_boat", "submarine", "missile_sub", "scuba", "kraken"]);
        let effect = |side| { let t = TechTree::embedded().side(side); t.effect(t.research("fleet").unwrap()) };
        assert_eq!(effect(Faction::NeoAlliance), "Unlocks Drone Carrier, Navy SEAL");
        assert_eq!(effect(Faction::StarFederation), "Unlocks Missile Submarine, Scuba Fanatic, Kraken");
        // Both sides have something against submarines, to find them and to hit them.
        for side in Faction::ALL {
            let tree = TechTree::embedded().side(side);
            assert!(ships(side).iter().filter_map(|u| tree.unit(u)).any(|u| u.sonar > 1 && u.weapons().any(|w| w.under)));
        }
    }

    #[test]
    fn each_side_has_its_own_power_building() {
        for (side, own, other) in [(Faction::NeoAlliance, "windmill", "tesla"), (Faction::StarFederation, "tesla", "windmill")] {
            let before = TechTree::embedded().side(side);
            let power: Vec<&str> = before.buildings.iter().filter(|b| b.placeable && b.makes.energy > 0.0).map(|b| b.id.as_str()).collect();
            assert_eq!(power, [own]);
            assert!(before.building(other).is_some(), "still knows what the enemy has");
            assert!(before.buildable(own).is_ok() && before.buildable(other).unwrap_err().starts_with("Only the "));
            let mut tree = before.clone();
            assert_eq!(tree.effect(tree.research("generators").unwrap()), format!("+30% output: {}", before.building(own).unwrap().name));
            tree.complete("generators");
            assert!(tree.building(own).unwrap().makes.energy > before.building(own).unwrap().makes.energy);
        }
        // They differ in looks only.
        let tree = TechTree::embedded();
        let (a, b) = (tree.building("windmill").unwrap(), tree.building("tesla").unwrap());
        assert!(a.makes == b.makes && a.cost == b.cost && a.health == b.health && a.build_time == b.build_time && a.stormy && b.stormy);
    }

    /// Everybody has something against everything, from the first tier on.
    #[test]
    fn both_sides_can_hit_aircraft_and_armour_on_foot() {
        for side in Faction::ALL {
            let tree = TechTree::embedded().side(side);
            let men: Vec<_> = tree.building("barracks").unwrap().produces.iter().filter(|u| tree.locked_by(u).is_none()).filter_map(|u| tree.unit(u)).collect();
            for class in [Class::Flying, Class::Vehicle] {
                let best = |m: &UnitDef| m.weapon.as_ref().is_some_and(|w| w.can_hit(class) && w.bonus.get(&class).is_some_and(|k| *k > 1.0) || w.only == [class]);
                assert!(men.iter().any(|m| best(m)), "{side:?} has nobody against {class:?}");
            }
        }
        let tree = TechTree::embedded();
        let hits = |id: &str| tree.unit(id).unwrap().weapon.as_ref().unwrap().can_hit(Class::Flying);
        assert!(!hits("tank") && !hits("submarine") && !hits("grenadier"));
        assert!(hits("gatling_tank") && hits("gatling_drone") && hits("helix") && hits("rocket_drone") && hits("marine") && hits("flak"));
        let words: Vec<String> = tree.unit("flak").unwrap().weapon.as_ref().unwrap().bonuses().collect();
        assert_eq!(words[0], "Only hits aircraft");
    }

    #[test]
    fn rejects_unknown_requirement() {
        let bad = EMBEDDED.replace("requires: [\"mine\", \"pump\"]", "requires: [\"nope\"]");
        assert_ne!(bad, EMBEDDED);
        assert!(TechTree::parse(&bad).is_err());
    }
}
