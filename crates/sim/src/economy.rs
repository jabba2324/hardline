//! The four-resource economy: water, energy, iron ore and steel.
//! Pure simulation, so it can be tested on its own.

use crate::tech::BuildingDef;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Stock {
    pub water: f32,
    pub energy: f32,
    pub ore: f32,
    pub steel: f32,
}

impl Stock {
    pub const NAMES: [&str; 4] = ["energy", "water", "ore", "steel"];
    const ENERGY: usize = 0;
    const WATER: usize = 1;
    pub const STEEL: usize = 3;

    pub fn array(self) -> [f32; 4] {
        [self.energy, self.water, self.ore, self.steel]
    }

    fn from_array([energy, water, ore, steel]: [f32; 4]) -> Self {
        Self { water, energy, ore, steel }
    }

    fn zip(self, o: Stock, f: impl Fn(f32, f32) -> f32) -> Stock {
        let (a, b) = (self.array(), o.array());
        Self::from_array(std::array::from_fn(|i| f(a[i], b[i])))
    }

    pub fn plus(self, o: Stock) -> Stock {
        self.zip(o, |a, b| a + b)
    }

    pub fn minus(self, o: Stock) -> Stock {
        self.zip(o, |a, b| a - b)
    }

    pub fn times(self, k: f32) -> Stock {
        self.zip(self, |a, _| a * k)
    }

    pub fn covers(self, cost: Stock) -> bool {
        self.array().iter().zip(cost.array()).all(|(have, need)| *have >= need)
    }

    /// "200 steel, 100 water" for the non-zero parts.
    pub fn describe(self) -> String {
        let a = self.array();
        // Steel first: it is what most things cost.
        [3, 1, 0, 2]
            .into_iter()
            .filter(|i| a[*i] > 0.0)
            .map(|i| format!("{} {}", (a[i] * 10.0).round() / 10.0, Self::NAMES[i]))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// What is missing to afford `cost`.
    pub fn shortfall(self, cost: Stock) -> Stock {
        cost.zip(self, |need, have| (need - have).max(0.0).ceil())
    }
}

#[cfg_attr(feature = "bevy", derive(bevy_ecs::prelude::Resource))]
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Economy {
    pub stock: Stock,
    /// The most that the Command Hubs have room for.
    pub room: Stock,
    /// Net change per second over the last tick.
    pub net: Stock,
    /// Finished buildings with a relay link, by id.
    pub owned: BTreeMap<String, u32>,
    /// 0..1: how much of the energy demand is being met.
    pub power: f32,
    /// The same for water.
    pub flow: f32,
}

/// Energy and water that buildings leave alone when there isn't enough, so that
/// there is always some for ordering whatever ends the shortage.
pub const RESERVE: f32 = 30.0;
/// Part of what is made during a shortage that goes into the reserve.
const SAVED: f32 = 0.25;

/// One finished building's rates.
pub struct Plant<'a> {
    pub def: &'a BuildingDef,
    /// Ore tiles under or next to it.
    pub ore_tiles: u32,
}

impl Plant<'_> {
    /// `power` is the factor on what buildings that profit from storms make.
    pub fn output(&self, power: f32) -> Stock {
        let mut m = self.def.makes;
        m.ore += self.def.per_ore * self.ore_tiles as f32;
        if self.def.stormy { m.times(power) } else { m }
    }

    /// Doesn't go on working when there is no room for what it makes. What costs
    /// nothing to run does, and so do hubs, which make a little of everything.
    fn stops(&self) -> bool {
        !self.def.hub && self.def.uses != Stock::default()
    }
}

impl Economy {
    /// There is no room for more of it, by its index in `Stock::NAMES`.
    pub fn full(&self, r: usize) -> bool {
        let (have, room) = (self.stock.array()[r], self.room.array()[r]);
        room > 0.0 && have > room - 0.5
    }

    /// Energy beyond the reserve, for charging units.
    pub fn spare_energy(&self) -> f32 {
        (self.stock.energy - RESERVE).max(0.0)
    }

    /// Advance by `dt` seconds. Resources are settled in the order energy,
    /// water, ore, steel; each is made first and then shared out evenly. A
    /// building short of one works that much slower from there on, so it draws
    /// its energy and water even while it waits for ore. The last of the energy
    /// and water is kept for orders; see [`RESERVE`]. Whatever has nowhere to put
    /// what it makes only works as fast as there is room, so that it wastes nothing.
    /// Returns how fast each of them worked, from 0 to 1.
    pub fn tick(&mut self, plants: &[Plant], power: f32, dt: f32) -> Vec<f32> {
        if dt <= 0.0 {
            return vec![0.0; plants.len()];
        }
        if plants.is_empty() {
            // Still aboard the MCV.
            self.net = Stock::default();
            self.power = 1.0;
            self.flow = 1.0;
            return vec![];
        }
        let held = plants.iter().fold(Stock::default(), |all, p| all.plus(p.def.storage));
        // With a hub gone, what no longer fits is lost. A refund may go over.
        let was = self.room.array();
        let kept = std::array::from_fn(|i| if held.array()[i] < was[i] - 0.5 { self.stock.array()[i].min(held.array()[i]) } else { self.stock.array()[i] });
        (self.stock, self.room) = (Stock::from_array(kept), held);
        let before = self.stock;
        let (mut have, room) = (before.array(), held.array());
        let mut rates = vec![1.0f32; plants.len()];
        // From steel back to water, as what makes one uses up those before it.
        for r in (1..have.len()).rev() {
            let (mut free, mut made) = (room[r] - have[r], 0.0);
            for (p, rate) in plants.iter().zip(&rates) {
                free += p.def.uses.array()[r] * rate * dt;
                let makes = p.output(power).array()[r] * rate * dt;
                if p.stops() {
                    made += makes;
                } else {
                    free -= makes;
                }
            }
            if made > free.max(0.0) {
                let part = free.max(0.0) / made;
                for (_, rate) in plants.iter().zip(&mut rates).filter(|(p, _)| p.stops() && p.output(power).array()[r] > 0.0) {
                    *rate *= part;
                }
            }
        }
        for r in 0..have.len() {
            let (mut made, mut wanted) = (0.0, 0.0);
            for (p, rate) in plants.iter().zip(&rates) {
                made += p.output(power).array()[r] * rate;
                wanted += p.def.uses.array()[r] * rate;
            }
            let kept = if r == Stock::ENERGY || r == Stock::WATER { have[r].max((have[r] + made * SAVED * dt).min(RESERVE)).min(RESERVE) } else { 0.0 };
            have[r] += made * dt;
            let share = if wanted > 0.0 { ((have[r] - kept) / (wanted * dt)).clamp(0.0, 1.0) } else { 1.0 };
            have[r] = (have[r] - wanted * share * dt).max(0.0);
            for (p, rate) in plants.iter().zip(&mut rates) {
                if p.def.uses.array()[r] > 0.0 {
                    *rate *= share;
                }
            }
            if r == Stock::ENERGY {
                self.power = share;
            } else if r == Stock::WATER {
                self.flow = share;
            }
        }
        for r in 0..have.len() {
            have[r] = have[r].min(room[r].max(before.array()[r]));
        }
        self.stock = Stock::from_array(have);
        self.net = self.stock.minus(before).times(1.0 / dt);
        rates
    }
}

/// The time of day when the sun sets.
pub const SUNSET: f32 = 0.6;

/// Sun height for a time of day in 0..1: rises at 0, noon at 0.3, sets at 0.6.
/// The night is the shorter part.
pub fn sun_height(day: f32) -> f32 {
    let d = day.rem_euclid(1.0);
    if d < SUNSET { (d / SUNSET * std::f32::consts::PI).sin() } else { -((d - SUNSET) / (1.0 - SUNSET) * std::f32::consts::PI).sin() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::TechTree;

    fn run(ids: &[&str], stock: Stock, power: f32, seconds: f32) -> Economy {
        let tech = TechTree::embedded();
        let plants: Vec<Plant> = ids.iter().map(|id| Plant { def: tech.building(id).unwrap(), ore_tiles: 4 }).collect();
        let mut e = Economy { stock, ..Default::default() };
        for _ in 0..(seconds * 20.0) as i32 {
            e.tick(&plants, power, 0.05);
        }
        e
    }

    #[test]
    fn full_chain_turns_ore_and_water_into_steel() {
        let base = ["hq", "windmill", "windmill", "pump", "mine", "steelworks"];
        let e = run(&base, Stock { energy: 100.0, ..Default::default() }, 1.0, 60.0);
        assert!(e.stock.steel > 60.0, "{e:?}");
        assert!(e.power > 0.99);
        assert!(e.stock.water > 0.0);
    }

    #[test]
    fn steelworks_needs_both_inputs() {
        let salvage = 0.5 * 60.0;
        let no_mine = run(&["hq", "windmill", "windmill", "pump", "steelworks"], Stock::default(), 1.0, 60.0);
        assert!((no_mine.stock.steel - salvage).abs() < 1.0, "{no_mine:?}");
        // The hub condenses a little water, so it only crawls without a pump.
        let no_pump = run(&["hq", "windmill", "windmill", "mine", "steelworks"], Stock::default(), 1.0, 60.0);
        let full = TechTree::embedded().building("steelworks").unwrap().makes.steel * 60.0;
        assert!(no_pump.stock.steel - salvage < full * 0.15, "{no_pump:?}");
    }

    /// What docs/PLAYING.md tells players to build.
    #[test]
    fn every_steel_line_adds_nearly_as_much_as_the_first() {
        let line = ["mine", "steelworks", "pump", "windmill", "windmill"];
        let made = |lines: usize| {
            let base: Vec<&str> = ["hq"].into_iter().chain(line.repeat(lines)).collect();
            let start = Stock { energy: 100.0, water: 50.0, ..Default::default() };
            let mut tech = TechTree::embedded();
            tech.buildings.iter_mut().find(|b| b.hub).unwrap().storage.steel = 1e6;
            let plants: Vec<Plant> = base.iter().map(|id| Plant { def: tech.building(id).unwrap(), ore_tiles: 4 }).collect();
            let mut e = Economy { stock: start, ..Default::default() };
            for _ in 0..4800 {
                e.tick(&plants, 1.0, tech.day_length / 4800.0);
            }
            e.stock.steel - 0.5 * tech.day_length
        };
        let (one, three) = (made(1), made(3));
        assert!(one > 6.0 * TechTree::embedded().day_length * 0.85, "{one}");
        assert!(three > one * 2.7, "{three} from three, {one} from one");
    }

    /// Whatever the time of day: that is only for show.
    #[test]
    fn power_is_steady_and_storms_raise_it() {
        let tech = TechTree::embedded();
        for id in ["windmill", "tesla"] {
            let made = |power: f32| run(&["hq", id], Stock::default(), power, 5.0).stock.energy;
            let hub = tech.building("hq").unwrap().makes.energy * 5.0;
            assert!((made(1.0) - hub - tech.building(id).unwrap().makes.energy * 5.0).abs() < 0.1);
            assert!(((made(tech.storm.energy) - hub) / (made(1.0) - hub) - tech.storm.energy).abs() < 0.01, "only the {id} makes more");
        }
    }

    #[test]
    fn energy_is_capped_by_storage() {
        let e = run(&["hq", "windmill"], Stock::default(), 1.0, 120.0);
        let hub = TechTree::embedded().building("hq").unwrap().storage;
        assert_eq!(e.room, hub);
        assert_eq!(e.stock.energy, hub.energy);
    }

    #[test]
    fn full_stores_stop_what_fills_them() {
        let room = TechTree::embedded().building("hq").unwrap().storage;
        let base = ["hq", "windmill", "windmill", "pump", "mine", "steelworks"];
        // Steel is full, and then ore, so that in the end nobody needs any water.
        let e = run(&base, room, 1.0, 60.0);
        assert_eq!(e.stock, room);
        assert!(e.net.array().iter().all(|n| n.abs() < 0.01) && e.power == 1.0, "{e:?}");
        // With room for steel the works go on, although everything else is full.
        let e = run(&base, Stock { steel: 0.0, ..room }, 1.0, 30.0);
        assert!(e.stock.steel > 6.0 * 30.0 * 0.95, "{e:?}");
        assert!((0..3).all(|r| e.full(r)) || e.stock.ore < room.ore, "{e:?}");
        assert!(e.net.water > -0.01 && e.stock.water > room.water - 1.0, "the pump keeps up: {e:?}");
    }

    #[test]
    fn a_refund_may_go_over_but_a_lost_hub_takes_its_share() {
        let tech = TechTree::embedded();
        let hub = || Plant { def: tech.building("hq").unwrap(), ore_tiles: 0 };
        let one = hub().def.storage;
        let mut e = Economy { stock: one, ..Default::default() };
        e.tick(&[hub(), hub()], 1.0, 0.05);
        assert_eq!(e.room, one.times(2.0));
        e.stock.steel = one.steel * 2.0 + 300.0;
        e.tick(&[hub(), hub()], 1.0, 0.05);
        assert_eq!(e.stock.steel, one.steel * 2.0 + 300.0);
        e.tick(&[hub()], 1.0, 0.05);
        assert_eq!(e.stock.steel, one.steel);
    }

    #[test]
    fn supplies_keep_until_the_first_hub() {
        let start = TechTree::embedded().start;
        assert_eq!(run(&[], start, 1.0, 30.0).stock, start);
    }

    #[test]
    fn buildings_cost_everything_but_energy_from_what_makes_it() {
        let tech = TechTree::embedded();
        for b in &tech.buildings {
            // What makes or passes on energy runs by itself, and without
            // a link there is nothing to draw it through.
            let free = b.makes.energy > 0.0 || b.hub || b.relay || !b.linked;
            assert_eq!(b.uses.energy > 0.0, !free, "{}'s use of energy", b.id);
            if b.placeable {
                for (what, cost, makes) in [
                    ("steel", b.cost.steel, 0.0),
                    ("water", b.cost.water, 0.0),
                    ("energy", b.cost.energy, b.makes.energy),
                    ("ore", b.cost.ore, 1.0),
                ] {
                    assert_eq!(cost > 0.0, makes == 0.0, "{} and {what}", b.id);
                }
                // Without any steelworks or pumps left, a hub alone has to be able to pay
                // for the first again.
                let hub = tech.building("hq").unwrap().makes;
                assert!(hub.steel > 0.0 && hub.water > 0.0);
                // Otherwise it could never be paid for.
                assert!(tech.building("hq").unwrap().storage.covers(b.cost), "one hub has no room for what {} costs", b.id);
            }
        }
        for id in ["mine", "steelworks"] {
            assert!(tech.building(id).unwrap().uses.water > 0.0, "{id} should draw water");
        }
    }

    #[test]
    fn mines_stop_without_water_and_idle_steelworks_still_draw() {
        let dry = run(&["hq", "windmill", "mine", "mine", "mine", "mine"], Stock::default(), 1.0, 60.0);
        let wet = run(&["hq", "windmill", "mine", "mine", "mine", "mine", "pump"], Stock::default(), 1.0, 60.0);
        assert!(dry.stock.ore < wet.stock.ore * 0.5, "{dry:?} {wet:?}");
        let idle = run(&["hq", "steelworks"], Stock { energy: 100.0, water: 100.0, ..Default::default() }, 0.0, 10.0);
        assert!(idle.stock.water < 80.0 && idle.stock.energy < 70.0, "{idle:?}");
    }

    /// After a blackout new windmills start everything up again.
    #[test]
    fn power_restarts_a_dead_base() {
        let mut base = run(&["hq", "pump", "mine", "mine"], Stock::default(), 1.0, 60.0);
        assert!(base.power < 0.99);
        let tech = TechTree::embedded();
        let plants: Vec<Plant> = ["hq", "windmill", "windmill", "pump", "mine", "mine"]
            .iter()
            .map(|id| Plant { def: tech.building(id).unwrap(), ore_tiles: 1 })
            .collect();
        base.tick(&plants, 1.0, 0.1);
        assert_eq!(base.power, 1.0);
    }

    /// The opening supplies plus the hub's trickle are always enough to get a
    /// steel industry going.
    #[test]
    fn opening_is_affordable() {
        let tech = TechTree::embedded();
        let mut e = Economy { stock: tech.start, ..Default::default() };
        let mut built = vec!["hq"];
        let mut clock = 0.0f32;
        e.stock = e.stock.minus(tech.unit("drone").unwrap().cost);
        for id in ["windmill", "windmill", "pump", "mine", "steelworks"] {
            let def = tech.building(id).unwrap();
            let started = clock;
            while !e.stock.covers(def.cost) {
                let plants: Vec<Plant> =
                    built.iter().map(|b| Plant { def: tech.building(b).unwrap(), ore_tiles: 2 }).collect();
                e.tick(&plants, 1.0, 0.25);
                clock += 0.25;
                assert!(clock - started < 150.0, "stuck saving for {id}: {:?}", e.stock);
            }
            e.stock = e.stock.minus(def.cost);
            built.push(id);
        }
    }

    /// Found by a playtest: with everything drawing what the hub made, a base
    /// without power could never order anything again.
    #[test]
    fn a_blackout_leaves_enough_to_order_power() {
        let tech = TechTree::embedded();
        let base = ["hq", "pump", "pump", "mine", "steelworks"];
        let e = run(&base, Stock::default(), 0.0, 60.0);
        assert!(e.power < 0.5, "{e:?}");
        let (drone, mill) = (tech.unit("drone").unwrap().cost.energy, tech.building("windmill").unwrap().cost.energy);
        assert!(e.stock.energy >= drone.max(mill), "{e:?}");
        assert!(e.stock.energy <= RESERVE + 0.01, "the rest goes to the buildings: {e:?}");
        // The same with water, and another pump.
        let e = run(&["hq", "windmill", "windmill", "windmill", "pump", "steelworks", "steelworks", "steelworks", "mine"], Stock::default(), 1.0, 90.0);
        assert!(e.flow < 1.0 && e.stock.water >= tech.building("pump").unwrap().cost.water, "{e:?}");
    }

    #[test]
    fn stock_never_goes_negative() {
        let e = run(&["steelworks", "steelworks", "mine", "pump"], Stock { energy: 5.0, ..Default::default() }, 0.0, 30.0);
        assert!(e.stock.array().iter().all(|v| *v >= 0.0), "{e:?}");
    }

    #[test]
    fn day_has_light_and_dark() {
        let lit = (0..1000).filter(|i| sun_height(*i as f32 / 1000.0) > 0.0).count();
        assert!((590..=610).contains(&lit));
    }

    #[test]
    fn costs_read_well() {
        let s = Stock { steel: 400.0, water: 100.0, ..Default::default() };
        assert_eq!(s.describe(), "400 steel, 100 water");
        assert!(!Stock::default().covers(s));
        assert_eq!(Stock { steel: 390.5, water: 100.0, ..Default::default() }.shortfall(s).describe(), "10 steel");
    }
}
