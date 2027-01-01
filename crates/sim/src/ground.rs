//! The smooth ground surface behind the hex rules: a height grid blended from
//! the tiles, and the mix of ground materials at each point.

use crate::hex::Hex;
use crate::houses::City;
use crate::map::{Biome, GameMap, LEVEL_HEIGHT, Terrain, WATER_Y};
use glam::Vec2;
use noise::{NoiseFn, Perlin};

/// Grid spacing in world units.
pub const CELL: f32 = 0.25;
/// How far the grid reaches past the outermost tiles.
pub const MARGIN: f32 = 6.0;

/// How far from its middle a road is known about.
pub const ROAD_REACH: f32 = 1.2;

/// Ground materials, in the order of the texture array layers.
/// The last two are for cities, which have them in place of snow and hardpan.
pub const LAYERS: [&str; 10] = ["grass", "steppe", "forest", "sand", "gravel", "rock", "snow", "hardpan", "paving", "rubble"];
const GRASS: usize = 0;
const STEPPE: usize = 1;
const FOREST: usize = 2;
const SAND: usize = 3;
const GRAVEL: usize = 4;
const ROCK: usize = 5;
const SNOW: usize = 6;
const HARDPAN: usize = 7;
const PAVING: usize = SNOW;
const RUBBLE: usize = HARDPAN;

/// The same as `ROAD_REACH` for the streets of a city. What is as far as `STREET` from
/// the middle is beside it.
const STREET_REACH: f32 = 2.4;

#[derive(Clone, Debug, Default)]
pub struct Ground {
    pub nx: usize,
    pub nz: usize,
    pub heights: Vec<f32>,
    /// Layer weights per grid point, 0..=255.
    pub layers: Vec<[u8; 8]>,
    /// Iron ore showing at the surface, 0..1.
    pub ore: Vec<f32>,
    /// Roads: how near the middle of one is, from 0 at `ROAD_REACH` to 1, and how
    /// worn it is there.
    pub roads: Vec<[f32; 2]>,
}

/// Height of a tile's centre, and how strongly rocky relief shows there.
fn tile_shape(terrain: Terrain, level: u8) -> (f32, f32) {
    let h = level as f32 * LEVEL_HEIGHT;
    match terrain {
        Terrain::DeepWater => (h - 0.9, 0.0),
        Terrain::Water => (h - 0.08, 0.0),
        Terrain::Beach | Terrain::Plains | Terrain::House | Terrain::Ruin | Terrain::Landmark | Terrain::Objective => (h, 0.0),
        Terrain::Forest => (h, 0.08),
        Terrain::Hills => (h + 0.08, 0.3),
        Terrain::Mountain => (h + 0.7, 1.15),
        Terrain::Peak => (h + 1.9, 1.7),
    }
}

/// Material mix for a tile. `n` is slow noise in -1..1 to vary it.
fn tile_layers(biome: Biome, terrain: Terrain, n: f32) -> [f32; 8] {
    let mut w = [0.0; 8];
    let patch = ((n + 0.15) * 2.2).clamp(0.0, 1.0);
    let mut put = |l: usize, v: f32| w[l] += v;
    use Terrain::*;
    match (biome, terrain) {
        (Biome::Tundra, Water | DeepWater | Beach) => put(GRAVEL, 1.0),
        (Biome::Moon, Water | DeepWater | Beach) => put(SAND, 1.0),
        (Biome::City, Beach) => { put(PAVING, 0.65); put(GRAVEL, 0.35) }
        (_, Water | DeepWater | Beach) => put(SAND, 1.0),

        // Trodden ground, which runs out into the streets.
        (Biome::Alpine, House | Landmark) => { put(GRAVEL, 0.75); put(HARDPAN, 0.25) }
        (Biome::Desert, House | Landmark) => { put(HARDPAN, 0.8); put(SAND, 0.2) }
        (Biome::Tundra, House | Landmark) => { put(GRAVEL, 0.65); put(SNOW, 0.35) }
        (Biome::Moon, House | Landmark) => { put(HARDPAN, 0.25); put(GRAVEL, 0.75) }

        (Biome::City, House | Landmark) => put(PAVING, 1.0),
        (Biome::City, Ruin) => { put(RUBBLE, 0.85); put(PAVING, 0.15) }
        (Biome::City, Plains | Objective) => { put(PAVING, 1.0 - patch * 0.6); put(RUBBLE, patch * 0.35); put(STEPPE, patch * 0.25) }
        (Biome::City, Forest) => { put(GRASS, 0.75); put(FOREST, 0.25) }
        (Biome::City, Hills) => { put(RUBBLE, 0.6); put(GRAVEL, 0.4) }
        (Biome::Alpine, Ruin) => put(GRAVEL, 1.0),
        (Biome::Desert, Ruin) => { put(HARDPAN, 0.4); put(GRAVEL, 0.6) }
        (Biome::Tundra, Ruin) => { put(GRAVEL, 0.85); put(SNOW, 0.15) }
        (Biome::Moon, Ruin) => put(GRAVEL, 1.0),

        (Biome::Alpine, Plains | Objective) => { put(GRASS, 1.0 - patch * 0.55); put(STEPPE, patch * 0.55) }
        (Biome::Alpine, Forest) => { put(FOREST, 0.8); put(GRASS, 0.2) }
        (Biome::Alpine, Hills) => { put(STEPPE, 0.5); put(GRAVEL, 0.25 + patch * 0.3); put(GRASS, 0.3) }

        (Biome::Desert, Plains | Objective) => { put(HARDPAN, 1.0 - patch); put(SAND, patch) }
        (Biome::Desert, Forest) => { put(STEPPE, 0.8); put(SAND, 0.2) }
        (Biome::Desert, Hills) => { put(GRAVEL, 0.6); put(HARDPAN, 0.4) }

        (Biome::Tundra, Plains | Objective) => { put(SNOW, 1.0 - patch * 0.7); put(STEPPE, patch * 0.7) }
        (Biome::Tundra, Forest) => { put(SNOW, 0.6); put(FOREST, 0.4) }
        (Biome::Tundra, Hills) => { put(SNOW, 0.45); put(GRAVEL, 0.55) }

        (Biome::Moon, Plains | Objective) => { put(SAND, 0.75 - patch * 0.45); put(GRAVEL, 0.25 + patch * 0.45) }
        (Biome::Moon, Forest) => { put(GRAVEL, 0.7); put(SAND, 0.3) }
        (Biome::Moon, Hills) => { put(GRAVEL, 0.7); put(ROCK, 0.3) }

        (Biome::Tundra, Mountain) => { put(ROCK, 0.6); put(SNOW, 0.4) }
        (_, Mountain) => { put(ROCK, 0.8); put(GRAVEL, 0.2) }
        (Biome::Alpine | Biome::Tundra, Peak) => { put(SNOW, 0.85); put(ROCK, 0.15) }
        (_, Peak) => put(ROCK, 1.0),
    }
    w
}

impl Ground {
    /// Show again how much ore there is around some tiles: `shows` goes from 0 to 1.
    pub fn stain(&mut self, seed: u64, tiles: &[Hex], shows: impl Fn(Hex) -> f32) {
        let noise = Noise::new(seed as u32);
        let mut points = std::collections::BTreeSet::new();
        for h in tiles {
            // As far as a tile counts, and a little for the bends.
            let (lo, hi) = (h.to_plane() - Vec2::splat(4.5 - MARGIN), h.to_plane() + Vec2::splat(4.5 + MARGIN));
            let (lo, hi) = ((lo / CELL).max(Vec2::ZERO).as_usizevec2(), (hi / CELL).as_usizevec2());
            for z in lo.y..=hi.y.min(self.nz - 1) {
                points.extend((lo.x..=hi.x.min(self.nx - 1)).map(|x| z * self.nx + x));
            }
        }
        for i in points {
            let p = Vec2::new((i % self.nx) as f32, (i / self.nx) as f32) * CELL - Vec2::splat(MARGIN);
            let q = bend(&noise, p);
            let (mut ore, mut all) = (0.0, 0.0);
            for h in Hex::from_plane(p).spiral(2) {
                let w = weight(q, h.to_plane());
                all += w;
                ore += w * shows(h);
            }
            self.ore[i] = ore / all;
        }
    }

    pub fn build(map: &GameMap) -> Ground {
        let size = map.world_size() + Vec2::splat(MARGIN * 2.0);
        let nx = (size.x / CELL).ceil() as usize + 1;
        let nz = (size.y / CELL).ceil() as usize + 1;
        let rows = std::thread::available_parallelism().map_or(1, |n| n.get()).min(8);
        let per = nz.div_ceil(rows);

        // Rows are independent, so share them between threads.
        let parts: Vec<Vec<(f32, [f32; 8], f32)>> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..rows)
                .map(|k| {
                    s.spawn(move || {
                        let noise = Noise::new(map.seed as u32);
                        let mut out = Vec::with_capacity(per * nx);
                        for z in k * per..((k + 1) * per).min(nz) {
                            for x in 0..nx {
                                let p = Vec2::new(x as f32, z as f32) * CELL - Vec2::splat(MARGIN);
                                out.push(sample(map, &noise, p));
                            }
                        }
                        out
                    })
                })
                .collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        let points: Vec<_> = parts.into_iter().flatten().collect();

        let mut g = Ground {
            nx,
            nz,
            heights: points.iter().map(|p| p.0).collect(),
            ore: points.iter().map(|p| p.2).collect(),
            layers: vec![],
            roads: vec![[0.0; 2]; nx * nz],
        };
        g.lay_roads(map);
        // Steep ground sheds its soil: show rock.
        g.layers = points
            .iter()
            .enumerate()
            .map(|(i, (_, w, _))| {
                let n = g.normal_at_index(i % nx, i / nx);
                let steep = smooth(0.80, 0.62, n.y);
                let total: f32 = w.iter().sum::<f32>().max(1e-3);
                std::array::from_fn(|l| {
                    let v = w[l] / total * (1.0 - steep) + if l == ROCK { steep } else { 0.0 };
                    (v * 255.0).round() as u8
                })
            })
            .collect();
        g
    }

    /// In a city `roads` has how near the middle of a street is in the same way, and then
    /// 1 where it runs along a row, 3 along a column, and 2 where two of them cross.
    fn lay_streets(&mut self, map: &GameMap, city: &City) {
        let near = |lines: &mut dyn Iterator<Item = f32>, at: f32| lines.map(|m| (at - m).abs()).fold(9.0, f32::min);
        for i in 0..self.nx * self.nz {
            let p = Vec2::new((i % self.nx) as f32, (i / self.nx) as f32) * CELL - Vec2::splat(MARGIN);
            let h = Hex::from_plane(p);
            let Some(t) = map.get(h) else { continue };
            let across = near(&mut city.columns.iter().map(|l| City::middle_of_column(*l)), p.x);
            let along = near(&mut city.rows.iter().map(|l| City::middle_of_row(*l)), p.y);
            let far = across.min(along);
            // It ends at the water, and at cliffs.
            if far >= STREET_REACH || t.terrain.is_water() || t.terrain == Terrain::Beach || t.ramp || t.terrain.ground_cost().is_none() && city.block(h).is_none() || !map.cliffs(h).is_empty() {
                continue;
            }
            let kind = if across.max(along) < 1.9 { 2.0 } else if along < across { 1.0 } else { 3.0 };
            self.roads[i] = [1.0 - far / STREET_REACH, kind];
        }
    }

    fn lay_roads(&mut self, map: &GameMap) {
        if let Some(city) = &map.city {
            return self.lay_streets(map, city);
        }
        for r in &map.roads {
            let (a, b) = (r.from.to_plane(), r.to.to_plane());
            let grid = |p: Vec2| ((p + MARGIN) / CELL).max(Vec2::ZERO).as_uvec2();
            let (lo, hi) = (grid(a.min(b) - ROAD_REACH), grid(a.max(b) + ROAD_REACH));
            for z in lo.y as usize..=(hi.y as usize + 1).min(self.nz - 1) {
                for x in lo.x as usize..=(hi.x as usize + 1).min(self.nx - 1) {
                    let p = Vec2::new(x as f32, z as f32) * CELL - Vec2::splat(MARGIN);
                    let k = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
                    let near = 1.0 - p.distance(a.lerp(b, k)) / ROAD_REACH;
                    let there = &mut self.roads[z * self.nx + x];
                    if near > there[0] {
                        *there = [near, r.wear[0] + (r.wear[1] - r.wear[0]) * k];
                    }
                }
            }
        }
    }

    fn at(&self, x: isize, z: isize) -> f32 {
        let x = x.clamp(0, self.nx as isize - 1) as usize;
        let z = z.clamp(0, self.nz as isize - 1) as usize;
        self.heights[z * self.nx + x]
    }

    /// Bilinear height at a plane position.
    pub fn height(&self, p: Vec2) -> f32 {
        if self.heights.is_empty() {
            return 0.0;
        }
        let g = (p + Vec2::splat(MARGIN)) / CELL;
        let (x, z) = (g.x.floor(), g.y.floor());
        let (fx, fz) = (g.x - x, g.y - z);
        let (x, z) = (x as isize, z as isize);
        let a = self.at(x, z) * (1.0 - fx) + self.at(x + 1, z) * fx;
        let b = self.at(x, z + 1) * (1.0 - fx) + self.at(x + 1, z + 1) * fx;
        a * (1.0 - fz) + b * fz
    }

    /// Level a building site: flat at `y` out to `radius`, easing back into the
    /// surrounding ground just beyond it.
    pub fn flatten(&mut self, centre: Vec2, radius: f32, y: f32) {
        const EASE: f32 = 0.6;
        let reach = Vec2::splat(radius + EASE);
        let lo = ((centre - reach + MARGIN) / CELL).floor().max(Vec2::ZERO).as_uvec2();
        let hi = ((centre + reach + MARGIN) / CELL).ceil().max(Vec2::ZERO).as_uvec2();
        for z in lo.y as usize..=(hi.y as usize).min(self.nz - 1) {
            for x in lo.x as usize..=(hi.x as usize).min(self.nx - 1) {
                let p = Vec2::new(x as f32, z as f32) * CELL - Vec2::splat(MARGIN);
                let k = smooth(radius + EASE, radius, p.distance(centre));
                let h = &mut self.heights[z * self.nx + x];
                *h += (y - *h) * k;
            }
        }
    }

    pub fn normal_at_index(&self, x: usize, z: usize) -> glam::Vec3 {
        let (x, z) = (x as isize, z as isize);
        let dx = self.at(x - 1, z) - self.at(x + 1, z);
        let dz = self.at(x, z - 1) - self.at(x, z + 1);
        glam::Vec3::new(dx, 2.0 * CELL, dz).normalize()
    }

    pub fn normal(&self, p: Vec2) -> glam::Vec3 {
        let e = 0.3;
        let dx = self.height(p - Vec2::X * e) - self.height(p + Vec2::X * e);
        let dz = self.height(p - Vec2::Y * e) - self.height(p + Vec2::Y * e);
        glam::Vec3::new(dx, 2.0 * e, dz).normalize()
    }
}

struct Noise {
    warp: Perlin,
    relief: Perlin,
    patch: Perlin,
}

impl Noise {
    fn new(seed: u32) -> Self {
        Self { warp: Perlin::new(seed ^ 0xa1), relief: Perlin::new(seed ^ 0xb2), patch: Perlin::new(seed ^ 0xc3) }
    }

    fn get(n: &Perlin, p: Vec2, f: f32) -> f32 {
        n.get([(p.x * f) as f64 + 13.7, (p.y * f) as f64 + 71.3]) as f32
    }

    /// Ridged fractal noise, about -0.5..0.5, for mountains and rough hills.
    fn ridges(&self, p: Vec2) -> f32 {
        let (mut sum, mut amp, mut f) = (0.0, 0.5, 0.33);
        for _ in 0..5 {
            sum += amp * (1.0 - 2.0 * Self::get(&self.relief, p, f).abs());
            amp *= 0.48;
            f *= 2.13;
        }
        sum - 0.42
    }
}

/// Bowls with raised rims in three sizes, for the moon.
fn craters(seed: u32, p: Vec2) -> f32 {
    let mut sum = 0.0;
    for (i, (cell, share)) in [(11.0f32, 0.55f32), (5.0, 0.5), (2.6, 0.45)].into_iter().enumerate() {
        let home = (p / cell).floor();
        for (dx, dz) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x as f32, z as f32))) {
            let at = home + Vec2::new(dx, dz);
            // Numbers in 0..1 for this cell.
            let mut n = seed ^ (at.x as i32 as u32).wrapping_mul(0x9e37_79b1) ^ (at.y as i32 as u32).wrapping_mul(0x85eb_ca77) ^ (i as u32) << 7;
            let mut next = || {
                n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
                n = (n ^ n >> 12).wrapping_mul(0x297a_2d39);
                n ^= n >> 15;
                n as f32 / u32::MAX as f32
            };
            if next() > share {
                continue;
            }
            let centre = (at + 0.5 + 0.5 * (Vec2::new(next(), next()) - 0.5)) * cell;
            let radius = cell * (0.17 + 0.13 * next());
            let d = p.distance(centre) / radius;
            if d < 1.6 {
                let bowl = -0.34 * (1.0 - (d * d).min(1.0));
                let rim = 0.13 * (-((d - 1.0) / 0.2).powi(2)).exp();
                sum += (bowl + rim) * radius.min(2.0);
            }
        }
    }
    sum
}

/// Where the blend of tiles is looked up, so that borders wander instead of tracing hexagons.
fn bend(noise: &Noise, p: Vec2) -> Vec2 {
    p + 0.42 * Vec2::new(Noise::get(&noise.warp, p, 0.55), Noise::get(&noise.warp, p + Vec2::splat(40.0), 0.55))
        + 0.16 * Vec2::new(Noise::get(&noise.warp, p, 1.7), Noise::get(&noise.warp, p - Vec2::splat(40.0), 1.7))
}

/// How much a tile with its middle there counts for in the blend.
fn weight(q: Vec2, c: Vec2) -> f32 {
    (-(q - c).length_squared() / (2.0 * 0.62 * 0.62)).exp()
}

fn sample(map: &GameMap, noise: &Noise, p: Vec2) -> (f32, [f32; 8], f32) {
    let q = bend(noise, p);
    let n = Noise::get(&noise.patch, p, 0.13) + 0.5 * Noise::get(&noise.patch, p, 0.5);
    let centre = Hex::from_plane(p);
    // High ground is blended apart from the rest, so that it ends in a cliff.
    let (mut high, mut hhigh) = (0.0, 0.0);
    // Sharper than the rest, or a corner between cliffs would fill up.
    let (mut near, mut near_high) = (0.0, 0.0);
    let (mut hsum, mut hw, mut relief) = (0.0, 0.0, 0.0);
    let (mut layers, mut ore) = ([0.0f32; 8], 0.0);
    for h in centre.spiral(2) {
        let c = h.to_plane();
        let (terrain, level, has_ore, top) =
            map.get(h).map_or((Terrain::DeepWater, 1, false, false), |t| (t.terrain, t.level, t.ore, t.high));
        let w = weight(q, c);
        let (height, rough) = tile_shape(terrain, level);
        let sharp = (-(q - c).length_squared() / (2.0 * 0.44 * 0.44)).exp();
        near += sharp;
        if top {
            near_high += sharp;
            high += w;
            hhigh += w * height;
        } else {
            hsum += w * height;
        }
        relief += w * rough;
        hw += w;
        for (sum, v) in layers.iter_mut().zip(tile_layers(map.biome, terrain, n)) {
            *sum += v * w;
        }
        if has_ore {
            ore += w;
        }
    }
    let bumps = 0.03 * Noise::get(&noise.relief, p, 0.9);
    let low = hw - high;
    let (foot, top) = (if low > 1e-6 { hsum / low } else { 0.0 }, if high > 1e-6 { hhigh / high } else { 0.0 });
    let part = near_high / near;
    let mut height = foot + (top - foot) * part;
    if part > 1e-4 && part < 0.9999 {
        // The more there is between them, the steeper, and the rockier the face of it.
        let drop = ((top - foot) / (2.5 * LEVEL_HEIGHT) - 0.4).clamp(0.0, 1.0);
        let wall = smooth(0.34, 0.66, part + 0.22 * drop * noise.ridges(p * 1.7));
        height = foot + (top - foot) * (part + (wall - part) * drop);
        height += drop * 4.0 * wall * (1.0 - wall) * 0.3 * noise.ridges(p * 2.3 + 9.0);
    }
    height += relief / hw * noise.ridges(p) + bumps;
    if map.biome == Biome::Moon {
        // Fading out towards the water, cliffs and where somebody starts.
        let start = map.starts.iter().map(|s| s.to_plane().distance(p)).fold(f32::MAX, f32::min);
        let dug = height + craters(map.seed as u32, p) * smooth(WATER_Y + 0.1, WATER_Y + 0.6, height) * smooth(2.8, 4.5, start) * smooth(0.02, 0.0, high.min(low) / hw);
        // None is so deep that it fills with water.
        height = dug.max(height.min(WATER_Y + 0.15));
    }
    // However deep the water next door, land you can build on stays dry.
    if map.get(centre).is_some_and(|t| t.terrain.buildable()) {
        height = height.max(WATER_Y + 0.07 - 0.35 * (p.distance(centre.to_plane()) - 0.5).max(0.0));
    }
    (height, layers, ore / hw)
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapSettings;

    #[test]
    fn surface_agrees_with_the_tiles() {
        let map = GameMap::generate(MapSettings::new(7));
        let (mut wet, mut total) = (0, 0);
        for (h, t) in map.iter() {
            let y = map.height_at(h.to_plane());
            if t.terrain.buildable() {
                assert!(y > WATER_Y, "{:?} at {h:?} is under water: {y}", t.terrain);
            }
            if t.terrain.is_water() {
                total += 1;
                wet += i32::from(y < WATER_Y);
            }
        }
        assert!(wet as f32 > total as f32 * 0.97, "{wet}/{total} water tiles under water");
    }

    #[test]
    fn flattening_only_touches_the_site() {
        let mut map = GameMap::generate(MapSettings::new(3));
        let (c, before) = (map.start().to_plane(), map.ground.clone());
        map.ground.flatten(c, 2.4, 3.0);
        assert!((map.height_at(c + Vec2::new(2.0, 0.0)) - 3.0).abs() < 1e-4);
        let far = c + Vec2::new(0.0, 4.0);
        assert_eq!(map.height_at(far), before.height(far));
    }

    /// Buildings need ground flat enough that their base plates cover the bumps.
    #[test]
    fn start_pad_is_flat() {
        for seed in 0..12 {
            let map = GameMap::generate(MapSettings::new(seed));
            let c = map.start().to_plane();
            let mid = map.height_at(c);
            for i in 0..24 {
                let a = i as f32 / 24.0 * std::f32::consts::TAU;
                let y = map.height_at(c + Vec2::from_angle(a) * 2.2);
                assert!((y - mid).abs() < 0.2, "seed {seed}: {y} vs {mid}");
            }
        }
    }

    #[test]
    fn layer_weights_are_normalised() {
        let map = GameMap::generate(MapSettings::new(3));
        assert_eq!(map.ground.layers.len(), map.ground.nx * map.ground.nz);
        for w in &map.ground.layers {
            let sum: u32 = w.iter().map(|v| *v as u32).sum();
            assert!((250..=260).contains(&sum), "{w:?}");
        }
    }

    #[test]
    fn ore_fades_only_where_it_is_dug() {
        let map = GameMap::generate(MapSettings::new(7));
        let tile = map.iter().find(|(h, t)| t.ore && h.spiral(1).iter().all(|n| map.contains(*n))).unwrap().0;
        let there = |h: Hex| map.get(h).is_some_and(|t| t.ore);
        let mut same = map.ground.clone();
        same.stain(map.seed, &[tile], |h| if there(h) { 1.0 } else { 0.0 });
        assert!(same.ore.iter().zip(&map.ground.ore).all(|(a, b)| (a - b).abs() < 1e-5), "nothing changed");
        let mut dug = map.ground.clone();
        dug.stain(map.seed, &[tile], |h| if there(h) && h != tile { 1.0 } else { 0.0 });
        let sum = |g: &Ground| g.ore.iter().sum::<f32>();
        assert!(sum(&dug) < sum(&map.ground) - 1.0);
        for (i, _) in dug.ore.iter().zip(&map.ground.ore).enumerate().filter(|(_, (a, b))| (*a - *b).abs() > 1e-3) {
            let p = Vec2::new((i % dug.nx) as f32, (i / dug.nx) as f32) * CELL - Vec2::splat(MARGIN);
            assert!(p.distance(tile.to_plane()) < 4.5, "{p}");
        }
    }
}
