//! Infantry: motion-captured men who run, stand about, and fire standing, kneeling
//! or lying down. The clips are made by tools/blender/motion.py. What a man does
//! here is only the picture of it; the rules know nothing of stances like these.

use crate::assets::Models;
use crate::combat::explode;
use crate::fx::{Bit, Fx, Look, Pic, any};
use crate::map::WATER_Y;
use crate::camera::CameraRig;
use crate::faction::Faction;
use crate::game::{Building, Selected, Track, Unit};
use crate::hex::Hex;
use crate::play::{Entities, Game};
use crate::ragdoll::Ragdoll;
use crate::ui::Curtain;
use crate::weather::roam;
use bevy::camera::visibility::{DynamicSkinnedMeshBounds, VisibilityRange};
use bevy::mesh::skinning::SkinnedMesh;
use bevy::prelude::*;
use hardline_sim::tech::Round;
use hardline_sim::units::Kind;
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
use joint::*;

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
    /// A grenade.
    Throw,
    /// Up from lying down, and the same backwards.
    Rise,
    Drop,
    /// With a jetpack.
    Fly,
    Swim,
    /// Fixing a charge to something.
    Plant,
}

/// How many metres of the models in tools/blender one unit of length here is.
const METRES: f32 = 3.8;

/// A place on a model as Blender has it: to the right, ahead and up, in metres.
fn spot(right: f32, ahead: f32, up: f32) -> Vec3 {
    Vec3::new(right, up, -ahead) / METRES
}

/// How a kind of soldier fights.
#[derive(Debug, PartialEq)]
struct Drill {
    model: &'static str,
    /// The set of clips, in the order of WEAPONS in motion.py.
    arms: usize,
    /// How often he fires standing and kneeling; otherwise he lies down.
    stand: f32,
    kneel: f32,
    /// How hard his weapon kicks.
    kick: f32,
}

const DRILLS: &[Drill] = &[
    Drill { model: "marine", arms: 0, stand: 0.36, kneel: 0.32, kick: 1.0 },
    Drill { model: "conscript", arms: 0, stand: 0.36, kneel: 0.32, kick: 1.0 },
    // He stays on his feet, for others to see.
    Drill { model: "sergeant", arms: 0, stand: 0.7, kneel: 0.3, kick: 1.0 },
    Drill { model: "rocketeer", arms: 1, stand: 0.4, kneel: 0.45, kick: 3.5 },
    Drill { model: "flak", arms: 1, stand: 0.55, kneel: 0.45, kick: 1.6 },
    Drill { model: "engineer", arms: 2, stand: 0.45, kneel: 0.55, kick: 0.0 },
    Drill { model: "grenadier", arms: GRENADES, stand: 1.0, kneel: 0.0, kick: 0.0 },
    Drill { model: "sniper", arms: 9, stand: 0.1, kneel: 0.4, kick: 4.0 },
    Drill { model: "medic", arms: 2, stand: 0.45, kneel: 0.55, kick: 0.0 },
    Drill { model: "jet", arms: 10, stand: 0.6, kneel: 0.4, kick: 1.0 },
    Drill { model: "cruise", arms: 1, stand: 0.25, kneel: 0.75, kick: 5.0 },
    Drill { model: "commando", arms: 11, stand: 0.6, kneel: 0.3, kick: 0.9 },
    Drill { model: "seal", arms: 11, stand: 0.45, kneel: 0.35, kick: 0.9 },
    Drill { model: "mech", arms: 7, stand: 1.0, kneel: 0.0, kick: 1.8 },
    Drill { model: "mechanic", arms: 2, stand: 0.45, kneel: 0.55, kick: 0.0 },
    Drill { model: "commissar", arms: 5, stand: 1.0, kneel: 0.0, kick: 2.2 },
    Drill { model: "flamer", arms: 4, stand: 1.0, kneel: 0.0, kick: 0.2 },
    Drill { model: "mortar", arms: 6, stand: 0.0, kneel: 1.0, kick: 0.0 },
    Drill { model: "cyborg", arms: 7, stand: 1.0, kneel: 0.0, kick: 0.6 },
    Drill { model: "fanatic", arms: 8, stand: 1.0, kneel: 0.0, kick: 0.0 },
    Drill { model: "scuba", arms: 8, stand: 1.0, kneel: 0.0, kick: 0.0 },
];
const GRENADES: usize = 3;
/// From this one on, the sets have only what is not done as with a rifle.
const LIKE_RIFLES: usize = 9;
const SWIMMERS: usize = 11;

fn drill(model: &str) -> Option<&'static Drill> {
    DRILLS.iter().find(|d| d.model == model)
}

/// Where a throw begins in its clip, when the hand lets go and when it has the next
/// one, in frames; and how much faster it is than a pitcher's.
const WIND_UP: f32 = 6.0;
const LET_GO: f32 = 23.0;
const RELOADED: f32 = 42.0;
const HASTE: f32 = 1.7;
/// The same in seconds.
pub const WIND_UP_TIME: f32 = (LET_GO - WIND_UP) / (30.0 * HASTE);

struct Arms {
    muzzle: Vec3,
    clips: Vec<(String, Clip)>,
}

impl Arms {
    fn find(&self, act: Act) -> Option<&Clip> {
        let name = match act {
            Act::Rest => "rest",
            Act::Look => "look",
            Act::Alert => "alert",
            Act::Run => "run",
            Act::Stand => "stand",
            Act::Kneel => "kneel",
            Act::Prone => "prone",
            Act::Throw => "throw",
            Act::Rise | Act::Drop => "rise",
            Act::Fly => "fly",
            Act::Swim => "swim",
            Act::Plant => "plant",
        };
        self.clips.iter().find(|c| c.0 == name).map(|c| &c.1)
    }
}

/// Everything men can do, from assets/data/men.bin.
#[derive(Resource)]
pub struct Moves {
    parents: Vec<Option<usize>>,
    pub rest: Vec<Vec3>,
    /// With a rifle, a launcher, a tool, a grenade and so on: see `Drill`.
    arms: Vec<Arms>,
}

impl Moves {
    /// How something is done with such arms.
    fn clip(&self, arms: usize, act: Act) -> &Clip {
        // Whoever is thrown to the ground lies there as a rifleman does.
        let rifle = (arms >= LIKE_RIFLES || matches!(act, Act::Prone | Act::Drop | Act::Rise)).then_some(0);
        // All who can swim do so as the commando does.
        let swimmer = (act == Act::Swim).then_some(SWIMMERS);
        std::iter::once(arms).chain(swimmer).chain(rifle).find_map(|a| self.arms[a].find(act)).unwrap_or_else(|| panic!("no {act:?} for {arms}"))
    }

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
    drill: &'static Drill,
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
    /// How far the barrels of a gatling gun have turned, and how fast they do.
    turned: f32,
    whirl: f32,
    /// How far what he holds is set down, or slung on his back, 0..1.
    laid: f32,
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

    /// Where his shots start from, in the world: the end of the barrel, or the hand
    /// that lets go.
    pub fn muzzle(&self, moves: &Moves, unit: &GlobalTransform, round: Round) -> Vec3 {
        let arms = &moves.arms[self.drill.arms];
        // So many metres down a forearm that is a gun.
        let barrel = |elbow: usize, long: f32| self.places[elbow].transform_point((moves.rest[elbow + 1] - moves.rest[elbow]).normalize() * long / METRES);
        unit.transform_point(match (self.drill.model, round) {
            ("cyborg", Round::Bullet) => self.places[GUN].transform_point(spot(0.03, 0.46, 0.0)),
            ("cyborg", _) => barrel(L_FORE, 0.68),
            ("mech", Round::Rocket) => self.on(moves, CHEST, spot(if rand::random() { 0.36 } else { -0.36 }, 0.16, 1.86)),
            ("mech", _) => barrel(R_FORE, 0.72),
            _ if self.drill.arms == GRENADES => moves.places(&moves.clip(GRENADES, Act::Throw).at(LET_GO), Quat::IDENTITY)[GUN].transform_point(arms.muzzle),
            _ => self.places[GUN].transform_point(arms.muzzle),
        })
    }

    /// Where a point of the model at rest is now, if it belongs to this joint.
    fn on(&self, moves: &Moves, joint: usize, at: Vec3) -> Vec3 {
        self.places[joint].transform_point(at - moves.rest[joint])
    }

    /// Has he got his tool up?
    pub fn works(&self) -> bool {
        self.blend >= 1.0 && matches!(self.act, Act::Stand | Act::Kneel)
    }

    /// Where to hit him.
    pub fn middle(&self, unit: &GlobalTransform) -> Vec3 {
        unit.transform_point(self.places[SPINE].translation.lerp(self.places[CHEST].translation, 0.5))
    }

    /// He shoots, or throws; in how many seconds is it on its way?
    pub fn fired(&mut self, round: Round) -> f32 {
        if round == Round::Charge {
            return 0.0;
        }
        self.recoil = self.drill.kick * if round == Round::Shell { 5.0 } else { 1.0 };
        if round == Round::Bullet {
            self.whirl = 34.0;
        }
        if self.drill.arms != GRENADES {
            return 0.0;
        }
        self.begin(Act::Throw, WIND_UP, 0.1);
        WIND_UP_TIME
    }

    /// Hit by something that goes `way`. What explodes throws him, however little
    /// it took.
    pub fn hit(&mut self, way: Vec3, damage: f32, round: Round) {
        let force = match round {
            Round::Charge | Round::Cruise | Round::Warhead | Round::Howitzer | Round::Bomb | Round::Nuclear | Round::Orbital => 80.0,
            Round::Mortar | Round::Torpedo => damage.max(60.0),
            // Thrown about by teeth and claws.
            Round::Bite | Round::Crush => damage.clamp(45.0, 75.0),
            Round::Shell | Round::Uranium | Round::Rocket | Round::Grenade | Round::Plasma => damage.max(45.0),
            Round::Flame | Round::Napalm | Round::Radiation | Round::Emp => 0.0,
            Round::Bullet | Round::Autocannon | Round::Slug | Round::Flak | Round::Drone => damage.min(20.0),
        };
        self.struck = (way.normalize_or_zero(), force);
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
    drill(model).is_some()
}

/// Give a unit its body.
pub fn embody(unit: &mut EntityCommands, models: &Models, moves: &Moves, faction: Faction, model: &str, at: Vec2) {
    let mut rng = rand::rng();
    let drill = drill(model).expect("a man");
    let rest = moves.clip(drill.arms, Act::Rest);
    let frame = rng.random_range(0.0..rest.poses.len() as f32);
    let shown = rest.at(frame);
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
        drill,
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
        turned: 0.0,
        whirl: 0.0,
        laid: 0.0,
        at,
        velocity: Vec2::ZERO,
        places,
        struck: (Vec3::ZERO, 0.0),
    });
}

/// How finely something can dissolve.
pub const DITHER: u8 = 16;

/// Leave out so many sixteenths of the pixels. A see-through body would show
/// everything under its clothes. This is meant for models that take over from
/// each other at a distance, so put that so far out that the camera's own does
/// not count. The living have it too, as it takes shaders of its own.
pub fn dissolve(gone: u8) -> VisibilityRange {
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
        let all = Faction::ALL.into_iter().flat_map(|f| DRILLS.iter().map(move |d| (f, d.model)));
        for (faction, model) in all.filter(|(f, m)| models.has(*f, m)) {
            let mut man = commands.spawn((Rehearsal, Transform::from_translation(rig.focus - Vec3::Y * 3.0), Visibility::default()));
            embody(&mut man, &models, &moves, faction, model, rig.focus.xz());
        }
    }
}

/// How to fire: standing, down on one knee or lying down, by chance.
fn choose_stance(rng: &mut impl Rng, drill: &Drill, walled: bool) -> Act {
    // Out of a nest nobody can see lying down.
    let most = if walled { drill.stand + drill.kneel } else { 1.0 };
    let roll = rng.random_range(0.0..most);
    if roll < drill.stand {
        Act::Stand
    } else if roll < drill.stand + drill.kneel || walled {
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
    mut fx: ResMut<Fx>,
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
        let clip_of = |act: Act| moves.clip(man.drill.arms, act);
        let gone = tf.translation.xz() - man.at;
        man.at = tf.translation.xz();
        man.velocity = man.velocity.lerp(gone / dt, 1.0 - (-dt * 12.0).exp());
        // An engineer aims his tool.
        let goal = unit.v.aim.or(unit.v.mending).map(Vec2::from);
        man.calm = if goal.is_some() { 0.0 } else { man.calm + dt };

        // What to do now?
        let act = man.act;
        let done = man.frame / clip_of(act).fps >= clip_of(act).length() - 1e-3;
        // In the air, or in water too deep to stand in.
        let afloat = matches!(unit.v.kind, Kind::Swimmer | Kind::Diver) && game.map.height_at(man.at) < WATER_Y - 0.1;
        let off_ground = (unit.v.kind == Kind::Flying).then_some(Act::Fly).or(afloat.then_some(Act::Swim));
        let plants = man.drill.model == "commando" && unit.v.aim.is_some_and(|a| game.occupied.contains_key(&Hex::from_plane(a.into())));
        let firing = matches!(act, Act::Stand | Act::Kneel | Act::Prone | Act::Drop | Act::Throw);
        if let Some(how) = off_ground {
            if act != how {
                man.begin(how, rng.random_range(0.0..40.0), 0.4);
            }
        } else if unit.v.pinned {
            // Sound waves hold him down: he crawls.
            match act {
                Act::Prone => {}
                Act::Drop if !done => {}
                Act::Drop => man.begin(Act::Prone, 0.0, 0.12),
                _ => man.begin(Act::Drop, 0.0, 0.14),
            }
        } else if unit.v.moving {
            if act != Act::Run {
                let start = rng.random_range(0.0..clip_of(Act::Run).poses.len() as f32);
                man.begin(Act::Run, start, if act == Act::Prone { 0.5 } else { 0.25 });
            }
        } else if man.calm == 0.0 {
            man.rethink -= dt;
            if !firing || man.rethink <= 0.0 {
                let walled = game.occupied.get(&unit.v.hex).is_some_and(|b| {
                    let b = ids.0.get(b).and_then(|e| buildings.get(*e).ok());
                    b.and_then(|b| game.tech.building(&b.v.def)).is_some_and(|d| d.shelters > 0)
                });
                man.stance = choose_stance(&mut rng, man.drill, walled);
                man.rethink = rng.random_range(5.0..11.0);
            }
            let wanted = if plants { Act::Plant } else { man.stance };
            match (act, wanted) {
                (Act::Drop, Act::Prone) | (Act::Throw, _) if !done => {}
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
                Act::Throw if done => man.begin(Act::Stand, 0.0, 0.12),
                Act::Stand | Act::Kneel if man.calm > 1.6 => {
                    fx.noise("reload", tf.translation, rng.random_range(0.0..0.6));
                    man.begin(Act::Alert, 0.0, 0.5)
                }
                Act::Rise if done => man.begin(Act::Alert, 0.0, 0.12),
                Act::Plant if man.calm > 0.5 => man.begin(Act::Alert, 0.0, 0.4),
                Act::Run | Act::Fly | Act::Swim => man.begin(if man.calm < 12.0 { Act::Alert } else { Act::Rest }, rng.random_range(0.0..90.0), 0.3),
                Act::Alert if man.calm > 12.0 => man.begin(Act::Rest, rng.random_range(0.0..90.0), 1.0),
                Act::Rest if man.frame > 4.0 * clip_of(act).poses.len() as f32 => man.begin(Act::Look, 0.0, 0.8),
                Act::Look if done => man.begin(Act::Rest, rng.random_range(0.0..200.0), 0.8),
                _ => {}
            }
        }

        // How does that look?
        let clip = clip_of(man.act);
        let stepped = man.frame;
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
            Act::Throw => {
                man.frame += dt * clip.fps * HASTE;
                clip.at(man.frame)
            }
            Act::Swim => {
                // He treads water when he has nowhere to go.
                man.frame += dt * clip.fps * (0.35 + man.velocity.length() * 0.75);
                clip.at(man.frame)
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
        if let Some(aim) = goal.filter(|_| firing || act == Act::Fly) {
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
        // On his elbows, one after the other.
        let crawl = if man.act == Act::Prone && unit.v.moving { 0.3 * ((man.at.x + man.at.y) * 16.0).sin() } else { 0.0 };
        let lean = Quat::from_rotation_y(man.yaw + crawl) * Quat::from_rotation_x(man.pitch + man.recoil * 0.05);
        man.places = moves.places(&pose, lean);
        if man.act == Act::Throw && (LET_GO..RELOADED).contains(&man.frame) {
            man.places[GUN].scale = Vec3::ZERO; // it is on its way
        }
        lay_down(man, dt);
        let step = clip.poses.len() as f32 / 2.0;
        let trod = man.act == Act::Run && (stepped / step) as i32 != (man.frame / step) as i32;
        adorn(&mut fx, man, &moves, tf, dt, trod, if trod { crate::sound::step(&game.map, man.at) } else { "step_soft" });
        for (e, place) in man.joints.iter().zip(&man.places) {
            if let Ok(mut t) = joints.get_mut(*e) {
                *t = *place;
            }
        }
    }
}

/// What he holds is not always in his hands: a mortar stands on the ground when it
/// fires, a rifle is on the back of whoever swims or has his hands full, and the
/// barrels of a gatling gun turn.
fn lay_down(man: &mut Man, dt: f32) {
    let (mortar, act) = (man.drill.model == "mortar", man.act);
    let away = if mortar { act == Act::Kneel } else { matches!(act, Act::Swim | Act::Plant) };
    man.laid += (f32::from(away) - man.laid) * (1.0 - (-dt * 7.0).exp());
    if man.laid > 0.01 {
        let to = if mortar {
            // On its plate, pointing up over his knee.
            let turn = Quat::from_rotation_y(man.yaw);
            let up = turn * Quat::from_rotation_x(1.08);
            Transform { translation: turn * spot(0.0, 0.46, 0.02) - up * spot(-0.02, -0.5, 0.15), rotation: up, ..default() }
        } else {
            let back = Transform { translation: spot(0.02, -0.2, 0.05), rotation: Quat::from_rotation_z(0.6) * Quat::from_rotation_x(1.5), ..default() };
            man.places[CHEST] * back
        };
        let gun = &mut man.places[GUN];
        gun.translation = gun.translation.lerp(to.translation, man.laid);
        gun.rotation = gun.rotation.slerp(to.rotation, man.laid);
    }
    if man.drill.model == "cyborg" {
        man.whirl *= (-dt * 1.6).exp();
        man.turned = (man.turned + man.whirl * dt) % std::f32::consts::TAU;
        // About the middle of the barrels, which is not where he would hold it.
        let (axis, spin) = (spot(0.03, 0.0, 0.0), Quat::from_rotation_z(man.turned));
        let gun = &mut man.places[GUN];
        gun.translation += gun.rotation * (axis - spin * axis);
        gun.rotation *= spin;
    }
}

/// Jets, fuses, chimneys, heavy steps and ripples.
fn adorn(fx: &mut Fx, man: &Man, moves: &Moves, tf: &Transform, dt: f32, trod: bool, ground: &'static str) {
    let now = |per_second: f32| rand::random::<f32>() < per_second * dt;
    let at = |joint: usize, p: Vec3| tf.transform_point(man.on(moves, joint, p));
    match (man.drill.model, man.act) {
        ("jet", Act::Fly) => {
            let down = tf.rotation * man.places[CHEST].rotation * Vec3::NEG_Y;
            for side in [-1.0, 1.0] {
                let nozzle = at(CHEST, spot(side * 0.235, -0.255, 0.93));
                let flicker = rand::random_range(0.7..1.25);
                fx.streak(nozzle + down * 0.36 * flicker, nozzle, 0.03, Vec3::new(1.0, 3.4, 9.0));
                fx.glow(nozzle + down * 0.03, 0.13 * flicker, Vec3::new(0.5, 1.8, 5.0));
                if now(26.0) {
                    fx.add(Bit::new(Pic::Fire, Look::Flame, nozzle + down * 0.12).going(down * 2.2 + any(0.25)).drag(2.0).size(0.045, 0.02).life(0.2));
                }
                if now(9.0) {
                    fx.add(Bit::new(Pic::Smoke, Look::Steam, nozzle + down * 0.4).going(down * 1.3 + any(0.2)).drag(1.5).size(0.05, 0.24).life(0.9));
                }
            }
            fx.light(at(CHEST, spot(0.0, -0.3, 0.8)), Look::Blue, 2.5e5, 2.6, 0.03, 0.0);
        }
        ("fanatic", _) => {
            // The fuse, which is lit from the start.
            let fuse = tf.transform_point(man.places[GUN].transform_point(spot(0.035, 0.0, 0.335)));
            fx.glow(fuse, 0.07 * rand::random_range(0.6..1.4), Vec3::new(8.0, 3.2, 0.6));
            if now(34.0) {
                fx.add(Bit::new(Pic::Streak, Look::Hot, fuse).going(any(0.9) + Vec3::Y * 0.6).weight(0.5).size(0.008, 0.003).life(0.3));
            }
            if now(7.0) {
                fx.add(Bit::new(Pic::Smoke, Look::Smoke, fuse).going(Vec3::Y * 0.35 + any(0.06)).size(0.02, 0.1).life(0.8).strength(0.6));
            }
        }
        ("flamer", _) => {
            let mouth = tf.transform_point(man.places[GUN].transform_point(spot(0.01, 0.75, 0.12)));
            fx.glow(mouth, 0.05 * rand::random_range(0.7..1.3), Vec3::new(6.0, 2.0, 0.4));
        }
        ("cyborg", _) => {
            for side in [-1.0, 1.0] {
                if now(if man.act == Act::Run { 5.0 } else { 2.2 }) {
                    fx.add(Bit::new(Pic::Smoke, Look::Smoke, at(CHEST, spot(side * 0.12, -0.34, 1.87))).going(Vec3::Y * 0.7 + any(0.08)).drag(0.4).size(0.03, 0.22).life(1.5).strength(0.55));
                }
            }
        }
        (model, Act::Swim) => {
            if matches!(model, "seal" | "scuba") && now(9.0) {
                // What he breathes out.
                let p = tf.transform_point(man.places[HEAD].translation).with_y(WATER_Y + 0.03) + any(0.1).with_y(0.0);
                fx.add(Bit::new(Pic::Bubble, Look::Water, p).size(0.015, 0.05).life(0.5).strength(0.6));
            }
            if now(3.0) {
                let p = tf.transform_point(man.places[HIPS].translation).with_y(WATER_Y + 0.03);
                fx.add(Bit::new(Pic::Ring, Look::Water, p).flat().size(0.1, 0.62).life(1.5).strength(0.3));
            }
            if now(8.0) {
                let hand = tf.transform_point(man.places[if rand::random() { L_HAND } else { R_HAND }].translation).with_y(WATER_Y + 0.03);
                fx.add(Bit::new(Pic::Smoke, Look::Water, hand).going(Vec3::Y * 0.7 + any(0.3)).weight(0.6).size(0.02, 0.09).life(0.4).strength(0.6));
            }
        }
        _ => {}
    }
    if trod {
        let heavy = matches!(man.drill.model, "mech" | "cyborg");
        fx.noise(if heavy { "step_mech" } else { ground }, tf.translation, 0.0);
    }
    if man.act == Act::Swim && now(0.8) {
        fx.noise("swim", tf.translation, 0.0);
    }
    if matches!(man.drill.model, "fanatic") && now(0.35) {
        fx.noise("fuse", tf.translation, 0.0);
    }
    if trod && matches!(man.drill.model, "mech" | "cyborg") {
        let feet = [L_FOOT, R_FOOT].map(|f| tf.transform_point(man.places[f].translation));
        let foot = if feet[0].y < feet[1].y { feet[0] } else { feet[1] };
        for _ in 0..4 {
            fx.add(Bit::new(Pic::Smoke, Look::Dust, foot - Vec3::Y * 0.05).going(any(0.7).with_y(0.12)).drag(2.4).size(0.05, 0.22).life(0.8).strength(0.6));
        }
    }
}

/// What became of him.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fate {
    Shot,
    /// By something that went off close by.
    Thrown,
    /// On fire: he runs before he falls.
    Burnt,
    /// By plasma.
    Seared,
    /// More machine than man: he goes up like one.
    Wrecked,
}

impl Fate {
    pub fn by(round: Round, kind: Kind) -> Self {
        match round {
            _ if kind == Kind::Heavy => Fate::Wrecked,
            Round::Flame | Round::Napalm | Round::Radiation => Fate::Burnt,
            Round::Plasma | Round::Orbital | Round::Emp => Fate::Seared,
            Round::Bullet | Round::Autocannon | Round::Slug | Round::Flak | Round::Drone | Round::Bite | Round::Crush => Fate::Shot,
            Round::Shell | Round::Uranium | Round::Rocket | Round::Grenade | Round::Mortar | Round::Cruise | Round::Warhead | Round::Charge | Round::Howitzer | Round::Torpedo | Round::Bomb | Round::Nuclear => Fate::Thrown,
        }
    }

    fn charred(self) -> bool {
        matches!(self, Fate::Burnt | Fate::Seared | Fate::Wrecked)
    }

    /// For how long he burns, and smokes, once he lies there.
    fn burns(self) -> (f32, f32) {
        match self {
            Fate::Shot => (0.0, 0.0),
            Fate::Thrown => (0.0, 1.1),
            Fate::Burnt => (5.0, 10.0),
            Fate::Seared => (0.0, 5.0),
            Fate::Wrecked => (6.0, 12.0),
        }
    }
}

/// Somebody on fire who runs, blind, for so much longer.
struct Blind {
    left: f32,
    way: f32,
    frame: f32,
    arms: usize,
}

/// Somebody who has fallen.
#[derive(Component)]
pub struct Corpse {
    joints: [Entity; COUNT],
    fate: Fate,
    runs: Option<Blind>,
    /// As he was when he was hit; his body, once he falls.
    man: (Places, Vec2, (Vec3, f32)),
    body: Option<Ragdoll>,
    middle: Vec3,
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
        self.body.as_ref().map_or(self.middle, |b| b.middle())
    }
}

/// How long the dead stay, and how long it takes them to fade, in seconds.
const LIE: f32 = 50.0;
const FADE: f32 = 4.0;
/// More than this many and the first ones go early.
const MOST: usize = 70;

/// Turn a unit that was killed into a body, which falls `wait` seconds from now.
pub fn fall(commands: &mut Commands, e: Entity, man: &Man, tf: &GlobalTransform, wait: f32, fate: Fate) {
    let tf = tf.compute_transform();
    let places: Places = std::array::from_fn(|j| tf * man.places[j]);
    let on_foot = !matches!(man.act, Act::Fly | Act::Swim);
    let runs = (fate == Fate::Burnt && on_foot).then(|| Blind { left: rand::random_range(1.0..2.3), way: rand::random_range(0.0..std::f32::consts::TAU), frame: man.frame, arms: man.drill.arms });
    commands
        .entity(e)
        .remove::<(Unit, Track, Man, Selected, crate::combat::Weapon)>()
        .insert(Corpse { joints: man.joints, fate, runs, middle: places[HIPS].translation, man: (places, man.velocity, man.struck), body: None, wait, age: 0.0, fading: None });
}

#[allow(clippy::type_complexity)]
pub fn move_corpses(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    ids: Res<Entities>,
    (models, moves, mut fx): (Res<Models>, Res<Moves>, ResMut<Fx>),
    buildings: Query<&Building>,
    mut corpses: Query<(Entity, &mut Corpse, &mut Transform, &Children)>,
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
    for (e, mut corpse, mut tf, children) in &mut corpses {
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
        let char = |commands: &mut Commands| {
            for c in children.iter().filter(|c| skins.contains(*c)) {
                commands.entity(c).insert(MeshMaterial3d(models.charred.clone()));
            }
        };
        if let Some(run) = &mut corpse.runs {
            run.left -= dt;
            if run.left > 0.0 {
                let places = stagger(run, &moves, &game, &mut fx, &mut tf, dt);
                for (j, place) in corpse.joints.iter().zip(&places) {
                    if let Ok(mut t) = joints.get_mut(*j) {
                        *t = *place;
                    }
                }
                corpse.man.0 = places.map(|p| *tf * p);
                corpse.middle = corpse.man.0[HIPS].translation;
                continue;
            }
            corpse.man.1 = Vec2::from_angle(run.way) * STAGGER;
            corpse.runs = None;
        }
        if corpse.body.is_none() {
            let (places, velocity, struck) = &corpse.man;
            corpse.body = Some(Ragdoll::new(places, tf.scale.x, velocity.extend(0.0).xzy(), struck.0, struck.1));
            if corpse.fate.charred() {
                char(&mut commands);
            }
            if corpse.fate == Fate::Wrecked {
                explode(&mut fx, &game.map, corpse.middle, 0.62, crate::combat::Boom::Fire, 0.0);
            }
            // Counted from here on.
            corpse.wait = corpse.age;
        }
        smoulder(&mut fx, corpse, dt);
        let body = corpse.body.as_mut().unwrap();
        if corpse.fading.is_none() {
            // Nobody builds on top of the dead, but nests are full of them.
            let hex = Hex::from_plane(body.middle().xz());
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
        if body.still() {
            continue;
        }
        body.advance(dt, &|p| game.map.height_at(p));
        let back = tf.compute_affine().inverse();
        for (j, place) in corpse.joints.iter().zip(body.places()) {
            if let Ok(mut t) = joints.get_mut(*j) {
                *t = Transform { translation: back.transform_point3(place.translation), rotation: tf.rotation.inverse() * place.rotation, scale: Vec3::ONE };
            }
        }
    }
}

/// How fast somebody on fire runs.
const STAGGER: f32 = 2.1;

/// He runs to and fro with his arms in the air, in flames.
fn stagger(run: &mut Blind, moves: &Moves, game: &Game, fx: &mut Fx, tf: &mut Transform, dt: f32) -> Places {
    run.way += roam(run.left * 2.3) * dt * 5.0;
    let ahead = Vec2::from_angle(run.way);
    let to = tf.translation.xz() + ahead * STAGGER * dt;
    let next = Hex::from_plane(to + ahead * 0.35);
    if game.occupied.contains_key(&next) || game.map.get(next).is_none_or(|t| t.terrain.is_water() || t.terrain.ground_cost().is_none()) {
        run.way += dt * 9.0;
    } else {
        tf.translation = to.extend(game.map.height_at(to)).xzy();
    }
    let facing = Quat::from_rotation_y((-ahead.x).atan2(-ahead.y));
    tf.rotation = tf.rotation.slerp(facing, (dt * 10.0).min(1.0));
    let clip = moves.clip(run.arms, Act::Run);
    run.frame += STAGGER * dt / (clip.stride * tf.scale.x) * clip.poses.len() as f32;
    let mut pose = clip.at(run.frame);
    let t = run.left * 15.0;
    for (arm, side) in [(L_ARM, -1.0), (R_ARM, 1.0)] {
        pose.turns[arm] = Quat::from_rotation_z(side * (1.35 + 0.45 * (t + side).sin())) * Quat::from_rotation_x(0.5 * (t * 0.8 + side * 2.0).cos());
        pose.turns[arm + 1] = Quat::from_rotation_z(side * (0.5 + 0.4 * (t * 1.2).cos()));
        pose.turns[arm + 2] = Quat::IDENTITY;
    }
    let mut places = moves.places(&pose, Quat::from_rotation_x(0.15 * t.sin()));
    places[GUN].scale = Vec3::ZERO; // he has let go of it
    for j in [HIPS, CHEST, HEAD, L_FORE, R_FORE, L_THIGH, R_THIGH] {
        if rand::random::<f32>() < dt * 22.0 {
            let p = tf.transform_point(places[j].translation) + any(0.03);
            fx.lick(p, rand::random_range(0.16..0.27), rand::random::<f32>() < 0.2);
        }
    }
    fx.light(tf.translation + Vec3::Y * 0.5, Look::Hot, 5.0e5, 3.5, 0.03, 0.0);
    places
}

/// He burns for a while, or smokes, wherever he has come to lie.
fn smoulder(fx: &mut Fx, corpse: &Corpse, dt: f32) {
    let (Some(body), (burns, smokes)) = (&corpse.body, corpse.fate.burns()) else { return };
    let age = corpse.age - corpse.wait;
    let now = |per_second: f32| rand::random::<f32>() < per_second * dt;
    if age >= burns.max(smokes) {
        return;
    }
    let places = body.places();
    let spot = places[[HIPS, CHEST, HEAD, L_THIGH, R_SHIN, L_ARM, R_FORE][rand::random_range(0..7)]].translation;
    if age < burns && now(30.0 * (1.0 - age / burns) + 6.0) {
        fx.lick(spot, 0.2 * (1.0 - 0.6 * age / burns), now(12.0));
    }
    if corpse.fate == Fate::Seared && age < 2.4 {
        if now(26.0) {
            fx.add(Bit::new(Pic::Streak, Look::Violet, spot + any(0.05)).going(Vec3::Y * 0.8 + any(0.35)).drag(0.6).size(0.01, 0.003).life(0.6));
        }
        fx.glow(body.middle(), 0.5 * (1.0 - age / 2.4), Vec3::new(1.6, 0.12, 2.6));
    }
    if now(if age < 1.2 { 24.0 } else { 5.0 } * (1.0 - age / smokes)) {
        let look = if corpse.fate == Fate::Seared { Look::Plasma } else { Look::Soot };
        fx.add(Bit::new(Pic::Smoke, look, spot).going(Vec3::Y * 0.5 + any(0.1)).drag(0.3).size(0.05, 0.28).life(1.6).strength(0.6));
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
        for d in DRILLS {
            let mut acts = vec![Act::Rest, Act::Look, Act::Alert, Act::Run];
            if d.stand > 0.0 {
                acts.push(Act::Stand);
            }
            match d.model {
                "jet" => acts.push(Act::Fly),
                "commando" => acts.extend([Act::Swim, Act::Plant]),
                _ => {}
            }
            if d.kneel > 0.0 {
                acts.push(Act::Kneel);
            }
            if d.stand + d.kneel < 1.0 {
                acts.extend([Act::Prone, Act::Rise]);
            }
            if d.arms == GRENADES {
                acts.push(Act::Throw);
            }
            for act in acts {
                let clip = m.clip(d.arms, act);
                assert!(clip.length() > 0.4, "{act:?}");
                for t in 0..clip.poses.len() * 2 {
                    let places = m.places(&clip.at(t as f32 + 0.5), Quat::IDENTITY);
                    let low = if act == Act::Swim { -0.25 } else { -0.05 };
                    assert!(places.iter().all(|p| p.is_finite() && (low..0.62).contains(&p.translation.y)), "{act:?} at {t}: {places:?}");
                }
            }
            assert!(m.clip(d.arms, Act::Run).stride > 0.4);
        }
    }

    #[test]
    fn barrels_point_ahead_at_the_height_of_the_stance() {
        let m = moves();
        for i in [0, 1, 9] {
            let height = |act| {
                let gun = m.places(&m.clip(i, act).at(0.0), Quat::IDENTITY)[GUN];
                assert!((gun.rotation * Vec3::NEG_Z).dot(Vec3::NEG_Z) > 0.99, "{act:?} should aim ahead");
                gun.transform_point(m.arms[i].muzzle).y
            };
            let (stand, kneel, prone) = (height(Act::Stand), height(Act::Kneel), height(Act::Prone));
            assert!(stand > kneel + 0.05 && kneel > prone + 0.05 && prone > 0.03, "{stand} {kneel} {prone}");
        }
    }

    #[test]
    fn men_fire_in_all_stances_but_not_lying_in_a_nest() {
        let mut rng = rand::rng();
        let mut seen = |model, walled| {
            let all: Vec<Act> = (0..400).map(|_| choose_stance(&mut rng, drill(model).unwrap(), walled)).collect();
            [Act::Stand, Act::Kneel, Act::Prone].map(|a| all.contains(&a))
        };
        assert_eq!(seen("marine", false), [true; 3]);
        assert_eq!(seen("rocketeer", false), [true; 3]);
        assert_eq!(seen("marine", true), [true, true, false]);
        assert_eq!(seen("flak", false), [true, true, false]);
        assert_eq!(seen("grenadier", false), [true, false, false]);
        assert_eq!(seen("mortar", false), [false, true, false]);
        assert_eq!(seen("cyborg", true), [true, false, false]);
    }

    #[test]
    fn grenades_leave_the_hand_high_and_soon() {
        let m = moves();
        let places = m.places(&m.clip(GRENADES, Act::Throw).at(LET_GO), Quat::IDENTITY);
        assert!(places[GUN].translation.y > places[SPINE].translation.y, "{places:?}");
        assert_eq!(m.clip(GRENADES, Act::Throw).fps, 30.0);
        assert!((0.2..0.4).contains(&WIND_UP_TIME));
        // Everybody the barracks trains has a drill.
        let tech = hardline_sim::tech::TechTree::embedded();
        for id in &tech.building("barracks").unwrap().produces {
            let model = &tech.unit(id).unwrap().model;
            assert!(is_man(model) || crate::beasts::is_beast(model), "{id}");
        }
    }
}
