//! Procedural terrain: fractal Perlin elevation and moisture, an island falloff,
//! and iron ore deposits. The rules work on hex tiles with whole height levels;
//! `ground.rs` turns them into the smooth surface that gets drawn.
//! Pure data, no Bevy, so it can be tested and previewed headless.

use crate::texts::text;
use crate::ground::Ground;
use crate::houses::City;
use crate::hex::{DIRECTIONS, HEX_WIDTH, Hex};
use crate::landmark::Landmark;
use crate::proto::clean;
use crate::tech::{BuildingDef, Footprint};
use crate::units::Kind;
use glam::Vec2;
use noise::{Fbm, MultiFractal, NoiseFn, Perlin};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha12Rng;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

/// World-space height of one level.
pub const LEVEL_HEIGHT: f32 = 0.32;
/// So many levels more from one tile to the next make a cliff. Whoever is so much
/// higher than others has the better of them.
pub const CLIFF: i32 = 3;
/// How many levels high ground is above the land around it.
const RISE: u8 = 5;
/// The start is guaranteed water and ore this many hexes away: clear of the
/// Command Hub, inside its build radius.
pub const NEARBY: std::ops::RangeInclusive<i32> = 3..=7;
/// Starts further apart than this, in hexes, are no better for it.
const FAR: i32 = 46;
/// Most players in a match.
pub const MOST_PLAYERS: u8 = 8;
/// How far apart further starts have to be.
const APART: i32 = 20;
/// How far away a town's middle is from every start and other town, at least. It
/// reaches six hexes from there.
const TOWN_AWAY: i32 = 13;
/// High ground keeps so far away from where players start.
const CLEAR: i32 = 10;
/// Levels below this are under water.
pub const SEA_LEVEL: u8 = 4;
/// Height of the water surface.
pub const WATER_Y: f32 = (SEA_LEVEL as f32 - 0.35) * LEVEL_HEIGHT;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Biome {
    #[default]
    Alpine,
    Desert,
    Tundra,
    Moon,
    City,
}

impl Biome {
    pub const ALL: [Biome; 5] = [Biome::Alpine, Biome::Desert, Biome::Tundra, Biome::Moon, Biome::City];

    pub fn name(self) -> &'static str {
        match self {
            Biome::Alpine => "Alpine",
            Biome::Desert => "Desert",
            Biome::Tundra => "Tundra",
            Biome::Moon => "Moon",
            Biome::City => "City",
        }
    }

    /// What it is called in the menus. [`Self::name`] is its word in commands and seeds.
    pub fn title(self) -> &'static str {
        match self {
            Biome::Alpine => text("places.alpine"),
            Biome::Desert => text("places.desert"),
            Biome::Tundra => text("places.tundra"),
            Biome::Moon => text("places.moon"),
            Biome::City => text("places.city"),
        }
    }

    pub fn parse(name: &str) -> Option<Biome> {
        // What the moon was called in older seeds.
        let name = if name.eq_ignore_ascii_case("alien") { "moon" } else { name };
        Biome::ALL.into_iter().find(|b| b.name().eq_ignore_ascii_case(name))
    }

    /// Shift applied to moisture: deserts are dry, alpine is lush.
    fn moisture_bias(self) -> f64 {
        match self {
            Biome::Alpine => 0.06,
            Biome::Desert => -0.14,
            Biome::Tundra => -0.02,
            Biome::Moon => 0.04,
            Biome::City => 0.0,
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
    /// A house, which infantry can go into.
    House,
    /// What is left of one. Infantry finds cover in it, and nothing drives through.
    Ruin,
    /// Under one of the tech buildings, which are always there.
    Landmark,
    /// An objective, in a match for territory.
    Objective,
}

impl Terrain {
    pub fn name(self) -> &'static str {
        match self {
            Terrain::DeepWater => text("places.deep_water"),
            Terrain::Water => text("places.shallows"),
            Terrain::Beach => text("places.beach"),
            Terrain::Plains => text("places.plains"),
            Terrain::Forest => text("places.forest"),
            Terrain::Hills => text("places.hills"),
            Terrain::Mountain => text("places.mountain"),
            Terrain::Peak => text("places.peak"),
            Terrain::House => text("places.house"),
            Terrain::Ruin => text("places.ruin"),
            Terrain::Landmark => text("places.tech_building"),
            Terrain::Objective => text("places.objective"),
        }
    }

    pub fn is_water(self) -> bool {
        matches!(self, Terrain::DeepWater | Terrain::Water)
    }

    /// Movement cost for ground vehicles; `None` is impassable.
    pub fn ground_cost(self) -> Option<f32> {
        match self {
            Terrain::Beach | Terrain::Plains | Terrain::Objective => Some(1.0),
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
            (Moon, DeepWater) => [30, 36, 46],
            (Moon, Water) => [62, 72, 84],
            (_, DeepWater) => [38, 70, 130],
            (Tundra, Water) => [90, 130, 165],
            (_, Water) => [70, 125, 175],

            (Alpine, Beach) => [196, 180, 130],
            (Alpine, Plains) => [98, 148, 70],
            (Alpine, Forest) => [62, 110, 52],
            (Alpine, Hills) => [120, 128, 80],
            (Alpine, Mountain) => [112, 104, 96],
            (Alpine, House) => [96, 84, 88],
            (Desert, House) => [240, 214, 170],
            (Tundra, House) => [70, 96, 140],
            (Moon, House) => [214, 210, 196],
            (City, House) => [66, 72, 86],
            (City, Ruin) => [96, 84, 74],
            (_, Ruin) => [92, 82, 74],
            (City, Beach) => [150, 146, 138],
            (City, Plains) => [150, 150, 146],
            (City, Forest) => [70, 104, 56],
            (City, Hills) => [126, 122, 112],
            (City, Mountain | Peak) => [108, 104, 100],
            (_, Landmark) => [120, 112, 104],
            (_, Objective) => [236, 196, 84],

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

            (Moon, Beach) => [150, 149, 146],
            (Moon, Plains) => [138, 137, 134],
            (Moon, Forest) => [104, 103, 102],
            (Moon, Hills) => [122, 121, 119],
            (Moon, Mountain) => [84, 84, 85],
            (Moon, Peak) => [190, 190, 188],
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
    /// On top of high ground, which ends in cliffs.
    pub high: bool,
    /// Part of a way up to some.
    pub ramp: bool,
    /// Small per-tile brightness jitter, -1..1.
    pub shade: f32,
}

impl Tile {
    /// Its level for comparing heights, in which beaches and the sea are all the same.
    fn step(&self) -> u8 {
        self.level.max(SEA_LEVEL + 1)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MapSettings {
    pub seed: u64,
    pub width: i32,
    pub height: i32,
    /// Force a biome instead of picking one from the seed.
    pub biome: Option<Biome>,
    /// How many players it has to have room for. Small ones may have more starts to choose from.
    pub starts: usize,
}

/// How large a map is. That goes by how many are to play on it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    #[default]
    Small,
    Medium,
    Large,
}

impl Size {
    /// The smallest with room for so many.
    pub fn with_room(players: u8) -> Size {
        match players {
            0..=2 => Size::Small,
            3..=4 => Size::Medium,
            _ => Size::Large,
        }
    }

    /// The most who can play on it.
    pub fn players(self) -> u8 {
        match self {
            Size::Small => 2,
            Size::Medium => 4,
            Size::Large => MOST_PLAYERS,
        }
    }

    /// Hexes from one edge to the other.
    pub fn side(self) -> i32 {
        match self {
            Size::Small => 72,
            Size::Medium => 100,
            Size::Large => 140,
        }
    }
}

impl MapSettings {
    pub fn new(seed: u64) -> Self {
        Self::sized(seed, Size::Small)
    }

    pub fn sized(seed: u64, size: Size) -> Self {
        Self { seed, width: size.side(), height: size.side(), biome: None, starts: size.players() as usize }
    }
}

/// Which map it is, in a form to show and to send. The seed is any text; the
/// same one always gives the same map.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MapInfo {
    pub seed: String,
    pub biome: Biome,
    pub size: Size,
    /// Clients generate the map themselves; this tells whether it came out the same.
    pub checksum: u64,
}

impl MapInfo {
    /// Generate a map from a seed, or a random one without. The seed decides the
    /// biome too. Asking for another one changes the seed to say so, as in
    /// "rusty canyon (tundra)": whoever has the seed can always make the map.
    pub fn generate(seed: Option<&str>, biome: Option<Biome>, size: Size) -> (MapInfo, GameMap) {
        let (name, named) = split_biome(seed.unwrap_or_default());
        // Only what can be shown, so that the seed on the screen is the whole seed.
        let name = clean(name, LONGEST_NAME);
        let name = if name.is_empty() { rand::random_range(0..1_000_000_000u32).to_string() } else { name };
        let number = seed_number(&name);
        let own = own_biome(&mut ChaCha12Rng::seed_from_u64(number));
        let biome = biome.or(named).unwrap_or(own);
        let seed = if biome == own { name } else { format!("{name} ({})", biome.name().to_lowercase()) };
        let map = GameMap::generate(MapSettings { biome: Some(biome), ..MapSettings::sized(number, size) });
        (MapInfo { seed, biome, size, checksum: map.checksum() }, map)
    }

    /// The map this describes.
    pub fn map(&self) -> Result<GameMap, String> {
        let (info, map) = Self::generate(Some(&self.seed), None, self.size);
        if info.checksum != self.checksum {
            return Err(text("server.this_client_makes_different").into());
        }
        Ok(map)
    }
}

/// With and without a biome at the end.
pub const LONGEST_SEED: usize = LONGEST_NAME + 9;
const LONGEST_NAME: usize = 32;

/// Takes the biome off the end of a seed like "rusty canyon (tundra)".
fn split_biome(seed: &str) -> (&str, Option<Biome>) {
    let split = seed.trim_end().strip_suffix(')').and_then(|s| s.rsplit_once('('));
    match split.and_then(|(name, b)| Some((name, Biome::parse(b.trim())?))) {
        Some((name, biome)) => (name, Some(biome)),
        None => (seed, None),
    }
}

/// The first thing a map takes from its random numbers.
fn own_biome(rng: &mut ChaCha12Rng) -> Biome {
    Biome::ALL[rng.random_range(0..Biome::ALL.len())]
}

/// The number a seed stands for: itself, if it is one. Capitals make no
/// difference, so that seeds can be passed on by word of mouth.
fn seed_number(seed: &str) -> u64 {
    let seed = seed.trim().to_lowercase();
    // FNV-1a.
    let hash = |s: &str| s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    seed.parse().unwrap_or_else(|_| hash(&seed))
}

/// Where a town is, and which way its streets run.
#[derive(Clone, Copy, Debug)]
pub struct Town {
    pub centre: Hex,
    /// The direction of its two streets, and how far on from that the one across them is.
    along: usize,
    bend: usize,
}

impl Town {
    fn at(&self, a: i32, b: i32) -> Hex {
        self.centre + DIRECTIONS[self.along] * a + DIRECTIONS[self.along + self.bend] * b
    }

    /// How many steps along the streets and across them.
    fn place(&self, h: Hex) -> (i32, i32) {
        let (u, v, d) = (DIRECTIONS[self.along], DIRECTIONS[self.along + self.bend], h - self.centre);
        let det = u.q * v.r - u.r * v.q;
        ((d.q * v.r - d.r * v.q) * det, (u.q * d.r - u.r * d.q) * det)
    }

    /// All its tiles: six rows of nine, one above the other.
    fn plots(&self) -> impl Iterator<Item = Hex> {
        let lean = if self.bend == 1 { 1 } else { -1 };
        let town = *self;
        (-3..=2).flat_map(move |b: i32| (-8i32..=8).filter(move |a| (2 * a + lean * b).abs() <= 9).map(move |a| town.at(a, b)))
    }

    fn is_street(&self, h: Hex) -> bool {
        let (a, b) = self.place(h);
        a == 0 && (-3..=2).contains(&b) || (b + 2).rem_euclid(3) == 0 && self.plots().any(|p| p == h)
    }

    /// The tiles before and after one on its street, with their directions.
    fn ways(&self, h: Hex) -> impl Iterator<Item = (Hex, usize)> {
        let (a, b) = self.place(h);
        let (along, across) = (self.along, self.along + self.bend);
        let row = [along, along + 3].into_iter().filter(move |_| (b + 2).rem_euclid(3) == 0);
        let column = [across, across + 3].into_iter().filter(move |_| a == 0);
        row.chain(column).map(move |d| (h.neighbor(d), d % 6))
    }

    /// The side of the street that a house is on.
    fn side(&self, h: Hex) -> i32 {
        if (self.place(h).1 + 3).rem_euclid(3) == 0 { 1 } else { -1 }
    }

    /// The two tiles of the street in front of a house.
    fn street_of(&self, h: Hex) -> Option<[Hex; 2]> {
        let (_, b) = self.place(h);
        let row = b + self.side(h);
        let mut near = h.neighbors().filter(|n| self.place(*n).1 == row);
        Some([near.next()?, near.next()?])
    }

    /// Which way a house of this town looks: straight at its street.
    pub fn front(&self, h: Hex) -> Vec2 {
        let [a, b] = self.street_of(h).expect("every row has another beside it");
        ((a.to_plane() + b.to_plane()) / 2.0 - h.to_plane()).normalize()
    }
}

/// A piece of road from the middle of one tile to that of the next. How worn it
/// is goes from 1 for the streets of a town to 0 where a track ends.
#[derive(Clone, Copy, Debug)]
pub struct Road {
    pub from: Hex,
    pub to: Hex,
    pub wear: [f32; 2],
}

impl Road {
    /// Is the middle of it nearer than this?
    pub fn runs_by(&self, p: Vec2, near: f32) -> bool {
        let (a, b) = (self.from.to_plane(), self.to.to_plane());
        let k = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a.lerp(b, k)) < near
    }
}

#[derive(Clone, Debug)]
pub struct GameMap {
    pub seed: u64,
    pub width: i32,
    pub height: i32,
    pub biome: Biome,
    tiles: Vec<Tile>,
    /// Centres of cleared 7-hex sites where players can start, two to four of
    /// them, or eight on a large map. The first two are the furthest apart.
    pub starts: Vec<Hex>,
    pub towns: Vec<Town>,
    pub roads: Vec<Road>,
    /// The streets, where all of it is a city.
    pub city: Option<City>,
    /// The middles of the tech buildings, of seven hexes each.
    pub landmarks: Vec<(Landmark, Hex)>,
    /// Where there is something to hold, in a match for territory.
    pub objectives: Vec<Hex>,
    /// The smooth surface.
    pub ground: Ground,
}

impl GameMap {
    pub fn generate(settings: MapSettings) -> GameMap {
        let MapSettings { seed, width, height, .. } = settings;
        // Not `StdRng`, which may give other numbers in the next version of rand.
        let mut rng = ChaCha12Rng::seed_from_u64(seed);
        let own = own_biome(&mut rng);
        let biome = settings.biome.unwrap_or(own);

        let elevation: Fbm<Perlin> = Fbm::new(rng.random())
            .set_octaves(4)
            .set_frequency(1.0)
            .set_persistence(0.4)
            .set_lacunarity(2.1);
        let moisture: Fbm<Perlin> = Fbm::new(rng.random()).set_octaves(3).set_frequency(1.0);
        let ore_noise = Perlin::new(rng.random());
        let offset = Vec2::new(rng.random_range(-500.0..500.0), rng.random_range(-500.0..500.0));

        let max = Hex::from_offset(width - 1, height - 1).to_plane();
        let mut tiles = Vec::with_capacity((width * height) as usize);
        for row in 0..height {
            for col in 0..width {
                let p = Hex::from_offset(col, row).to_plane();
                let n = (p + offset) / 40.0;
                let mut e = (elevation.get([n.x as f64, n.y as f64]) + 1.0) * 0.5;

                // Island falloff: push the rim of the map under the sea.
                let u = (p / max) * 2.0 - Vec2::ONE;
                let edge = u.x.abs().max(u.y.abs()) as f64;
                let falloff = ((edge - 0.62) / 0.38).clamp(0.0, 1.0);
                e = e * 1.18 - 0.03 - falloff * falloff * 0.55;

                let m = (moisture.get([n.x as f64 * 1.3 + 40.0, n.y as f64 * 1.3]) + 1.0) * 0.5
                    + biome.moisture_bias();
                let o = ore_noise.get([p.x as f64 * 0.11, p.y as f64 * 0.11]);
                // Nobody builds a city on a mountain.
                let e = if biome == Biome::City { e.min(0.59) } else { e };
                tiles.push(classify(e, m, o, rng.random_range(-1.0..1.0)));
            }
        }

        let mut map = GameMap { seed, width, height, biome, tiles, starts: Default::default(), towns: vec![], roads: vec![], city: None, landmarks: vec![], objectives: vec![], ground: Ground::default() };
        map.tidy();
        map.prepare_starts(&mut rng, settings.starts);
        map.raise(match settings.starts {
            0..=2 => 5,
            3..=4 => 8,
            _ => 16,
        } / if biome == Biome::City { 2 } else { 1 });
        let landmarks = if settings.starts > 2 { 4 } else { 2 };
        if biome == Biome::City {
            map.place_landmarks(landmarks);
            map.build_city(&mut ChaCha12Rng::seed_from_u64(seed ^ 0x63_69_74_79));
        } else {
            map.settle();
            map.place_landmarks(landmarks);
        }
        map.ground = Ground::build(&map);
        map
    }

    /// Raise some of the land: high ground that ends in cliffs, with a few ramps that
    /// lead up to it. Some of it lies at the sea, where nobody can land then.
    fn raise(&mut self, most: usize) {
        // Luck of its own, like that of the towns.
        let mut rng = ChaCha12Rng::seed_from_u64(self.seed ^ 0x68_69_67_68);
        let noise = Perlin::new(rng.random());
        let reach: HashSet<Hex> = self.reachable(self.start()).into_iter().collect();
        let places: Vec<Hex> = self.iter().map(|t| t.0).filter(|h| reach.contains(h) && self.from_starts(*h) >= CLEAR + 3).collect();
        if places.is_empty() {
            return;
        }
        let (mut done, mut coast) = (0, 0);
        for i in 0..most * 14 {
            let at = places[rng.random_range(0..places.len())];
            let wide = rng.random_range(3.4..6.6f32);
            let area = self.high_area(at, wide, &noise);
            let sea = area.iter().flat_map(|h| h.neighbors()).filter(|n| self.get(*n).is_some_and(|t| t.terrain.is_water())).count();
            // First of all one or two at the sea.
            if area.len() < 30 || coast < 1 + most / 8 && i < most * 7 && sea < 6 {
                continue;
            }
            if self.raise_here(area, &reach, &mut rng) {
                done += 1;
                coast += usize::from(sea >= 6);
                if done == most {
                    break;
                }
            }
        }
    }

    /// How far it is to the nearest start.
    fn from_starts(&self, h: Hex) -> i32 {
        self.starts.iter().map(|s| s.distance(h)).min().unwrap_or(99)
    }

    /// The land around a place, as far as it may be raised, with a wavy edge.
    fn high_area(&self, at: Hex, wide: f32, noise: &Perlin) -> HashSet<Hex> {
        let free = |h: Hex| {
            let land = self.get(h).is_some_and(|t| !t.terrain.is_water() && !t.high && !t.ramp);
            land && self.from_starts(h) >= CLEAR && h.spiral(3).iter().all(|n| self.get(*n).is_none_or(|t| !t.high && !t.ramp))
        };
        let fits = |h: Hex| {
            let p = h.to_plane();
            let bend = noise.get([p.x as f64 * 0.16, p.y as f64 * 0.16]) as f32;
            p.distance(at.to_plane()) / HEX_WIDTH + bend * 3.0 < wide && free(h)
        };
        let mut area: HashSet<Hex> = at.spiral(wide as i32 + 3).into_iter().filter(|h| fits(*h)).collect();
        // No spikes, and no dents.
        for _ in 0..2 {
            let near = |h: Hex| h.neighbors().filter(|n| area.contains(n)).count();
            let edge: HashSet<Hex> = area.iter().flat_map(|h| h.neighbors()).chain(area.iter().copied()).collect();
            area = edge.into_iter().filter(|h| if area.contains(h) { near(*h) >= 3 } else { near(*h) >= 4 && free(*h) }).collect();
        }
        // In one piece.
        let (mut whole, mut next) = (HashSet::new(), vec![at]);
        while let Some(h) = next.pop() {
            if area.contains(&h) && whole.insert(h) {
                next.extend(h.neighbors());
            }
        }
        whole
    }

    /// False if that would cut something off, or if there is no room for ramps. Then
    /// everything stays what it was.
    fn raise_here(&mut self, area: HashSet<Hex>, reach: &HashSet<Hex>, rng: &mut ChaCha12Rng) -> bool {
        let before = self.tiles.clone();
        let mut all: Vec<Hex> = area.into_iter().collect();
        all.sort();
        let mut levels: Vec<u8> = all.iter().filter_map(|h| self.get(*h)).filter(|t| t.terrain.ground_cost().is_some()).map(|t| t.level).collect();
        if levels.len() < 26 {
            return false;
        }
        levels.sort();
        let top = levels[levels.len() / 2].max(SEA_LEVEL + 1) + RISE;
        // What is left over between it and the sea goes up as well.
        for _ in 0..2 {
            for h in &all {
                let t = self.get_mut(*h).unwrap();
                t.high = true;
                if t.terrain.ground_cost().is_some() {
                    t.level = top;
                    if t.terrain == Terrain::Beach {
                        t.terrain = Terrain::Plains;
                    }
                } else {
                    t.level = t.level.max(top);
                }
            }
            let ramps = self.lay_ramps(&all, top, if all.len() > 62 { 3 } else { 2 }, rng);
            let open: HashSet<Hex> = self.reachable(self.start()).into_iter().collect();
            let mut shut: Vec<Hex> = reach.iter().copied().filter(|h| !open.contains(h)).collect();
            if ramps >= 2 && shut.is_empty() {
                return true;
            }
            self.tiles.clone_from(&before);
            if ramps < 2 || shut.len() > 14 || shut.iter().any(|h| self.from_starts(*h) < CLEAR || self.get(*h).is_some_and(|t| t.high || t.ramp)) {
                return false;
            }
            all.append(&mut shut);
            all.sort();
            all.dedup();
        }
        false
    }

    /// Ways up to high ground, as far from each other as can be: three tiles wide, one
    /// level with each step, half of it cut into the cliff. Returns how many there are.
    fn lay_ramps(&mut self, area: &[Hex], top: u8, want: usize, rng: &mut ChaCha12Rng) -> usize {
        let mut ways: Vec<(Vec<(Hex, u8)>, Hex)> = vec![];
        for &edge in area {
            for dir in 0..6 {
                let out = DIRECTIONS[dir];
                if self.get(edge + out).is_none_or(|t| t.high) {
                    continue;
                }
                let way = (3..=7u8).find_map(|steps| {
                    let outside = steps as i32 / 2;
                    let foot = edge + out * (outside + 1);
                    let low = self.get(foot).filter(|t| !t.high && !t.ramp && t.terrain.ground_cost().is_some())?.level;
                    if low + steps + 1 != top {
                        return None;
                    }
                    let sides = [Hex::new(0, 0), DIRECTIONS[(dir + 2) % 6], DIRECTIONS[(dir + 4) % 6]];
                    let way: Vec<(Hex, u8)> = (1..=steps).flat_map(|k| sides.map(|s| (edge + out * (outside + 1 - k as i32) + s, low + k))).collect();
                    let flat = |h: Hex, level: u8, by: u8| self.get(h).is_some_and(|t| t.terrain.ground_cost().is_some() && !t.ramp && t.level.abs_diff(level) <= by);
                    let open = sides.iter().all(|s| flat(foot + *s, low, 1)) && flat(foot + out, low, 1);
                    let above = edge + out * (outside - steps as i32);
                    let arrives = sides.iter().all(|s| flat(above + *s, top, 0)) && flat(above - out, top, 0);
                    let clear = way.iter().enumerate().all(|(i, (h, level))| {
                        let inside = i / 3 >= outside as usize;
                        self.get(*h).is_some_and(|t| {
                            !t.terrain.is_water() && !t.ore && !t.ramp && t.terrain.ground_cost().is_some() && (inside || t.high || t.level <= *level)
                        }) && self.from_starts(*h) >= CLEAR - 2
                    });
                    (open && arrives && clear).then_some(way)
                });
                ways.extend(way.map(|w| (w, edge)));
            }
        }
        let mut made: Vec<Hex> = vec![];
        while made.len() < want && !ways.is_empty() {
            let apart = |h: Hex| made.iter().map(|m| m.distance(h)).min().unwrap_or(99);
            let most = ways.iter().map(|w| apart(w.1)).max().unwrap();
            if most < 6 {
                break;
            }
            let best: Vec<usize> = (0..ways.len()).filter(|i| apart(ways[*i].1) + 1 >= most).collect();
            let (way, edge) = ways.swap_remove(best[rng.random_range(0..best.len())]);
            for (h, level) in way {
                let t = self.get_mut(h).unwrap();
                (t.level, t.ramp, t.high) = (level, true, false);
                if t.terrain != Terrain::Hills {
                    t.terrain = Terrain::Plains;
                }
            }
            made.push(edge);
        }
        made.len()
    }

    /// Nobody gets from one of these neighbours to the other, other than by air.
    pub fn is_cliff(&self, a: Hex, b: Hex) -> bool {
        self.get(a).zip(self.get(b)).is_some_and(|(a, b)| a.step().abs_diff(b.step()) as i32 >= CLIFF)
    }

    /// Is `a` so much higher than `b` that it makes a difference?
    pub fn overlooks(&self, a: Hex, b: Hex) -> bool {
        self.get(a).zip(self.get(b)).is_some_and(|(a, b)| a.step() as i32 - b.step() as i32 >= CLIFF)
    }

    /// The directions in which there is a cliff beside a tile, up or down.
    pub fn cliffs(&self, h: Hex) -> Vec<usize> {
        (0..6).filter(|d| self.is_cliff(h, h.neighbor(*d))).collect()
    }

    /// Build the towns: one that is as far from one player as from another, if there
    /// is a place for it, and one not far from each start.
    fn settle(&mut self) {
        // Luck of its own, so that the land stays what it was without them.
        let mut rng = ChaCha12Rng::seed_from_u64(self.seed ^ 0x70_77_6e);
        let reach: HashSet<Hex> = self.reachable(self.start()).into_iter().collect();
        let starts = self.starts.clone();
        let nearest = |h: Hex| starts.iter().map(|s| s.distance(h)).min().unwrap_or(0);
        // Where most of the ground is flat and free.
        let fits = |map: &GameMap, h: Hex| {
            let level = map.get(h).map_or(0, |t| t.level);
            h.spiral(4).into_iter().filter(|n| reach.contains(n) && map.is_plot(*n, level)).count()
        };
        let most = 1 + 3 * 4 * (4 + 1);
        let places: Vec<(Hex, usize)> = self
            .iter()
            .map(|(h, _)| h)
            .filter(|h| reach.contains(h) && nearest(*h) >= TOWN_AWAY)
            .map(|h| (h, fits(self, h)))
            .filter(|p| p.1 as i32 * 10 >= most * 7)
            .collect();
        let mut towns: Vec<Hex> = vec![];
        for i in 0..=starts.len() {
            // Lower is better: even distances for the first, near its start for the others.
            let score = |h: Hex| match i {
                0 => {
                    let mut far: Vec<i32> = starts.iter().map(|s| s.distance(h)).collect();
                    far.sort();
                    (far[1] - far[0]) * 2 + far[0] / 2
                }
                _ => (starts[i - 1].distance(h) - TOWN_AWAY) * 2,
            };
            let near = |h: Hex| i == 0 || starts[i - 1].distance(h) == nearest(h) && nearest(h) < TOWN_AWAY + 9;
            let free = places.iter().filter(|(h, _)| near(*h) && towns.iter().all(|t| t.distance(*h) >= TOWN_AWAY));
            let mut best: Vec<(f32, Hex)> = free.map(|(h, n)| (score(*h) as f32 - *n as f32 * 0.3 + rng.random_range(0.0..4.0), *h)).collect();
            best.sort_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, h)) = best.into_iter().find(|b| self.build_town(b.1, &mut rng)) {
                towns.push(h);
            }
        }
        // They must not end up in the way of another town.
        for town in self.towns.clone() {
            self.lay_tracks(town, &mut rng);
        }
        self.roads.sort_by_key(|r| (r.from.q, r.from.r, r.to.q, r.to.r));
        self.open_up(&reach);
    }

    /// Nothing that was open may end up walled in by houses.
    pub(crate) fn open_up(&mut self, reach: &HashSet<Hex>) {
        loop {
            let open: HashSet<Hex> = self.reachable(self.start()).into_iter().collect();
            let house = |h: &Hex| self.get(*h).is_some_and(|t| matches!(t.terrain, Terrain::House | Terrain::Ruin));
            let shut: Vec<Hex> = reach.iter().copied().filter(|h| !open.contains(h) && !house(h)).collect();
            let Some(wall) = shut.iter().flat_map(|h| h.neighbors()).filter(house).min() else { break };
            self.get_mut(wall).unwrap().terrain = Terrain::Plains;
        }
    }

    /// Steps over land from `from` to everywhere.
    fn steps(&self, from: Hex) -> HashMap<Hex, i32> {
        let mut out = HashMap::from([(from, 0)]);
        let mut queue = VecDeque::from([from]);
        while let Some(h) = queue.pop_front() {
            let far = out[&h] + 1;
            for n in h.neighbors() {
                if !out.contains_key(&n) && self.can_step(Kind::Vehicle, h, n) {
                    out.insert(n, far);
                    queue.push_back(n);
                }
            }
        }
        out
    }

    /// Find room for three objectives and some tech buildings: near the middle, and
    /// about as far from one start as from another.
    fn place_landmarks(&mut self, buildings: usize) {
        // Luck of its own, like that of the towns.
        let mut rng = ChaCha12Rng::seed_from_u64(self.seed ^ 0x6c_61_6e_64);
        let ways: Vec<HashMap<Hex, i32>> = self.starts.iter().map(|s| self.steps(*s)).collect();
        let roads: HashSet<Hex> = self.roads.iter().flat_map(|r| [r.from, r.to]).collect();
        let middle = Hex::from_plane(self.center());
        // The first two starts are those that two players get.
        let uneven = |far: &[i32]| {
            let all = far.iter().max().unwrap_or(&0) - far.iter().min().unwrap_or(&0);
            let two = far.get(1).map_or(0, |b| far[0].abs_diff(*b));
            all as f32 * 0.4 + two as f32
        };
        // Lower is better.
        let score = |h: Hex| -> Option<f32> {
            let mut far: Vec<i32> = vec![];
            for w in &ways {
                far.push(*w.get(&h)?);
            }
            Some(uneven(&far) + middle.distance(h) as f32 * 0.35)
        };
        let scores: HashMap<Hex, f32> = self.iter().filter_map(|(h, _)| Some((h, score(h)?))).collect();
        let mut kinds = Landmark::TECH.to_vec();
        for i in (1..kinds.len()).rev() {
            kinds.swap(i, rng.random_range(0..=i));
        }
        kinds.truncate(buildings);
        let mut order: Vec<(Hex, f32)> = scores.iter().map(|(h, s)| (*h, s + (h.q * 7 + h.r * 13).rem_euclid(5) as f32 * 0.1)).collect();
        order.sort_by(|a, b| a.1.total_cmp(&b.1).then((a.0.q, a.0.r).cmp(&(b.0.q, b.0.r))));
        let mut taken: Vec<Hex> = vec![];
        // What those so far add up to from each start.
        let mut sums = vec![0; ways.len()];
        for (i, what) in (0..3u8).map(Landmark::Objective).chain(kinds).enumerate() {
            // With less room around it where there is no other way.
            let found = [(7, 11, 0), (6, 10, 1), (5, 8, 2), (3, 5, 3)].into_iter().find_map(|(apart, away, loose)| {
                let fits = |h: &Hex| {
                    taken.iter().all(|t| t.distance(*h) >= apart)
                        && self.starts.iter().all(|s| s.distance(*h) >= away)
                        && self.has_room(*h, what, loose, &roads, &scores)
                };
                // Apart from each other, and as good for one as for another altogether.
                let worth = |(h, s): &(Hex, f32)| {
                    let near = taken.iter().map(|t| t.distance(*h)).min().unwrap_or(99);
                    let all: Vec<i32> = ways.iter().zip(&sums).map(|(w, s)| s + w[h]).collect();
                    let all = if i < 3 { uneven(&all) } else { 0.0 };
                    s + all + (11 - near).max(0) as f32 * 1.5
                };
                let mut best: Vec<(f32, Hex)> = order.iter().filter(|o| fits(&o.0)).map(|o| (worth(o), o.0)).collect();
                best.sort_by(|a, b| a.0.total_cmp(&b.0));
                best.into_iter().map(|b| b.1).find(|h| what.objective() || self.stays_open(&h.spiral(1), &scores))
            });
            let Some(at) = found else { continue };
            taken.push(at);
            if i < 3 {
                self.objectives.push(at);
                sums.iter_mut().zip(&ways).for_each(|(s, w)| *s += w[&at]);
                let t = self.get_mut(at).unwrap();
                t.terrain = Terrain::Plains;
            } else {
                let level = self.get(at).unwrap().level;
                for h in at.spiral(1) {
                    self.set(h, Terrain::Landmark, level);
                }
                // Somewhere to stand in front of it.
                for h in at.ring(2) {
                    if self.get(h).is_some_and(|t| matches!(t.terrain, Terrain::Forest | Terrain::Hills)) {
                        self.get_mut(h).unwrap().terrain = Terrain::Plains;
                    }
                }
                self.landmarks.push((what, at));
            }
        }
    }

    /// Is there flat and open ground for it?
    fn has_room(&self, at: Hex, what: Landmark, loose: i32, roads: &HashSet<Hex>, land: &HashMap<Hex, f32>) -> bool {
        let Some(level) = self.get(at).map(|t| t.level) else { return false };
        let free = |h: &Hex| self.get(*h).is_some_and(|t| matches!(t.terrain, Terrain::Plains | Terrain::Forest | Terrain::Hills) && !t.ore && t.level.abs_diff(level) as i32 <= loose / 2);
        let walks = |h: &Hex| land.contains_key(h) && self.get(*h).is_some_and(|t| t.level.abs_diff(level) <= 1);
        let around = |r: i32| at.ring(r).iter().filter(|h| walks(h)).count() as i32;
        if what.objective() {
            free(&at) && around(1) >= 6 - loose && around(2) >= 9 - loose * 2
        } else {
            at.spiral(1).iter().all(|h| free(h) && !roads.contains(h)) && around(2) >= 11 - loose * 2
        }
    }

    /// Can one still get everywhere with these tiles shut?
    fn stays_open(&self, shut: &[Hex], land: &HashMap<Hex, f32>) -> bool {
        let from = self.start();
        let mut seen = HashSet::from([from]);
        let mut queue = vec![from];
        while let Some(h) = queue.pop() {
            for n in h.neighbors() {
                if !shut.contains(&n) && self.can_step(Kind::Vehicle, h, n) && seen.insert(n) {
                    queue.push(n);
                }
            }
        }
        // Other buildings already stand on some of it.
        land.keys().all(|h| seen.contains(h) || shut.contains(h) || self.get(*h).is_some_and(|t| t.terrain == Terrain::Landmark))
    }

    /// For a match for territory: nothing can be built on the objectives.
    pub fn mark_objectives(&mut self) {
        for h in self.objectives.clone() {
            self.get_mut(h).unwrap().terrain = Terrain::Objective;
        }
    }

    /// Is this ground on the town's level, that can be cleared for it?
    fn is_plot(&self, h: Hex, level: u8) -> bool {
        let clear = |t: &Tile| matches!(t.terrain, Terrain::Plains | Terrain::Forest | Terrain::Hills) && !t.ore;
        let flat = |n: Hex| self.get(n).is_some_and(|n| !n.terrain.is_water() && n.level == level);
        self.get(h).is_some_and(|t| clear(t) && t.level == level) && h.neighbors().filter(|n| flat(*n)).count() >= 4
    }

    /// Lay out a town in blocks: two streets with houses on both sides, and one
    /// that crosses them. It has to have room for most of them.
    fn build_town(&mut self, centre: Hex, rng: &mut ChaCha12Rng) -> bool {
        let Some(level) = self.get(centre).map(|t| t.level) else { return false };
        // Turned the way that has the most room.
        let turns = (0..3).flat_map(|along| [1, 2].map(|bend| Town { centre, along, bend }));
        let fits = |t: &Town| t.plots().filter(|h| self.is_plot(*h, level)).count();
        let town = turns.max_by_key(|t| (fits(t), rng.random_range(0..100))).unwrap();
        if fits(&town) * 10 < town.plots().count() * 7 {
            return false;
        }
        // Streets as far as they can be walked from the middle.
        let mut streets = HashSet::new();
        let mut next = vec![centre];
        while let Some(h) = next.pop() {
            if town.is_street(h) && self.is_plot(h, level) && streets.insert(h) {
                next.extend(town.ways(h).map(|(n, _)| n));
            }
        }
        let front = |h: &Hex| town.street_of(*h).is_some_and(|s| s.iter().all(|n| streets.contains(n)));
        // A plot is left empty here and there.
        let houses: Vec<Hex> = town.plots().filter(|h| !town.is_street(*h) && self.is_plot(*h, level) && front(h) && rng.random_bool(0.94)).collect();
        if houses.len() < 10 {
            return false;
        }
        for h in &streets {
            self.set(*h, Terrain::Plains, level);
        }
        for h in houses {
            self.set(h, Terrain::House, level);
        }
        for h in &streets {
            for (n, _) in town.ways(*h).filter(|w| w.1 < 3 && streets.contains(&w.0)) {
                self.roads.push(Road { from: *h, to: n, wear: [1.0, 1.0] });
            }
        }
        self.towns.push(town);
        true
    }

    /// Out of a town its streets turn into tracks, which peter out.
    fn lay_tracks(&mut self, town: Town, rng: &mut ChaCha12Rng) {
        let plots: HashSet<Hex> = town.plots().collect();
        let streets = town.plots().filter(|h| town.is_street(*h) && self.has_road(*h));
        let mut ends: Vec<(Hex, usize)> = streets.flat_map(|h| town.ways(h).map(move |(n, dir)| (h, n, dir))).filter(|e| !plots.contains(&e.1)).map(|e| (e.0, e.2)).collect();
        ends.sort_by_key(|e| (e.0.q, e.0.r, e.1));
        for (end, dir) in ends {
            let long = rng.random_range(4..8);
            let mut at = end;
            for i in 0..long {
                let to = at.neighbor(dir);
                let level = |h: Hex| self.get(h).map_or(0, |t| t.level);
                let open = self.get(to).is_some_and(|t| t.terrain == Terrain::Plains && !t.ore);
                if !open || level(to).abs_diff(level(at)) > 1 || self.starts.iter().any(|s| s.distance(to) < 5) {
                    break;
                }
                let wear = |i: i32| if i == 0 { 1.0 } else { 0.62 * (1.0 - i as f32 / long as f32) };
                self.roads.push(Road { from: at, to, wear: [wear(i), wear(i + 1)] });
                at = to;
            }
        }
    }

    /// Does a road run through this tile?
    pub fn has_road(&self, h: Hex) -> bool {
        self.is_street(h) || self.roads.iter().any(|r| r.from == h || r.to == h && r.wear[1] > 0.0)
    }

    /// Is this tile on a street of a city?
    pub fn is_street(&self, h: Hex) -> bool {
        self.city.as_ref().is_some_and(|c| c.block(h).is_none()) && self.get(h).is_some_and(|t| t.terrain == Terrain::Plains && !t.ore && !t.ramp)
    }

    /// Open up the land: what is left of forests and hills is worth going
    /// around, and the plains are wide steps rather than ragged ones.
    fn tidy(&mut self) {
        // Specks of rough ground among the plains go.
        let rough = |t: &Tile| !t.terrain.is_water() && !t.terrain.buildable();
        let mut seen = HashSet::new();
        for h in self.iter().filter(|(_, t)| rough(t)).map(|(h, _)| h).collect::<Vec<_>>() {
            if !seen.insert(h) {
                continue;
            }
            let mut patch = vec![h];
            let mut i = 0;
            while i < patch.len() {
                for n in patch[i].neighbors().collect::<Vec<_>>() {
                    if self.get(n).is_some_and(rough) && seen.insert(n) {
                        patch.push(n);
                    }
                }
                i += 1;
            }
            if patch.len() < SPECK {
                for h in patch {
                    self.get_mut(h).unwrap().terrain = Terrain::Plains;
                }
            }
        }
        // Where most neighbours are on another level, join them.
        for _ in 0..3 {
            let mut moves = vec![];
            for (h, t) in self.iter().filter(|(_, t)| t.terrain == Terrain::Plains) {
                let around: Vec<u8> = h.neighbors().filter_map(|n| self.get(n)).filter(|n| n.terrain.ground_cost().is_some()).map(|n| n.level).collect();
                let on = |level: u8| around.iter().filter(|l| **l == level).count();
                for level in [t.level - 1, t.level + 1] {
                    if level > SEA_LEVEL && on(level) >= 4 {
                        moves.push((h, level));
                    }
                }
            }
            for (h, level) in moves {
                self.get_mut(h).unwrap().level = level;
            }
        }
    }

    /// The first player's start.
    pub fn start(&self) -> Hex {
        self.starts[0]
    }

    /// Tells maps apart, to check that a client has the same one as the server.
    pub fn checksum(&self) -> u64 {
        // FNV-1a over everything the rules look at.
        let mut sum = 0xcbf2_9ce4_8422_2325u64;
        let mut add = |v: u64| sum = (sum ^ v).wrapping_mul(0x0100_0000_01b3);
        for t in &self.tiles {
            add(t.terrain as u64 | (t.level as u64) << 8 | (t.ore as u64) << 16 | (t.high as u64) << 17 | (t.ramp as u64) << 18);
        }
        for s in self.starts.iter().chain(self.landmarks.iter().map(|l| &l.1)).chain(&self.objectives) {
            add(s.q as u32 as u64 | (s.r as u32 as u64) << 32);
        }
        for l in &self.landmarks {
            l.0.id().bytes().for_each(|b| add(b as u64));
        }
        sum
    }

    /// Level the ground for a building at `centre`. Returns how far around it
    /// that reaches.
    pub fn flatten_for(&mut self, def: &BuildingDef, centre: Hex, y: f32) -> f32 {
        let pad = match def.footprint {
            Footprint::Small => 0.95,
            Footprint::Large => 2.45,
        };
        self.ground.flatten(centre.to_plane(), pad, y);
        pad + 1.0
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

    /// Flatten the forest there. False if there is none that can be.
    pub fn fell(&mut self, h: Hex) -> bool {
        let trees = self.biome != Biome::Moon;
        let wood = self.get_mut(h).filter(|t| trees && t.terrain == Terrain::Forest);
        wood.map(|t| t.terrain = Terrain::Plains).is_some()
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
    pub fn on_ground(&self, h: Hex) -> glam::Vec3 {
        h.to_world(self.height_at(h.to_plane()))
    }

    pub fn is_shore(&self, h: Hex) -> bool {
        self.get(h).is_some_and(|t| t.terrain.buildable() && !t.high)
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
        let mut seen = HashSet::from([from]);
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
        let climbs = kind == Kind::Vehicle || kind.on_foot();
        kind.cost(tb.terrain).is_some() && (!climbs || ta.level.abs_diff(tb.level) <= 1) && (kind == Kind::Flying || !self.is_cliff(a, b))
    }

    /// Ground tiles connected to `from` (ignoring buildings).
    pub fn reachable(&self, from: Hex) -> Vec<Hex> {
        let mut seen = HashSet::from([from]);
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

    /// Pick start sites far apart in the largest landmass, and make them all
    /// equally good.
    fn prepare_starts(&mut self, rng: &mut ChaCha12Rng, players: usize) {
        let mut seen = HashSet::new();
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
                    *t = Tile { terrain: Terrain::Plains, level: SEA_LEVEL + 1, ore: false, high: false, ramp: false, shade: 0.0 };
                }
            }
            best = self.reachable(c);
        }

        // Prefer flat buildable ground with water and ore already in reach, away
        // from the edges of the map. Lower is better.
        let roomy: HashSet<Hex> = best.iter().copied().filter(|h| self.is_roomy(*h)).collect();
        let score = |h: Hex| {
            let level = self.get(h).map_or(0, |t| t.level);
            let flat = h
                .spiral(2)
                .iter()
                .filter(|n| self.get(**n).is_some_and(|t| t.terrain.buildable() && t.level == level))
                .count() as f32;
            let edge = h.spiral(5).iter().filter(|n| !self.contains(**n)).count() as f32;
            let land = h.spiral(6).iter().filter(|n| self.get(**n).is_some_and(|t| t.terrain.ground_cost().is_some())).count() as f32;
            let room = h.spiral(8).iter().filter(|n| roomy.contains(n)).count().min(40) as f32;
            edge * 5.0 - flat * 3.0 - land * 0.25 - room * 1.5
                + if self.near(h, Self::is_shore) { 0.0 } else { 60.0 }
                + if self.near(h, Self::is_ore_site) { 0.0 } else { 15.0 }
        };
        let mut sites: Vec<(Hex, f32)> = best.iter().map(|h| (*h, score(*h))).collect();
        sites.sort_by(|a, b| a.1.total_cmp(&b.1));
        // The best site of each neighbourhood will do.
        let most = 80 * (self.width * self.height) as usize / (72 * 72);
        let mut picks: Vec<(Hex, f32)> = vec![];
        for s in sites {
            if picks.len() < most && picks.iter().all(|p| p.0.distance(s.0) > 3) {
                picks.push(s);
            }
        }
        // Distance counts up to a point; beyond it, the better ground does.
        let pair = |a: &(Hex, f32), b: &(Hex, f32)| a.1 + b.1 - 4.0 * a.0.distance(b.0).min(FAR) as f32;
        let mut chosen = (picks[0], picks[0]);
        for (i, a) in picks.iter().enumerate() {
            for b in &picks[i + 1..] {
                if pair(a, b) < pair(&chosen.0, &chosen.1) {
                    chosen = (*a, *b);
                }
            }
        }
        let mut starts = vec![chosen.0.0, chosen.1.0];
        // More to choose from, where there is good ground well away from the rest.
        let good = chosen.0.1.max(chosen.1.1) + 25.0;
        // There have to be enough, even if that takes worse ground or less distance.
        let (mut worst, mut apart) = (good, if players > 2 { APART + 4 } else { APART });
        while starts.len() < players.max(4) {
            let away = |h: Hex| starts.iter().map(|s| s.distance(h)).min().unwrap();
            let more = picks.iter().filter(|p| p.1 < worst && away(p.0) >= apart);
            if let Some(p) = more.max_by(|a, b| (away(a.0) as f32 * 2.0 - a.1).total_cmp(&(away(b.0) as f32 * 2.0 - b.1))) {
                starts.push(p.0);
            } else if starts.len() >= players || apart < 8 {
                break;
            } else if worst < good + 120.0 {
                worst += 30.0;
            } else {
                apart -= 2;
            }
        }
        for start in starts.clone() {
            self.prepare_start(start, rng);
        }
        for start in starts.clone() {
            self.make_room(start, &starts);
        }
        // A lake may have cut the way between them.
        for other in &starts[1..] {
            self.connect(starts[0], *other);
        }
        for &start in &starts {
            self.ensure_ore(start);
        }
        self.share_ore(&starts);
        self.starts = starts;
    }

    /// Flatten a pad, so that an MCV can deploy where it starts, and make sure
    /// there is water and ore within reach.
    fn prepare_start(&mut self, start: Hex, rng: &mut ChaCha12Rng) {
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
    }

    /// Flat and clear enough for a large building?
    fn is_roomy(&self, h: Hex) -> bool {
        let Some(level) = self.get(h).map(|t| t.level) else { return false };
        h.spiral(1).iter().all(|n| self.get(*n).is_some_and(|t| t.terrain.buildable() && t.level == level))
    }

    /// Level a few clearings around a start with too little room for a base.
    fn make_room(&mut self, start: Hex, starts: &[Hex]) {
        for _ in 0..4 {
            // Outside the pad that the first hub goes on.
            let spots: Vec<Hex> = (4..=9).flat_map(|r| start.ring(r)).filter(|h| self.is_roomy(*h)).collect();
            if spots.len() >= 14 {
                return;
            }
            let reach: HashSet<Hex> = self.reachable(start).into_iter().collect();
            // How much of a clearing here is land already.
            let land = |h: &Hex| {
                let area = h.spiral(2);
                let ore = area.iter().any(|n| self.get(*n).is_none_or(|t| t.ore));
                let near = starts.iter().any(|s| s.distance(*h) <= 4) || spots.iter().any(|s| s.distance(*h) <= 1);
                if ore || near { 0 } else { area.iter().filter(|n| reach.contains(n)).count() }
            };
            let best = (5..=9).flat_map(|r| start.ring(r)).max_by_key(|h| (land(h), -h.distance(start)));
            let Some(c) = best.filter(|h| land(h) >= 13) else { return };
            let level = self.get(c).map_or(SEA_LEVEL + 1, |t| t.level).max(SEA_LEVEL);
            for h in c.spiral(2) {
                self.set(h, Terrain::Plains, level);
            }
            self.grade(c, 2, level, start);
        }
    }

    /// If there is no way on land from `a` to `b`, make one: the straight line
    /// becomes a gentle strip of plains.
    fn connect(&mut self, a: Hex, b: Hex) {
        if self.reachable(a).contains(&b) {
            return;
        }
        let steps = a.distance(b);
        let at = |k: i32| Hex::from_plane(a.to_plane().lerp(b.to_plane(), k as f32 / steps as f32));
        for k in 0..=steps {
            if at(k).distance(a) > 2 && at(k).distance(b) > 2 {
                for h in at(k).spiral(1).into_iter().filter(|h| h.distance(a) > 2 && h.distance(b) > 2) {
                    self.set(h, Terrain::Plains, SEA_LEVEL + 1);
                }
            }
        }
        for s in [a, b] {
            let level = self.get(s).map_or(SEA_LEVEL + 1, |t| t.level);
            self.grade(s, 2, level, s);
        }
    }

    /// The nearest ore may be across a strait or up a cliff, or have gone under
    /// a road. Then put some where it can be reached.
    fn ensure_ore(&mut self, start: Hex) {
        let reach: HashSet<Hex> = self.reachable(start).into_iter().collect();
        if self.near(start, |m, h| m.is_ore_site(h) && reach.contains(&h)) {
            return;
        }
        let fits = |h: &Hex| reach.contains(h) && h.distance(start) > 2 && self.get(*h).is_some_and(|t| t.terrain.buildable());
        let room = |h: &Hex| h.spiral(1).iter().filter(|n| fits(n)).count();
        let spot = NEARBY.flat_map(|r| start.ring(r)).filter(|h| fits(h)).max_by_key(|h| (room(h), -h.distance(start)));
        for h in spot.map_or(vec![], |c| c.spiral(1).into_iter().filter(|h| fits(h)).collect()) {
            self.get_mut(h).unwrap().ore = true;
        }
    }

    /// Ore tiles a mine could use near a start.
    fn ore_around(&self, start: Hex) -> Vec<Hex> {
        start.spiral(*NEARBY.end() + 1).into_iter().filter(|h| self.is_ore_site(*h)).collect()
    }

    /// Give starts with less ore some more next to what they have, then take
    /// the furthest from the others, until all have about the same.
    fn share_ore(&mut self, starts: &[Hex]) {
        const SPARE: usize = 6;
        let want = starts.iter().map(|s| self.ore_around(*s).len()).max().unwrap().clamp(6, 28);
        for &s in starts {
            let mut have = self.ore_around(s);
            let mut i = 0;
            while have.len() < want && i < have.len() {
                for n in have[i].neighbors().collect::<Vec<_>>() {
                    let ok = n.distance(s) > 2 && n.distance(s) <= *NEARBY.end() + 1 && !have.contains(&n);
                    if have.len() < want
                        && ok
                        && let Some(t) = self.get_mut(n).filter(|t| t.terrain.ground_cost().is_some())
                    {
                        if !t.terrain.buildable() {
                            t.terrain = Terrain::Plains;
                        }
                        t.ore = true;
                        have.push(n);
                    }
                }
                i += 1;
            }
        }
        let least = starts.iter().map(|s| self.ore_around(*s).len()).min().unwrap();
        for &s in starts {
            // Nearest first, so this drops the furthest.
            for h in self.ore_around(s).into_iter().skip(least + SPARE) {
                self.get_mut(h).unwrap().ore = false;
            }
        }
    }

    /// All plains, for tests that need room.
    #[cfg(test)]
    pub(crate) fn flatten_all(&mut self) {
        self.tiles.iter_mut().for_each(|t| *t = Tile { terrain: Terrain::Plains, level: SEA_LEVEL + 1, ore: false, high: false, ramp: false, shade: 0.0 });
        self.landmarks.clear();
        self.objectives.clear();
    }

    /// A map kept in testdata/, a line to each row: `~` is water, `#` can't be
    /// crossed, a digit is open ground on that level, a letter rough ground.
    #[cfg(test)]
    pub(crate) fn drawn(rows: &str, starts: Vec<Hex>) -> GameMap {
        let mut map = GameMap::generate(MapSettings::new(1));
        map.landmarks.clear();
        map.objectives.clear();
        for (row, line) in rows.lines().enumerate() {
            for (col, c) in line.bytes().enumerate() {
                let (terrain, level) = match c {
                    b'~' => (Terrain::Water, SEA_LEVEL - 1),
                    b'0'..=b'9' => (Terrain::Plains, c - b'0'),
                    b'a'..=b'z' => (Terrain::Hills, c - b'a'),
                    _ => (Terrain::Mountain, SEA_LEVEL + 9),
                };
                let h = Hex::from_offset(col as i32, row as i32);
                map.set(h, terrain, level);
                let t = map.get_mut(h).unwrap();
                (t.high, t.ramp) = (false, false);
            }
        }
        map.ground = Ground::build(&map);
        map.starts = starts;
        map
    }

    #[cfg(test)]
    pub(crate) fn plant(&mut self, h: Hex) {
        let level = self.get(h).unwrap().level;
        self.set(h, Terrain::Forest, level);
    }

    #[cfg(test)]
    pub(crate) fn flood(&mut self, h: Hex) {
        self.set(h, Terrain::Water, SEA_LEVEL);
    }

    #[cfg(test)]
    pub(crate) fn house(&mut self, h: Hex) {
        let level = self.get(h).unwrap().level;
        self.set(h, Terrain::House, level);
    }

    /// High ground without a way up.
    #[cfg(test)]
    pub(crate) fn lift(&mut self, tiles: impl IntoIterator<Item = Hex>) {
        for h in tiles {
            let t = self.get_mut(h).unwrap();
            (t.level, t.high) = (SEA_LEVEL + 1 + RISE, true);
        }
        self.ground = Ground::build(self);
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
    fn pick_open_ground(&self, from: Hex, r: i32, rng: &mut ChaCha12Rng) -> Hex {
        let reach: HashSet<Hex> = self.reachable(from).into_iter().collect();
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
        let roads: HashSet<Hex> = self.roads.iter().filter(|r| r.wear[0] > 0.2).flat_map(|r| [r.from, r.to]).collect();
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
                        let light = 0.75 + 0.06 * (t.level as f32 - SEA_LEVEL as f32).clamp(-3.0, 8.0)
                            + t.shade * 0.03;
                        if t.ore {
                            c = [0.85, 0.33, 0.12];
                        }
                        // A dark line at the foot of cliffs.
                        if h.neighbors().any(|n| self.overlooks(n, h) && self.get(n).is_some_and(|t| t.high) && p.distance(n.to_plane()) < 1.25) {
                            c = c.map(|v| v * 0.5);
                        }
                        if self.is_street(h) {
                            c = [0.25, 0.26, 0.28];
                        } else if roads.contains(&h) {
                            let road = if self.biome == Biome::Desert { [0.62, 0.47, 0.32] } else { [0.52, 0.47, 0.41] };
                            c = std::array::from_fn(|i| c[i] * 0.3 + road[i] * 0.7);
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

/// Elevations where the hills and the mountains begin.
const FOOT: f64 = 0.77;
const ROCK: f64 = 0.83;
/// Patches of rough ground smaller than this are cleared.
const SPECK: usize = 7;

fn classify(e: f64, m: f64, ore: f64, shade: f32) -> Tile {
    use Terrain::*;
    let terrain = if e < 0.30 {
        DeepWater
    } else if e < 0.40 {
        Water
    } else if e < 0.43 {
        Beach
    } else if e < FOOT {
        if m > 0.70 { Forest } else { Plains }
    } else if e < ROCK {
        if m > 0.74 { Forest } else { Hills }
    } else if e < 0.93 {
        Mountain
    } else {
        Peak
    };
    // Terraces: wide steps on the lowlands, steeper in the mountains.
    let level = match terrain {
        DeepWater => 1 + ((e / 0.30) * 2.0).clamp(0.0, 1.99) as u8,
        Water => SEA_LEVEL - 1,
        Beach => SEA_LEVEL,
        _ => SEA_LEVEL + 1 + ((e - 0.43) / 0.17).max(0.0) as u8 + ((e - ROCK) / 0.04).max(0.0) as u8,
    };
    let ore = ore > 0.52 && matches!(terrain, Plains | Beach | Hills);
    Tile { terrain, level, ore, high: false, ramp: false, shade }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_is_deterministic() {
        let a = GameMap::generate(MapSettings::new(42));
        let b = GameMap::generate(MapSettings::new(42));
        assert_eq!(a.biome, b.biome);
        assert_eq!(a.starts, b.starts);
        assert_eq!(a.checksum(), b.checksum());
        assert_ne!(a.checksum(), GameMap::generate(MapSettings::new(43)).checksum());
        for ((ha, ta), (hb, tb)) in a.iter().zip(b.iter()) {
            assert_eq!(ha, hb);
            assert_eq!(ta.terrain, tb.terrain);
            assert_eq!(ta.level, tb.level);
        }
    }

    /// A seed has to go on giving the map people know it for. If this fails
    /// because the generator was changed on purpose, raise `proto::VERSION`
    /// along with the numbers here.
    #[test]
    fn seeds_keep_their_maps() {
        let known: [(&str, Biome, u64); 4] = [
            ("7", Biome::Tundra, 2535829411736925935),
            ("rusty canyon", Biome::Moon, 5697830961350774331),
            ("Battle of the Fjord", Biome::Tundra, 11095326116712619154),
            ("\u{fc}ber", Biome::Alpine, 16117135643067752722),
        ];
        let made = ["7", "rusty canyon", "Battle of the Fjord", "\u{fc}ber"].map(|s| MapInfo::generate(Some(s), None, Size::Small).0);
        let made: Vec<_> = made.iter().map(|m| (m.seed.as_str(), m.biome, m.checksum)).collect();
        assert_eq!(made, known);
    }

    #[test]
    fn seeds_are_any_text() {
        let sum = |s: &str| MapInfo::generate(Some(s), None, Size::Small).0.checksum;
        assert_eq!(sum("Rusty Canyon"), sum("  rusty canyon "));
        assert_ne!(sum("rusty canyon"), sum("rusty canyons"));
        assert_eq!(sum("42"), GameMap::generate(MapSettings::new(42)).checksum());
        // What can't be shown doesn't count, and nothing at all means a random one.
        let odd = MapInfo::generate(Some("<b>x\n"), None, Size::Small).0;
        assert!(odd.seed == "bx" && odd.checksum == sum("bx"));
        assert_ne!(MapInfo::generate(Some(" "), None, Size::Small).0.seed, MapInfo::generate(None, None, Size::Small).0.seed);
        // Another biome is another map, and the seed says so.
        let (info, map) = MapInfo::generate(Some("rusty canyon"), Some(Biome::Tundra), Size::Small);
        assert_eq!((info.seed.as_str(), info.biome), ("rusty canyon (tundra)", Biome::Tundra));
        assert_eq!(info.map().unwrap().checksum(), map.checksum());
        assert_eq!(sum("Rusty Canyon (Tundra)"), info.checksum);
        assert_eq!(sum("7 (alien)"), sum("7 (moon)"));
        assert_eq!(MapInfo::generate(Some(&info.seed), Some(Biome::Desert), Size::Small).0.seed, "rusty canyon (desert)");
        // Its own biome needs no mention.
        assert_eq!(MapInfo::generate(Some(&info.seed), Some(Biome::Moon), Size::Small).0.seed, "rusty canyon");
        // The longest seed still comes back whole.
        for biome in Biome::ALL {
            let info = MapInfo::generate(Some(&"w".repeat(99)), Some(biome), Size::Small).0;
            assert!(info.map().is_ok() && info.biome == biome, "{info:?}");
        }
        assert!(MapInfo { checksum: 1, ..info }.map().is_err());
    }

    /// The promise to the player: from the first Command Hub you can always
    /// reach a pump site and a mine site, on ground connected to the start.
    #[test]
    fn every_start_has_flat_ground_water_and_ore() {
        let check = |seed: u64| {
            let map = GameMap::generate(MapSettings::new(seed));
            let reach: HashSet<Hex> = map.reachable(map.start()).into_iter().collect();
            assert!(reach.len() > 150, "seed {seed}: tiny island");
            for &start in &map.starts {
                assert!(reach.contains(&start), "seed {seed}: no way between the starts");
                let level = map.get(start).unwrap().level;
                for h in start.spiral(1) {
                    let t = map.get(h).unwrap();
                    assert!(t.terrain.buildable() && t.level == level, "seed {seed}: start not flat");
                }
                assert!(map.near(start, |m, h| m.is_shore(h) && reach.contains(&h)), "seed {seed}: no water");
                assert!(map.near(start, |m, h| m.is_ore_site(h) && reach.contains(&h)), "seed {seed}: no ore");
                let room = (4..=9).flat_map(|r| start.ring(r)).filter(|h| map.is_roomy(*h)).count();
                assert!(room >= 8, "seed {seed}: only {room} sites for large buildings");
            }
            let apart = map.starts[0].distance(map.starts[1]);
            assert!(apart >= 24, "seed {seed}: starts only {apart} apart");
            let near = |a: usize| (0..map.starts.len()).filter(|b| *b != a).map(|b| map.starts[a].distance(map.starts[b])).min().unwrap();
            assert!((0..map.starts.len()).all(|i| near(i) >= APART), "seed {seed}: starts too close: {:?}", map.starts);
            let ore: Vec<usize> = map.starts.iter().map(|s| map.ore_around(*s).len()).collect();
            let (least, most) = (*ore.iter().min().unwrap(), *ore.iter().max().unwrap());
            assert!(least >= 5 && most - least <= 6, "seed {seed}: ore {ore:?}");
            map.starts.len()
        };
        std::thread::scope(|s| {
            for part in 0..4 {
                s.spawn(move || {
                    let choice = (0..60).filter(|i| check(i * 4 + part) > 2).count();
                    assert!(choice > 30, "most maps should offer more than two starts, not {choice} of 60");
                });
            }
        });
    }

    #[test]
    fn larger_maps_have_room_for_everybody() {
        let check = |(seed, size): (u64, Size)| {
            let map = GameMap::generate(MapSettings::sized(seed, size));
            assert_eq!((map.width, map.starts.len()), (size.side(), size.players() as usize), "seed {seed}");
            let reach: HashSet<Hex> = map.reachable(map.start()).into_iter().collect();
            for s in &map.starts {
                assert!(reach.contains(s), "seed {seed}: no way to {s:?}");
                assert!(map.near(*s, |m, h| m.is_shore(h)) && map.near(*s, |m, h| m.is_ore_site(h)), "seed {seed}: nothing near {s:?}");
                let next = map.starts.iter().filter(|o| *o != s).map(|o| o.distance(*s)).min().unwrap();
                assert!(next >= 16, "seed {seed}: starts {next} apart");
            }
            let ore: Vec<usize> = map.starts.iter().map(|s| map.ore_around(*s).len()).collect();
            let (least, most) = (*ore.iter().min().unwrap(), *ore.iter().max().unwrap());
            assert!(least >= 5 && most - least <= 7, "seed {seed}: ore {ore:?}");
            map.starts.iter().flat_map(|a| map.starts.iter().filter(move |b| *b != a).map(move |b| a.distance(*b))).min().unwrap()
        };
        std::thread::scope(|s| {
            for part in 0..4 {
                s.spawn(move || {
                    for i in 0..10 {
                        let (m, l) = (check((i * 4 + part, Size::Medium)), check((i * 4 + part, Size::Large)));
                        println!("{}: {m} and {l} apart", i * 4 + part);
                    }
                });
            }
        });
    }

    /// Even with nothing useful around, the start gets a lake and ore.
    #[test]
    fn barren_land_is_given_water_and_ore() {
        for seed in 0..10 {
            let mut map = GameMap::generate(MapSettings::new(seed));
            for t in &mut map.tiles {
                *t = Tile { terrain: Terrain::Plains, level: SEA_LEVEL + 3, ore: false, high: false, ramp: false, shade: 0.0 };
            }
            map.prepare_starts(&mut ChaCha12Rng::seed_from_u64(seed), 2);
            let reach: HashSet<Hex> = map.reachable(map.start()).into_iter().collect();
            for &start in &map.starts {
                assert!(map.near(start, |m, h| m.is_shore(h) && reach.contains(&h)), "seed {seed}");
                assert!(map.near(start, |m, h| m.is_ore_site(h) && reach.contains(&h)), "seed {seed}");
            }
        }
    }

    #[test]
    fn towns_are_shared_out_and_block_nobody() {
        let check = |seed: u64| {
            let map = GameMap::generate(MapSettings::new(seed));
            if map.biome == Biome::City {
                // See houses.rs.
                return 99;
            }
            let houses: Vec<Hex> = map.iter().filter(|(_, t)| t.terrain == Terrain::House).map(|(h, _)| h).collect();
            let open: HashSet<Hex> = map.reachable(map.start()).into_iter().collect();
            assert!(map.starts.iter().all(|s| open.contains(s)), "seed {seed}: a town cuts off a start");
            for h in &houses {
                assert!(map.starts.iter().all(|s| s.distance(*h) >= TOWN_AWAY - 6), "seed {seed}: a house in a base");
                assert!(!map.get(*h).unwrap().terrain.buildable());
                assert!(houses.iter().filter(|o| o.distance(*h) <= 12).count() >= 3, "seed {seed}: a lonely house at {h:?}");
            }
            // In rows, with a street in front of every one.
            for h in &houses {
                let town = map.towns.iter().min_by_key(|t| t.centre.distance(*h)).unwrap();
                let street = town.street_of(*h).unwrap();
                assert!(street.iter().all(|s| map.has_road(*s) && open.contains(s)), "seed {seed}: no street at {h:?}");
            }
            for r in &map.roads {
                assert!(r.from.distance(r.to) == 1);
                for h in [r.from, r.to] {
                    assert!(map.get(h).unwrap().terrain.ground_cost().is_some(), "seed {seed}: a road through {:?}", map.get(h).unwrap().terrain);
                }
            }
            houses.len()
        };
        let all: Vec<usize> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..4).map(|part| s.spawn(move || (0..25).map(|i| check(i * 4 + part)).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        let towns = all.iter().filter(|n| **n >= 20).count();
        assert!(towns >= 85, "only {towns} of 100 maps have proper towns: {all:?}");
    }

    /// High ground is there, can be reached, and leaves everybody's base alone.
    #[test]
    fn cliffs_and_ramps() {
        let check = |(seed, size): (u64, Size)| {
            let map = GameMap::generate(MapSettings::sized(seed, size));
            let open: HashSet<Hex> = map.reachable(map.start()).into_iter().collect();
            let (mut high, mut coast, mut tops) = (0, 0, HashSet::new());
            for (h, t) in map.iter().filter(|(_, t)| t.high) {
                assert!(map.from_starts(h) >= CLEAR, "seed {seed}: a cliff in a base");
                high += 1;
                if t.terrain.ground_cost().is_some() {
                    assert!(open.contains(&h), "seed {seed}: no way up to {h:?}");
                }
                for n in h.neighbors() {
                    let Some(o) = map.get(n) else { continue };
                    if o.terrain.is_water() {
                        coast += 1;
                        assert!(!map.can_step(Kind::Swimmer, n, h) && !map.is_shore(h), "seed {seed}: landing on a cliff");
                    } else if !o.high && !o.ramp && o.terrain.ground_cost().is_some() {
                        assert!(map.is_cliff(h, n) && !map.can_step(Kind::Infantry, n, h) && map.can_step(Kind::Flying, n, h), "seed {seed}: {h:?} {n:?}");
                        let (up, down) = (map.height_at(h.to_plane()), map.height_at(n.to_plane()));
                        // Hills at the foot of it take some of that away.
                        assert!(up - down > if o.terrain == Terrain::Hills { 0.2 } else { 0.5 } || t.terrain.ground_cost().is_none(), "seed {seed} {:?}: {h:?} {t:?} at {up}, {n:?} {o:?} at {down}", map.biome);
                    }
                }
                tops.insert(t.level);
            }
            let ore = map.iter().filter(|(h, t)| t.ore && !open.contains(h) && h.neighbors().any(|n| open.contains(&n) || map.get(n).is_some_and(|t| t.high))).count();
            assert_eq!(ore, 0, "seed {seed}: ore nobody gets to");
            assert!(map.objectives.len() == 3 && map.objectives.iter().all(|o| open.contains(o)), "seed {seed}");
            (high, coast)
        };
        std::thread::scope(|s| {
            for part in 0..4 {
                s.spawn(move || {
                    let small: Vec<_> = (0..25).map(|i| check((i * 4 + part, Size::Small))).collect();
                    println!("{small:?}");
                    assert!(small.iter().filter(|s| s.0 >= 50).count() >= 22, "too little high ground: {small:?}");
                    assert!(small.iter().filter(|s| s.1 > 0).count() >= 12, "too few cliffs at the sea: {small:?}");
                    check((part, Size::Medium));
                    check((part, Size::Large));
                });
            }
        });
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
