//! The animals: how they run, swim, leap at their prey and fall. Their models have
//! joints, and all that moves them is worked out here; the rules only know where they
//! are and what they bite.

use crate::assets::Models;
use crate::faction::Faction;
use crate::fx::{Bit, Fx, Look, Pic, any};
use crate::game::{Building, Selected, Track, Unit};
use crate::hex::Hex;
use crate::map::WATER_Y;
use crate::men::{Badge, DITHER, dissolve};
use crate::play::{Entities, Game};
use crate::weather::roam;
use bevy::camera::visibility::DynamicSkinnedMeshBounds;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// The joints of a model: each has those it hangs from before it.
pub struct Rig {
    joints: Vec<(Vec3, Option<usize>)>,
    names: HashMap<String, usize>,
}

impl Rig {
    /// From the joints of a model in any order: their names, their places at rest and
    /// which of them each hangs from.
    pub fn new(all: Vec<(String, Vec3, Option<usize>)>) -> Self {
        let names = all.iter().enumerate().map(|(i, j)| (j.0.clone(), i)).collect();
        Self { joints: all.into_iter().map(|j| (j.1, j.2)).collect(), names }
    }

    fn rest(&self, name: &str) -> Vec3 {
        self.names.get(name).map_or(Vec3::ZERO, |j| self.joints[*j].0)
    }

    /// Where all joints are in this pose, in the space of the model.
    fn places(&self, pose: &Pose) -> Vec<Transform> {
        let mut out: Vec<Option<Transform>> = vec![None; self.joints.len()];
        fn place(rig: &Rig, pose: &Pose, out: &mut [Option<Transform>], j: usize) -> Transform {
            if let Some(t) = out[j] {
                return t;
            }
            let (rest, parent) = rig.joints[j];
            let turn = pose.turns.get(&j).copied().unwrap_or_default();
            let t = match parent {
                Some(p) => {
                    let from = place(rig, pose, out, p);
                    Transform { translation: from.transform_point(rest - rig.joints[p].0), rotation: from.rotation * turn, ..default() }
                }
                None => Transform { translation: pose.shift + pose.tilt * (rest - pose.about) + pose.about, rotation: pose.tilt * turn, ..default() },
            };
            out[j] = Some(t);
            t
        }
        (0..self.joints.len()).map(|j| place(self, pose, &mut out, j)).collect()
    }
}

/// How far each joint is turned from how it is at rest, and where the whole animal is:
/// tilted about a point, and moved.
struct Pose<'a> {
    rig: &'a Rig,
    turns: HashMap<usize, Quat>,
    shift: Vec3,
    tilt: Quat,
    about: Vec3,
}

impl Pose<'_> {
    /// Pitch (up), yaw (to the left) and roll.
    fn turn(&mut self, joint: &str, pitch: f32, yaw: f32, roll: f32) {
        if let Some(j) = self.rig.names.get(joint) {
            let by = Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);
            let q = self.turns.entry(*j).or_default();
            *q *= by;
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sort {
    Dog,
    Bear,
    Ray,
    Kraken,
}

fn sort(model: &str) -> Option<Sort> {
    Some(match model {
        "dog" => Sort::Dog,
        "bear" => Sort::Bear,
        "stingray" => Sort::Ray,
        "kraken" => Sort::Kraken,
        _ => return None,
    })
}

pub fn is_beast(model: &str) -> bool {
    sort(model).is_some()
}

impl Sort {
    fn swims(self) -> bool {
        matches!(self, Sort::Ray | Sort::Kraken)
    }

    /// How long it takes to strike, and after how much of it the blow lands.
    fn strike(self) -> (f32, f32) {
        match self {
            Sort::Dog => (0.72, 0.24),
            Sort::Bear => (0.95, 0.36),
            Sort::Ray => (0.9, 0.28),
            Sort::Kraken => (1.5, 0.45),
        }
    }

    /// How far it goes for the one it strikes, at the most, and how close it gets.
    fn reach(self) -> (f32, f32) {
        match self {
            Sort::Dog => (1.5, 0.3),
            Sort::Bear => (1.0, 0.75),
            Sort::Ray => (1.0, 0.7),
            Sort::Kraken => (0.9, 0.9),
        }
    }
}

/// A blow on its way, or just done.
#[derive(Clone, Copy)]
struct Strike {
    age: f32,
    at: Vec3,
    /// With the left paw.
    left: bool,
}

#[derive(Component)]
pub struct Beast {
    sort: Sort,
    rig: Arc<Rig>,
    joints: Vec<Entity>,
    places: Vec<Transform>,
    at: Vec2,
    speed: f32,
    /// Strides it has made, and its own clock.
    stride: f32,
    clock: f32,
    /// Seconds since it last had something to do.
    calm: f32,
    /// How much it runs, sits and lies, from 0 to 1.
    runs: f32,
    sits: f32,
    lies: f32,
    strike: Option<Strike>,
    left: bool,
    flinch: f32,
    struck: Vec3,
}

impl Beast {
    /// It strikes at what is there; in how many seconds does it land?
    pub fn strikes(&mut self, at: Vec3) -> f32 {
        self.left = !self.left;
        self.strike = Some(Strike { age: 0.0, at, left: self.left });
        self.calm = 0.0;
        self.sort.strike().1
    }

    pub fn middle(&self, unit: &GlobalTransform) -> Vec3 {
        let body = ["Spine", "Mantle", "Body"].iter().find_map(|n| self.rig.names.get(*n));
        unit.transform_point(body.map_or(Vec3::Y * 0.1, |j| self.places[*j].translation))
    }

    pub fn hit(&mut self, way: Vec3) {
        self.flinch = 1.0;
        self.struck = way.normalize_or_zero();
    }

    /// What it gives off when it strikes, and how high.
    pub fn voice(&self) -> (&'static str, f32) {
        match self.sort {
            Sort::Dog => ("dog", 1.0),
            Sort::Bear => ("bear", 1.0),
            Sort::Ray => ("splash_small", 0.9),
            Sort::Kraken => ("kraken", 1.0),
        }
    }

    /// And when it dies.
    pub fn cry(&self) -> (&'static str, f32) {
        match self.sort {
            Sort::Dog => ("dog_hurt", 1.0),
            Sort::Bear => ("bear", 0.72),
            Sort::Ray => ("splash_small", 0.8),
            Sort::Kraken => ("kraken", 0.66),
        }
    }
}

/// Give a unit its body.
pub fn embody(unit: &mut EntityCommands, models: &Models, faction: Faction, model: &str, at: Vec2) {
    let sort = sort(model).expect("an animal");
    let model = models.of(faction, model);
    let (binds, _) = model.skin.as_ref().expect("animals have a skin");
    let rig = model.rig.clone().expect("animals have joints");
    let places = rig.places(&Pose { rig: &rig, turns: default(), shift: Vec3::ZERO, tilt: Quat::IDENTITY, about: Vec3::ZERO });
    let mut joints = vec![];
    unit.with_children(|p| {
        joints = places.iter().map(|t| p.spawn((*t, Visibility::default())).id()).collect();
        for part in &model.parts {
            p.spawn((
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(part.material.clone()),
                SkinnedMesh { inverse_bindposes: binds.clone(), joints: joints.clone() },
                DynamicSkinnedMeshBounds,
                dissolve(0),
            ));
        }
    });
    unit.insert(Beast {
        sort,
        rig,
        joints,
        places,
        at,
        speed: 0.0,
        stride: rand::random(),
        clock: rand::random_range(0.0..100.0),
        calm: rand::random_range(0.0..6.0),
        runs: 0.0,
        sits: 0.0,
        lies: 0.0,
        strike: None,
        left: false,
        flinch: 0.0,
        struck: Vec3::ZERO,
    });
}

fn ease(k: f32) -> f32 {
    let k = k.clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Up from 0 to 1 until `top`, and down again until the end.
fn bump(k: f32, top: f32) -> f32 {
    if k < top { ease(k / top) } else { ease((1.0 - k) / (1.0 - top)) }
}

pub fn animate_beasts(
    time: Res<Time>,
    game: Res<Game>,
    mut fx: ResMut<Fx>,
    mut beasts: Query<(&Unit, &mut Beast, &Transform)>,
    mut joints: Query<&mut Transform, Without<Beast>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (unit, mut beast, tf) in &mut beasts {
        let beast = &mut *beast;
        let gone = tf.translation.xz() - beast.at;
        beast.at = tf.translation.xz();
        beast.speed += (gone.length() / dt - beast.speed) * (1.0 - (-dt * 10.0).exp());
        beast.clock += dt;
        beast.calm = if unit.v.moving || unit.v.aim.is_some() || unit.v.pinned { 0.0 } else { beast.calm + dt };
        let near = |now: &mut f32, to: bool, rate: f32| *now += (f32::from(to) - *now) * (1.0 - (-dt * rate).exp());
        near(&mut beast.runs, unit.v.moving && beast.speed > 0.05, 8.0);
        near(&mut beast.sits, beast.calm > 9.0 && beast.strike.is_none(), 2.5);
        near(&mut beast.lies, unit.v.pinned, 5.0);
        beast.flinch *= (-dt * 6.0).exp();
        if let Some(s) = &mut beast.strike {
            s.age += dt;
            if s.age > beast.sort.strike().0 {
                beast.strike = None;
            }
        }
        let before = beast.stride;
        let long = if beast.sort.swims() { 1.5 } else { beast.rig.rest("LF1").y * if beast.sort == Sort::Dog { 3.9 } else { 2.9 } };
        beast.stride += gone.length() / (long * tf.scale.x);
        if beast.sort.swims() {
            beast.stride += dt * 0.16;
        } else if (before * 2.0) as i32 != (beast.stride * 2.0) as i32 && beast.runs > 0.5 {
            fx.noise_like(crate::sound::step(&game.map, beast.at), tf.translation, 0.0, if beast.sort == Sort::Bear { 1.3 } else { 0.6 }, if beast.sort == Sort::Bear { 0.7 } else { 1.35 });
            if beast.sort == Sort::Bear {
                let p = tf.translation + any(0.12).with_y(0.03);
                fx.add(Bit::new(Pic::Smoke, Look::Dust, p).going(any(0.25).with_y(0.2)).drag(2.0).size(0.05, 0.26).life(0.8).strength(0.5));
            }
        }
        // Where its prey is, as it sees it.
        let prey = beast.strike.map(|s| tf.compute_affine().inverse().transform_point3(s.at));
        let pose = match beast.sort {
            Sort::Dog | Sort::Bear => on_four_legs(beast, prey),
            Sort::Ray => ray(beast, prey),
            Sort::Kraken => kraken(beast, prey),
        };
        let mut places = beast.rig.places(&pose);
        if beast.flinch > 0.01 {
            let by = Quat::from_rotation_z(beast.flinch * 0.12 * (beast.clock * 40.0).sin());
            places.iter_mut().for_each(|p| *p = Transform::from_rotation(by) * *p);
        }
        beast.places = places;
        for (e, place) in beast.joints.iter().zip(&beast.places) {
            if let Ok(mut t) = joints.get_mut(*e) {
                *t = *place;
            }
        }
    }
}

/// How far to go for the prey: the way there over the ground, and how much of it, now.
fn lunge(beast: &Beast, prey: Vec3, k: f32) -> Vec3 {
    let (most, close) = beast.sort.reach();
    let way = prey.with_y(0.0);
    way.normalize_or_zero() * (way.length() - close * 0.5).clamp(0.0, most) * k
}

fn on_four_legs<'a>(beast: &'a Beast, prey: Option<Vec3>) -> Pose<'a> {
    let (rig, dog) = (&*beast.rig, beast.sort == Sort::Dog);
    let (hips, tall, t) = (rig.rest("Hips"), rig.rest("LF1").y, beast.clock);
    let mut pose = Pose { rig, turns: default(), shift: Vec3::ZERO, tilt: Quat::IDENTITY, about: hips };
    let (runs, still) = (beast.runs, 1.0 - beast.runs);

    // Running: the front legs, and then the hind ones, never quite together.
    let swing = if dog { 0.72 } else { 0.55 };
    for (leg, off, front) in [("LF", 0.0, true), ("RF", 0.13, true), ("LB", 0.52, false), ("RB", 0.64, false)] {
        let a = (beast.stride + off) * TAU;
        let (ahead, lift) = (a.cos() * swing * runs, (-a.sin()).max(0.0) * runs);
        pose.turn(&format!("{leg}1"), ahead + if front { 0.0 } else { 0.12 * runs }, 0.0, 0.0);
        if front {
            pose.turn(&format!("{leg}2"), lift * 1.0, 0.0, 0.0);
            pose.turn(&format!("{leg}3"), -lift * 1.5, 0.0, 0.0);
        } else if dog {
            pose.turn(&format!("{leg}2"), -lift * 0.9, 0.0, 0.0);
            pose.turn(&format!("{leg}3"), lift * 0.7 - ahead * 0.35, 0.0, 0.0);
            pose.turn(&format!("{leg}4"), -lift * 0.9, 0.0, 0.0);
        } else {
            pose.turn(&format!("{leg}2"), -lift * 0.9, 0.0, 0.0);
            pose.turn(&format!("{leg}3"), -lift * 0.5, 0.0, 0.0);
        }
    }
    let a = beast.stride * TAU;
    let bound = (a + 0.9).sin();
    pose.tilt = Quat::from_rotation_x(bound * if dog { 0.1 } else { 0.08 } * runs);
    pose.shift.y += tall * runs * (0.05 * (a * 2.0).sin() - 0.06);
    pose.turn("Spine", -bound * 0.16 * runs, 0.0, 0.0);
    pose.turn("Chest", -bound * 0.1 * runs, 0.0, if dog { 0.0 } else { 0.07 * a.cos() * runs });
    pose.turn("Neck", (bound * 0.15 - if dog { 0.32 } else { 0.0 }) * runs, 0.0, 0.0);
    pose.turn("Head", if dog { 0.28 * runs } else { -0.1 * runs }, 0.0, 0.0);

    // Standing: it breathes and looks around.
    let breath = (t * if dog { 5.0 } else { 2.0 }).sin();
    pose.turn("Chest", 0.012 * breath * still, 0.0, 0.0);
    let look = (roam(t * 0.23) * 1.6).clamp(-1.0, 1.0);
    let sniff = (roam(t * 0.17 + 9.0) - 0.25).max(0.0);
    pose.turn("Neck", -sniff * if dog { 0.9 } else { 0.55 } * still * (1.0 - beast.sits), look * 0.32 * still, 0.0);
    pose.turn("Head", -sniff * 0.3 * still, look * 0.38 * still, 0.12 * roam(t * 0.4 + 3.0) * still);
    if dog {
        // Out of breath.
        pose.turn("Jaw", -0.16 - 0.07 * breath, 0.0, 0.0);
    }
    let wag = (t * 7.0).sin() * if dog { 0.22 * still + 0.05 } else { 0.1 };
    for tail in ["Tail1", "Tail2", "Tail3"] {
        pose.turn(tail, -0.42 * runs - 0.03, wag, 0.0);
    }

    // Sitting: down with the hind legs, and up with the chest.
    let s = ease(beast.sits);
    if s > 0.001 {
        let up = if dog { 0.62 } else { 0.72 };
        pose.tilt *= Quat::from_rotation_x(up * s);
        pose.shift.y -= hips.y * if dog { 0.58 } else { 0.52 } * s;
        for side in ["L", "R"] {
            pose.turn(&format!("{side}F1"), -up * s * 0.9, 0.0, 0.0);
            pose.turn(&format!("{side}F2"), -up * s * 0.1, 0.0, 0.0);
            pose.turn(&format!("{side}B1"), s * if dog { 0.55 } else { 0.6 }, 0.0, 0.0);
            pose.turn(&format!("{side}B2"), -s * if dog { 1.0 } else { 0.9 }, 0.0, 0.0);
            pose.turn(&format!("{side}B3"), s * if dog { 0.35 } else { -0.4 }, 0.0, 0.0);
            pose.turn(&format!("{side}B4"), -s * 0.5, 0.0, 0.0);
        }
        pose.turn("Neck", -0.3 * s, 0.0, 0.0);
        pose.turn("Head", -0.2 * s, 0.0, 0.0);
        pose.turn("Tail1", 0.55 * s, 0.0, 0.0);
    }

    // Held down: flat on the ground.
    let l = ease(beast.lies);
    if l > 0.001 {
        pose.shift.y -= tall * 0.62 * l;
        for side in ["L", "R"] {
            pose.turn(&format!("{side}F1"), -0.9 * l, 0.0, 0.0);
            pose.turn(&format!("{side}F2"), 2.3 * l, 0.0, 0.0);
            pose.turn(&format!("{side}B1"), 1.15 * l, 0.0, 0.0);
            pose.turn(&format!("{side}B2"), -1.9 * l, 0.0, 0.0);
            pose.turn(&format!("{side}B3"), 1.2 * l, 0.0, 0.0);
        }
        pose.turn("Neck", -0.35 * l, 0.0, 0.0);
    }

    // At the throat of its prey.
    if let (Some(s), Some(prey)) = (beast.strike, prey) {
        let (long, lands) = beast.sort.strike();
        let (k, top) = (s.age / long, lands / long);
        let b = bump(k, top);
        pose.shift += lunge(beast, prey, b);
        let yaw = (-prey.x).atan2(-prey.z) * b;
        pose.tilt = Quat::from_rotation_y(yaw) * pose.tilt;
        if dog {
            // A leap with the front paws out, and a shake of the head.
            pose.shift.y += tall * 0.75 * (k / top).min(1.0).mul_add(PI, 0.0).sin().max(0.0) + tall * 0.1 * b;
            pose.tilt *= Quat::from_rotation_x(0.38 * b * if k < top { 1.0 } else { 0.5 });
            for side in ["L", "R"] {
                pose.turn(&format!("{side}F1"), 0.95 * b, 0.0, 0.0);
                pose.turn(&format!("{side}F2"), 0.35 * b, 0.0, 0.0);
                pose.turn(&format!("{side}B1"), -0.65 * b, 0.0, 0.0);
                pose.turn(&format!("{side}B2"), 0.35 * b, 0.0, 0.0);
            }
            let open = if k < top { (k / top).sqrt() } else { (1.0 - (k - top) * 9.0).max(0.0) };
            pose.turn("Jaw", -0.85 * open, 0.0, 0.0);
            let shake = if k > top { (1.0 - k) * (s.age * 42.0).sin() } else { 0.0 };
            pose.turn("Neck", -0.15 * b, shake * 0.6, 0.0);
            pose.turn("Head", 0.2 * open, shake * 0.5, 0.0);
        } else {
            // Up on its hind legs, and down with a paw.
            let up = if k < top { ease(k / top * 1.25) } else { ease((1.0 - k) / (1.0 - top)) };
            pose.tilt *= Quat::from_rotation_x(0.85 * up);
            pose.shift.y -= hips.y * 0.06 * up;
            for side in ["L", "R"] {
                pose.turn(&format!("{side}B1"), -0.72 * up, 0.0, 0.0);
                let this = (side == "L") == s.left;
                let out = if side == "L" { -1.0 } else { 1.0 };
                // Back behind the ear, and across.
                let blow = if k < top * 0.7 { ease(k / top / 0.7) } else { 1.0 - ease((k - top * 0.7) / (top * 0.55)) };
                if this {
                    let wide = if k < top * 1.25 { blow } else { 0.0 };
                    pose.turn(&format!("{side}F1"), 0.55 * up + 1.25 * wide, 0.0, out * 0.75 * wide);
                    pose.turn(&format!("{side}F2"), 0.75 * up * wide, 0.0, 0.0);
                    pose.turn("Spine", 0.0, -out * (0.5 * wide - 0.3 * (1.0 - wide) * b), 0.0);
                } else {
                    pose.turn(&format!("{side}F1"), 0.5 * up, 0.0, out * 0.2 * up);
                    pose.turn(&format!("{side}F2"), 0.7 * up, 0.0, 0.0);
                }
            }
            pose.turn("Neck", -0.55 * up, 0.0, 0.0);
            pose.turn("Head", -0.15 * up, 0.0, 0.1 * (s.age * 30.0).sin() * b);
            pose.turn("Jaw", -0.75 * bump(k, top * 0.7), 0.0, 0.0);
        }
    }
    pose
}

fn ray<'a>(beast: &'a Beast, prey: Option<Vec3>) -> Pose<'a> {
    let t = beast.stride * TAU;
    let mut pose = Pose { rig: &beast.rig, turns: default(), shift: Vec3::ZERO, tilt: Quat::IDENTITY, about: Vec3::ZERO };
    let big = 0.18 + 0.2 * beast.runs;
    for (side, s) in [("L", -1.0), ("R", 1.0)] {
        for i in 0..3 {
            // The beat runs out to the tips.
            let beat = (t - 0.75 * i as f32).sin();
            pose.turn(&format!("{side}W{}", i + 1), 0.08 * (t - 0.8 * i as f32 - 1.0).cos(), 0.0, s * beat * big * (0.7 + 0.35 * i as f32));
        }
    }
    pose.shift.y -= 0.035 * t.sin() * (0.5 + beast.runs);
    for i in 0..5 {
        pose.turn(&format!("Tail{}", i + 1), 0.02, 0.1 * (t * 0.6 - 0.7 * i as f32).sin(), 0.0);
    }
    if let (Some(s), Some(prey)) = (beast.strike, prey) {
        // The tail comes over its back.
        let (long, lands) = beast.sort.strike();
        let (k, top) = (s.age / long, lands / long);
        let b = bump(k, top);
        pose.shift += lunge(beast, prey, b) + Vec3::Y * 0.14 * b;
        pose.tilt = Quat::from_rotation_y((-prey.x).atan2(-prey.z) * b) * Quat::from_rotation_x(-0.2 * b);
        for i in 0..5 {
            pose.turn(&format!("Tail{}", i + 1), -[0.75, 0.75, 0.65, 0.45, 0.3][i] * b, 0.0, 0.0);
        }
        for (side, s) in [("L", -1.0), ("R", 1.0)] {
            pose.turn(&format!("{side}W1"), 0.0, 0.0, s * 0.3 * b);
            pose.turn(&format!("{side}W2"), 0.0, 0.0, s * 0.35 * b);
        }
    }
    pose
}

/// As in beasts.py.
const ARMS: usize = 8;
const LINKS: usize = 6;

fn kraken<'a>(beast: &'a Beast, prey: Option<Vec3>) -> Pose<'a> {
    let t = beast.clock;
    let mut pose = Pose { rig: &beast.rig, turns: default(), shift: Vec3::ZERO, tilt: Quat::IDENTITY, about: Vec3::ZERO };
    // It swims in pushes, the arms trail and open again.
    let push = (beast.stride * TAU).sin();
    pose.turn("Mantle", 0.05 * push, 0.06 * (t * 0.9).sin(), 0.0);
    pose.shift.y += 0.03 * (t * 1.1).sin();
    let strike = beast.strike.zip(prey);
    let (long, lands) = beast.sort.strike();
    let (rise, grip) = strike.map_or((0.0, 0.0), |(s, _)| {
        let (k, top) = (s.age / long, lands / long);
        (if k < top { ease(k / top * 1.3) } else { ease((1.0 - k) / (1.0 - top)) }, if k < top * 0.55 { 0.0 } else { ease((k - top * 0.55) / (top * 0.45)) * ease((1.0 - k) * 3.0) })
    });
    for i in 0..ARMS {
        let a = (i as f32 + 0.5) / ARMS as f32 * TAU;
        // Out of the middle, in the model's axes: Blender's x and z.
        let out = Vec3::new(a.cos(), a.sin() * 0.6, 0.0).normalize();
        // Turning about this brings an arm that goes ahead to its side.
        let axis = Vec3::NEG_Z.cross(out).normalize();
        for n in 0..LINKS {
            let along = n as f32 / LINKS as f32;
            let wave = (t * 2.1 - along * 4.2 + i as f32 * 1.9).sin();
            let drift = (t * 1.3 - along * 3.0 + i as f32 * 0.8).cos();
            let calm = 1.0 - grip * 0.8;
            let mut open = (0.13 * wave + 0.10 * push * beast.runs) * (0.4 + along) * calm;
            // First wide open and up out of the water, then closed round its prey.
            open += if n < 2 { 0.52 * rise * (1.0 - grip) + 0.16 * grip } else { 0.1 * rise * (1.0 - grip) - 0.42 * grip };
            let q = Quat::from_axis_angle(axis, open) * Quat::from_axis_angle(Vec3::NEG_Z, 0.1 * drift * (0.3 + along) * calm);
            if let Some(j) = beast.rig.names.get(&format!("A{i}{n}")) {
                pose.turns.insert(*j, q);
            }
        }
    }
    if let Some((s, prey)) = strike {
        let b = bump(s.age / long, lands / long);
        pose.shift += lunge(beast, prey, b) + Vec3::Y * 0.42 * rise;
        pose.tilt = Quat::from_rotation_y((-prey.x).atan2(-prey.z) * rise) * Quat::from_rotation_x(0.35 * rise - 0.3 * grip);
        pose.turn("Body", 0.0, 0.1 * grip * (s.age * 17.0).sin(), 0.0);
    }
    pose
}

/// An animal that was killed: it falls on its side, or turns its belly up and sinks.
#[derive(Component)]
pub struct Carcass {
    sort: Sort,
    rig: Arc<Rig>,
    joints: Vec<Entity>,
    from: Vec<Transform>,
    /// To which side it falls.
    side: f32,
    /// Where it lies, before it slides or sinks.
    at: Vec3,
    slides: Vec3,
    wait: f32,
    age: f32,
    fading: Option<f32>,
}

/// How long it lies there, and how long it takes to fade.
const LIE: f32 = 40.0;
const SINK: f32 = 5.0;
const FADE: f32 = 4.0;

pub fn fall(commands: &mut Commands, e: Entity, beast: &Beast, tf: &GlobalTransform, wait: f32) {
    let right = tf.right().dot(beast.struck);
    let side = if right.abs() > 0.1 { right.signum() } else if rand::random() { 1.0 } else { -1.0 };
    commands.entity(e).remove::<(Unit, Track, Beast, Selected, crate::combat::Weapon)>().insert(Carcass {
        sort: beast.sort,
        rig: beast.rig.clone(),
        joints: beast.joints.clone(),
        from: beast.places.clone(),
        side,
        at: tf.translation(),
        slides: beast.struck.with_y(0.0) * 0.25,
        wait,
        age: 0.0,
        fading: None,
    });
}

#[allow(clippy::type_complexity)]
pub fn move_carcasses(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    ids: Res<Entities>,
    mut fx: ResMut<Fx>,
    buildings: Query<&Building>,
    mut dead: Query<(Entity, &mut Carcass, &mut Transform, &Children)>,
    mut joints: Query<&mut Transform, Without<Carcass>>,
    (badges, skins): (Query<(), With<Badge>>, Query<(), With<SkinnedMesh>>),
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (e, mut c, mut tf, children) in &mut dead {
        let c = &mut *c;
        if c.age == 0.0 {
            children.iter().filter(|c| badges.contains(*c)).for_each(|b| commands.entity(b).despawn());
        }
        let before = c.age;
        c.age += dt;
        let t = c.age - c.wait;
        if t < 0.0 {
            continue;
        }
        let swims = c.sort.swims();
        let long = if swims { 2.2 } else { 0.55 };
        if t < long + dt {
            let pose = lifeless(c.sort, &c.rig, c.side, t / long);
            let k = ease(t / long * 2.0);
            for ((e, to), from) in c.joints.iter().zip(c.rig.places(&pose)).zip(&c.from) {
                if let Ok(mut j) = joints.get_mut(*e) {
                    *j = Transform { translation: from.translation.lerp(to.translation, k), rotation: from.rotation.slerp(to.rotation, k), scale: Vec3::ONE };
                }
            }
            let at = c.at + c.slides * ease(t / long);
            tf.translation = if swims { c.at } else { at.with_y(game.map.height_at(at.xz())) };
        }
        if swims {
            tf.translation = c.at.with_y(c.at.y - 0.12 * t);
            if t < 3.0 && rand::random::<f32>() < dt * 14.0 {
                let p = (c.at + any(0.5)).with_y(WATER_Y + 0.02);
                fx.add(Bit::new(Pic::Bubble, Look::Water, p).going(Vec3::Y * 0.12).size(0.03, 0.09).life(0.9));
            }
        } else if before - c.wait < long * 0.75 && t >= long * 0.75 {
            for _ in 0..8 {
                fx.add(Bit::new(Pic::Smoke, Look::Dust, tf.translation + any(0.2).with_y(0.05)).going(any(0.5).with_y(0.25)).drag(2.0).size(0.07, 0.34).life(0.9).strength(0.6));
            }
            fx.noise_like("step_soft", tf.translation, 0.0, 1.6, 0.6);
        }
        if c.fading.is_none() {
            let hex = Hex::from_plane(tf.translation.xz());
            let built_on = game.occupied.get(&hex).and_then(|b| buildings.get(*ids.0.get(b)?).ok()).is_some();
            if t > if swims { SINK } else { LIE } || built_on && !swims {
                c.fading = Some(0.0);
            }
        }
        if let Some(f) = &mut c.fading {
            let step = |t: f32| (t / FADE * DITHER as f32) as u8;
            let was = step(*f);
            *f += dt;
            let now = step(*f);
            if now >= DITHER {
                commands.entity(e).despawn();
            } else if now != was {
                children.iter().filter(|c| skins.contains(*c)).for_each(|s| {
                    commands.entity(s).insert(dissolve(now));
                });
            }
        }
    }
}

/// How it lies there, when it has come so far.
fn lifeless(sort: Sort, rig: &Rig, side: f32, k: f32) -> Pose<'_> {
    let down = (k * k).min(1.0);
    let mut pose = Pose { rig, turns: default(), shift: Vec3::ZERO, tilt: Quat::IDENTITY, about: Vec3::ZERO };
    match sort {
        Sort::Dog | Sort::Bear => {
            let hips = rig.rest("Hips");
            pose.about = hips;
            pose.tilt = Quat::from_rotation_z(-side * 1.5 * down);
            // On its flank, which is as thick as it is wide there.
            pose.shift.y = -down * hips.y * if sort == Sort::Dog { 0.8 } else { 0.62 };
            for (i, leg) in ["LF", "RF", "LB", "RB"].into_iter().enumerate() {
                let under = f32::from((leg.starts_with('L')) == (side < 0.0));
                let (ahead, front) = (0.25 + 0.3 * under, i < 2);
                pose.turn(&format!("{leg}1"), if front { ahead } else { -ahead * 0.5 } * k, 0.0, side * 0.12 * (1.0 - under) * k);
                pose.turn(&format!("{leg}2"), if front { 0.5 } else { -0.45 } * k, 0.0, 0.0);
                pose.turn(&format!("{leg}3"), if front { -0.7 } else { 0.3 } * k, 0.0, 0.0);
            }
            pose.turn("Neck", -0.35 * k, 0.0, -side * 0.22 * k);
            pose.turn("Head", 0.1, 0.0, -side * 0.12 * k);
            pose.turn("Jaw", -0.35 * k, 0.0, 0.0);
            pose.turn("Tail1", 0.3 * k, 0.0, 0.0);
        }
        Sort::Ray => {
            pose.tilt = Quat::from_rotation_z(side * 2.6 * ease(k));
            for (w, s) in [("L", -1.0), ("R", 1.0)] {
                for i in 1..4 {
                    pose.turn(&format!("{w}W{i}"), 0.0, 0.0, -s * 0.2 * k);
                }
            }
        }
        Sort::Kraken => {
            pose.tilt = Quat::from_rotation_z(side * 1.9 * ease(k)) * Quat::from_rotation_x(0.5 * ease(k));
            for i in 0..ARMS {
                for n in 0..LINKS {
                    pose.turn(&format!("A{i}{n}"), -0.16 * k, 0.08 * (i as f32 * 1.7).sin() * k, 0.0);
                }
            }
        }
    }
    pose
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig() -> Rig {
        Rig::new(vec![("Head".into(), Vec3::new(0.0, 1.0, -1.0), Some(1)), ("Hips".into(), Vec3::Y, None)])
    }

    #[test]
    fn joints_hang_from_each_other_in_any_order() {
        let rig = rig();
        let mut pose = Pose { rig: &rig, turns: default(), shift: Vec3::ZERO, tilt: Quat::IDENTITY, about: Vec3::ZERO };
        assert_eq!(rig.places(&pose)[0].translation, Vec3::new(0.0, 1.0, -1.0));
        pose.turn("Hips", std::f32::consts::FRAC_PI_2, 0.0, 0.0);
        // Nose up.
        assert!(rig.places(&pose)[0].translation.distance(Vec3::new(0.0, 2.0, 0.0)) < 1e-5);
    }

    #[test]
    fn every_animal_of_the_rules_has_a_body() {
        let tech = hardline_sim::tech::TechTree::embedded();
        for u in tech.units.iter().filter(|u| u.beast) {
            assert!(is_beast(&u.model), "{}", u.id);
        }
    }

    #[test]
    fn a_blow_lands_before_it_is_over() {
        for s in [Sort::Dog, Sort::Bear, Sort::Ray, Sort::Kraken] {
            assert!(s.strike().1 < s.strike().0);
        }
        assert!(bump(0.3, 0.3) > 0.99 && bump(1.0, 0.3) < 0.01);
    }
}
