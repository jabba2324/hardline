//! The weather: now and then a lightning storm. While it lasts, power buildings
//! make more, and everybody sees and shoots less far.

use crate::tech::Storms;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha12Rng;
use serde::{Deserialize, Serialize};

/// Seconds for the clouds to gather before a storm, and to clear after it.
pub const GATHER: f32 = 10.0;

/// What players see of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Weather {
    /// There is a storm, with all that it does.
    pub storm: bool,
    /// 0..1: how far the clouds have closed in.
    pub clouds: f32,
}

impl Weather {
    /// The part of its sight that is left to anything.
    pub fn sight(&self, rules: &Storms, hexes: i32) -> i32 {
        if self.storm { (hexes as f32 * rules.range).round() as i32 } else { hexes }
    }

    /// The factor on the range of units' weapons.
    pub fn range(&self, rules: &Storms) -> f32 {
        if self.storm { rules.range } else { 1.0 }
    }

    /// The factor on what power buildings make.
    pub fn power(&self, rules: &Storms) -> f32 {
        if self.storm { rules.energy } else { 1.0 }
    }
}

/// When it changes. It has luck of its own, so that nothing else in a match
/// depends on it.
pub struct Sky {
    pub now: Weather,
    left: f32,
    luck: ChaCha12Rng,
}

impl Sky {
    pub fn new(seed: u64, rules: &Storms) -> Sky {
        let mut luck = ChaCha12Rng::seed_from_u64(seed ^ 0x0073_746f_726d);
        let left = luck.random_range(rules.every.0..=rules.every.1);
        Sky { now: Weather::default(), left, luck }
    }

    /// Whether a storm has just begun, or ended.
    pub fn tick(&mut self, rules: &Storms, dt: f32) -> Option<bool> {
        self.left -= dt;
        let mut turned = None;
        if self.left <= 0.0 {
            self.now.storm = !self.now.storm;
            let (from, to) = if self.now.storm { rules.lasts } else { rules.every };
            self.left = self.luck.random_range(from..=to);
            turned = Some(self.now.storm);
        }
        let goal = if self.now.storm || self.left < GATHER { 1.0 } else { 0.0 };
        self.now.clouds += (goal - self.now.clouds).clamp(-dt / GATHER, dt / GATHER);
        turned
    }

    /// Have the next change come in so many seconds.
    pub fn turn_in(&mut self, seconds: f32) {
        self.left = seconds;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::TechTree;

    #[test]
    fn storms_come_and_go_at_random() {
        let rules = TechTree::embedded().storm;
        let changes = |seed: u64| {
            let mut sky = Sky::new(seed, &rules);
            let mut out = vec![];
            for i in 0..36_000 {
                let t = i as f32 * 0.1;
                if let Some(storm) = sky.tick(&rules, 0.1) {
                    assert_eq!(storm, sky.now.storm);
                    assert!(sky.now.clouds > 0.98, "the clouds were there first: {}", sky.now.clouds);
                    out.push(t);
                }
            }
            out
        };
        let (a, b) = (changes(1), changes(2));
        assert_ne!(a, b);
        assert_eq!(a, changes(1));
        for times in [a, b] {
            assert!(times.len() > 10 && times[0] >= rules.every.0 - 0.2, "{times:?}");
            for (i, w) in times.windows(2).enumerate() {
                let (from, to) = if i % 2 == 0 { rules.lasts } else { rules.every };
                assert!((from - 0.2..to + 0.2).contains(&(w[1] - w[0])), "{times:?}");
            }
        }
    }
}
