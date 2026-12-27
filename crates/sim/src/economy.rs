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
    pub energy_cap: f32,
    /// Net change per second over the last tick.
    pub net: Stock,
    /// Finished buildings with a relay link, by id.
    pub owned: BTreeMap<String, u32>,
    /// 0..1: how much of the energy demand is being met.
    pub power: f32,
    /// The same for water.
    pub flow: f32,
    /// 0..1 sunlight for the solar panels.
    pub sun: f32,
    pub night: Night,
}

/// What it takes to get through the night at full power, as things stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Night {
    /// Energy to have in store: by day for the coming night, by night for what
    /// is left of it. With the reserve, and without what orders and units take.
    pub needs: f32,
    /// The same for the whole of the night, however much of it is over.
    pub whole: f32,
    /// The stores are being drawn on, now that the sun is too low.
    pub on: bool,
}

/// Time of day from which panels work at full power, and until which.
const FULL_SUN: std::ops::Range<f32> = 0.152..0.448;

impl Night {
    pub fn ahead(plants: &[Plant], day: f32, day_length: f32) -> Self {
        let used: f32 = plants.iter().map(|p| p.def.uses.energy).sum();
        let made = |sun: f32| plants.iter().map(|p| p.output(sun).energy).sum::<f32>();
        let (dark, bright) = (made(0.0), made(1.0));
        let short = |t: f32| (used - dark - (bright - dark) * sunlight(t)).max(0.0);
        let d = day.rem_euclid(1.0);
        let on = !FULL_SUN.contains(&d) && short(d) > 0.0;
        let from = match d {
            // The last of the night before.
            _ if d < FULL_SUN.start && on => d + 1.0,
            _ => d.max(FULL_SUN.end),
        };
        let store = |from: f32| {
            const STEPS: usize = 256;
            let step = (1.0 + FULL_SUN.start - from) / STEPS as f32;
            let sum: f32 = (0..STEPS).map(|i| short(from + (i as f32 + 0.5) * step)).sum();
            if sum > 0.0 { sum * step * day_length + RESERVE } else { 0.0 }
        };
        Self { needs: store(from), whole: store(FULL_SUN.end), on }
    }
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
    pub fn output(&self, sun: f32) -> Stock {
        let mut m = self.def.makes;
        m.ore += self.def.per_ore * self.ore_tiles as f32;
        if self.def.solar { m.times(sun) } else { m }
    }
}

impl Economy {
    /// Energy beyond the reserve, for charging units.
    pub fn spare_energy(&self) -> f32 {
        (self.stock.energy - RESERVE).max(0.0)
    }

    /// Advance by `dt` seconds. Resources are settled in the order energy,
    /// water, ore, steel; each is made first and then shared out evenly. A
    /// building short of one works that much slower from there on, so it draws
    /// its energy and water even while it waits for ore. The last of the energy
    /// and water is kept for orders; see [`RESERVE`].
    pub fn tick(&mut self, plants: &[Plant], sun: f32, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        self.sun = sun;
        if plants.is_empty() {
            // Still aboard the MCV.
            self.net = Stock::default();
            self.power = 1.0;
            self.flow = 1.0;
            return;
        }
        self.energy_cap = plants.iter().map(|p| p.def.storage).sum();
        let before = self.stock;
        let mut have = before.array();
        let mut rates = vec![1.0f32; plants.len()];
        for r in 0..have.len() {
            let (mut made, mut wanted) = (0.0, 0.0);
            for (p, rate) in plants.iter().zip(&rates) {
                made += p.output(sun).array()[r] * rate;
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
        have[Stock::ENERGY] = have[Stock::ENERGY].min(self.energy_cap);
        self.stock = Stock::from_array(have);
        self.net = self.stock.minus(before).times(1.0 / dt);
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

/// What solar panels get out of it.
pub fn sunlight(day: f32) -> f32 {
    (sun_height(day) * 1.4).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::TechTree;

    fn run(ids: &[&str], stock: Stock, sun: f32, seconds: f32) -> Economy {
        let tech = TechTree::embedded();
        let plants: Vec<Plant> = ids.iter().map(|id| Plant { def: tech.building(id).unwrap(), ore_tiles: 4 }).collect();
        let mut e = Economy { stock, ..Default::default() };
        for _ in 0..(seconds * 20.0) as i32 {
            e.tick(&plants, sun, 0.05);
        }
        e
    }

    #[test]
    fn full_chain_turns_ore_and_water_into_steel() {
        let base = ["hq", "solar", "solar", "battery", "pump", "mine", "steelworks"];
        let e = run(&base, Stock { energy: 100.0, ..Default::default() }, 1.0, 60.0);
        assert!(e.stock.steel > 60.0, "{e:?}");
        assert!(e.power > 0.99);
        assert!(e.stock.water > 0.0);
    }

    #[test]
    fn steelworks_needs_both_inputs() {
        let salvage = 0.5 * 60.0;
        let no_mine = run(&["hq", "solar", "solar", "pump", "steelworks"], Stock::default(), 1.0, 60.0);
        assert!((no_mine.stock.steel - salvage).abs() < 1.0, "{no_mine:?}");
        // The hub condenses a little water, so it only crawls without a pump.
        let no_pump = run(&["hq", "solar", "solar", "mine", "steelworks"], Stock::default(), 1.0, 60.0);
        let full = TechTree::embedded().building("steelworks").unwrap().makes.steel * 60.0;
        assert!(no_pump.stock.steel - salvage < full * 0.15, "{no_pump:?}");
    }

    /// What docs/PLAYING.md tells players to build.
    #[test]
    fn every_steel_line_adds_nearly_as_much_as_the_first() {
        let line = ["mine", "steelworks", "pump", "solar", "solar", "battery", "battery", "battery"];
        let made = |lines: usize| {
            let base: Vec<&str> = ["hq"].into_iter().chain(line.repeat(lines)).collect();
            let start = Stock { energy: 100.0, water: 50.0, ..Default::default() };
            // A whole day and night.
            let tech = TechTree::embedded();
            let plants: Vec<Plant> = base.iter().map(|id| Plant { def: tech.building(id).unwrap(), ore_tiles: 4 }).collect();
            let mut e = Economy { stock: start, ..Default::default() };
            for i in 0..4800 {
                e.tick(&plants, sunlight(i as f32 / 4800.0), tech.day_length / 4800.0);
            }
            e.stock.steel - 0.5 * tech.day_length
        };
        let (one, three) = (made(1), made(3));
        assert!(one > 6.0 * TechTree::embedded().day_length * 0.85, "{one}");
        // The hub helps the first one through the night.
        assert!(three > one * 2.7, "{three} from three, {one} from one");
    }

    #[test]
    fn solar_stops_at_night_and_batteries_carry_the_base() {
        let start = Stock { energy: 500.0, ..Default::default() };
        let flat = run(&["hq", "solar", "pump", "mine", "mine", "mine"], start, 0.0, 60.0);
        let kept = run(&["hq", "solar", "battery", "pump", "mine", "mine", "mine"], start, 0.0, 60.0);
        assert!(flat.power < 0.9, "drained without a battery: {}", flat.power);
        assert!(kept.power > 0.99, "battery should last: {}", kept.power);
        assert!(kept.stock.ore > flat.stock.ore);
    }

    #[test]
    fn energy_is_capped_by_storage() {
        let e = run(&["hq", "solar"], Stock::default(), 1.0, 120.0);
        let hub = TechTree::embedded().building("hq").unwrap().storage;
        assert_eq!(e.energy_cap, hub);
        assert_eq!(e.stock.energy, hub);
    }

    #[test]
    fn supplies_keep_until_the_first_hub() {
        let start = TechTree::embedded().start;
        assert_eq!(run(&[], start, 1.0, 30.0).stock, start);
    }

    #[test]
    fn buildings_cost_all_but_what_they_make_and_draw_power() {
        let tech = TechTree::embedded();
        for b in &tech.buildings {
            // What makes, keeps or passes on energy runs by itself, and without
            // a link there is nothing to draw it through.
            let free = b.makes.energy > 0.0 || b.storage > 0.0 || b.relay || !b.linked;
            assert_eq!(b.uses.energy > 0.0, !free, "{}'s use of energy", b.id);
            if b.placeable {
                for (what, cost, makes) in [
                    ("steel", b.cost.steel, b.makes.steel),
                    ("water", b.cost.water, b.makes.water),
                    ("energy", b.cost.energy, b.makes.energy),
                    ("ore", b.cost.ore, 1.0),
                ] {
                    assert_eq!(cost > 0.0, makes == 0.0, "{} and {what}", b.id);
                }
                // Otherwise it could never be paid for without a battery.
                assert!(b.cost.energy <= tech.building("hq").unwrap().storage, "{} costs too much energy", b.id);
            }
        }
        for id in ["mine", "steelworks"] {
            assert!(tech.building(id).unwrap().uses.water > 0.0, "{id} should draw water");
        }
    }

    #[test]
    fn mines_stop_without_water_and_idle_steelworks_still_draw() {
        let dry = run(&["hq", "solar", "mine", "mine", "mine", "mine"], Stock::default(), 1.0, 60.0);
        let wet = run(&["hq", "solar", "mine", "mine", "mine", "mine", "pump"], Stock::default(), 1.0, 60.0);
        assert!(dry.stock.ore < wet.stock.ore * 0.5, "{dry:?} {wet:?}");
        let idle = run(&["hq", "steelworks"], Stock { energy: 100.0, water: 100.0, ..Default::default() }, 0.0, 10.0);
        assert!(idle.stock.water < 80.0 && idle.stock.energy < 70.0, "{idle:?}");
    }

    /// After a blackout the panels start everything up again.
    #[test]
    fn solar_restarts_a_dead_base() {
        let mut base = run(&["hq", "solar", "solar", "pump", "mine", "mine"], Stock::default(), 0.0, 60.0);
        assert!(base.power < 0.99);
        let tech = TechTree::embedded();
        let plants: Vec<Plant> = ["hq", "solar", "solar", "pump", "mine", "mine"]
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
        for id in ["solar", "solar", "battery", "pump", "mine", "steelworks"] {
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
    /// without panels could never order anything again.
    #[test]
    fn a_blackout_leaves_enough_to_order_solar_panels() {
        let tech = TechTree::embedded();
        let base = ["hq", "pump", "pump", "mine", "steelworks", "battery", "battery"];
        let e = run(&base, Stock::default(), 0.0, 60.0);
        assert!(e.power < 0.5, "{e:?}");
        let (drone, solar) = (tech.unit("drone").unwrap().cost.energy, tech.building("solar").unwrap().cost.energy);
        assert!(e.stock.energy >= drone.max(solar), "{e:?}");
        assert!(e.stock.energy <= RESERVE + 0.01, "the rest goes to the buildings: {e:?}");
        // The same with water, and another pump.
        let e = run(&["hq", "solar", "solar", "solar", "pump", "steelworks", "steelworks", "steelworks", "mine"], Stock::default(), 1.0, 90.0);
        assert!(e.flow < 1.0 && e.stock.water >= tech.building("pump").unwrap().cost.water, "{e:?}");
    }

    #[test]
    fn stock_never_goes_negative() {
        let e = run(&["steelworks", "steelworks", "mine", "pump"], Stock { energy: 5.0, ..Default::default() }, 0.0, 30.0);
        assert!(e.stock.array().iter().all(|v| *v >= 0.0), "{e:?}");
    }

    #[test]
    fn what_the_night_needs_is_what_it_takes() {
        let tech = TechTree::embedded();
        let line = ["mine", "steelworks", "pump", "pump", "solar", "solar", "solar"];
        let ids: Vec<&str> = ["hq"].into_iter().chain(line).chain(["battery"; 8]).collect();
        let plants: Vec<Plant> = ids.iter().map(|id| Plant { def: tech.building(id).unwrap(), ore_tiles: 4 }).collect();
        let needs = |day: f32| Night::ahead(&plants, day, tech.day_length);
        let noon = needs(0.3);
        assert!(noon.needs > 1000.0 && !noon.on);
        let full = Stock { energy: 3000.0, water: 500.0, ..Default::default() };
        let mut e = Economy { stock: full, ..Default::default() };
        let (mut last, mut lowest) = (noon.needs, f32::MAX);
        for i in 0..8500 {
            let day = 0.3 + i as f32 / 10_000.0;
            let now = needs(day);
            assert!((now.whole - noon.needs).abs() < 1.0);
            if now.on {
                assert!(now.needs <= last + 0.5, "it only falls: {last} to {} at {day}", now.needs);
                last = now.needs;
            }
            if lowest == f32::MAX && now.on {
                e.stock = full;
            }
            e.tick(&plants, sunlight(day), tech.day_length / 10_000.0);
            if now.on || lowest < f32::MAX {
                lowest = lowest.min(e.stock.energy);
            }
        }
        let took = full.energy - lowest;
        assert!((took + RESERVE - noon.needs).abs() < 15.0, "took {took}, said {}", noon.needs);
        assert!(last < RESERVE + 5.0, "nothing is left to need by the morning: {last}");
        // In the morning it is about the next night.
        assert!((needs(0.12).needs - noon.needs).abs() < 1.0);
        assert_eq!(Night::ahead(&plants[..1], 0.8, tech.day_length), Night::default(), "the hub keeps itself going");
    }

    #[test]
    fn day_has_light_and_dark() {
        assert!(sunlight(0.3) == 1.0 && sunlight(0.8) == 0.0);
        let lit = (0..1000).filter(|i| sunlight(*i as f32 / 1000.0) > 0.0).count();
        assert!((550..=650).contains(&lit));
    }

    #[test]
    fn costs_read_well() {
        let s = Stock { steel: 400.0, water: 100.0, ..Default::default() };
        assert_eq!(s.describe(), "400 steel, 100 water");
        assert!(!Stock::default().covers(s));
        assert_eq!(Stock { steel: 390.5, water: 100.0, ..Default::default() }.shortfall(s).describe(), "10 steel");
    }
}
