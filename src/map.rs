//! Procedural terrain: fractal Perlin elevation and moisture, an island falloff,
//! and iron ore deposits. The rules work on hex tiles with whole height levels;
//! `ground.rs` turns them into the smooth surface that gets drawn.
//! Pure data, no Bevy ECS, so it can be tested and previewed headless.

use crate::ground::Ground;
use crate::hex::Hex;
use crate::units::Kind;
use bevy::math::Vec2;
use noise::{Fbm, MultiFractal, NoiseFn, Perlin};
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::collections::VecDeque;

/// World-space height of one level.
pub const LEVEL_HEIGHT: f32 = 0.32;
/// The start is guaranteed water and ore this many hexes away: clear of the
/// Command Hub, inside its build radius.
pub const NEARBY: std::ops::RangeInclusive<i32> = 3..=7;
/// Levels below this are under water.
pub const SEA_LEVEL: u8 = 4;
/// Height of the water surface.
pub const WATER_Y: f32 = (SEA_LEVEL as f32 - 0.35) * LEVEL_HEIGHT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Biome {
    Alpine,
    Desert,
    Tundra,
    Alien,
}

impl Biome {
    pub const ALL: [Biome; 4] = [Biome::Alpine, Biome::Desert, Biome::Tundra, Biome::Alien];

    pub fn name(self) -> &'static str {
        match self {
            Biome::Alpine => "Alpine",
            Biome::Desert => "Desert",
            Biome::Tundra => "Tundra",
            Biome::Alien => "Alien",
        }
    }

    /// Shift applied to moisture: deserts are dry, alpine is lush.
    fn moisture_bias(self) -> f64 {
        match self {
            Biome::Alpine => 0.06,
            Biome::Desert => -0.14,
            Biome::Tundra => -0.02,
            Biome::Alien => 0.04,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Terrain {
    DeepWater,
    Water,
    Beach,
    Plains,
    Forest,
    Hills,
    Mountain,
    Peak,
}

impl Terrain {
    pub fn name(self) -> &'static str {
        match self {
            Terrain::DeepWater => "Deep water",
            Terrain::Water => "Shallows",
            Terrain::Beach => "Beach",
            Terrain::Plains => "Plains",
            Terrain::Forest => "Forest",
            Terrain::Hills => "Hills",
            Terrain::Mountain => "Mountain",
            Terrain::Peak => "Peak",
        }
    }

    pub fn is_water(self) -> bool {
        matches!(self, Terrain::DeepWater | Terrain::Water)
    }

    /// Movement cost for ground vehicles; `None` is impassable.
    pub fn ground_cost(self) -> Option<f32> {
        match self {
            Terrain::Beach | Terrain::Plains => Some(1.0),
            Terrain::Forest => Some(1.7),
            Terrain::Hills => Some(2.0),
            _ => None,
        }
    }

    pub fn buildable(self) -> bool {
        matches!(self, Terrain::Beach | Terrain::Plains)
    }

    /// Base colour in sRGB.
    pub fn color(self, biome: Biome) -> [f32; 3] {
        use Biome::*;
        use Terrain::*;
        let c: [u8; 3] = match (biome, self) {
            (Alien, DeepWater) => [44, 52, 40],
            (Alien, Water) => [92, 96, 68],
            (_, DeepWater) => [38, 70, 130],
            (Tundra, Water) => [90, 130, 165],
            (_, Water) => [70, 125, 175],

            (Alpine, Beach) => [196, 180, 130],
            (Alpine, Plains) => [98, 148, 70],
            (Alpine, Forest) => [62, 110, 52],
            (Alpine, Hills) => [120, 128, 80],
            (Alpine, Mountain) => [112, 104, 96],
            (Alpine, Peak) => [236, 238, 242],

            (Desert, Beach) => [214, 190, 140],
            (Desert, Plains) => [204, 168, 108],
            (Desert, Forest) => [170, 150, 90],
            (Desert, Hills) => [176, 128, 84],
            (Desert, Mountain) => [140, 96, 68],
            (Desert, Peak) => [118, 80, 60],

            (Tundra, Beach) => [150, 150, 145],
            (Tundra, Plains) => [214, 220, 226],
            (Tundra, Forest) => [176, 190, 186],
            (Tundra, Hills) => [160, 166, 170],
            (Tundra, Mountain) => [118, 122, 130],
            (Tundra, Peak) => [248, 250, 255],

            (Alien, Beach) => [188, 138, 108],
            (Alien, Plains) => [156, 108, 82],
            (Alien, Forest) => [118, 74, 56],
            (Alien, Hills) => [128, 98, 82],
            (Alien, Mountain) => [92, 72, 66],
            (Alien, Peak) => [70, 54, 52],
        };
        [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub terrain: Terrain,
    /// Height level. Units can climb one level per step; buildings need all
    /// their tiles on the same one.
    pub level: u8,
    pub ore: bool,
    /// Small per-tile brightness jitter, -1..1.
    pub shade: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct MapSettings {
    pub seed: u64,
    pub width: i32,
    pub height: i32,
    /// Force a biome instead of picking one from the seed.
    pub biome: Option<Biome>,
}

impl MapSettings {
    pub fn new(seed: u64) -> Self {
        Self { seed, width: 72, height: 72, biome: None }
    }
}

#[derive(Clone, Debug)]
pub struct GameMap {
    pub seed: u64,
    pub width: i32,
    pub height: i32,
    pub biome: Biome,
    tiles: Vec<Tile>,
    /// Centre of a cleared 7-hex site where the player's MCV starts.
    pub start: Hex,
    /// The smooth surface.
    pub ground: Ground,
}

impl GameMap {
    pub fn generate(settings: MapSettings) -> GameMap {
        let MapSettings { seed, width, height, .. } = settings;
        let mut rng = StdRng::seed_from_u64(seed);
        let biome = settings
            .biome
            .unwrap_or(Biome::ALL[rng.random_range(0..Biome::ALL.len())]);

        let elevation: Fbm<Perlin> = Fbm::new(rng.random())
            .set_octaves(5)
            .set_frequency(1.0)
            .set_persistence(0.5)
            .set_lacunarity(2.1);
        let moisture: Fbm<Perlin> = Fbm::new(rng.random()).set_octaves(3).set_frequency(1.0);
        let ore_noise = Perlin::new(rng.random());
        let offset = Vec2::new(rng.random_range(-500.0..500.0), rng.random_range(-500.0..500.0));

        let max = Hex::from_offset(width - 1, height - 1).to_plane();
        let mut tiles = Vec::with_capacity((width * height) as usize);
        for row in 0..height {
            for col in 0..width {
                let p = Hex::from_offset(col, row).to_plane();
                let n = (p + offset) / 38.0;
                let mut e = (elevation.get([n.x as f64, n.y as f64]) + 1.0) * 0.5;

                // Island falloff: push the rim of the map under the sea.
                let u = (p / max) * 2.0 - Vec2::ONE;
                let edge = u.x.abs().max(u.y.abs()) as f64;
                let falloff = ((edge - 0.62) / 0.38).clamp(0.0, 1.0);
                e = e * 1.18 - 0.06 - falloff * falloff * 0.55;

                let m = (moisture.get([n.x as f64 * 1.3 + 40.0, n.y as f64 * 1.3]) + 1.0) * 0.5
                    + biome.moisture_bias();
                let o = ore_noise.get([p.x as f64 * 0.11, p.y as f64 * 0.11]);
                tiles.push(classify(e, m, o, rng.random_range(-1.0..1.0)));
            }
        }

        let mut map = GameMap { seed, width, height, biome, tiles, start: Hex::default(), ground: Ground::default() };
        map.start = map.prepare_start(&mut rng);
        map.ground = Ground::build(&map);
        map
    }

    pub fn contains(&self, h: Hex) -> bool {
        let (c, r) = h.to_offset();
        c >= 0 && r >= 0 && c < self.width && r < self.height
    }

    pub fn get(&self, h: Hex) -> Option<&Tile> {
        if !self.contains(h) {
            return None;
        }
        let (c, r) = h.to_offset();
        self.tiles.get((r * self.width + c) as usize)
    }

    pub fn get_mut(&mut self, h: Hex) -> Option<&mut Tile> {
        if !self.contains(h) {
            return None;
        }
        let (c, r) = h.to_offset();
        self.tiles.get_mut((r * self.width + c) as usize)
    }

    pub fn iter(&self) -> impl Iterator<Item = (Hex, &Tile)> {
        let w = self.width;
        self.tiles
            .iter()
            .enumerate()
            .map(move |(i, t)| (Hex::from_offset(i as i32 % w, i as i32 / w), t))
    }

    pub fn world_size(&self) -> Vec2 {
        Hex::from_offset(self.width - 1, self.height - 1).to_plane()
    }

    pub fn center(&self) -> Vec2 {
        self.world_size() * 0.5
    }

    /// Height of the ground surface at a position on the plane.
    pub fn height_at(&self, p: Vec2) -> f32 {
        self.ground.height(p)
    }

    /// Centre of a tile on the ground surface.
    pub fn on_ground(&self, h: Hex) -> bevy::math::Vec3 {
        h.to_world(self.height_at(h.to_plane()))
    }

    pub fn is_shore(&self, h: Hex) -> bool {
        self.get(h).is_some_and(|t| t.terrain.buildable())
            && h.neighbors().any(|n| self.get(n).is_some_and(|t| t.terrain.is_water()))
    }

    /// Where a slipway can run into open water from a large building at
    /// `centre`: the tile that fits between two of its outer ones.
    pub fn slipway(&self, centre: Hex) -> Option<Hex> {
        (0..6)
            .map(|i| centre.neighbor(i) + crate::hex::DIRECTIONS[(i + 1) % 6])
            .filter(|h| self.water_from(*h, 40).len() >= 40)
            .min_by(|a, b| self.height_at(a.to_plane()).total_cmp(&self.height_at(b.to_plane())))
    }

    /// Up to `limit` connected water tiles, nearest to `from` first.
    pub fn water_from(&self, from: Hex, limit: usize) -> Vec<Hex> {
        let wet = |h: Hex| self.get(h).is_some_and(|t| t.terrain.is_water());
        let mut out = if wet(from) { vec![from] } else { vec![] };
        let mut seen = std::collections::HashSet::from([from]);
        let mut next = 0;
        while next < out.len() && out.len() < limit {
            out.extend(out[next].neighbors().filter(|n| wet(*n) && seen.insert(*n)).collect::<Vec<_>>());
            next += 1;
        }
        out
    }

    /// An ore deposit a mine can stand on.
    pub fn is_ore_site(&self, h: Hex) -> bool {
        self.get(h).is_some_and(|t| t.ore && t.terrain.buildable())
    }

    /// Is there such a tile within `NEARBY` of `from`?
    pub fn near(&self, from: Hex, want: impl Fn(&Self, Hex) -> bool) -> bool {
        NEARBY.flat_map(|r| from.ring(r)).any(|h| want(self, h))
    }

    /// Can this type of unit step directly from `a` to its neighbour `b`?
    pub fn can_step(&self, kind: Kind, a: Hex, b: Hex) -> bool {
        let (Some(ta), Some(tb)) = (self.get(a), self.get(b)) else { return false };
        // Only land units mind steep ground.
        let climbs = matches!(kind, Kind::Infantry | Kind::Vehicle);
        kind.cost(tb.terrain).is_some() && (!climbs || (ta.level as i32 - tb.level as i32).abs() <= 1)
    }

    /// Ground tiles connected to `from` (ignoring buildings).
    pub fn reachable(&self, from: Hex) -> Vec<Hex> {
        let mut seen = std::collections::HashSet::from([from]);
        let mut queue = VecDeque::from([from]);
        let mut out = Vec::new();
        while let Some(h) = queue.pop_front() {
            out.push(h);
            for n in h.neighbors() {
                if !seen.contains(&n) && self.can_step(Kind::Vehicle, h, n) {
                    seen.insert(n);
                    queue.push_back(n);
                }
            }
        }
        out
    }

    /// Pick the start site in the largest landmass and flatten a 7-hex pad
    /// so the MCV can always deploy where it starts. Also makes sure there is
    /// ore within reach.
    fn prepare_start(&mut self, rng: &mut StdRng) -> Hex {
        let mut seen = std::collections::HashSet::new();
        let mut best: Vec<Hex> = Vec::new();
        let candidates: Vec<Hex> = self
            .iter()
            .filter(|(_, t)| t.terrain.ground_cost().is_some())
            .map(|(h, _)| h)
            .collect();
        for h in candidates {
            if seen.contains(&h) {
                continue;
            }
            let region = self.reachable(h);
            seen.extend(region.iter().copied());
            if region.len() > best.len() {
                best = region;
            }
        }
        if best.is_empty() {
            // Degenerate seed with no land at all: raise an island in the middle.
            let c = Hex::from_plane(self.center());
            for h in c.spiral(6) {
                if let Some(t) = self.get_mut(h) {
                    *t = Tile { terrain: Terrain::Plains, level: SEA_LEVEL + 1, ore: false, shade: 0.0 };
                }
            }
            best = self.reachable(c);
        }

        // Prefer flat buildable ground with water and ore already in reach,
        // near the middle of the region.
        let centroid = best.iter().map(|h| h.to_plane()).sum::<Vec2>() / best.len() as f32;
        let score = |h: Hex| {
            let level = self.get(h).map_or(0, |t| t.level);
            let flat = h
                .spiral(2)
                .iter()
                .filter(|n| self.get(**n).is_some_and(|t| t.terrain.buildable() && t.level == level))
                .count() as f32;
            let edge = h.spiral(5).iter().filter(|n| !self.contains(**n)).count() as f32;
            (h.to_plane() - centroid).length() * 0.5 - flat * 3.0
                + if self.near(h, Self::is_shore) { 0.0 } else { 60.0 }
                + if self.near(h, Self::is_ore_site) { 0.0 } else { 15.0 }
                + edge * 5.0
        };
        let start = best.iter().copied().min_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap();

        let needs_lake = !self.near(start, Self::is_shore);
        // A lake has to sit at sea level, so don't leave the pad high above it.
        let highest = if needs_lake { SEA_LEVEL + 2 } else { u8::MAX };
        let level = self.get(start).map_or(SEA_LEVEL + 1, |t| t.level.clamp(SEA_LEVEL, highest));
        for h in start.spiral(2) {
            if let Some(t) = self.get_mut(h) {
                t.terrain = Terrain::Plains;
                t.level = level;
                t.ore = false;
            }
        }
        self.grade(start, 2, level, start);

        // Whatever the noise did not provide, make: a small lake...
        if needs_lake {
            let c = self.pick_open_ground(start, 6, rng);
            for h in c.spiral(1) {
                self.set(h, Terrain::Water, SEA_LEVEL - 1);
            }
            for h in c.ring(2) {
                // Leave the start pad alone.
                if h.distance(start) > 2 {
                    self.set(h, Terrain::Beach, SEA_LEVEL);
                }
            }
            self.grade(c, 2, SEA_LEVEL, start);
        }
        // ...and an iron ore field.
        if !self.near(start, Self::is_ore_site) {
            let c = self.pick_open_ground(start, 5, rng);
            for h in c.spiral(1) {
                if h.distance(start) > 2
                    && let Some(t) = self.get_mut(h)
                    && !t.terrain.is_water()
                {
                    if !t.terrain.buildable() {
                        t.terrain = Terrain::Plains;
                    }
                    t.ore = true;
                }
            }
        }
        start
    }

    fn set(&mut self, h: Hex, terrain: Terrain, level: u8) {
        if let Some(t) = self.get_mut(h) {
            *t = Tile { terrain, level, ore: false, ..*t };
        }
    }

    /// Slope the land around a flat area gently (one level per tile), so the
    /// area stays reachable. Leaves water and the pad around `keep` alone.
    fn grade(&mut self, centre: Hex, radius: i32, level: u8, keep: Hex) {
        for step in 1..=6u8 {
            let (low, high) = (level.saturating_sub(step).max(SEA_LEVEL), level + step);
            for h in centre.ring(radius + step as i32) {
                if h.distance(keep) > 2
                    && let Some(t) = self.get_mut(h)
                    && !t.terrain.is_water()
                    && !(low..=high).contains(&t.level)
                {
                    t.level = t.level.clamp(low, high);
                    if t.terrain.ground_cost().is_none() {
                        t.terrain = Terrain::Hills;
                    }
                }
            }
        }
    }

    /// The tile `r` steps from `from` with the most dry, reachable land around
    /// it, chosen at random among equals.
    fn pick_open_ground(&self, from: Hex, r: i32, rng: &mut StdRng) -> Hex {
        let reach: std::collections::HashSet<Hex> = self.reachable(from).into_iter().collect();
        let open = |h: &Hex| h.spiral(2).iter().filter(|n| reach.contains(n)).count();
        let ring = from.ring(r);
        let most = ring.iter().map(open).max().unwrap_or(0);
        let picks: Vec<Hex> = ring.into_iter().filter(|h| open(h) == most).collect();
        picks[rng.random_range(0..picks.len())]
    }

    /// Render the map to an RGBA image, `px_per_unit` pixels per world unit.
    /// Used for the minimap and `--map-preview`.
    pub fn to_rgba(&self, px: u32, py: u32) -> Vec<u8> {
        let size = self.world_size() + Vec2::splat(2.0);
        let mut out = Vec::with_capacity((px * py * 4) as usize);
        for y in 0..py {
            for x in 0..px {
                let p = Vec2::new(
                    (x as f32 + 0.5) / px as f32 * size.x - 1.0,
                    (y as f32 + 0.5) / py as f32 * size.y - 1.0,
                );
                let h = Hex::from_plane(p);
                let rgb = match self.get(h) {
                    Some(t) => {
                        let mut c = t.terrain.color(self.biome);
                        let light = 0.75 + 0.06 * (t.level as f32 - SEA_LEVEL as f32).clamp(-3.0, 5.0)
                            + t.shade * 0.03;
                        if t.ore {
                            c = [0.85, 0.33, 0.12];
                        }
                        c.map(|v| (v * light).clamp(0.0, 1.0))
                    }
                    None => Terrain::DeepWater.color(self.biome).map(|v| v * 0.6),
                };
                out.extend_from_slice(&[
                    (rgb[0] * 255.0) as u8,
                    (rgb[1] * 255.0) as u8,
                    (rgb[2] * 255.0) as u8,
                    255,
                ]);
            }
        }
        out
    }
}

fn classify(e: f64, m: f64, ore: f64, shade: f32) -> Tile {
    use Terrain::*;
    let terrain = if e < 0.30 {
        DeepWater
    } else if e < 0.40 {
        Water
    } else if e < 0.43 {
        Beach
    } else if e < 0.64 {
        if m > 0.58 { Forest } else { Plains }
    } else if e < 0.74 {
        if m > 0.66 { Forest } else { Hills }
    } else if e < 0.85 {
        Mountain
    } else {
        Peak
    };
    // Terraces: wide steps on the lowlands, steeper in the mountains.
    let level = match terrain {
        DeepWater => 1 + ((e / 0.30) * 2.0).clamp(0.0, 1.99) as u8,
        Water => SEA_LEVEL - 1,
        Beach => SEA_LEVEL,
        _ => SEA_LEVEL + 1 + (((e - 0.43) / 0.085).max(0.0) as u8) + if e > 0.74 { ((e - 0.74) / 0.04) as u8 } else { 0 },
    };
    let ore = ore > 0.52 && matches!(terrain, Plains | Beach | Hills);
    Tile { terrain, level, ore, shade }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic() {
        let a = GameMap::generate(MapSettings::new(42));
        let b = GameMap::generate(MapSettings::new(42));
        assert_eq!(a.biome, b.biome);
        assert_eq!(a.start, b.start);
        for ((ha, ta), (hb, tb)) in a.iter().zip(b.iter()) {
            assert_eq!(ha, hb);
            assert_eq!(ta.terrain, tb.terrain);
            assert_eq!(ta.level, tb.level);
        }
    }

    /// The promise to the player: from the first Command Hub you can always
    /// reach a pump site and a mine site, on ground connected to the start.
    #[test]
    fn every_start_has_flat_ground_water_and_ore() {
        let check = |seed: u64| {
            let map = GameMap::generate(MapSettings::new(seed));
            let level = map.get(map.start).unwrap().level;
            for h in map.start.spiral(1) {
                let t = map.get(h).unwrap();
                assert!(t.terrain.buildable() && t.level == level, "seed {seed}: start not flat");
            }
            let reach: std::collections::HashSet<Hex> = map.reachable(map.start).into_iter().collect();
            assert!(reach.len() > 150, "seed {seed}: tiny island");
            assert!(map.near(map.start, |m, h| m.is_shore(h) && reach.contains(&h)), "seed {seed}: no water");
            assert!(map.near(map.start, |m, h| m.is_ore_site(h) && reach.contains(&h)), "seed {seed}: no ore");
        };
        std::thread::scope(|s| {
            for part in 0..4 {
                s.spawn(move || (0..60).for_each(|i| check(i * 4 + part)));
            }
        });
    }

    /// Even with nothing useful around, the start gets a lake and ore.
    #[test]
    fn barren_land_is_given_water_and_ore() {
        for seed in 0..10 {
            let mut map = GameMap::generate(MapSettings::new(seed));
            for t in &mut map.tiles {
                *t = Tile { terrain: Terrain::Plains, level: SEA_LEVEL + 3, ore: false, shade: 0.0 };
            }
            let start = map.prepare_start(&mut StdRng::seed_from_u64(seed));
            let reach: std::collections::HashSet<Hex> = map.reachable(start).into_iter().collect();
            assert!(map.near(start, |m, h| m.is_shore(h) && reach.contains(&h)), "seed {seed}");
            assert!(map.near(start, |m, h| m.is_ore_site(h) && reach.contains(&h)), "seed {seed}");
        }
    }

    #[test]
    fn map_has_a_mix_of_terrain() {
        let map = GameMap::generate(MapSettings::new(7));
        let count = |k: Terrain| map.iter().filter(|(_, t)| t.terrain == k).count();
        assert!(count(Terrain::DeepWater) > 100);
        assert!(count(Terrain::Plains) > 100);
        assert!(count(Terrain::Hills) + count(Terrain::Mountain) > 20);
    }
}
