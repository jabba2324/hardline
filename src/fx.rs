//! What burns, glows, smokes and flies apart. All of it is one heap of small
//! pictures, which are drawn together as a single mesh; the recipes for blasts and
//! shots made of them are in combat.rs. Here too are the lights they cast, the marks
//! they leave on the ground and the fires that go on burning.

use crate::camera::MainCamera;
use crate::{NewWorld, WorldGone};
use crate::lighting::Clock;
use crate::map::{Biome, GameMap, WATER_Y};
use crate::play::Game;
use crate::textures::{Kind, Pixels, mip_chain, texture};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// The pictures, by their row and column among all of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pic {
    /// These billow, and wear away in the course of their life.
    Smoke,
    Fire,
    Glow,
    /// Long and thin: drawn along the way it goes.
    Streak,
    Ring,
    Star,
    /// The fire at a muzzle; also drawn along its way.
    Tongue,
    Clod,
    Embers,
    Bubble,
}

/// Colours, from the first moment to the last.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    /// White-hot, orange, deep red, and black smoke in the end.
    Fire,
    /// The same without the smoke, for tongues and jets.
    Flame,
    /// What burns by itself: never quite as hot.
    Blaze,
    Smoke,
    Steam,
    Soot,
    /// As the ground is.
    Dust,
    Dirt,
    /// Sparks and flashes: these only shine.
    Hot,
    Red,
    Blue,
    Violet,
    Green,
    /// A cloud of plasma.
    Plasma,
    Water,
    Brass,
    /// The haze where there is radiation.
    Sick,
}

/// At which part of its life, the light it gives, its own colour, and how much of
/// what is behind it that hides.
type Key = (f32, [f32; 3], [f32; 3], f32);

const NONE: [f32; 3] = [0.0; 3];
const COAL: [f32; 3] = [0.035, 0.03, 0.028];

impl Look {
    fn keys(self) -> &'static [Key] {
        match self {
            Look::Fire => &[
                (0.0, [9.0, 6.0, 2.6], COAL, 0.1),
                (0.1, [6.0, 1.5, 0.12], COAL, 0.5),
                (0.24, [2.6, 0.18, 0.003], COAL, 0.8),
                (0.5, [0.95, 0.018, 0.0], COAL, 0.9),
                (0.78, [0.24, 0.003, 0.0], COAL, 0.7),
                (1.0, NONE, COAL, 0.0),
            ],
            Look::Flame => &[
                (0.0, [2.2, 3.2, 7.0], NONE, 0.0),
                (0.1, [8.0, 5.2, 1.7], NONE, 0.05),
                (0.34, [3.6, 0.5, 0.015], COAL, 0.45),
                (0.66, [1.1, 0.035, 0.0], COAL, 0.65),
                (1.0, [0.1, 0.0, 0.0], COAL, 0.0),
            ],
            Look::Blaze => &[
                (0.0, [3.4, 1.3, 0.12], COAL, 0.1),
                (0.25, [2.6, 0.42, 0.012], COAL, 0.4),
                (0.65, [1.0, 0.04, 0.0], COAL, 0.5),
                (1.0, NONE, COAL, 0.0),
            ],
            Look::Smoke => &[(0.0, [0.9, 0.4, 0.1], [0.5, 0.49, 0.47], 0.0), (0.06, [0.25, 0.1, 0.02], [0.52, 0.51, 0.49], 0.75), (0.3, NONE, [0.56, 0.55, 0.53], 0.62), (1.0, NONE, [0.6, 0.59, 0.57], 0.0)],
            Look::Steam => &[(0.0, NONE, [0.85, 0.87, 0.9], 0.0), (0.15, NONE, [0.85, 0.87, 0.9], 0.4), (1.0, NONE, [0.9, 0.92, 0.95], 0.0)],
            Look::Soot => &[(0.0, [2.0, 0.28, 0.02], COAL, 0.0), (0.12, [0.8, 0.07, 0.0], COAL, 0.8), (0.3, [0.05, 0.0, 0.0], [0.05, 0.045, 0.042], 0.85), (0.65, NONE, [0.1, 0.095, 0.09], 0.55), (1.0, NONE, [0.17, 0.165, 0.16], 0.0)],
            Look::Dust => &[(0.0, NONE, [1.0; 3], 0.0), (0.08, NONE, [1.0; 3], 0.7), (0.4, NONE, [1.1; 3], 0.45), (1.0, NONE, [1.2; 3], 0.0)],
            Look::Dirt => &[(0.0, NONE, [0.32; 3], 1.0), (0.85, NONE, [0.32; 3], 1.0), (1.0, NONE, [0.32; 3], 0.0)],
            Look::Hot => &[(0.0, [11.0, 7.5, 3.4], NONE, 0.0), (0.3, [9.0, 3.6, 0.6], NONE, 0.0), (0.75, [4.0, 0.6, 0.03], NONE, 0.0), (1.0, NONE, NONE, 0.0)],
            Look::Red => &[(0.0, [10.0, 4.4, 1.6], NONE, 0.0), (0.25, [7.0, 0.95, 0.1], NONE, 0.0), (0.7, [2.8, 0.1, 0.02], NONE, 0.0), (1.0, NONE, NONE, 0.0)],
            Look::Blue => &[(0.0, [6.0, 8.0, 11.0], NONE, 0.0), (0.3, [0.9, 3.4, 9.0], NONE, 0.0), (0.75, [0.08, 0.7, 4.0], NONE, 0.0), (1.0, NONE, NONE, 0.0)],
            Look::Violet => &[(0.0, [8.0, 7.5, 11.0], NONE, 0.0), (0.25, [6.0, 1.2, 9.5], NONE, 0.0), (0.7, [2.2, 0.12, 4.2], NONE, 0.0), (1.0, NONE, NONE, 0.0)],
            Look::Green => &[(0.0, [2.0, 6.0, 2.6], NONE, 0.0), (0.4, [0.3, 4.2, 1.0], NONE, 0.0), (1.0, NONE, NONE, 0.0)],
            Look::Plasma => &[
                (0.0, [5.0, 9.0, 11.0], NONE, 0.0),
                (0.16, [5.5, 2.4, 10.0], NONE, 0.05),
                (0.42, [3.6, 0.35, 5.6], [0.1, 0.03, 0.12], 0.25),
                (0.72, [0.9, 0.05, 1.8], [0.08, 0.04, 0.1], 0.35),
                (1.0, NONE, [0.12, 0.08, 0.15], 0.0),
            ],
            Look::Water => &[(0.0, NONE, [0.75, 0.83, 0.88], 0.9), (0.6, NONE, [0.7, 0.8, 0.86], 0.6), (1.0, NONE, [0.7, 0.8, 0.86], 0.0)],
            Look::Sick => &[(0.0, [0.05, 0.3, 0.02], [0.3, 0.48, 0.1], 0.0), (0.25, [0.07, 0.42, 0.03], [0.3, 0.48, 0.1], 0.32), (0.6, [0.03, 0.2, 0.01], [0.34, 0.48, 0.14], 0.25), (1.0, NONE, [0.4, 0.5, 0.2], 0.0)],
            Look::Brass => &[(0.0, [0.5, 0.25, 0.05], [0.75, 0.5, 0.18], 1.0), (0.2, NONE, [0.75, 0.5, 0.18], 1.0), (0.9, NONE, [0.6, 0.4, 0.15], 1.0), (1.0, NONE, [0.6, 0.4, 0.15], 0.0)],
        }
    }

    /// The light it gives, its own colour and how much it hides, `k` of the way
    /// through its life.
    fn at(self, k: f32) -> (Vec3, Vec3, f32) {
        let keys = self.keys();
        let i = keys.iter().rposition(|key| key.0 <= k).unwrap_or(0).min(keys.len() - 2);
        let (a, b) = (&keys[i], &keys[i + 1]);
        let t = ((k - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
        (Vec3::from(a.1).lerp(b.1.into(), t), Vec3::from(a.2).lerp(b.2.into(), t), a.3 + (b.3 - a.3) * t)
    }
}

/// One of the many.
#[derive(Clone, Debug)]
pub struct Bit {
    pic: Pic,
    look: Look,
    at: Vec3,
    velocity: Vec3,
    /// How strongly it falls, or rises if below 0; and how the air slows it down.
    weight: f32,
    drag: f32,
    /// Below 0 it is not there yet.
    age: f32,
    life: f32,
    size: (f32, f32),
    turn: f32,
    spin: f32,
    /// For what is drawn along its way: how many seconds of it.
    length: f32,
    /// Lies on the ground.
    flat: bool,
    bounces: bool,
    /// Leaves such a trail behind it.
    trail: Option<Look>,
    owed: f32,
    strength: f32,
    /// Which of the pictures of its kind.
    which: usize,
}

impl Bit {
    pub fn new(pic: Pic, look: Look, at: Vec3) -> Self {
        Self {
            pic,
            look,
            at,
            velocity: Vec3::ZERO,
            weight: 0.0,
            drag: 0.0,
            age: 0.0,
            life: 0.5,
            size: (0.2, 0.2),
            turn: rand::random_range(0.0..TAU),
            spin: 0.0,
            length: 0.05,
            flat: false,
            bounces: false,
            trail: None,
            owed: 0.0,
            strength: 1.0,
            which: rand::random_range(0..64),
        }
    }

    pub fn going(mut self, velocity: Vec3) -> Self {
        self.velocity = velocity;
        self
    }

    /// Half as wide as it looks, first and last.
    pub fn size(mut self, from: f32, to: f32) -> Self {
        self.size = (from, to);
        self
    }

    /// More or less so many seconds.
    pub fn life(mut self, seconds: f32) -> Self {
        self.life = seconds * rand::random_range(0.75..1.25);
        self
    }

    pub fn wait(mut self, seconds: f32) -> Self {
        self.age = -seconds;
        self
    }

    pub fn weight(mut self, weight: f32) -> Self {
        self.weight = weight;
        self
    }

    pub fn drag(mut self, drag: f32) -> Self {
        self.drag = drag;
        self
    }

    pub fn spin(mut self, spin: f32) -> Self {
        self.spin = spin;
        self
    }

    pub fn long(mut self, seconds: f32) -> Self {
        self.length = seconds;
        self
    }

    pub fn flat(mut self) -> Self {
        self.flat = true;
        self
    }

    pub fn bounces(mut self) -> Self {
        self.bounces = true;
        self
    }

    pub fn trail(mut self, look: Look) -> Self {
        self.trail = Some(look);
        self
    }

    pub fn strength(mut self, strength: f32) -> Self {
        self.strength = strength;
        self
    }
}

/// A short-lived light.
struct Light {
    at: Vec3,
    color: Vec3,
    power: f32,
    range: f32,
    age: f32,
    life: f32,
}

/// Burnt ground.
struct Mark {
    at: Vec2,
    size: f32,
    turn: f32,
    age: f32,
    which: usize,
}

/// Something that goes on burning.
struct Blaze {
    at: Vec3,
    size: f32,
    left: f32,
    whole: f32,
    owed: f32,
    /// Only now and then a wisp of smoke, so that the fire can be seen.
    clean: bool,
}

/// A picture for this frame only.
struct Quad {
    corners: [Vec3; 4],
    cell: Cell,
    color: [f32; 4],
    far: f32,
}

/// Column, row and size among the pictures.
type Cell = (f32, f32, f32);

/// Something to be heard once. See sounds.ron for the names.
pub struct Noise {
    pub name: &'static str,
    /// Nowhere, if it isn't on the map.
    pub at: Option<Vec3>,
    pub wait: f32,
    pub loud: f32,
    pub speed: f32,
}

/// Something that goes on, for as long as somebody says so in every frame.
#[derive(Clone)]
pub struct Hum {
    pub name: &'static str,
    pub at: Option<Vec3>,
    pub loud: f32,
    pub speed: f32,
}

/// Everything there is of this at the moment, and what is to be heard of it.
#[derive(Resource)]
pub struct Fx {
    noises: Vec<Noise>,
    hums: Vec<Hum>,
    /// Those that go on by themselves for so many seconds.
    lasting: Vec<(Hum, f32)>,
    bits: Vec<Bit>,
    lights: Vec<Light>,
    marks: Vec<Mark>,
    blazes: Vec<Blaze>,
    /// Streaks for this frame: tail, head, half width, colour.
    streaks: Vec<(Vec3, Vec3, f32, Vec3)>,
    glows: Vec<(Vec3, f32, Vec3)>,
    /// The colour of dust on this map.
    pub dust: Vec3,
    marks_drawn: f32,
    marks_new: bool,
    sheet: Handle<Mesh>,
    ground: Handle<Mesh>,
    /// The part of the small stuff that there is to be; see options.rs.
    pub detail: f32,
}

/// More than this and the small stuff is left out.
const MANY: usize = 4500;
const MOST: usize = 7000;
const LIGHTS: usize = 10;
const MARKS: usize = 90;
/// How long burnt ground stays so, in seconds.
const MARK_LIFE: f32 = 55.0;
const GRAVITY: f32 = 9.0;
/// The way the wind blows.
const WIND: Vec3 = Vec3::new(0.28, 0.0, 0.13);

pub fn any(size: f32) -> Vec3 {
    let r = || rand::random_range(-size..=size);
    Vec3::new(r(), r(), r())
}

/// Any way there is, one long.
pub fn way() -> Vec3 {
    let y = rand::random_range(-1.0..1.0f32);
    let a = Vec2::from_angle(rand::random_range(0.0..TAU)) * (1.0 - y * y).sqrt();
    Vec3::new(a.x, y, a.y)
}

impl Fx {
    pub fn add(&mut self, bit: Bit) {
        let small = matches!(bit.pic, Pic::Streak | Pic::Clod | Pic::Smoke);
        let n = self.bits.len();
        if small && self.detail < 1.0 && rand::random::<f32>() > self.detail {
            return;
        }
        if n < MANY || n < MOST && (!small || rand::random::<f32>() < 0.4) {
            self.bits.push(bit);
        }
    }

    /// A flash of light on everything around.
    pub fn light(&mut self, at: Vec3, look: Look, power: f32, range: f32, life: f32, wait: f32) {
        if self.lights.len() as f32 > 60.0 * self.detail {
            return;
        }
        let (color, ..) = look.at(0.3);
        self.lights.push(Light { at, color: color / color.max_element().max(0.01), power, range, age: -wait, life });
    }

    pub fn scorch(&mut self, at: Vec3, size: f32, wait: f32) {
        if self.marks.len() >= MARKS {
            self.marks.remove(0);
        }
        self.marks.push(Mark { at: at.xz(), size, turn: rand::random_range(0.0..TAU), age: -wait, which: rand::random_range(0..4) });
        self.marks_new = true;
    }

    /// Set fire to a place for so many seconds.
    pub fn burn(&mut self, at: Vec3, size: f32, seconds: f32, wait: f32) {
        if self.blazes.len() < 140 {
            self.blazes.push(Blaze { at, size, left: seconds + wait, whole: seconds, owed: 0.0, clean: false });
        }
    }

    /// The same, but it burns with little smoke.
    pub fn burn_clean(&mut self, at: Vec3, size: f32, seconds: f32, wait: f32) {
        if self.blazes.len() < 140 {
            self.blazes.push(Blaze { at, size, left: seconds + wait, whole: seconds, owed: 0.0, clean: true });
        }
    }

    /// A streak for this frame.
    pub fn streak(&mut self, tail: Vec3, head: Vec3, wide: f32, color: Vec3) {
        self.streaks.push((tail, head, wide, color));
    }

    /// A glow for this frame.
    pub fn glow(&mut self, at: Vec3, size: f32, color: Vec3) {
        self.glows.push((at, size, color));
    }

    /// A noise from a place on the map, `wait` seconds from now.
    pub fn noise(&mut self, name: &'static str, at: Vec3, wait: f32) {
        self.noise_like(name, at, wait, 1.0, 1.0);
    }

    /// The same, but louder or quieter, and faster or slower.
    pub fn noise_like(&mut self, name: &'static str, at: Vec3, wait: f32, loud: f32, speed: f32) {
        self.noises.push(Noise { name, at: Some(at), wait, loud, speed });
    }

    /// For the player and not from anywhere: buttons and messages.
    pub fn ui(&mut self, name: &'static str) {
        self.noises.push(Noise { name, at: None, wait: 0.0, loud: 1.0, speed: 1.0 });
    }

    /// Something runs here, in this frame.
    pub fn hum(&mut self, name: &'static str, at: Vec3, loud: f32, speed: f32) {
        self.hums.push(Hum { name, at: Some(at), loud, speed });
    }

    /// It is all around.
    pub fn hum_all(&mut self, name: &'static str, loud: f32, speed: f32) {
        self.hums.push(Hum { name, at: None, loud, speed });
    }

    /// It goes on here for so many seconds.
    pub fn hum_for(&mut self, name: &'static str, at: Vec3, loud: f32, seconds: f32) {
        self.lasting.push((Hum { name, at: Some(at), loud, speed: 1.0 }, seconds));
    }

    /// What is to be heard in this frame, which is `dt` long.
    pub fn listen(&mut self, dt: f32) -> (Vec<Noise>, Vec<Hum>) {
        let mut hums = std::mem::take(&mut self.hums);
        hums.extend(self.lasting.iter().map(|(h, _)| h.clone()));
        self.lasting.retain_mut(|(_, left)| {
            *left -= dt;
            *left > 0.0
        });
        (std::mem::take(&mut self.noises), hums)
    }

    /// Whatever burns: where, and how large it is.
    pub fn fires(&self) -> impl Iterator<Item = (Vec3, f32)> {
        self.blazes.iter().filter(|b| b.left <= b.whole).map(|b| (b.at, b.size))
    }

    pub fn clear(&mut self) {
        self.lasting.clear();
        self.bits.clear();
        self.lights.clear();
        self.marks.clear();
        self.blazes.clear();
        self.marks_new = true;
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.bits.len()
    }

    /// A tongue of fire and a wisp of smoke, for whatever is alight.
    pub fn lick(&mut self, at: Vec3, size: f32, smoke: bool) {
        self.add(Bit::new(Pic::Fire, Look::Blaze, at + any(size * 0.35).with_y(0.0)).going(Vec3::Y * size * 2.2 + any(size * 0.5) + WIND * 0.5).size(size * 0.5, size * 0.75).life(0.55).drag(0.6).spin(rand::random_range(-1.0..1.0)));
        if smoke {
            self.add(Bit::new(Pic::Smoke, Look::Soot, at + Vec3::Y * size * 0.7 + any(size * 0.3)).going(Vec3::Y * size * 1.9 + WIND * 2.0 + any(size * 0.25)).size(size * 0.45, size * 1.7).life(2.4).wait(0.25).drag(0.25).spin(rand::random_range(-0.4..0.4)));
        }
    }
}

/// Make the pictures, and what they are drawn with.
pub fn prepare(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let px = pictures();
    let atlas = images.add(texture(px.size, &[mip_chain(&px, Kind::Color)], Kind::Color));
    let mut layer = |bias: f32| {
        materials.add(StandardMaterial {
            base_color_texture: Some(atlas.clone()),
            // The colours say themselves how much they hide: nothing, if they only shine.
            alpha_mode: AlphaMode::Premultiplied,
            unlit: true,
            cull_mode: None,
            // Always after the water.
            depth_bias: bias,
            ..default()
        })
    };
    let (sheet, ground) = (meshes.add(mesh(&[])), meshes.add(mesh(&[])));
    for (m, material) in [(&sheet, layer(900.0)), (&ground, layer(300.0))] {
        commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(material), Transform::default(), NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
    }
    for _ in 0..LIGHTS {
        commands.spawn((Lamp, PointLight { intensity: 0.0, shadow_maps_enabled: false, ..default() }, Transform::default(), Visibility::Hidden));
    }
    commands.insert_resource(Fx {
        detail: 1.0,
        noises: vec![],
        hums: vec![],
        lasting: vec![],
        bits: vec![],
        lights: vec![],
        marks: vec![],
        blazes: vec![],
        streaks: vec![],
        glows: vec![],
        dust: Vec3::splat(0.4),
        marks_drawn: 0.0,
        marks_new: false,
        sheet,
        ground,
    });
}

/// Nothing stays from one world to the next.
pub fn settle(mut fx: ResMut<Fx>, mut meshes: ResMut<Assets<Mesh>>, game: Option<Res<Game>>, mut new: MessageReader<NewWorld>, mut gone: MessageReader<WorldGone>) {
    if new.read().count() + gone.read().count() == 0 {
        return;
    }
    fx.clear();
    for m in [&fx.sheet, &fx.ground] {
        let _ = meshes.insert(m.id(), mesh(&[]));
    }
    if let Some(game) = game {
        fx.dust = match game.map.biome {
            Biome::Alpine => Vec3::new(0.30, 0.245, 0.17),
            Biome::Desert => Vec3::new(0.62, 0.45, 0.27),
            Biome::Tundra => Vec3::new(0.66, 0.70, 0.76),
            Biome::Moon => Vec3::new(0.40, 0.40, 0.39),
            Biome::City => Vec3::new(0.42, 0.39, 0.35),
        };
    }
}

/// One of the lights that are lent to whatever shines the most.
#[derive(Component)]
pub struct Lamp;

/// A mesh of these; never quite empty, which the renderer would not like.
fn mesh(quads: &[Quad]) -> Mesh {
    let n = quads.len().max(1);
    let (mut at, mut uv, mut color) = (Vec::with_capacity(n * 4), Vec::with_capacity(n * 4), Vec::with_capacity(n * 4));
    for q in quads {
        let (x, y, w) = q.cell;
        at.extend(q.corners.map(|c| c.to_array()));
        uv.extend([[x, y + w], [x + w, y + w], [x + w, y], [x, y]]);
        color.extend([q.color; 4]);
    }
    if quads.is_empty() {
        at.extend([[0.0; 3]; 4]);
        uv.extend([[0.0; 2]; 4]);
        color.extend([[0.0; 4]; 4]);
    }
    let index = (0..n as u32).flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| i * 4 + k)).collect();
    let up = vec![[0.0, 1.0, 0.0]; n * 4];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, color)
        .with_inserted_indices(Indices::U32(index))
}

/// Let everything age and move.
pub fn advance(time: Res<Time>, game: Res<Game>, mut fx: ResMut<Fx>) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let fx = &mut *fx;
    let map: &GameMap = &game.map;
    let mut trails = vec![];
    fx.bits.retain_mut(|b| {
        b.age += dt;
        if b.age < 0.0 {
            return true;
        }
        if b.age >= b.life {
            return false;
        }
        b.velocity.y -= b.weight * GRAVITY * dt;
        b.velocity *= (-b.drag * dt).exp();
        b.at += b.velocity * dt;
        b.turn += b.spin * dt;
        if b.bounces {
            let floor = map.height_at(b.at.xz()).max(WATER_Y) + 0.02;
            if b.at.y < floor {
                b.at.y = floor;
                b.velocity = Vec3::new(b.velocity.x * 0.45, -b.velocity.y * 0.32, b.velocity.z * 0.45);
                b.spin *= 0.4;
            }
        }
        if let Some(look) = b.trail {
            b.owed += dt * 34.0;
            while b.owed >= 1.0 {
                b.owed -= 1.0;
                trails.push(Bit::new(Pic::Smoke, look, b.at).going(any(0.08) + WIND).size(b.size.0 * 1.2, b.size.0 * 4.0).life(0.8).strength(0.7));
            }
        }
        true
    });
    for t in trails {
        fx.add(t);
    }
    fx.lights.retain_mut(|l| {
        l.age += dt;
        l.age < l.life
    });
    for i in (0..fx.blazes.len()).rev() {
        let b = &mut fx.blazes[i];
        b.left -= dt;
        if b.left <= 0.0 {
            fx.blazes.swap_remove(i);
            continue;
        }
        if b.left > b.whole {
            continue;
        }
        // It burns down.
        let k = (b.left / b.whole * 1.6).min(1.0);
        b.owed += dt * (6.0 + 7.0 * k);
        let (at, size, smoky) = (b.at, b.size * (0.35 + 0.65 * k), if b.clean { 0.07 } else { 0.55 });
        let n = b.owed as usize;
        b.owed -= n as f32;
        for _ in 0..n {
            let on = at + Vec3::new(rand::random_range(-1.0..1.0), 0.0, rand::random_range(-1.0..1.0)) * size * 0.7;
            fx.lick(on, size * rand::random_range(0.45..0.9), rand::random::<f32>() < smoky);
            if rand::random::<f32>() < 0.12 {
                fx.add(Bit::new(Pic::Streak, Look::Hot, on).going(Vec3::Y * 1.8 + any(0.7)).size(0.012, 0.006).life(0.9).drag(0.8).weight(-0.05).long(0.05));
            }
        }
    }
    for m in &mut fx.marks {
        m.age += dt;
    }
    let before = fx.marks.len();
    fx.marks.retain(|m| m.age < MARK_LIFE);
    fx.marks_new |= fx.marks.len() != before;
}

/// Build the meshes for this frame.
pub fn draw(
    time: Res<Time>,
    clock: Res<Clock>,
    game: Res<Game>,
    mut fx: ResMut<Fx>,
    mut meshes: ResMut<Assets<Mesh>>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut lamps: Query<(&mut PointLight, &mut Transform, &mut Visibility), With<Lamp>>,
) {
    let Ok((cam, view)) = camera.single() else { return };
    let fx = &mut *fx;
    // What only shows its colour is as bright as the day.
    let day = 1.0 - 0.86 * clock.darkness();
    let (eye, ahead) = (view.translation(), *view.forward());
    let (right, up) = (*view.right(), *view.up());
    let seen = |p: Vec3, size: f32| cam.world_to_ndc(view, p).is_some_and(|n| n.z > 0.0 && n.x.abs() < 1.15 + size * 0.2 && n.y.abs() < 1.15 + size * 0.3);
    let mut quads: Vec<Quad> = Vec::with_capacity(fx.bits.len() + fx.streaks.len() * 2);

    // From one point to another, facing the camera as well as it can.
    let along = |tail: Vec3, head: Vec3, wide: f32| {
        let side = (head - tail).cross(eye - head).normalize_or(right) * wide;
        // Seen from ahead it is still as large as it is wide.
        let extra = (head - tail).normalize_or(up) * wide;
        [tail - side - extra, tail + side - extra, head + side + extra, head - side + extra]
    };
    for b in fx.bits.iter().filter(|b| b.age >= 0.0) {
        let k = b.age / b.life;
        let out = 1.0 - (1.0 - k) * (1.0 - k);
        let size = b.size.0 + (b.size.1 - b.size.0) * out;
        if size <= 0.0 || !seen(b.at, size) {
            continue;
        }
        let (glow, own, cover) = b.look.at(k);
        let own = own * if matches!(b.look, Look::Dust | Look::Dirt) { fx.dust } else { Vec3::ONE };
        let far = (b.at - eye).dot(ahead);
        // What drifts up to the camera must not hide everything else.
        let strength = if b.flat { b.strength } else { b.strength * smooth(size * 1.2, size * 1.2 + 2.6, far) };
        let color = |part: f32| {
            let c = (glow + own * cover * day) * strength * part;
            [c.x, c.y, c.z, cover * strength * part]
        };
        let corners = match b.pic {
            Pic::Streak | Pic::Tongue => {
                let d = b.velocity * b.length;
                if b.pic == Pic::Tongue { along(b.at, b.at + d, size) } else { along(b.at - d, b.at, size) }
            }
            _ => {
                let (s, c) = (b.turn.sin() * size, b.turn.cos() * size);
                let (r, u, at) = if b.flat {
                    (Vec3::X, Vec3::NEG_Z, b.at)
                } else {
                    // A little nearer, so that the ground does not cut it off.
                    let near = (size * 0.8).min(far * 0.3);
                    let shrink = (far - near) / far;
                    (right * shrink, up * shrink, b.at + (eye - b.at) * (near / far))
                };
                let (x, y) = (r * c + u * s, u * c - r * s);
                [at - x - y, at + x - y, at + x + y, at - x + y]
            }
        };
        match b.pic {
            Pic::Smoke => {
                // One picture blends into the next.
                let f = k * 7.0;
                let (i, part) = (f as usize, f.fract());
                for (i, part) in [(i, 1.0 - part), ((i + 1).min(7), part)] {
                    if part > 0.02 {
                        quads.push(Quad { corners, cell: cell(b.pic, b.which, i), color: color(part), far });
                    }
                }
            }
            _ => quads.push(Quad { corners, cell: cell(b.pic, b.which, (k * 8.0) as usize), color: color(1.0), far }),
        }
    }
    for (tail, head, wide, c) in fx.streaks.drain(..) {
        if seen(head, 1.0) || seen(tail, 1.0) {
            let far = (head - eye).dot(ahead);
            // A white heart in a coloured glow.
            for (w, c) in [(wide * 3.4, c * 0.4), (wide, c + Vec3::splat(c.max_element() * 0.3))] {
                quads.push(Quad { corners: along(tail, head, w), cell: cell(Pic::Streak, 0, 0), color: [c.x, c.y, c.z, 0.0], far });
            }
        }
    }
    for (at, size, c) in fx.glows.drain(..) {
        if seen(at, size) {
            let (x, y) = (right * size, up * size);
            let far = (at - eye).dot(ahead);
            quads.push(Quad { corners: [at - x - y, at + x - y, at + x + y, at - x + y], cell: cell(Pic::Glow, 0, 0), color: [c.x, c.y, c.z, 0.0], far });
        }
    }
    quads.sort_by(|a, b| b.far.total_cmp(&a.far));
    let _ = meshes.insert(fx.sheet.id(), mesh(&quads));

    // The brightest get a light.
    let strength = |l: &Light| if l.age < 0.0 { 0.0 } else { l.power * (1.0 - l.age / l.life).powi(2) };
    fx.lights.sort_by(|a, b| strength(b).total_cmp(&strength(a)));
    for (i, (mut lamp, mut tf, mut vis)) in lamps.iter_mut().enumerate() {
        match fx.lights.get(i).filter(|l| strength(l) > 0.0) {
            Some(l) => {
                lamp.color = Color::linear_rgb(l.color.x, l.color.y, l.color.z);
                (lamp.intensity, lamp.range) = (strength(l), l.range);
                tf.translation = l.at;
                vis.set_if_neq(Visibility::Visible);
            }
            None => drop(vis.set_if_neq(Visibility::Hidden)),
        }
    }

    // The ground only when something about it has changed.
    fx.marks_drawn += time.delta_secs();
    let changing = fx.marks.iter().any(|m| m.age < 0.6 || m.age > MARK_LIFE - 12.0);
    if fx.marks_new || changing && fx.marks_drawn > 0.2 {
        (fx.marks_new, fx.marks_drawn) = (false, 0.0);
        let quads: Vec<Quad> = fx.marks.iter().filter(|m| m.age >= 0.0).flat_map(|m| drape(m, &game.map)).collect();
        let _ = meshes.insert(fx.ground.id(), mesh(&quads));
    }
}

/// A mark that follows the ground.
fn drape(m: &Mark, map: &GameMap) -> Vec<Quad> {
    const N: usize = 5;
    let turn = Vec2::from_angle(m.turn);
    let point = |i: usize, j: usize| {
        let p = m.at + turn.rotate(Vec2::new(i as f32, j as f32) / N as f32 * 2.0 - 1.0) * m.size;
        p.extend(map.height_at(p) + 0.035).xzy()
    };
    let thin = 0.8 * ((MARK_LIFE - m.age) / 12.0).clamp(0.0, 1.0);
    let (x, y, w) = (m.which as f32 * 0.25, 0.75, 0.25);
    let step = w / N as f32;
    let mut out = Vec::with_capacity(N * N);
    for j in 0..N {
        for i in 0..N {
            let corners = [point(i, j + 1), point(i + 1, j + 1), point(i + 1, j), point(i, j)];
            // Not over the edge of a cliff, nor on water.
            let (lo, hi) = corners.iter().fold((f32::MAX, f32::MIN), |(l, h), c| (l.min(c.y), h.max(c.y)));
            if lo > WATER_Y + 0.04 && hi - lo < m.size * 0.6 {
                out.push(Quad { corners, cell: (x + i as f32 * step, y + j as f32 * step, step), color: [0.02 * thin, 0.018 * thin, 0.016 * thin, thin], far: 0.0 });
            }
        }
    }
    out
}

/// So many pictures in a row, and the size of each in pixels.
const ROW: usize = 8;
const CELL: usize = 256;

/// Where a picture is. `frame` counts through those that change with time.
fn cell(pic: Pic, which: usize, frame: usize) -> Cell {
    let (x, y) = match pic {
        Pic::Smoke => (frame.min(7), which % 2),
        Pic::Fire => (frame.min(7), 2 + which % 3),
        Pic::Glow => (0, 5),
        Pic::Streak => (1, 5),
        Pic::Ring => (2, 5),
        Pic::Star => (3, 5),
        Pic::Tongue => (4, 5),
        Pic::Clod => (5, 5),
        Pic::Embers => (6, 5),
        Pic::Bubble => (7, 5),
    };
    // Half a pixel in, away from the neighbours.
    let (one, edge) = (1.0 / ROW as f32, 0.5 / (ROW * CELL) as f32);
    (x as f32 * one + edge, y as f32 * one + edge, one - 2.0 * edge)
}

/// Smooth noise, 0..1.
fn noise(p: Vec3) -> f32 {
    let i = p.floor();
    let f = p - i;
    let f = f * f * (3.0 - 2.0 * f);
    let (x, y, z) = (i.x as i32, i.y as i32, i.z as i32);
    let hash = |dx: i32, dy: i32, dz: i32| {
        let mut h = (x + dx).wrapping_mul(374_761_393) ^ (y + dy).wrapping_mul(668_265_263) ^ (z + dz).wrapping_mul(1_274_126_177);
        h = (h ^ (h >> 13)).wrapping_mul(1_103_515_245);
        ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let plane = |dz: i32| mix(mix(hash(0, 0, dz), hash(1, 0, dz), f.x), mix(hash(0, 1, dz), hash(1, 1, dz), f.x), f.y);
    mix(plane(0), plane(1), f.z)
}

fn cloudy(p: Vec3, octaves: usize) -> f32 {
    let (mut sum, mut size, mut whole, mut p) = (0.0, 1.0, 0.0, p);
    for _ in 0..octaves {
        sum += noise(p) * size;
        whole += size;
        size *= 0.52;
        p = p * 2.03 + Vec3::new(7.3, 1.9, 3.1);
    }
    sum / whole
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// All the pictures on one square sheet: how bright, already times how much it
/// hides, and how much it hides.
fn pictures() -> Pixels {
    let size = ROW * CELL;
    let mut rgba = vec![0u8; size * size * 4];
    std::thread::scope(|s| {
        for (row, part) in rgba.chunks_mut(size * CELL * 4).enumerate() {
            s.spawn(move || {
                for y in 0..CELL {
                    for x in 0..size {
                        // The burnt ground takes up two rows.
                        let (color, cover) = if row >= 6 {
                            let p = Vec2::new((x % (2 * CELL)) as f32, ((row - 6) * CELL + y) as f32) / CELL as f32 - 1.0;
                            (Vec3::ONE, burnt(p, x / (2 * CELL)))
                        } else {
                            let p = (Vec2::new((x % CELL) as f32, y as f32) + 0.5) / CELL as f32 * 2.0 - 1.0;
                            picture(row, x / CELL, p)
                        };
                        let c = color * cover;
                        let i = (y * size + x) * 4;
                        for (k, v) in c.to_array().into_iter().enumerate() {
                            let v = v.clamp(0.0, 1.0);
                            let v = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
                            part[i + k] = (v * 255.0 + 0.5) as u8;
                        }
                        part[i + 3] = (cover.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                    }
                }
            });
        }
    });
    Pixels { size: size as u32, rgba }
}

/// The colour and the cover of a point, -1..1, in one of the pictures.
fn picture(row: usize, column: usize, p: Vec2) -> (Vec3, f32) {
    let r = p.length();
    // Nothing reaches its neighbour.
    let edge = 1.0 - smooth(0.82, 0.99, p.abs().max_element().max(r * 0.97));
    if edge <= 0.0 {
        return (Vec3::ZERO, 0.0);
    }
    let seed = row as f32 * 17.7;
    let t = column as f32 / 7.0;
    match row {
        0 | 1 => {
            // Billows: round heads with creases between them, lit from above.
            let thick = |p: Vec2| {
                let q = p.extend(t * 0.55 + seed);
                let bent = p + 0.34 * (Vec2::new(cloudy(q * 1.4, 3), cloudy(q * 1.4 + 31.0, 3)) - 0.5);
                let q = (bent * 1.9).extend(t * 0.5 + seed);
                let heads = 1.0 - (2.0 * cloudy(q, 5) - 1.0).abs() * 1.9;
                1.05 - bent.length() * 1.32 + (heads - 0.45) * 0.62
            };
            let d = thick(p);
            let cover = smooth(0.02 + t * 0.3, 0.42 + t * 0.55, d) * edge;
            if cover <= 0.0 {
                return (Vec3::ZERO, 0.0);
            }
            let light = 0.68 + 1.15 * (d - thick(p + Vec2::new(-0.07, -0.1))) - 0.2 * p.y;
            (Vec3::splat(light.clamp(0.22, 1.0)), cover)
        }
        2..=4 => {
            // Torn sheets of flame, which fall apart.
            let q = p.extend(t * 0.8 + seed);
            let bent = p + 0.55 * (Vec2::new(cloudy(q * 1.7, 3), cloudy(q * 1.7 + 47.0, 3)) - 0.5);
            let q = (bent * 2.3).extend(t * 0.9 + seed);
            let veins = 1.0 - (2.0 * cloudy(q, 5) - 1.0).abs() * 2.3;
            let e = 0.98 - bent.length() * 1.25 + (veins - 0.35) * 0.75 - t * 0.55;
            let cover = smooth(0.0, 0.34, e) * edge;
            let v = (0.12 + e * 1.05).clamp(0.0, 1.0);
            (Vec3::new(v.powf(0.7), v.powf(1.5), v.powf(2.4)), cover)
        }
        _ => {
            let angle = p.y.atan2(p.x);
            let v = match column {
                0 => (1.0 - r).max(0.0).powf(2.6),
                // A streak: thin, brightest at its head, which is up.
                1 => {
                    let head = ((1.0 - p.y) / 2.0).clamp(0.0, 1.0);
                    (1.0 - p.x.abs()).max(0.0).powi(3) * head.powf(0.8) * smooth(0.0, 0.06, 1.0 - head).max(0.55)
                }
                2 => {
                    let wobble = 0.05 * (cloudy(Vec3::new(angle.cos() * 2.0, angle.sin() * 2.0, 5.0), 4) - 0.5);
                    let d = (r - 0.8 - wobble) / 0.1;
                    let inner = smooth(0.1, 0.8, r) * 0.2 * smooth(0.0, 0.1, 0.82 - r);
                    (-d * d).exp() * (0.55 + 0.6 * cloudy(Vec3::new(p.x * 5.0, p.y * 5.0, 9.0), 3)) + inner
                }
                // Rays, no two alike.
                3 => {
                    let rays = (0..9).map(|i| {
                        let a = i as f32 * 2.399 + 0.3;
                        let long = 0.45 + 0.5 * noise(Vec3::new(i as f32 * 3.7, 0.5, 0.5));
                        let off = (angle - a + TAU * 1.5).rem_euclid(TAU) - TAU / 2.0;
                        (-(off * r * 16.0).powi(2)).exp() * (1.0 - r / long).max(0.0) * if off.abs() < 1.2 { 1.0 } else { 0.0 }
                    });
                    rays.sum::<f32>() + (1.0 - r * 2.2).max(0.0).powi(2) * 1.4
                }
                // A tongue of flame: its root is below.
                4 => {
                    let k = (1.0 - p.y) / 2.0;
                    let wide = 0.62 * (k * 3.4 + 0.12).min(1.0) * (1.0 - k).powf(0.75);
                    let ragged = 0.55 + 0.95 * cloudy(Vec3::new(p.x * 3.0, p.y * 2.0, 3.0), 4);
                    let d = 1.0 - p.x.abs() / (wide * ragged).max(1e-3);
                    d.max(0.0).powf(0.8) * (1.15 - k * 0.5) * smooth(0.0, 0.05, k)
                }
                5 => {
                    let lump = 0.55 + 0.28 * cloudy(Vec3::new(angle.cos() * 1.6, angle.sin() * 1.6, 2.0), 3);
                    let light = 0.5 + 0.5 * cloudy(Vec3::new(p.x * 4.0, p.y * 4.0, 1.0), 3) - 0.3 * p.y;
                    return (Vec3::splat(light.clamp(0.1, 1.0)), 1.0 - smooth(lump - 0.08, lump, r));
                }
                6 => {
                    let n = cloudy(Vec3::new(p.x * 7.0, p.y * 7.0, 4.0), 4);
                    smooth(0.52, 0.72, n) * (1.0 - r).max(0.0).powf(0.7) * 1.3
                }
                // Bright at the rim, like something round that one can see through.
                _ => smooth(0.2, 0.86, r) * (1.0 - smooth(0.86, 0.92, r)) + 0.08 * (1.0 - smooth(0.8, 0.9, r)),
            };
            let v = (v * edge).clamp(0.0, 1.0);
            // These shine: the hottest is the whitest.
            (Vec3::splat(1.0), v)
        }
    }
}

/// How black the ground is there.
fn burnt(p: Vec2, which: usize) -> f32 {
    let angle = p.y.atan2(p.x);
    let seed = which as f32 * 11.3;
    let r = p.length();
    let reach = 0.42 + 0.5 * cloudy(Vec3::new(angle.cos() * 2.6, angle.sin() * 2.6, seed), 4);
    let rays = cloudy(Vec3::new(angle.cos() * 9.0, angle.sin() * 9.0, seed + r * 0.7), 3);
    let k = (1.0 - r / reach).max(0.0);
    let grain = 0.6 + 0.5 * cloudy(Vec3::new(p.x * 9.0, p.y * 9.0, seed), 3);
    (smooth(0.0, 0.75, k) * grain + smooth(0.0, 0.3, k) * (rays - 0.35).max(0.0) * 1.1).min(1.0) * (1.0 - smooth(0.85, 0.98, r))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_go_from_white_hot_to_nothing() {
        let all = [Look::Fire, Look::Flame, Look::Blaze, Look::Smoke, Look::Steam, Look::Soot, Look::Dust, Look::Dirt, Look::Hot, Look::Red, Look::Blue, Look::Violet, Look::Green, Look::Plasma, Look::Water, Look::Brass];
        for look in all {
            assert!(look.keys().windows(2).all(|w| w[0].0 < w[1].0) && look.keys()[0].0 == 0.0 && look.keys().last().unwrap().0 == 1.0, "{look:?}");
            let (glow, _, cover) = look.at(1.0);
            assert!(glow.max_element() <= 0.1 && cover == 0.0, "{look:?} ends with a jump");
        }
        let (young, ..) = Look::Fire.at(0.0);
        let (old, ..) = Look::Fire.at(0.5);
        assert!(young.min_element() > 2.0 && old.x > old.y * 10.0, "deep red at the end");
    }

    #[test]
    fn pictures_stay_inside_their_frames() {
        for row in 0..6 {
            for column in 0..8 {
                for i in 0..40 {
                    let k = i as f32 / 20.0 - 1.0;
                    for p in [Vec2::new(k, -1.0), Vec2::new(k, 1.0), Vec2::new(-1.0, k), Vec2::new(1.0, k)] {
                        assert_eq!(picture(row, column, p).1, 0.0, "row {row}, column {column} at {p}");
                    }
                }
                let some = (0..400).map(|i| picture(row, column, Vec2::new((i % 20) as f32, (i / 20) as f32) / 10.0 - 0.95).1).fold(0.0, f32::max);
                assert!(some > 0.2, "row {row}, column {column} is empty");
            }
        }
    }
}
