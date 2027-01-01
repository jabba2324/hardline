//! The houses of towns and cities: what kind stands on a hex, and how much it takes
//! until only a ruin is left of it.

use crate::hex::{HEX_WIDTH, Hex};
use crate::map::{Biome, GameMap, Terrain, Town};
use glam::Vec2;
use std::collections::HashSet;

#[derive(Debug, PartialEq)]
pub struct HouseKind {
    /// Its ruin is the same with `_ruin` behind it.
    pub model: &'static str,
    pub name: &'static str,
    /// Rows of windows to fire from.
    pub storeys: u32,
    pub health: f32,
}

const fn kind(model: &'static str, name: &'static str, storeys: u32, health: f32) -> HouseKind {
    HouseKind { model, name, storeys, health }
}

static ALPINE: [HouseKind; 4] = [
    kind("town_alpine_a", "House", 1, 500.0),
    kind("town_alpine_b", "House", 2, 650.0),
    kind("town_alpine_d", "House", 3, 800.0),
    kind("town_alpine_c", "Church", 2, 1000.0),
];
static DESERT: [HouseKind; 4] = [
    kind("town_desert_a", "House", 1, 450.0),
    kind("town_desert_b", "House", 1, 450.0),
    kind("town_desert_c", "House", 2, 600.0),
    kind("town_desert_d", "House", 3, 750.0),
];
static TUNDRA: [HouseKind; 4] = [
    kind("town_tundra_a", "House", 1, 450.0),
    kind("town_tundra_b", "Store", 1, 500.0),
    kind("town_tundra_c", "House", 1, 450.0),
    kind("town_tundra_d", "Block of flats", 3, 900.0),
];
static MOON: [HouseKind; 4] = [
    kind("town_moon_a", "Dome", 1, 500.0),
    kind("town_moon_b", "Dwelling", 1, 500.0),
    kind("town_moon_c", "Dwelling", 2, 650.0),
    kind("town_moon_d", "Dwelling", 3, 800.0),
];
static CITY: [HouseKind; 6] = [
    kind("city_tower", "High-rise", 4, 1600.0),
    kind("city_office", "Office block", 3, 1400.0),
    kind("city_flats", "Block of flats", 3, 1100.0),
    kind("city_shop", "Shop", 2, 700.0),
    kind("city_factory", "Factory", 2, 1200.0),
    kind("city_depot", "Warehouse", 1, 900.0),
];

/// Every kind there is in a landscape, and how many of a hundred are like that.
pub fn kinds(biome: Biome) -> (&'static [HouseKind], &'static [u32]) {
    match biome {
        Biome::Alpine => (&ALPINE, &[40, 36, 24, 0]),
        Biome::Desert => (&DESERT, &[32, 28, 22, 18]),
        Biome::Tundra => (&TUNDRA, &[32, 18, 28, 22]),
        Biome::Moon => (&MOON, &[34, 28, 20, 18]),
        Biome::City => (&CITY, &[20, 15, 25, 25, 8, 7]),
    }
}

/// What a block of a city is like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Centre,
    Flats,
    Works,
    Park,
    /// Open ground, with room for a base.
    Square,
    /// Hardly anything still stands there.
    Razed,
}

impl Block {
    /// Shares of the kinds in `CITY`.
    fn shares(self) -> &'static [u32] {
        match self {
            Block::Centre => &[38, 32, 8, 22, 0, 0],
            Block::Flats | Block::Park | Block::Square => &[6, 4, 58, 32, 0, 0],
            Block::Works => &[0, 7, 12, 17, 22, 42],
            Block::Razed => &[20, 16, 30, 22, 7, 5],
        }
    }

    /// Of a hundred plots at the street, and of those behind them, how many have a house.
    pub fn built(self) -> (u32, u32) {
        match self {
            Block::Centre => (97, 80),
            Block::Flats => (96, 68),
            Block::Works => (86, 72),
            Block::Park => (5, 0),
            Block::Square => (0, 0),
            Block::Razed => (88, 70),
        }
    }

    /// Of a hundred houses, how many are ruins from the start.
    pub fn ruined(self) -> u32 {
        if self == Block::Razed { 78 } else { 13 }
    }
}

/// How wide the roads of a city are, in tiles: two vehicles can pass each other.
pub const WIDE: i32 = 2;
/// So far from where somebody starts there are no houses.
const BASE: i32 = 7;

/// The streets of a city: bands of two columns or two rows of the map.
#[derive(Clone, Debug, Default)]
pub struct City {
    /// Where each begins.
    pub columns: Vec<i32>,
    pub rows: Vec<i32>,
}

impl City {
    /// Which block a tile is in, or `None` on a street.
    pub fn block(&self, h: Hex) -> Option<(usize, usize)> {
        let (col, row) = h.to_offset();
        let part = |lines: &[i32], at: i32| {
            let i = lines.partition_point(|l| *l <= at);
            (i == 0 || at >= lines[i - 1] + WIDE).then_some(i)
        };
        Some((part(&self.columns, col)?, part(&self.rows, row)?))
    }

    /// How many tiles it is to the nearest street, and which way that is.
    pub fn to_street(&self, h: Hex) -> (i32, Vec2) {
        let (col, row) = h.to_offset();
        let near = |lines: &[i32], at: i32, way: Vec2| {
            lines.iter().map(move |l| if at < *l { (l - at, way) } else { ((at - l - WIDE + 1).max(0), -way) }).min_by_key(|n| n.0)
        };
        near(&self.rows, row, Vec2::Y).into_iter().chain(near(&self.columns, col, Vec2::X)).min_by_key(|n| n.0).unwrap_or((99, Vec2::Y))
    }

    /// The middle line of a street that begins there.
    pub fn middle_of_column(line: i32) -> f32 {
        // Every other row is half a tile further on.
        (line as f32 + 0.75) * HEX_WIDTH
    }

    pub fn middle_of_row(line: i32) -> f32 {
        (line as f32 + 0.5) * 1.5
    }
}

impl GameMap {
    /// A number that belongs to this hex on this map.
    pub fn lot(&self, h: Hex) -> u32 {
        let mut v = self.seed ^ ((h.q as u32 as u64) << 32 | h.r as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (v >> 33) as u32
    }

    fn town(&self, h: Hex) -> Option<&Town> {
        self.towns.iter().min_by_key(|t| t.centre.distance(h))
    }

    pub fn is_house(&self, h: Hex) -> bool {
        self.get(h).is_some_and(|t| t.terrain == Terrain::House)
    }

    /// The kind of block of a city that a hex is in.
    pub fn block(&self, h: Hex) -> Option<Block> {
        let (c, r) = self.city.as_ref()?.block(h)?;
        Some(match self.lot(Hex::new(c as i32 * 7 + 1000, r as i32 * 5 - 1000)) % 100 {
            0..26 => Block::Centre,
            26..52 => Block::Flats,
            52..66 => Block::Works,
            66..75 => Block::Park,
            75..86 => Block::Square,
            _ => Block::Razed,
        })
    }

    /// What stands on a hex, whole or as a ruin.
    pub fn house_kind(&self, h: Hex) -> Option<&'static HouseKind> {
        self.get(h).filter(|t| matches!(t.terrain, Terrain::House | Terrain::Ruin))?;
        let (kinds, mut shares) = kinds(self.biome);
        // The church stands where the streets meet.
        if self.biome == Biome::Alpine && self.town(h).is_some_and(|t| t.centre.neighbor(0) == h) {
            return kinds.last();
        }
        if let Some(b) = self.block(h) {
            shares = b.shares();
        }
        let mut left = self.lot(h) % 100;
        kinds.iter().zip(shares).find_map(|(k, share)| {
            let found = left < *share;
            left = left.saturating_sub(*share);
            found.then_some(k)
        })
    }

    /// Which way the house there looks: at its street.
    pub fn front(&self, h: Hex) -> Option<Vec2> {
        match &self.city {
            Some(c) => Some(c.to_street(h).1),
            None => Some(self.town(h)?.front(h)),
        }
    }

    /// Nothing but a ruin is left of the house there. False if there is none.
    pub fn collapse(&mut self, h: Hex) -> bool {
        self.get_mut(h).filter(|t| t.terrain == Terrain::House).map(|t| t.terrain = Terrain::Ruin).is_some()
    }

    /// Cover the land with streets and blocks. Where somebody starts there is open
    /// ground, and so there is around ore, cliffs, ramps and what can be captured.
    pub(crate) fn build_city(&mut self, rng: &mut impl rand::Rng) {
        let mut lines = |most: i32, lo: i32, hi: i32| {
            let mut at = rng.random_range(1..hi);
            let mut out = vec![];
            while at < most {
                out.push(at);
                at += WIDE + rng.random_range(lo..=hi);
            }
            out
        };
        let (columns, rows) = (lines(self.width, 6, 9), lines(self.height, 5, 8));
        self.city = Some(City { columns, rows });
        let reach: HashSet<Hex> = self.reachable(self.start()).into_iter().collect();
        let all: Vec<Hex> = self.iter().map(|t| t.0).filter(|h| reach.contains(h)).collect();
        let mut plans = vec![];
        for h in all {
            let Some(block) = self.block(h) else {
                plans.push((h, Terrain::Plains));
                continue;
            };
            let t = self.get(h).unwrap();
            let start = self.starts.iter().map(|s| s.distance(h)).min().unwrap_or(99);
            let free = start > BASE
                && !t.ore
                && !t.ramp
                && t.terrain != Terrain::Beach
                && self.landmarks.iter().all(|l| l.1.distance(h) > 2)
                && self.objectives.iter().all(|o| o.distance(h) > 1)
                && h.neighbors().all(|n| self.get(n).is_some_and(|t| !t.ramp && !t.terrain.is_water() && (!t.ore || self.lot(h) % 3 > 0)) && !self.is_cliff(h, n));
            let far = self.city.as_ref().unwrap().to_street(h).0;
            let lot = self.lot(h) / 100;
            let (at_street, behind) = block.built();
            let house = free && lot % 100 < if far <= 1 { at_street } else { behind };
            let what = if house {
                if lot / 100 % 100 < block.ruined() { Terrain::Ruin } else { Terrain::House }
            } else if block == Block::Park && start > BASE && !t.ore && !t.ramp && lot % 100 < 75 {
                Terrain::Forest
            } else {
                Terrain::Plains
            };
            plans.push((h, what));
        }
        for (h, what) in plans {
            let t = self.get_mut(h).unwrap();
            // Objectives and what stands already stay what they are, and so do quays.
            if t.terrain.ground_cost().is_some() && t.terrain != Terrain::Beach {
                t.terrain = what;
            }
        }
        // Yards with houses all round them are built up as well.
        let open: HashSet<Hex> = self.reachable(self.start()).into_iter().collect();
        for h in reach.iter().filter(|h| !open.contains(h)) {
            let ruin = self.lot(*h).is_multiple_of(5);
            let yard = self.objectives.iter().all(|o| o != h);
            if let Some(t) = self.get_mut(*h).filter(|t| yard && !t.ore && !t.ramp && matches!(t.terrain, Terrain::Plains | Terrain::Forest)) {
                t.terrain = if ruin { Terrain::Ruin } else { Terrain::House };
            }
        }
        self.open_up(&reach);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{MapSettings, Size};

    #[test]
    fn shares_add_up() {
        for biome in Biome::ALL {
            let (kinds, shares) = kinds(biome);
            assert_eq!((kinds.len(), shares.iter().sum::<u32>()), (shares.len(), 100));
        }
        for b in [Block::Centre, Block::Flats, Block::Works, Block::Park, Block::Square, Block::Razed] {
            assert_eq!((b.shares().len(), b.shares().iter().sum::<u32>()), (CITY.len(), 100), "{b:?}");
        }
    }

    #[test]
    fn cities_are_mostly_houses_and_wide_roads() {
        let check = |(seed, size): (u64, Size)| {
            let map = GameMap::generate(MapSettings { biome: Some(Biome::City), ..MapSettings::sized(seed, size) });
            let open: HashSet<Hex> = map.reachable(map.start()).into_iter().collect();
            let count = |t: Terrain| map.iter().filter(|(_, o)| o.terrain == t).count();
            let (houses, ruins) = (count(Terrain::House), count(Terrain::Ruin));
            let city = map.city.as_ref().unwrap();
            let streets = open.iter().filter(|h| city.block(**h).is_none()).count();
            let land = houses + ruins + open.len();
            assert!(map.starts.iter().all(|s| open.contains(s)), "seed {seed}");
            assert!(map.objectives.len() == 3 && map.objectives.iter().all(|o| open.contains(o)), "seed {seed}: {:?}", map.objectives);
            assert_eq!(map.landmarks.len(), if size == Size::Small { 2 } else { 4 }, "seed {seed}");
            for (h, t) in map.iter().filter(|(_, t)| matches!(t.terrain, Terrain::House | Terrain::Ruin)) {
                assert!(map.house_kind(h).is_some() && city.block(h).is_some() && !t.ore);
                assert!(map.starts.iter().all(|s| s.distance(h) > BASE));
            }
            (houses * 100 / land, ruins * 100 / land, streets * 100 / land)
        };
        std::thread::scope(|s| {
            for part in 0..4 {
                s.spawn(move || {
                    let all: Vec<_> = (0..14).map(|i| check((i * 4 + part, Size::Small))).chain([check((part, Size::Medium)), check((part, Size::Large))]).collect();
                    println!("{all:?}");
                    let mean = |f: fn(&(usize, usize, usize)) -> usize| all.iter().map(f).sum::<usize>() / all.len();
                    assert!(mean(|a| a.0) >= 12 && mean(|a| a.1) >= 3 && mean(|a| a.2) >= 25, "{all:?}");
                });
            }
        });
    }
}
