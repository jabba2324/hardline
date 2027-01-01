//! A war that never ends, to look at behind the menu. It is a match like any
//! other, with both sides led from here: reinforcements arrive from outside the
//! picture for free, and what was destroyed is put up again. Nobody wins.

use hardline_sim::Id;
use hardline_sim::faction::Faction;
use hardline_sim::hex::Hex;
use hardline_sim::lobby::parse_colour;
use hardline_sim::map::GameMap;
use hardline_sim::proto::Command;
use hardline_sim::rules::Match;
use hardline_sim::tech::TechTree;
use hardline_sim::units::{Kind, Stance};
use hardline_sim::view::Target;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};

/// Who comes, and how often compared to the others.
type Cast = &'static [(&'static str, u32)];

const GROUND: [Cast; 2] = [
    &[("marine", 9), ("rocketeer", 5), ("sergeant", 2), ("cruise", 1), ("mech", 2), ("atv", 4), ("tank", 6), ("plasma_tank", 3), ("missile_platform", 1)],
    &[("conscript", 9), ("grenadier", 5), ("flak", 2), ("flamer", 2), ("cyborg", 2), ("fanatic", 1), ("gatling_tank", 4), ("heavy_tank", 6), ("flame_tank", 3), ("buggy", 3), ("biker", 1), ("artillery_tank", 1), ("tank_hunter", 2)],
];
const AIR: [Cast; 2] = [
    &[("helix", 4), ("rocket_drone", 4), ("plasma_drone", 3), ("bomber", 2)],
    &[("gatling_drone", 5), ("suicide_drone", 3), ("zeppelin", 2)],
];

/// What stands where: hexes ahead of the middle towards the own side, and hexes
/// to the side.
type Plan = &'static [(&'static str, i32, i32)];

const PLANS: [Plan; 2] = [
    &[("hq", 11, 0), ("autocannon_turret", 5, -3), ("plasma", 6, 1), ("launcher", 7, 4), ("nest", 4, -1), ("barracks", 7, -6), ("windmill", 8, 3), ("factory", 11, -6)],
    &[("hq", 11, 0), ("gatling", 5, -3), ("flame", 4, 1), ("artillery", 8, 4), ("gatling", 6, 3), ("flakgun", 7, -1), ("barracks", 7, -6), ("tesla", 8, 2), ("factory", 11, -6)],
];

/// Soldiers and vehicles on each side, and aircraft.
const CROWD: usize = 14;
const WINGS: usize = 2;
/// Hexes from the middle to where reinforcements arrive: out of the picture.
const DEPTH: i32 = 10;
/// Seconds between two super weapons, at least and at most.
const DOOM: std::ops::Range<f32> = 50.0..95.0;
/// Seconds between looks at how it is going.
const THINK: f32 = 1.0;
/// Seconds until something destroyed is put up again.
const REBUILD: f32 = 14.0;

struct Work {
    owner: u8,
    def: &'static str,
    at: Hex,
    id: Option<Id>,
    /// Since when it has been gone.
    gone: f32,
}

pub struct War {
    /// Where they fight.
    pub middle: Hex,
    think: f32,
    works: Vec<Work>,
    luck: SmallRng,
    /// When the next super weapon strikes.
    doom: f32,
}

/// The side of the picture a player comes from.
fn side(who: u8) -> i32 {
    if who == 0 { -1 } else { 1 }
}

/// So many hexes to the right in the picture, and so many down.
fn beside(at: Hex, right: i32, down: i32) -> Hex {
    // Down is every second row straight below.
    at + Hex::new(right - down.div_euclid(2), down)
}

impl War {
    pub fn begin(map: GameMap, base: TechTree) -> (Match, War) {
        let mut luck = SmallRng::from_os_rng();
        let dry = |h: Hex| map.get(h).is_some_and(|t| t.terrain.buildable());
        let open = |h: &Hex| (0..=DEPTH / 2).map(|d| beside(*h, d * 2, 0)).chain((1..=DEPTH / 2).map(|d| beside(*h, -d * 2, 0))).flat_map(|h| h.spiral(3)).filter(|h| dry(*h)).count();
        let inside = |h: &Hex| [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().all(|(x, y)| map.contains(beside(*h, x * (DEPTH + 2), y * DEPTH)));
        // One of the best places, not always the same.
        let mut places: Vec<(usize, Hex)> = map.iter().map(|t| t.0).filter(inside).map(|h| (open(&h), h)).collect();
        places.sort_by_key(|p| std::cmp::Reverse(p.0));
        let middle = if places.is_empty() { map.starts[0] } else { places[luck.random_range(0..places.len().min(12))].1 };

        let ends = [map.starts[0], map.starts[map.starts.len() - 1]];
        let sides = [Faction::NeoAlliance, Faction::StarFederation];
        let mut base = base;
        base.wrecks.lasts = 25.0;
        let mut m = Match::new(map, base, sides.iter().zip(ends).map(|(f, at)| (f.name().to_string(), *f, at)).collect());
        m.watched = true;
        for (p, colour) in m.players.iter_mut().zip(["blue", "orange"]) {
            p.colour = parse_colour(colour).unwrap_or(p.colour);
        }
        m.day = [0.3, 0.42, 0.55, 0.7, 0.76][luck.random_range(0..5)];
        let mut war = War { middle, think: 0.0, works: vec![], doom: luck.random_range(DOOM) * 0.6, luck };
        for who in 0..2 {
            for (def, ahead, down) in PLANS[who as usize] {
                war.works.push(Work { owner: who, def, at: beside(middle, side(who) * ahead, *down), id: None, gone: f32::MIN });
            }
        }
        war.put_up(&mut m, true);
        // The hubs keep the match going. Without one the MCV does.
        for who in 0..2 {
            if war.works.iter().any(|w| w.owner == who && w.def == "hq" && w.id.is_some()) {
                m.units.retain(|_, u| u.owner != who || u.def != "mcv");
            }
        }
        for _ in 0..CROWD / 2 {
            for who in 0..2 {
                war.reinforce(&mut m, who, false, 5);
            }
        }
        (m, war)
    }

    /// Lead both sides for the next `dt` seconds.
    pub fn direct(&mut self, m: &mut Match, dt: f32) {
        self.think -= dt;
        if self.think > 0.0 {
            return;
        }
        self.think = THINK;
        // Nobody runs out of anything.
        for p in &mut m.players {
            let stock = &mut p.economy.stock;
            (stock.steel, stock.water, stock.energy) = (5000.0, 5000.0, p.economy.room.energy);
        }
        for u in m.units.values_mut() {
            if let Some(def) = m.players[u.owner as usize].tech.unit(&u.def) {
                (u.vitals.ammo, u.vitals.energy) = (def.ammo, def.energy);
            }
        }
        for b in m.buildings.values_mut().filter(|b| b.def == "hq") {
            b.health = m.players[b.owner as usize].tech.building("hq").map_or(b.health, |d| d.health);
        }
        // Whoever strayed too far makes room for others.
        let middle = self.middle;
        m.units.retain(|_, u| u.def == "mcv" || u.kind == Kind::Flying || u.hex.distance(middle) < DEPTH + 6);
        self.put_up(m, false);
        for who in 0..2 {
            let count = |air: bool| m.units.values().filter(|u| u.owner == who && u.def != "mcv" && (u.kind == Kind::Flying) == air).count();
            // Whoever is pushed back gets more.
            let ahead = |u: &&hardline_sim::rules::Unit| (u.at.x - middle.to_plane().x) * side(who) as f32 > 3.0;
            let pushed = m.units.values().filter(|u| u.owner != who && u.kind != Kind::Flying).filter(ahead).count();
            let (men, wings) = (count(false), count(true));
            if men < CROWD + pushed.min(8) {
                self.reinforce(m, who, false, DEPTH);
            }
            if wings < WINGS && self.luck.random_ratio(1, 5) {
                self.reinforce(m, who, true, DEPTH + 3);
            }
            self.send(m, who);
        }
        if m.time > self.doom {
            self.doom = m.time + self.luck.random_range(DOOM);
            // A little into the other half. It is out of nowhere, beyond the picture.
            let who = self.luck.random_range(0..2u8);
            let to = beside(middle, -side(who) * self.luck.random_range(1..=5), self.luck.random_range(-4..=4));
            let from = beside(middle, side(who) * DEPTH * 2, self.luck.random_range(-6..=6)).to_plane();
            m.strike_for_show(who, ["uplink", "silo"][who as usize], from, to);
        }
    }

    /// Those with nothing to do go to the front, and some at a target further away.
    fn send(&mut self, m: &mut Match, who: u8) {
        let idle: Vec<(Id, Kind, bool)> =
            m.units.values().filter(|u| u.owner == who && u.def != "mcv" && u.path.is_empty() && u.goal.is_none()).map(|u| (u.id, u.kind, u.hex.distance(self.middle) > 4)).collect();
        for (id, kind, far) in idle {
            let foes: Vec<Target> = m.buildings.values().filter(|b| b.owner != who && b.def != "hq").map(|b| Target::Building(b.id))
                .chain(m.units.values().filter(|u| u.owner != who && u.def != "mcv").map(|u| Target::Unit(u.id))).collect();
            let units = vec![id];
            if kind == Kind::Flying && !foes.is_empty() {
                if self.luck.random_ratio(1, 3) {
                    let target = foes[self.luck.random_range(0..foes.len())];
                    let _ = m.order(who, &Command::Attack { units, target });
                }
            } else if far || self.luck.random_ratio(1, 6) {
                // A little into the other half, so that the lines meet.
                let to = beside(self.middle, side(who) * self.luck.random_range(-2..=2), self.luck.random_range(-5..=5));
                let _ = m.order(who, &Command::Move { units, to });
            }
        }
    }

    fn reinforce(&mut self, m: &mut Match, who: u8, air: bool, ahead: i32) {
        let cast = if air { AIR } else { GROUND }[who as usize];
        let mut n = self.luck.random_range(0..cast.iter().map(|c| c.1).sum::<u32>());
        let def = cast.iter().find(|c| if n < c.1 { true } else { n -= c.1; false }).unwrap().0;
        let Some(kind) = m.players[who as usize].tech.unit(def).map(|d| d.kind) else { return };
        let near = beside(self.middle, side(who) * ahead, self.luck.random_range(-4..=4));
        let free = |h: &Hex| kind == Kind::Flying && m.map.contains(*h) || m.map.get(*h).is_some_and(|t| kind.cost(t.terrain).is_some()) && !m.occupied.contains_key(h);
        let Some(at) = near.spiral(4).into_iter().find(free) else { return };
        let id = m.spawn_unit(who, def, at);
        let _ = m.order(who, &Command::Stance { units: vec![id], stance: Stance::Attack });
        if def == "jet" {
            let _ = m.order(who, &Command::Fly { units: vec![id], on: true });
        }
    }

    /// Put up what is missing: at once to begin with, and later bit by bit.
    fn put_up(&mut self, m: &mut Match, now: bool) {
        for w in &mut self.works {
            if w.id.is_some_and(|id| m.buildings.contains_key(&id)) {
                continue;
            }
            if w.id.take().is_some() {
                w.gone = m.time;
            }
            if m.time - w.gone < REBUILD {
                continue;
            }
            // Not on top of anybody.
            let stood = |h: &Hex| !now && m.units.values().any(|u| u.kind != Kind::Flying && u.hex.distance(*h) < 2);
            // The hub must stand somewhere, as the match would end without it.
            let spots: Vec<Hex> = w.at.spiral(if w.def == "hq" { 16 } else if now { 4 } else { 1 }).into_iter().filter(|h| !stood(h)).collect();
            let Some((id, at)) = spots.into_iter().find_map(|h| Some((m.put_up(w.owner, w.def, h)?, h))) else { continue };
            (w.id, w.at) = (Some(id), at);
            if now {
                let health = m.players[w.owner as usize].tech.building(w.def).map(|d| d.health);
                let b = m.buildings.get_mut(&id).unwrap();
                b.health = health.unwrap_or(b.health);
                if let Some(s) = &mut b.site {
                    s.progress = s.total;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Seat, Session};
    use hardline_sim::map::Biome;
    use hardline_sim::tech::EMBEDDED;
    use hardline_sim::view::Event;

    #[test]
    fn each_side_has_only_its_own() {
        let base = TechTree::embedded();
        for (who, side) in [Faction::NeoAlliance, Faction::StarFederation].into_iter().enumerate() {
            let tech = base.clone().side(side);
            for (id, _) in GROUND[who].iter().chain(AIR[who]) {
                assert!(tech.unit(id).is_some_and(|d| d.side.is_none_or(|s| s == side)), "{} has no {id}", side.name());
            }
            for (id, ..) in PLANS[who] {
                assert!(tech.building(id).is_some_and(|d| d.side.is_none_or(|s| s == side)), "{} has no {id}", side.name());
            }
        }
    }

    #[test]
    fn the_war_behind_the_menu_never_ends() {
        std::thread::scope(|s| {
            for (i, biome) in Biome::ALL.into_iter().enumerate() {
                s.spawn(move || {
                    let mut show = Session::open(Seat::Show { seed: Some(format!("show {i}")), biome: Some(biome), tech: EMBEDDED.into() }, "", 20.0, crate::Form::Compact).unwrap();
                    assert!(show.is_show() && show.watching() && show.lobby.is_none());
                    let mut fallen = [0, 0];
                    for part in 0..40 {
                        let (mut shots, before) = (0, show.view.units.clone());
                        for _ in 0..200 {
                            show.update(0.05);
                            shots += show.events().iter().filter(|e| matches!(e, Event::Shot { .. })).count();
                        }
                        assert!(show.view.outcome.is_none(), "{}: over after {} s, left {:?} {:?}", biome.name(), part * 10, show.view.buildings.iter().filter(|b| b.def == "hq").map(|b| (b.owner, b.at, b.health)).collect::<Vec<_>>(), show.view.units.iter().filter(|u| u.def == "mcv").map(|u| (u.owner, u.hex)).collect::<Vec<_>>());
                        assert!(part == 0 || shots > 20, "{}: only {shots} shots in ten seconds, at {}", biome.name(), part * 10);
                        assert!(show.view.units.len() < 65, "{} units", show.view.units.len());
                        for u in before {
                            fallen[u.owner as usize] += show.view.units.iter().all(|n| n.id != u.id) as i32;
                        }
                    }
                    println!("{}: {fallen:?} fell, {} buildings", biome.name(), show.view.buildings.len());
                    assert!(fallen.iter().all(|n| *n > 20), "{}: {fallen:?} fell in 400 seconds", biome.name());
                });
            }
        });
    }
}
