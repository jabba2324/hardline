//! How much iron ore there is in the ground. Every hexagon of a deposit holds some,
//! and mines use up what is under and next to them. Which holds how much comes from
//! the map's seed, so that clients work it out like the server.

use crate::hex::Hex;
use crate::map::{GameMap, NEARBY};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha12Rng;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Ore {
    /// What a hexagon holds, and by which part of that it is more or less, by chance.
    pub hex: f32,
    pub spread: f32,
    /// What there is altogether near each start.
    pub start: f32,
    /// Seconds of work left in a mine when its owner is told.
    pub low: f32,
}

/// How far from a start its own ore reaches, in hexes.
const FIELD: i32 = *NEARBY.end() + 1;

impl GameMap {
    /// What each hexagon with ore holds at first.
    pub fn deposits(&self, rules: &Ore) -> BTreeMap<Hex, f32> {
        // Luck of its own, so that the land stays what it was.
        let mut rng = ChaCha12Rng::seed_from_u64(self.seed ^ 0x6f_72_65);
        let vary = 1.0 - rules.spread..=1.0 + rules.spread;
        let mut all: BTreeMap<Hex, f32> = self.iter().filter(|(_, t)| t.ore).map(|(h, _)| (h, rules.hex * rng.random_range(vary.clone()))).collect();
        // The same for everybody to begin with.
        for (i, start) in self.starts.iter().enumerate() {
            let nearest = |h: Hex| (0..self.starts.len()).min_by_key(|s| self.starts[*s].distance(h)) == Some(i);
            let field: Vec<Hex> = all.keys().copied().filter(|h| h.distance(*start) <= FIELD && nearest(*h)).collect();
            let sum: f32 = field.iter().map(|h| all[h]).sum();
            for h in field {
                *all.get_mut(&h).unwrap() *= rules.start / sum;
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapSettings;
    use crate::tech::TechTree;

    #[test]
    fn every_start_has_as_much_ore_and_there_is_more_to_go_for() {
        let rules = TechTree::embedded().ore;
        let mut most = vec![];
        for seed in 0..60 {
            let map = GameMap::generate(MapSettings::new(seed));
            let all = map.deposits(&rules);
            assert_eq!(all, map.deposits(&rules));
            assert!(all.values().all(|a| *a > 0.0));
            for s in &map.starts {
                let nearest = |h: Hex| map.starts.iter().min_by_key(|o| o.distance(h)) == Some(s);
                let near: f32 = all.iter().filter(|(h, _)| h.distance(*s) <= FIELD && nearest(**h)).map(|(_, a)| a).sum();
                assert!((near / rules.start - 1.0).abs() < 0.01, "seed {seed}: {near}");
            }
            let reach: std::collections::HashSet<Hex> = map.reachable(map.start()).into_iter().collect();
            let far = |h: &Hex| map.starts.iter().all(|s| s.distance(*h) > FIELD);
            let open: f32 = all.iter().filter(|(h, _)| far(h) && reach.contains(h) && map.is_ore_site(**h)).map(|(_, a)| a).sum();
            most.push((open / (rules.start * map.starts.len() as f32) * 100.0) as i32);
        }
        most.sort();
        println!("ore away from the starts, in percent of what is near them: {most:?}");
        assert!(most[0] >= 60, "too little to go for: {most:?}");
    }
}
