//! What one player can see of a match: the message the server sends out many
//! times a second, and what headless clients read. Enemies are only in it while
//! something of the player's sees them; enemy buildings stay as last seen.

use crate::Id;
use crate::economy::Economy;
use crate::faction::Faction;
use crate::hex::Hex;
use crate::landmark::{Landmark, PostView};
use crate::map::{GameMap, Terrain};
use crate::relay::Node;
use crate::sites::{Scene, facing};
use crate::tech::{Round, TechTree};
use crate::units::{Kind, Stance};
use crate::weather::Weather;
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Stands in for a player's number where someone is only watching.
pub const WATCHER: u8 = u8::MAX;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct View {
    /// Which player this is for, as an index into `players`, or `WATCHER`.
    pub you: u8,
    pub players: Vec<PlayerInfo>,
    /// Seconds of play since the start.
    pub time: f32,
    /// How fast it is played: 1 is normal, 0 is paused.
    pub speed: f32,
    /// There is no fog of war.
    pub revealed: bool,
    /// Everything is in sight but what an enemy jams.
    pub surveyed: bool,
    pub outcome: Option<Outcome>,
    /// Time of day in 0..1; the sun is up until 0.6.
    pub day: f32,
    pub days: u32,
    pub weather: Weather,
    pub economy: Economy,
    /// Every player's economy, for those who only watch.
    pub economies: Vec<Economy>,
    /// Research finished.
    pub done: Vec<String>,
    pub units: Vec<UnitView>,
    pub buildings: Vec<BuildingView>,
    /// Wrecks in sight.
    pub wrecks: Vec<WreckView>,
    /// Radiation, which everybody knows about.
    pub fallout: Vec<FalloutView>,
    /// Objectives and tech buildings. Everybody knows who holds them.
    pub posts: Vec<PostView>,
    /// Victory points by team, in a match for territory.
    pub points: Vec<(u8, f32)>,
    /// How much is left of the ore in the ground, in percent, where some of it is gone.
    /// As last seen; whatever isn't here has all of it, as far as the player knows.
    pub ore: Vec<(Hex, u8)>,
    /// Forest that tracked vehicles have flattened, as far as the player has seen.
    pub felled: Vec<Hex>,
    /// Houses that have been shot down, in the same way.
    pub ruined: Vec<Hex>,
    /// What is left of houses in sight that have been hit, in percent.
    pub battered: Vec<(Hex, u8)>,
    /// Tiles that would be in sight if an enemy weren't jamming there.
    pub jammed: Vec<Hex>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlayerInfo {
    pub name: String,
    pub faction: Faction,
    /// Index into `lobby::COLOURS`.
    pub colour: u8,
    /// Those with the same one are allies.
    pub team: u8,
    pub connected: bool,
    /// Not a person, as far as it says so.
    pub ai: bool,
    /// Has lost.
    pub out: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Won,
    Lost,
    Draw,
    /// For those who only watched: the team that won.
    WonBy(u8),
}

/// What a weapon is, or is to be, fired at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Unit(Id),
    Building(Id),
    Ground(Hex),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnitView {
    pub id: Id,
    pub owner: u8,
    pub def: String,
    /// As it is now: some infantry can take off.
    pub kind: Kind,
    pub hex: Hex,
    /// Exact position on the ground plane.
    pub at: [f32; 2],
    /// Radians; 0 looks along -z and positive turns left.
    pub heading: f32,
    pub health: f32,
    /// All it can have, with what its owner has researched.
    pub whole: f32,
    pub moving: bool,
    /// What it is aiming at right now.
    pub aim: Option<[f32; 2]>,
    /// What the gunner on its roof is aiming at.
    pub gunner: Option<[f32; 2]>,
    /// Below the surface.
    pub under: bool,
    /// An aircraft that has come down to let infantry on or off.
    pub low: bool,
    /// In the sound waves of an enemy's suppressor: infantry crawls, vehicles are slow.
    pub pinned: bool,
    /// Stopped by an EMP.
    pub stunned: bool,
    /// Infantry among trees or in a nest, which takes less damage.
    pub cover: bool,
    /// 0 to 3, by what it has destroyed.
    pub level: u8,
    /// The site a drone is at work on.
    pub building: Option<Id>,
    /// Where it is repairing or healing something.
    pub mending: Option<[f32; 2]>,
    /// Only for the player's own units, and for those who watch.
    pub own: Option<Orders>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Orders {
    pub energy: f32,
    pub ammo: Option<u32>,
    pub path: Vec<Hex>,
    pub attack: Option<Target>,
    pub stance: Stance,
    /// Has lost its nerve: it runs, and takes no orders.
    pub fleeing: bool,
    /// The site a drone is building, or on its way to.
    pub job: Option<Id>,
    /// Drawing energy from a relay post, or rounds from a supply depot.
    pub charging: bool,
    pub loading: bool,
    /// Who is on board.
    pub cargo: Vec<Passenger>,
    /// The ship or aircraft it is on its way to.
    pub boarding: Option<Id>,
    /// Where it is to lay mines.
    pub laying: Vec<Hex>,
    /// Near an enemy's jammer, so it doesn't shoot far.
    pub jammed: bool,
    /// The wreck it takes apart, or is on its way to.
    pub scrap: Option<Id>,
    /// What it has destroyed.
    pub kills: u32,
}

/// What is left of a vehicle, an aircraft or a building. It has the number that
/// this had.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WreckView {
    pub id: Id,
    /// What it was, and whose.
    pub def: String,
    pub owner: u8,
    pub building: bool,
    pub hex: Hex,
    pub at: [f32; 2],
    pub heading: f32,
    /// Steel still in it, and at first.
    pub steel: f32,
    pub whole: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FalloutView {
    pub at: [f32; 2],
    /// In hexes.
    pub wide: f32,
    /// Seconds until it is gone, and how long it lasts altogether.
    pub left: f32,
    pub seconds: f32,
}

/// Infantry on board a ship or an aircraft.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Passenger {
    pub def: String,
    pub health: f32,
    pub ammo: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BuildingView {
    pub id: Id,
    pub owner: u8,
    pub def: String,
    pub at: Hex,
    pub tiles: Vec<Hex>,
    /// Height of the ground it stands on.
    pub ground: f32,
    pub health: f32,
    /// Finished and linked to a hub.
    pub online: bool,
    /// Shut down by its owner. It still passes the link on.
    pub off: bool,
    /// Stopped by an EMP.
    pub stunned: bool,
    /// Top of its relay post, and of the one it is linked through.
    pub lens: [f32; 3],
    pub link: Option<[f32; 3]>,
    /// What its gun is aiming at right now.
    pub aim: Option<[f32; 2]>,
    /// Present while it is going up.
    pub site: Option<SiteView>,
    /// What it is making; only for the player's own, and for those who watch.
    pub work: Option<WorkView>,
    /// Seconds a super weapon has charged; only for the player's own, and for
    /// those who watch.
    pub charge: Option<f32>,
    /// In sight now, not from memory.
    pub seen: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SiteView {
    pub progress: f32,
    pub total: f32,
    pub unaided: bool,
    pub builders: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorkView {
    pub queue: Vec<String>,
    pub progress: f32,
    /// Where new units go.
    pub rally: Option<Hex>,
}

/// Something that happened, for whoever could notice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Notice { kind: Notice, text: String },
    /// `by` is the unit or building that fired; `None` if it can't be seen. It
    /// lands after `flight` seconds.
    Shot { by: Option<Id>, from: [f32; 2], to: [f32; 2], target: Target, damage: f32, round: Round, flight: f32 },
    /// A super weapon has been fired, and hits everything within `wide` hexes in
    /// `delay` seconds. Everybody gets to know.
    Strike { by: Id, owner: u8, from: [f32; 2], to: [f32; 2], round: Round, delay: f32, wide: f32 },
    /// An objective or a tech building has somebody new.
    Captured { id: Id, by: u8 },
    /// A house has come down.
    Collapsed { at: Hex },
    /// Gone, by such a round from there.
    Destroyed { id: Id, tiles: Vec<Hex>, at: [f32; 2], building: bool, round: Round, from: [f32; 2] },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Notice {
    Info,
    /// A building is finished.
    Built,
    /// A unit has left its factory.
    Ready,
    Research,
    /// A unit has become a veteran, or a better one.
    Promoted,
    /// A unit can't carry out its orders.
    Stuck,
    /// The player is being shot at.
    Attack,
    /// The player, or an ally, has captured something.
    Captured,
    /// Something of the player's was destroyed.
    Lost,
    /// Something of an enemy's was destroyed.
    Kill,
    /// An enemy came into sight.
    Spotted,
    /// The match itself: someone joined, left, won or lost.
    Match,
    /// Something the player asked for that can't be, other than an order.
    Refused,
}

/// Which tiles a player sees.
#[derive(Clone, Debug, Default)]
pub struct Sight {
    width: i32,
    seen: Vec<bool>,
    /// The same for what flies, which high ground neither hides nor shows.
    air: Vec<bool>,
}

/// Somebody who looks around.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: Hex,
    /// How many hexes it sees.
    pub far: i32,
    pub flies: bool,
}

impl Sight {
    /// From high ground one sees a hex further down, and from below nothing up there.
    pub fn new(map: &GameMap, eyes: impl Iterator<Item = Eye>) -> Self {
        let none = vec![false; (map.width * map.height) as usize];
        let mut s = Sight { width: map.width, seen: none.clone(), air: none };
        for Eye { at, far, flies } in eyes {
            let up = !flies && map.get(at).is_some_and(|t| t.high);
            let range = far + i32::from(up);
            for r in at.r - range..=at.r + range {
                let dr = r - at.r;
                for q in at.q + (-range).max(-dr - range)..=at.q + range.min(-dr + range) {
                    let h = Hex::new(q, r);
                    let Some(t) = map.get(h) else { continue };
                    let i = s.index(h);
                    let near = h.distance(at) <= far;
                    s.air[i] |= near;
                    // Nobody hides on top of a mountain.
                    let hidden = !flies && t.high && t.terrain.ground_cost().is_some() | matches!(t.terrain, Terrain::House | Terrain::Ruin | Terrain::Landmark) && map.overlooks(h, at);
                    s.seen[i] |= if near { !hidden } else { map.overlooks(at, h) };
                }
            }
        }
        s
    }

    /// Everything, for those who watch.
    pub fn all(map: &GameMap) -> Self {
        let all = vec![true; (map.width * map.height) as usize];
        Sight { width: map.width, seen: all.clone(), air: all }
    }

    /// Take away what is on those tiles, and return which of them were seen.
    pub fn hide(&mut self, tiles: impl Iterator<Item = Hex>) -> Vec<Hex> {
        let mut out = vec![];
        for h in tiles.filter(|h| self.sees(*h) || self.shows(*h, true)).collect::<Vec<_>>() {
            let i = self.index(h);
            if std::mem::take(&mut self.seen[i]) | std::mem::take(&mut self.air[i]) {
                out.push(h);
            }
        }
        out
    }

    fn index(&self, h: Hex) -> usize {
        let (c, r) = h.to_offset();
        (r * self.width + c) as usize
    }

    pub fn sees(&self, h: Hex) -> bool {
        self.shows(h, false)
    }

    /// Would something there be seen, that flies or doesn't?
    pub fn shows(&self, h: Hex, flies: bool) -> bool {
        let (c, r) = h.to_offset();
        c >= 0 && c < self.width && r >= 0 && if flies { &self.air } else { &self.seen }.get((r * self.width + c) as usize).copied().unwrap_or(false)
    }

    /// Row by row.
    pub fn tiles(&self) -> &[bool] {
        &self.seen
    }
}

/// A building still going up sees no further than its own surroundings.
pub fn building_sight(tech: &TechTree, def: &str, finished: bool) -> i32 {
    if finished { tech.building(def).map_or(0, |d| d.sight) } else { 2 }
}

impl View {
    pub fn mine(&self, owner: u8) -> bool {
        owner == self.you
    }

    /// Is it the player's own, or of somebody on the same team?
    pub fn ours(&self, owner: u8) -> bool {
        self.mine(owner) || self.allied(owner, self.you)
    }

    pub fn allied(&self, a: u8, b: u8) -> bool {
        let team = |w: u8| self.players.get(w as usize).map(|p| p.team);
        team(a).is_some() && team(a) == team(b)
    }

    /// The names of everybody on a team.
    pub fn names(&self, team: u8) -> String {
        self.players.iter().filter(|p| p.team == team).map(|p| p.name.as_str()).collect::<Vec<_>>().join(crate::texts::text("words.and"))
    }

    /// The one of this kind that a player holds.
    pub fn holding(&self, who: u8, what: Landmark) -> Option<&PostView> {
        self.posts.iter().find(|p| p.what == what && p.owner == Some(who))
    }

    pub fn territory(&self) -> bool {
        !self.points.is_empty()
    }

    /// Are there any teams of more than one?
    pub fn teams(&self) -> bool {
        self.players.iter().enumerate().any(|(i, p)| self.players[..i].iter().any(|o| o.team == p.team))
    }

    pub fn sight(&self, map: &GameMap, tech: &TechTree) -> Sight {
        if self.revealed {
            return Sight::all(map);
        }
        // Allies show what they see, until they are out.
        let sees = |o: u8| self.mine(o) || self.ours(o) && self.players.get(o as usize).is_some_and(|p| !p.out);
        let units = self.units.iter().filter(|u| sees(u.owner)).map(|u| (u.hex, tech.unit(&u.def).map_or(0, |d| d.sight), u.kind == Kind::Flying));
        let buildings = self.buildings.iter().filter(|b| sees(b.owner)).map(|b| (b.at, building_sight(tech, &b.def, b.site.is_none()), false));
        let mut sight = if self.surveyed { Sight::all(map) } else { Sight::new(map, units.chain(buildings).map(|(at, far, flies)| Eye { at, far: self.weather.sight(&tech.storm, far), flies })) };
        sight.hide(self.jammed.iter().copied());
        sight
    }

    pub fn occupied(&self) -> HashMap<Hex, Id> {
        self.buildings.iter().flat_map(|b| b.tiles.iter().map(|h| (*h, b.id))).collect()
    }

    /// For checking where the player can build. `occupied` comes from the
    /// method of that name.
    pub fn scene<'a>(&'a self, map: &'a GameMap, tech: &'a TechTree, occupied: &'a HashMap<Hex, Id>) -> Scene<'a> {
        Scene {
            map,
            tech,
            stock: self.economy.stock,
            owned: &self.economy.owned,
            drones: self.units.iter().filter(|u| u.owner == self.you && tech.unit(&u.def).is_some_and(|d| d.builds)).count(),
            hatching: self.buildings.iter().filter(|b| b.owner == self.you).filter_map(|b| b.work.as_ref()).flat_map(|w| &w.queue).filter(|q| tech.unit(q).is_some_and(|d| d.builds)).count(),
            hubs: self.buildings.iter().filter(|b| b.owner == self.you && b.site.is_none() && tech.building(&b.def).is_some_and(|d| d.hub)).count(),
            backlog: self.buildings.iter().filter(|b| b.owner == self.you && b.site.is_some_and(|s| !s.unaided) && tech.building(&b.def).is_some_and(|d| !d.wall)).count(),
            occupied,
            gates: self.buildings.iter().filter(|b| b.owner == self.you && tech.building(&b.def).is_some_and(|d| d.wall)).map(|b| b.at).collect(),
            standing: self.units.iter().filter(|u| u.kind != Kind::Flying && u.kind != Kind::Mine).map(|u| u.hex).collect(),
            posts: self
                .buildings
                .iter()
                .filter(|b| b.owner == self.you && b.online)
                .filter_map(|b| {
                    let d = tech.building(&b.def).filter(|d| d.linked)?;
                    Some(Node { at: b.at, footprint: d.footprint, lens: Vec3::from(b.lens), hub: d.hub })
                })
                .collect(),
            movers: self
                .units
                .iter()
                .filter(|u| u.owner == self.you && u.kind != Kind::Flying)
                .map(|u| (u.hex, u.kind))
                .collect(),
            makers: self.buildings.iter().filter(|b| b.owner == self.you).filter_map(|b| Some((b.at, tech.building(&b.def)?))).collect(),
        }
    }
}

impl BuildingView {
    /// Which way it is turned.
    pub fn facing(&self, map: &GameMap, tech: &TechTree) -> glam::Quat {
        tech.building(&self.def).map_or(glam::Quat::IDENTITY, |d| facing(map, d, self.at))
    }

    /// The middle of its nearest tile to `from`.
    pub fn nearest(&self, from: Vec2) -> Vec2 {
        nearest_tile(&self.tiles, from)
    }
}

pub fn nearest_tile(tiles: &[Hex], from: Vec2) -> Vec2 {
    tiles.iter().map(|h| h.to_plane()).min_by(|a, b| a.distance(from).total_cmp(&b.distance(from))).unwrap_or(from)
}
