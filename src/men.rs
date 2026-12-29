//! Infantry: motion-captured men who run, stand about, and fire standing, kneeling
//! or lying down. The clips are made by tools/blender/motion.py. What a man does
//! here is only the picture of it; the rules know nothing of stances like these.

use crate::assets::Models;
use crate::camera::CameraRig;
use crate::faction::Faction;
use crate::game::{Building, Selected, Track, Unit};
use crate::hex::Hex;
use crate::play::{Entities, Game};
use crate::ragdoll::Ragdoll;
use crate::ui::Curtain;
use bevy::camera::visibility::{DynamicSkinnedMeshBounds, VisibilityRange};
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;
use rand::Rng;
use std::path::Path;

/// The joints, in the order of motion.py.
pub mod joint {
    pub const HIPS: usize = 0;
    pub const SPINE: usize = 1;
    pub const CHEST: usize = 2;
    pub const NECK: usize = 3;
    pub const HEAD: usize = 4;
    pub const L_CLAV: usize = 5;
    pub const L_ARM: usize = 6;
    pub const L_FORE: usize = 7;
    pub const L_HAND: usize = 8;
    pub const R_CLAV: usize = 9;
    pub const R_ARM: usize = 10;
    pub const R_FORE: usize = 11;
    pub const R_HAND: usize = 12;
    pub const L_THIGH: usize = 13;
    pub const L_SHIN: usize = 14;
    pub const L_FOOT: usize = 15;
    pub const R_THIGH: usize = 16;
    pub const R_SHIN: usize = 17;
    pub const R_FOOT: usize = 18;
    pub const GUN: usize = 19;
    pub const COUNT: usize = 20;
}
use joint::{CHEST, COUNT, GUN, SPINE};

/// Their names in the models.
pub const NAMES: [&str; COUNT] = [
    "Hips", "Spine", "Chest", "Neck", "Head", "LClav", "LArm", "LFore", "LHand", "RClav", "RArm", "RFore", "RHand", "LThigh", "LShin",
    "LFoot", "RThigh", "RShin", "RFoot", "Gun",
];

/// Where the joints are, in the space of the model.
pub type Places = [Transform; COUNT];

#[derive(Clone, Copy, Debug)]
struct Pose {
    hips: Vec3,
    /// Each joint's rotation, relative to its parent.
    turns: [Quat; COUNT],
}

impl Pose {
    fn towards(&self, to: &Pose, k: f32) -> Pose {
        Pose { hips: self.hips.lerp(to.hips, k), turns: std::array::from_fn(|j| nlerp(self.turns[j], to.turns[j], k)) }
    }
}

fn nlerp(a: Quat, b: Quat, k: f32) -> Quat {
    let b = if a.dot(b) < 0.0 { -b } else { b };
    (a * (1.0 - k) + b * k).normalize()
}

struct Clip {
    poses: Vec<Pose>,
    fps: f32,
    /// How far a stride goes.
    stride: f32,
    loops: bool,
}

impl Clip {
    fn length(&self) -> f32 {
        self.poses.len() as f32 / self.fps
    }

    /// `t` in frames.
    fn at(&self, t: f32) -> Pose {
        let n = self.poses.len();
        let i = t.max(0.0) as usize;
        let (a, b) = if self.loops { (i % n, (i + 1) % n) } else { (i.min(n - 1), (i + 1).min(n - 1)) };
        self.poses[a].towards(&self.poses[b], t.max(0.0).fract())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Rest,
    Look,
    Alert,
    Run,
    /// Firing.
    Stand,
    Kneel,
    Prone,
    /// Up from lying down, and the same backwards.
    Rise,
    Drop,
}

struct Arms {
    muzzle: Vec3,
    clips: Vec<(String, Clip)>,
}

impl Arms {
    fn clip(&self, act: Act) -> &Clip {
        let name = match act {
            Act::Rest => "rest",
            Act::Look => "look",
            Act::Alert => "alert",
            Act::Run => "run",
            Act::Stand => "stand",
            Act::Kneel => "kneel",
            Act::Prone => "prone",
            Act::Rise | Act::Drop => "rise",
        };
        &self.clips.iter().find(|c| c.0 == name).unwrap().1
    }
}

/// Everything men can do, from assets/data/men.bin.
#[derive(Resource)]
pub struct Moves {
    parents: Vec<Option<usize>>,
    pub rest: Vec<Vec3>,
    /// With a rifle, and with a launcher.
    arms: Vec<Arms>,
}

impl Moves {
    pub fn read(path: &Path) -> Self {
        let data = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let mut at = 0;
        let mut take = |n: usize| {
            at += n;
            &data[at - n..at]
        };
        assert_eq!(take(4), b"MEN1", "{}", path.display());
        macro_rules! num {
            ($t:ty) => {
                <$t>::from_le_bytes(take(size_of::<$t>()).try_into().unwrap())
            };
        }
        macro_rules! vec3 {
            () => {
                Vec3::new(num!(f32), num!(f32), num!(f32))
            };
        }
        assert_eq!(num!(u32) as usize, COUNT);
        let (parents, rest) = (0..COUNT).map(|_| (usize::try_from(num!(i32)).ok(), vec3!())).unzip();
        let arms = (0..num!(u32))
            .map(|_| {
                let muzzle = vec3!();
                let clips = (0..num!(u32))
                    .map(|_| {
                        let name = String::from_utf8_lossy(take(8)).trim_end_matches('\0').to_string();
                        let n = num!(u32) as usize;
                        let (fps, stride, loops) = (num!(f32), num!(f32), num!(f32) > 0.0);
                        let hips: Vec<Vec3> = (0..n).map(|_| vec3!()).collect();
                        let mut poses = Vec::with_capacity(n);
                        for hips in hips {
                            let mut turns = [Quat::IDENTITY; COUNT];
                            for q in &mut turns {
                                *q = Quat::from_array(std::array::from_fn(|_| num!(i16) as f32 / 32767.0)).normalize();
                            }
                            poses.push(Pose { hips, turns });
                        }
                        (name, Clip { poses, fps, stride, loops })
                    })
                    .collect();
                Arms { muzzle, clips }
            })
            .collect();
        Self { parents, rest, arms }
    }

    /// Where the joints of a pose are, with the upper body leant by `lean` (half
    /// of it in the back, half in the chest).
    fn places(&self, pose: &Pose, lean: Quat) -> Places {
        let half = Quat::IDENTITY.slerp(lean, 0.5);
        let mut out = [Transform::IDENTITY; COUNT];
        for j in 0..COUNT {
            out[j] = match self.parents[j] {
                None => Transform { translation: pose.hips, rotation: pose.turns[j], ..default() },
                Some(p) => Transform {
                    translation: out[p].translation + out[p].rotation * (self.rest[j] - self.rest[p]),
                    rotation: out[p].rotation * pose.turns[j],
                    ..default()
                },
            };
            if j == SPINE || j == CHEST {
                out[j].rotation = half * out[j].rotation;
            }
        }
        out
    }
}

/// On the units that are people.
#[derive(Component)]
pub struct Man {
    weapon: usize,
    joints: [Entity; COUNT],
    act: Act,
    /// How far into the clip, in frames.
    frame: f32,
    /// What he was like before he began this, and how much of the change is over.
    from: Pose,
    shown: Pose,
    blend: f32,
    blend_time: f32,
    /// How he fires at the moment, and when he may change his mind.
    stance: Act,
    rethink: f32,
    /// Seconds since he last had something to aim at.
    calm: f32,
    /// Where he aims: up, and to the left.
    pitch: f32,
    yaw: f32,
    recoil: f32,
    at: Vec2,
    velocity: Vec2,
    pub places: Places,
    /// The last hit he took: which way it went, and its damage.
    struck: (Vec3, f32),
}

impl Man {
    pub fn act(&self) -> Act {
        self.act
    }

    /// The end of the barrel, in the world.
    pub fn muzzle(&self, moves: &Moves, unit: &GlobalTransform) -> Vec3 {
        unit.transform_point(self.places[GUN].transform_point(moves.arms[self.weapon].muzzle))
    }

    /// Where to hit him.
    pub fn middle(&self, unit: &GlobalTransform) -> Vec3 {
        unit.transform_point(self.places[SPINE].translation.lerp(self.places[CHEST].translation, 0.5))
    }

    pub fn fired(&mut self) {
        self.recoil = if self.weapon == 1 { 3.5 } else { 1.0 };
    }

    pub fn hit(&mut self, way: Vec3, damage: f32) {
        self.struck = (way.normalize_or_zero(), damage);
    }

    fn begin(&mut self, act: Act, frame: f32, blend: f32) {
        (self.act, self.frame) = (act, frame);
        (self.from, self.blend, self.blend_time) = (self.shown, 0.0, blend);
    }
}

/// On the ring and band round his feet, which he loses when he falls.
#[derive(Component)]
pub struct Badge;

pub fn is_man(model: &str) -> bool {
    matches!(model, "rifleman" | "rocketeer")
}

/// Give a unit its body.
pub fn embody(unit: &mut EntityCommands, models: &Models, moves: &Moves, faction: Faction, model: &str, at: Vec2) {
    let mut rng = rand::rng();
    let weapon = usize::from(model == "rocketeer");
    let frame = rng.random_range(0.0..moves.arms[weapon].clip(Act::Rest).poses.len() as f32);
    let shown = moves.arms[weapon].clip(Act::Rest).at(frame);
    let places = moves.places(&shown, Quat::IDENTITY);
    let model = models.of(faction, model);
    let (binds, order) = model.skin.as_ref().expect("men have a skin");
    let mut joints = [Entity::PLACEHOLDER; COUNT];
    unit.with_children(|p| {
        joints = std::array::from_fn(|j| p.spawn((places[j], Visibility::default())).id());
        for part in &model.parts {
            p.spawn((
                Mesh3d(part.mesh.clone()),
                MeshMaterial3d(part.material.clone()),
                SkinnedMesh { inverse_bindposes: binds.clone(), joints: order.iter().map(|j| joints[*j]).collect() },
                DynamicSkinnedMeshBounds,
                dissolve(0),
            ));
        }
    });
    unit.insert(Man {
        weapon,
        joints,
        act: Act::Rest,
        frame,
        from: shown,
        shown,
        blend: 1.0,
        blend_time: 1.0,
        stance: Act::Stand,
        rethink: 0.0,
        calm: 100.0,
        pitch: 0.0,
        yaw: 0.0,
        recoil: 0.0,
        at,
        velocity: Vec2::ZERO,
        places,
        struck: (Vec3::ZERO, 0.0),
    });
}

/// How finely something can dissolve.
const DITHER: u8 = 16;

/// Leave out so many sixteenths of the pixels. A see-through body would show
/// everything under its clothes. This is meant for models that take over from
/// each other at a distance, so put that so far out that the camera's own does
/// not count. The living have it too, as it takes shaders of its own.
fn dissolve(gone: u8) -> VisibilityRange {
    const FAR: f32 = 100_000.0;
    let start = -FAR * gone as f32 / DITHER as f32;
    VisibilityRange { start_margin: 0.0..0.0, end_margin: start..start + FAR, use_aabb: false }
}

/// One of each man, there while the loading screen is.
#[derive(Component)]
pub struct Rehearsal;

/// Have the shaders for men ready before the first one leaves the barracks: draw
/// some under the ground, behind the loading screen.
pub fn rehearse(
    mut commands: Commands,
    models: Res<Models>,
    moves: Res<Moves>,
    rig: Res<CameraRig>,
    curtain: Query<(), With<Curtain>>,
    there: Query<Entity, With<Rehearsal>>,
) {
    if curtain.is_empty() {
        for e in &there {
            commands.entity(e).despawn();
        }
    } else if there.is_empty() {
        for (faction, model) in Faction::ALL.into_iter().flat_map(|f| [(f, "rifleman"), (f, "rocketeer")]) {
            let mut man = commands.spawn((Rehearsal, Transform::from_translation(rig.focus - Vec3::Y * 3.0), Visibility::default()));
            embody(&mut man, &models, &moves, faction, model, rig.focus.xz());
        }
    }
}

/// How to fire: standing, down on one knee or lying down, by chance.
fn choose_stance(rng: &mut impl Rng, launcher: bool, walled: bool) -> Act {
    let roll: f32 = rng.random();
    // Out of a nest nobody can see lying down; and a launcher needs room behind it.
    let (stand, kneel) = if walled { (0.65, 0.35) } else if launcher { (0.4, 0.45) } else { (0.36, 0.32) };
    if roll < stand {
        Act::Stand
    } else if roll < stand + kneel {
        Act::Kneel
    } else {
        Act::Prone
    }
}

pub fn animate_men(
    time: Res<Time>,
    game: Res<Game>,
    ids: Res<Entities>,
    moves: Res<Moves>,
    buildings: Query<&Building>,
    mut men: Query<(&Unit, &mut Man, &Transform)>,
    mut joints: Query<&mut Transform, (Without<Man>, Without<Building>)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut rng = rand::rng();
    for (unit, mut man, tf) in &mut men {
        let man = &mut *man;
        let arms = &moves.arms[man.weapon];
        let gone = tf.translation.xz() - man.at;
        man.at = tf.translation.xz();
        man.velocity = man.velocity.lerp(gone / dt, 1.0 - (-dt * 12.0).exp());
        man.calm = if unit.v.aim.is_some() { 0.0 } else { man.calm + dt };

        // What to do now?
        let (act, length) = (man.act, arms.clip(man.act).length());
        let done = man.frame / arms.clip(act).fps >= length - 1e-3;
        let firing = matches!(act, Act::Stand | Act::Kneel | Act::Prone | Act::Drop);
        if unit.v.moving {
            if act != Act::Run {
                let start = rng.random_range(0.0..arms.clip(Act::Run).poses.len() as f32);
                man.begin(Act::Run, start, if act == Act::Prone { 0.5 } else { 0.25 });
            }
        } else if man.calm == 0.0 {
            man.rethink -= dt;
            if !firing || man.rethink <= 0.0 {
                let walled = game.occupied.get(&unit.v.hex).is_some_and(|b| {
                    let b = ids.0.get(b).and_then(|e| buildings.get(*e).ok());
                    b.and_then(|b| game.tech.building(&b.v.def)).is_some_and(|d| d.shelters > 0)
                });
                man.stance = choose_stance(&mut rng, man.weapon == 1, walled);
                man.rethink = rng.random_range(5.0..11.0);
            }
            let wanted = man.stance;
            match (act, wanted) {
                (Act::Drop, Act::Prone) if !done => {}
                (a, w) if a == w => {}
                (Act::Drop, Act::Prone) => man.begin(Act::Prone, 0.0, 0.12),
                (_, Act::Prone) => man.begin(Act::Drop, 0.0, 0.18),
                (_, w) => man.begin(w, 0.0, if act == Act::Prone { 0.6 } else { 0.35 }),
            }
        } else {
            match act {
                // Nothing to shoot at any more: stay down a little.
                Act::Drop if done => man.begin(Act::Prone, 0.0, 0.12),
                Act::Prone if man.calm > 3.0 => man.begin(Act::Rise, 0.0, 0.12),
                Act::Stand | Act::Kneel if man.calm > 1.6 => man.begin(Act::Alert, 0.0, 0.5),
                Act::Rise if done => man.begin(Act::Alert, 0.0, 0.12),
                Act::Run => man.begin(if man.calm < 12.0 { Act::Alert } else { Act::Rest }, rng.random_range(0.0..90.0), 0.3),
                Act::Alert if man.calm > 12.0 => man.begin(Act::Rest, rng.random_range(0.0..90.0), 1.0),
                Act::Rest if man.frame > 4.0 * arms.clip(act).poses.len() as f32 => man.begin(Act::Look, 0.0, 0.8),
                Act::Look if done => man.begin(Act::Rest, rng.random_range(0.0..200.0), 0.8),
                _ => {}
            }
        }

        // How does that look?
        let clip = arms.clip(man.act);
        let scale = tf.scale.x;
        let mut pose = match man.act {
            Act::Run => {
                // The feet keep up with the ground, or nearly: he is in a hurry.
                man.frame += gone.length() / (clip.stride * scale * 1.22) * clip.poses.len() as f32;
                clip.at(man.frame)
            }
            Act::Drop => {
                man.frame += dt * clip.fps * 1.45;
                clip.at(clip.poses.len() as f32 - 1.0 - man.frame)
            }
            _ => {
                man.frame += dt * clip.fps;
                clip.at(man.frame)
            }
        };
        if man.blend < 1.0 {
            man.blend = (man.blend + dt / man.blend_time).min(1.0);
            let k = man.blend * man.blend * (3.0 - 2.0 * man.blend);
            pose = man.from.towards(&pose, k);
        }
        man.shown = pose;

        // Lean towards the target, and back from the kick of a shot.
        let (mut pitch, mut yaw) = (0.0, 0.0);
        if let Some(aim) = unit.v.aim.map(Vec2::from).filter(|_| firing) {
            let target = aim.extend(game.map.height_at(aim) + 0.35).xzy();
            let chest = tf.transform_point(man.places[CHEST].translation);
            let way = tf.rotation.inverse() * (target - chest);
            let most = if man.act == Act::Prone { 0.16 } else { 0.5 };
            pitch = way.y.atan2(way.xz().length()).clamp(-most, most);
            yaw = (-way.x).atan2(-way.z).clamp(-0.8, 0.8);
        }
        let ease = 1.0 - (-dt * 9.0).exp();
        man.pitch += (pitch - man.pitch) * ease;
        man.yaw += (yaw - man.yaw) * ease;
        man.recoil *= (-dt * 16.0).exp();
        let lean = Quat::from_rotation_y(man.yaw) * Quat::from_rotation_x(man.pitch + man.recoil * 0.05);
        man.places = moves.places(&pose, lean);
        for (e, place) in man.joints.iter().zip(&man.places) {
            if let Ok(mut t) = joints.get_mut(*e) {
                *t = *place;
            }
        }
    }
}

/// Somebody who has fallen.
#[derive(Component)]
pub struct Corpse {
    joints: [Entity; COUNT],
    body: Ragdoll,
    /// Falls when the shot arrives.
    wait: f32,
    age: f32,
    fading: Option<f32>,
}

impl Corpse {
    pub fn fades(&self) -> bool {
        self.fading.is_some()
    }

    pub fn middle(&self) -> Vec3 {
        self.body.middle()
    }
}

/// How long the dead stay, and how long it takes them to fade, in seconds.
const LIE: f32 = 50.0;
const FADE: f32 = 4.0;
/// More than this many and the first ones go early.
const MOST: usize = 70;

/// Turn a unit that was killed into a body, which falls `wait` seconds from now.
pub fn fall(commands: &mut Commands, e: Entity, man: &Man, tf: &GlobalTransform, wait: f32) {
    let tf = tf.compute_transform();
    let places: Places = std::array::from_fn(|j| tf * man.places[j]);
    let body = Ragdoll::new(&places, tf.scale.x, man.velocity.extend(0.0).xzy(), man.struck.0, man.struck.1);
    commands
        .entity(e)
        .remove::<(Unit, Track, Man, Selected, crate::combat::Weapon)>()
        .insert(Corpse { joints: man.joints, body, wait, age: 0.0, fading: None });
}

#[allow(clippy::type_complexity)]
pub fn move_corpses(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    ids: Res<Entities>,
    buildings: Query<&Building>,
    mut corpses: Query<(Entity, &mut Corpse, &Transform, &Children)>,
    mut joints: Query<&mut Transform, (Without<Corpse>, Without<Building>)>,
    badges: Query<(), With<Badge>>,
    skins: Query<(), With<SkinnedMesh>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut ages: Vec<f32> = corpses.iter().filter(|c| c.1.fading.is_none()).map(|c| c.1.age).collect();
    ages.sort_by(f32::total_cmp);
    let oldest = ages.get(MOST).copied().unwrap_or(f32::MAX);
    for (e, mut corpse, tf, children) in &mut corpses {
        let corpse = &mut *corpse;
        if corpse.age == 0.0 {
            for c in children.iter().filter(|c| badges.contains(*c)) {
                commands.entity(c).despawn();
            }
        }
        corpse.age += dt;
        if corpse.age < corpse.wait {
            continue;
        }
        if corpse.fading.is_none() {
            // Nobody builds on top of the dead, but nests are full of them.
            let hex = Hex::from_plane(corpse.body.middle().xz());
            let built_on = game.occupied.get(&hex).and_then(|b| buildings.get(*ids.0.get(b)?).ok());
            let built_on = built_on.and_then(|b| game.tech.building(&b.v.def)).is_some_and(|d| d.shelters == 0);
            if corpse.age > LIE || corpse.age >= oldest || built_on {
                corpse.fading = Some(0.0);
            }
        }
        if let Some(t) = &mut corpse.fading {
            let step = |t: f32| (t / FADE * DITHER as f32) as u8;
            let was = step(*t);
            *t += dt;
            let now = step(*t);
            if now >= DITHER {
                commands.entity(e).despawn();
                continue;
            }
            if now != was {
                for c in children.iter().filter(|c| skins.contains(*c)) {
                    commands.entity(c).insert(dissolve(now));
                }
            }
        }
        if corpse.body.still() {
            continue;
        }
        corpse.body.advance(dt, &|p| game.map.height_at(p));
        let back = tf.compute_affine().inverse();
        for (j, place) in corpse.joints.iter().zip(corpse.body.places()) {
            if let Ok(mut t) = joints.get_mut(*j) {
                *t = Transform { translation: back.transform_point3(place.translation), rotation: tf.rotation.inverse() * place.rotation, scale: Vec3::ONE };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moves() -> Moves {
        Moves::read(&crate::assets::assets_dir().join("data/men.bin"))
    }

    #[test]
    fn men_have_all_their_clips() {
        let m = moves();
        assert_eq!(m.arms.len(), 2);
        for arms in &m.arms {
            for act in [Act::Rest, Act::Look, Act::Alert, Act::Run, Act::Stand, Act::Kneel, Act::Prone, Act::Rise] {
                let clip = arms.clip(act);
                assert!(clip.length() > 0.4, "{act:?}");
                for t in 0..clip.poses.len() * 2 {
                    let places = m.places(&clip.at(t as f32 + 0.5), Quat::IDENTITY);
                    assert!(places.iter().all(|p| p.is_finite() && (-0.03..0.5).contains(&p.translation.y)), "{act:?} at {t}: {places:?}");
                }
            }
            assert!(arms.clip(Act::Run).stride > 0.4);
        }
    }

    #[test]
    fn barrels_point_ahead_at_the_height_of_the_stance() {
        let m = moves();
        for arms in &m.arms {
            let height = |act| {
                let gun = m.places(&arms.clip(act).at(0.0), Quat::IDENTITY)[GUN];
                assert!((gun.rotation * Vec3::NEG_Z).dot(Vec3::NEG_Z) > 0.99, "{act:?} should aim ahead");
                gun.transform_point(arms.muzzle).y
            };
            let (stand, kneel, prone) = (height(Act::Stand), height(Act::Kneel), height(Act::Prone));
            assert!(stand > kneel + 0.05 && kneel > prone + 0.05 && prone > 0.03, "{stand} {kneel} {prone}");
        }
    }

    #[test]
    fn men_fire_in_all_stances_but_not_lying_in_a_nest() {
        let mut rng = rand::rng();
        let mut seen = |launcher, walled| {
            let all: Vec<Act> = (0..400).map(|_| choose_stance(&mut rng, launcher, walled)).collect();
            [Act::Stand, Act::Kneel, Act::Prone].map(|a| all.contains(&a))
        };
        assert_eq!(seen(false, false), [true; 3]);
        assert_eq!(seen(true, false), [true; 3]);
        assert_eq!(seen(false, true), [true, true, false]);
    }
}
