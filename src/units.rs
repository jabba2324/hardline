//! Units on the move: they glide from one view of the match to the next, over
//! the ground, on the water or through the air. Also their moving parts, and the
//! bars that show how they are doing.

use crate::assets::Models;
use crate::camera::MainCamera;
use crate::faction::Faction;
use crate::fx::{Bit, Fx, Look, Pic, any};
use crate::game::{Building, Selected, Track, Unit, draw_reach};
use crate::hex::{DIRECTIONS, Hex};
use crate::map::WATER_Y;
use crate::play::{Beat, Entities, Game};
use crate::towns;
use bevy::prelude::*;
use hardline_sim::rules::{turn, yaw};
use hardline_sim::tech::{On, UnitDef};
use hardline_sim::units::{Kind, reach};

pub fn move_units(
    time: Res<Time>,
    game: Res<Game>,
    ids: Res<Entities>,
    beat: Res<Beat>,
    models: Res<Models>,
    buildings: Query<&Building>,
    mut q: Query<(Entity, &Unit, &mut Track, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let map = &game.map;
    // Where others are in the air, for those who mean to hit them.
    let above: Vec<Vec3> = q.iter().filter(|u| u.1.kind == Kind::Flying).map(|u| u.3.translation).collect();
    // The height to clear at a point: ground, water or a roof.
    let floor = |p: Vec2| {
        let ground = map.height_at(p).max(WATER_Y);
        let roof = game.occupied.get(&Hex::from_plane(p)).and_then(|id| buildings.get(*ids.0.get(id)?).ok());
        let house = towns::roof(map, &models, p).unwrap_or(ground);
        (ground, roof.map_or(house, |b| b.v.ground + b.height))
    };
    for (e, unit, mut track, mut tf) in &mut q {
        let (at, heading) = track.at(beat.part());
        let turn = Quat::from_rotation_y(heading);
        if unit.kind == Kind::Flying {
            if dt <= 0.0 {
                continue;
            }
            let ease = 1.0 - (-dt * 6.0).exp();
            let going = ((at - tf.translation.xz()) / dt).clamp_length_max(20.0);
            track.velocity = track.velocity.lerp(going, ease);
            let velocity = track.velocity;
            let def = game.tech.unit(&unit.v.def);
            // Down to where somebody can climb in.
            let hover = if unit.v.low { 0.5 } else { def.map_or(1.5, |d| d.hover) };
            let mut low = f32::MIN;
            for p in [at, at + velocity * 0.45] {
                let (ground, roof) = floor(p);
                low = low.max(ground + hover).max(roof + 0.45);
            }
            let bob = (time.elapsed_secs_wrapped() * 1.7 + e.index_u32() as f32).sin() * 0.035;
            let (mut want, mut quick, mut pitch) = (low + bob, 3.0, 0.0);
            // Whoever crashes into something comes down on it.
            if let Some(aim) = unit.v.aim.map(Vec2::from)
                && def.and_then(|d| d.weapon.as_ref()).is_some_and(|w| w.suicide)
            {
                let far = aim.distance(at);
                let foe = above.iter().filter(|p| p.xz().distance(aim) < 0.7 && p.xz().distance(at) > 0.01).map(|p| p.y).reduce(f32::max);
                let end = foe.unwrap_or(floor(aim).0 + 0.3);
                want = end + (low - end) * (far / 5.0).clamp(0.0, 1.0);
                quick = 9.0;
                pitch = -((tf.translation.y - end) / far.max(0.8)).atan().clamp(-1.2, 1.2);
            }
            let y = tf.translation.y + (want - tf.translation.y) * (1.0 - (-dt * quick).exp());
            tf.translation = Vec3::new(at.x, y, at.y);
            let rotation = if def.is_some_and(|d| d.plane) {
                // Wings bank into the bend; the way it goes lags behind the way it will.
                let bend = -velocity.normalize_or_zero().perp_dot(going.normalize_or_zero()) * 6.0;
                turn * Quat::from_rotation_z((bend * 0.5).clamp(-0.95, 0.95))
            } else {
                let stiff = 11.0 * def.map_or(1.0, |d| bulk(d).max(1.0)).powi(2);
                Quat::from_rotation_arc(Vec3::Y, Vec3::new(velocity.x, stiff, velocity.y).normalize()) * turn * Quat::from_rotation_x(pitch)
            };
            tf.rotation = tf.rotation.slerp(rotation, (dt * 6.0).min(1.0));
        } else {
            // Sit on the ground, tilted with the slope; boats float level.
            let ground = map.height_at(at) + towns::heap(map, at);
            let boat = unit.kind.is_ship() || unit.kind.swims() && ground < WATER_Y;
            let mut y = if boat { WATER_Y } else { ground };
            if dt > 0.0 {
                track.velocity = track.velocity.lerp((at - tf.translation.xz()) / dt, 1.0 - (-dt * 6.0).exp());
            }
            if boat && matches!(unit.kind, Kind::Submarine | Kind::Diver) {
                // Its periscopes stay out of the water, for its own side to see.
                let deep = match unit.v.def.as_str() {
                    "stingray" => 0.13,
                    "kraken" => 0.32,
                    _ if unit.kind == Kind::Submarine => 0.27,
                    _ => 0.07,
                };
                let down = if unit.v.under { deep } else { 0.0 };
                y += (tf.translation.y - y).clamp(-deep, 0.0).lerp(-down, 1.0 - (-dt * 2.0).exp());
            }
            // One with a jetpack comes down gently.
            if tf.translation.y > y + 0.02 && game.tech.unit(&unit.v.def).is_some_and(|d| d.flies.is_some()) {
                y += (tf.translation.y - y - 0.6 * dt).max(0.0) * (-dt * 4.0).exp();
            }
            let to = Vec3::new(at.x, y, at.y);
            if tf.translation != to {
                tf.translation = to;
            }
            let up = if boat { Vec3::Y } else { map.ground.normal(at) };
            // Two wheels lean into the bend.
            let lean = if unit.v.def == "biker" && dt > 0.0 {
                let going = (at - tf.translation.xz()).normalize_or(track.velocity.normalize_or_zero());
                let ahead = (tf.rotation * Vec3::NEG_Z).xz().normalize_or_zero();
                let to = Vec2::from_angle(-heading - std::f32::consts::FRAC_PI_2);
                (-(ahead.perp_dot(to) + going.perp_dot(to) * 0.3) * 1.6).clamp(-0.6, 0.6)
            } else {
                0.0
            };
            let want = Quat::from_rotation_arc(Vec3::Y, up) * turn * Quat::from_rotation_z(lean);
            let rotation = if lean == 0.0 && (unit.kind == Kind::Vehicle || unit.kind.is_ship()) {
                // Just as it drives, or it would seem to slide; only the slope comes gently.
                let slope = tf.rotation.lerp(want, (dt * 9.0).min(1.0)) * Vec3::Y;
                Quat::from_rotation_arc(Vec3::Y, slope) * turn
            } else {
                tf.rotation.slerp(want, (dt * 9.0).min(1.0))
            };
            if tf.rotation != rotation {
                tf.rotation = rotation;
            }
        }
    }
}

/// Turns towards what the gunner on the roof aims at.
#[derive(Component)]
pub struct Gunner;

pub fn turn_gunners(time: Res<Time>, units: Query<&Unit>, mut guns: Query<(&ChildOf, &mut Transform), With<Gunner>>) {
    for (parent, mut tf) in &mut guns {
        let Ok(u) = units.get(parent.parent()) else { continue };
        let (want, rate) = match u.v.gunner {
            Some(aim) => (yaw(Vec2::from(aim) - Vec2::from(u.v.at)) - u.v.heading, 9.0),
            None => (0.0, 1.5),
        };
        tf.rotation = tf.rotation.slerp(Quat::from_rotation_y(want), (time.delta_secs() * rate).min(1.0));
    }
}

/// Turrets follow what their unit aims at.
pub fn turn_turrets(
    time: Res<Time>,
    units: Query<&Unit>,
    buildings: Query<(&Building, &Transform), Without<Turret>>,
    mut turrets: Query<(&ChildOf, &mut Transform), With<Turret>>,
) {
    for (parent, mut tf) in &mut turrets {
        if let Ok((b, stands)) = buildings.get(parent.parent()) {
            // It stays as it was after firing.
            if let Some(aim) = b.v.aim {
                let want = Quat::from_rotation_y(yaw(Vec2::from(aim) - b.v.at.to_plane()));
                tf.rotation = tf.rotation.slerp(stands.rotation.inverse() * want, (time.delta_secs() * 7.0).min(1.0));
            }
            continue;
        }
        let Ok(u) = units.get(parent.parent()) else { continue };
        let (want, rate) = match u.v.aim {
            Some(aim) => (yaw(Vec2::from(aim) - Vec2::from(u.v.at)) - u.v.heading, 7.0),
            None => (0.0, 2.0),
        };
        tf.rotation = tf.rotation.slerp(Quat::from_rotation_y(want), (time.delta_secs() * rate).min(1.0));
    }
}

/// Lines to units that draw energy from a relay post or rounds from a depot.
pub fn draw_supply(mut gizmos: Gizmos, game: Res<Game>, units: Query<(&Unit, &Transform, Has<Selected>)>, buildings: Query<&Building>) {
    for (u, tf, selected) in &units {
        let Some(own) = &u.v.own else { continue };
        let me = tf.translation;
        // How far what the selected ones do for others reaches.
        if selected && let Some(d) = game.tech.unit(&u.v.def) {
            if let Some(m) = &d.mends {
                draw_reach(&mut gizmos, &game.map, u.v.hex, m.range, Color::srgb(0.35, 0.9, 0.55));
            }
            for (range, color) in [(d.purges, Color::srgb(1.0, 0.35, 0.3)), (d.sonar, Color::srgb(0.3, 0.8, 0.9)), (d.jams, Color::srgb(1.0, 0.62, 0.15)), (d.suppresses, Color::srgb(0.35, 0.65, 1.0)), (d.detects, Color::srgb(0.95, 0.85, 0.25)), (d.supply.as_ref().map_or(0, |s| s.range), Color::srgb(1.0, 0.72, 0.2))].into_iter().filter(|r| r.0 > 0) {
                draw_reach(&mut gizmos, &game.map, u.v.hex, range, color);
            }
            if d.steadies > 0 {
                draw_reach(&mut gizmos, &game.map, u.v.hex, d.steadies, Color::srgb(0.45, 0.7, 1.0));
            }
        }
        let nearest = |want: &dyn Fn(&Building) -> bool, at: &dyn Fn(&Building) -> Vec3| {
            let mine = buildings.iter().filter(|b| b.v.owner == game.you && b.v.online && want(b));
            mine.map(at).min_by(|a, b| a.xz().distance(me.xz()).total_cmp(&b.xz().distance(me.xz())))
        };
        if own.charging
            && let Some(lens) = nearest(&|b| game.tech.building(&b.v.def).is_some_and(|d| d.linked), &|b| b.lens())
        {
            gizmos.line(lens, me + Vec3::Y * 0.1, game.color(game.you));
        }
        let depot = |b: &Building| game.tech.building(&b.v.def).is_some_and(|d| d.supply.is_some());
        // Vehicles get theirs from a supply drone, too.
        let carts = units.iter().filter(|(d, at, _)| {
            let s = game.tech.unit(&d.v.def).and_then(|d| d.supply.as_ref());
            d.v.owner == game.you && d.v.id != u.v.id && s.is_some_and(|s| s.serves(u.kind) && at.translation.xz().distance(me.xz()) <= reach(s.range) + 0.3)
        });
        let cart = carts.map(|(_, at, _)| at.translation + Vec3::Y * 0.4).min_by(|a, b| a.distance(me).total_cmp(&b.distance(me)));
        if own.loading
            && let Some(from) = nearest(&depot, &|b| b.middle(0.7)).into_iter().chain(cart).min_by(|a, b| a.xz().distance(me.xz()).total_cmp(&b.xz().distance(me.xz())))
        {
            gizmos.line(from, me + Vec3::Y * 0.15, Color::srgb(1.0, 0.72, 0.2));
        }
    }
}

/// A separately moving piece of a unit's model.
pub struct Attachment {
    pub model: &'static str,
    pub at: Vec3,
    pub motion: Motion,
}

pub enum Motion {
    /// Radians per second about each axis.
    Spin(Vec3),
    Turret,
    /// A second gun, which turns by itself.
    #[allow(dead_code, reason = "no unit has one at the moment, but the rules allow it")]
    Gunner,
    /// As the wind blows.
    Wind,
    /// Half of a silo's lid, on this side.
    Lid(f32),
    /// The missile in a silo.
    Warhead,
    /// A piece of wall towards the next tile this way, if there is something to join.
    Arm(Hex),
    /// Rolls, and steers if it is in front. `ahead` is how far it is from the middle.
    Wheel { left: bool, radius: f32, ahead: f32 },
}

impl Attachment {
    /// The left half of a lid is the right one turned round.
    pub fn turn(&self) -> Quat {
        if matches!(self.motion, Motion::Lid(s) if s < 0.0) || matches!(self.motion, Motion::Wheel { left: true, .. }) { Quat::from_rotation_y(std::f32::consts::PI) } else { Quat::IDENTITY }
    }
}

/// Where the moving pieces go; the models are in tools/blender/make_models.py.
pub fn attachments(faction: Faction, model: &str) -> Vec<Attachment> {
    let mut all = tops(model);
    let part = |model, at: [f32; 3], motion| Attachment { model, at: at.into(), motion };
    // Half the gauge, the radius and how far ahead of the middle each axle is.
    let (wheel, side, radius, axles): (_, f32, f32, &[f32]) = match model {
        "mcv" if faction == Faction::NeoAlliance => ("mcv_wheel", 0.31, 0.165, &[-0.66, -0.3, 0.32, 0.66]),
        "apc" => ("apc_wheel", 0.265, 0.15, &[-0.54, -0.2, 0.18, 0.52]),
        "atv" => ("atv_wheel", 0.32, 0.17, &[-0.4, 0.42]),
        "buggy" => ("buggy_wheel", 0.285, 0.165, &[-0.42, 0.42]),
        "supply_drone" => ("supply_drone_wheel", 0.245, 0.13, &[-0.42, -0.04, 0.34]),
        "missile_platform" => ("missile_platform_wheel", 0.31, 0.165, &[-0.7, -0.36, 0.28, 0.64]),
        "flak_truck" => ("flak_truck_wheel", 0.275, 0.165, &[-0.62, -0.3, 0.58]),
        "scrapper" => ("scrapper_wheel", 0.285, 0.175, &[-0.6, -0.26, 0.54]),
        _ => return all,
    };
    for y in axles {
        for s in [-1.0, 1.0] {
            all.push(part(wheel, [side * s, radius, -y], Motion::Wheel { left: s < 0.0, radius, ahead: *y }));
        }
    }
    all
}

fn tops(model: &str) -> Vec<Attachment> {
    use Motion::*;
    let part = |model, at: [f32; 3], motion| Attachment { model, at: at.into(), motion };
    match model {
        "drone" => [(0.34, 0.31, -34.0), (-0.34, 0.31, 34.0), (0.34, -0.31, 34.0), (-0.34, -0.31, -34.0)]
            .map(|(x, z, spin)| part("drone_rotor", [x, 0.075, z], Spin(Vec3::Y * spin)))
            .into(),
        "buggy" => vec![part("buggy_turret", [0.0, 0.59, 0.34], Turret)],
        "atv" => vec![part("atv_turret", [0.0, 0.53, 0.04], Turret)],
        "tank" => vec![part("tank_turret", [0.0, 0.38, 0.06], Turret)],
        "suppressor" => vec![part("suppressor_turret", [0.0, 0.35, -0.02], Turret)],
        "plasma_tank" => vec![part("plasma_tank_turret", [0.0, 0.45, 0.02], Turret)],
        "missile_platform" => vec![part("missile_platform_turret", [0.0, 0.37, 0.34], Turret)],
        "gatling_tank" => vec![part("gatling_tank_turret", [0.0, 0.38, 0.0], Turret)],
        "flak_truck" => vec![part("flak_truck_turret", [0.0, 0.5, -0.1], Turret)],
        "scrapper" => vec![part("scrapper_turret", [0.0, 0.56, 0.16], Turret)],
        "uplink" => vec![part("uplink_dish", [0.0, 1.03, 0.0], Spin(Vec3::Y * 0.16))],
        "silo" => vec![part("silo_door", [0.0, 0.81, -0.12], Lid(1.0)), part("silo_door", [0.0, 0.81, -0.12], Lid(-1.0)), part("nuke", [0.0, -2.6, -0.12], Warhead)],
        "heavy_tank" => vec![part("heavy_tank_turret", [0.0, 0.42, 0.06], Turret)],
        "flame_tank" => vec![part("flame_tank_turret", [0.0, 0.375, -0.14], Turret)],
        "artillery_tank" => vec![part("artillery_tank_turret", [0.0, 0.4, 0.3], Turret)],
        // On the axis, as high as `MOUNTS` in tools/blender/details.py has them.
        "gatling" => vec![part("gatling_turret", [0.0, 0.42, 0.0], Turret)],
        "suppressor_post" => vec![part("suppressor_post_turret", [0.0, 0.46, 0.0], Turret)],
        "autocannon_post" => vec![part("autocannon_post_turret", [0.0, 0.42, 0.0], Turret)],
        "launcher" => vec![part("launcher_turret", [0.0, 0.4, 0.0], Turret)],
        "plasma" => vec![part("plasma_turret", [0.0, 0.46, 0.0], Turret)],
        "flame" => vec![part("flame_turret", [0.0, 0.36, 0.0], Turret)],
        "flakgun" => vec![part("flakgun_turret", [0.0, 0.4, 0.0], Turret)],
        "artillery" => vec![part("artillery_turret", [0.0, 0.38, 0.0], Turret)],
        "wall" => DIRECTIONS.into_iter().map(|d| part("wall_arm", [0.0; 3], Arm(d))).collect(),
        "windmill" => vec![part("windmill_rotor", [0.0, 1.99, -0.28], Wind)],
        "frigate" => vec![part("frigate_turret", [0.0, 0.22, -0.82], Turret)],
        "destroyer" => vec![part("destroyer_turret", [0.0, 0.3, -0.62], Turret)],
        "flak_boat" => vec![part("flak_boat_turret", [0.0, 0.45, -0.28], Turret)],
        "helix" => [(0.68, -0.46, -31.0), (-0.68, -0.46, 31.0), (0.68, 0.62, 31.0), (-0.68, 0.62, -31.0)]
            .map(|(x, z, spin)| part("helix_rotor", [x, 0.13, z], Spin(Vec3::Y * spin)))
            .into(),
        "jammer" => [(0.34, 0.34, -34.0), (-0.34, 0.34, 34.0), (0.34, -0.34, 34.0), (-0.34, -0.34, -34.0)]
            .map(|(x, z, spin)| part("jammer_rotor", [x, 0.07, z], Spin(Vec3::Y * spin)))
            .into(),
        "rocket_drone" => [-1.0, 1.0].map(|s| part("rocket_drone_rotor", [0.31 * s, 0.035, 0.06], Spin(Vec3::Y * 37.0 * s))).into(),
        "plasma_drone" => [-1.0, 1.0].map(|s| part("plasma_drone_rotor", [0.54 * s, 0.08, 0.04], Spin(Vec3::Y * 29.0 * s))).into(),
        "gatling_drone" => [-1.0, 1.0].map(|s| part("gatling_drone_rotor", [0.44 * s, 0.1, 0.02], Spin(Vec3::Y * 33.0 * s))).into(),
        "chinnuk" => vec![part("chinnuk_rotor", [0.0, 0.53, -0.82], Spin(Vec3::Y * 22.0)), part("chinnuk_rotor", [0.0, 0.71, 0.86], Spin(Vec3::Y * -22.0))],
        // These push from behind.
        "recon_drone" => vec![part("recon_drone_rotor", [0.0, 0.015, 0.57], Spin(Vec3::Z * 39.0))],
        "suicide_drone" => vec![part("suicide_drone_rotor", [0.0, 0.0, 0.45], Spin(Vec3::Z * 43.0))],
        "zeppelin" => [-1.0, 1.0].map(|s| part("zeppelin_rotor", [0.95 * s, -0.4, 0.5], Spin(Vec3::Z * 16.0 * s))).into(),
        _ => vec![],
    }
}

/// Every mesh of a model and its moving pieces, for see-through previews.
pub fn with_attachments<'a>(models: &'a Models, faction: Faction, model: &str) -> Vec<(&'a crate::assets::Part, Transform)> {
    let own = models.of(faction, model).parts.iter().map(|p| (p, Transform::IDENTITY));
    let moving = attachments(faction, model).into_iter().filter(|a| !matches!(a.motion, Motion::Arm(_) | Motion::Warhead)).flat_map(|a| models.of(faction, a.model).parts.iter().map(move |p| (p, Transform::from_translation(a.at).with_rotation(a.turn()))));
    own.chain(moving).collect()
}

#[derive(Component)]
pub struct Rotor(pub Vec3);

/// A wheel, how far it has rolled and how much it steers, in radians.
#[derive(Component)]
pub struct Wheel {
    left: bool,
    radius: f32,
    ahead: f32,
    rolled: f32,
    steers: f32,
    was: Option<(Vec2, f32)>,
}

impl Wheel {
    pub fn new(left: bool, radius: f32, ahead: f32) -> Wheel {
        Wheel { left, radius, ahead, rolled: 0.0, steers: 0.0, was: None }
    }
}

/// Wheels roll as far as their vehicle goes, and those in front point into the bend.
pub fn roll_wheels(time: Res<Time>, units: Query<&Transform, (With<Unit>, Without<Wheel>)>, mut wheels: Query<(&ChildOf, &mut Wheel, &mut Transform)>) {
    let dt = time.delta_secs();
    for (parent, mut wheel, mut tf) in &mut wheels {
        let Ok(on) = units.get(parent.parent()) else { continue };
        let ahead = on.rotation * Vec3::NEG_Z;
        let now = (on.translation.xz(), (-ahead.x).atan2(-ahead.z));
        let Some(was) = wheel.was.replace(now) else { continue };
        let gone = (now.0 - was.0).dot(ahead.xz().normalize_or_zero());
        if gone.abs() < 1e-5 || dt <= 0.0 {
            continue;
        }
        wheel.rolled = (wheel.rolled + gone / wheel.radius) % std::f32::consts::TAU;
        if wheel.ahead > 0.0 {
            let bend = turn(0.0, now.1 - was.1, 1.0) / gone;
            let want = (bend * wheel.ahead * 1.6).atan().clamp(-0.6, 0.6);
            wheel.steers += (want - wheel.steers) * (1.0 - (-dt * 10.0).exp());
        }
        let mount = if wheel.left { std::f32::consts::PI } else { 0.0 };
        tf.rotation = Quat::from_rotation_y(wheel.steers) * Quat::from_rotation_x(-wheel.rolled) * Quat::from_rotation_y(mount);
    }
}

/// Turns towards the target.
#[derive(Component)]
pub struct Turret;

pub fn animate_parts(time: Res<Time>, mut rotors: Query<(&Rotor, &mut Transform)>) {
    for (r, mut tf) in &mut rotors {
        tf.rotate_local(Quat::from_scaled_axis(r.0 * time.delta_secs()));
    }
}

/// A wall's arm, and which way it goes.
#[derive(Component)]
pub struct WallArm(pub Hex);

/// How an arm that is modelled to the front lies.
pub fn arm_turn(way: Hex) -> Quat {
    Quat::from_rotation_y(yaw(way.to_plane()))
}

/// Walls reach out to the walls and defences of their side next to them.
pub fn join_walls(game: Res<Game>, walls: Query<&Building>, mut arms: Query<(&WallArm, &ChildOf, &mut Visibility)>, mut done: Local<u64>) {
    if *done == game.updates && !game.is_added() {
        return;
    }
    *done = game.updates;
    let defends = |h: Hex, owner: u8| {
        let b = game.occupied.get(&h).and_then(|id| game.view.buildings.iter().find(|b| b.id == *id));
        b.is_some_and(|b| b.owner == owner && game.tech.building(&b.def).is_some_and(|d| d.defence))
    };
    for (arm, parent, mut shown) in &mut arms {
        let Ok(b) = walls.get(parent.parent()) else { continue };
        shown.set_if_neq(if defends(b.v.at + arm.0, b.v.owner) { Visibility::Inherited } else { Visibility::Hidden });
    }
}

/// A wall sinks into the ground for units of its own side that come by.
pub fn open_walls(time: Res<Time>, game: Res<Game>, units: Query<(&Unit, &Transform), Without<Building>>, mut walls: Query<(&Building, &mut Transform)>) {
    for (b, mut tf) in &mut walls {
        if !game.tech.building(&b.v.def).is_some_and(|d| d.wall) {
            continue;
        }
        let here = b.v.at.to_plane();
        let comes = units.iter().any(|(u, at)| {
            let far = at.translation.xz().distance(here);
            u.v.owner == b.v.owner && u.kind != Kind::Flying && (far < 0.95 || u.v.moving && far < 1.5)
        });
        // The post of an open one still shows where it is.
        let want = b.v.ground - if comes && b.v.site.is_none() { b.height - 0.03 } else { 0.0 };
        if (tf.translation.y - want).abs() > 1e-3 {
            tf.translation.y += (want - tf.translation.y) * (1.0 - (-time.delta_secs() * 7.0).exp());
        }
    }
}

/// Foam behind ships, the wash of propellers, and bubbles over what is under water.
/// Those in a nest that heals them glow.
pub fn leave_traces(time: Res<Time>, game: Res<Game>, mut fx: ResMut<Fx>, units: Query<(&Unit, &Track, &Transform)>, posts: Query<&Building>) {
    let dt = time.delta_secs();
    let now = |per_second: f32| rand::random::<f32>() < per_second * dt;
    for b in &posts {
        if let Some(aim) = b.v.aim.map(Vec2::from)
            && let Some(d) = game.tech.building(&b.v.def).filter(|d| d.suppresses > 0)
        {
            hum(&mut fx, &game, b.middle(0.94), aim, d.suppresses, 1.3, dt);
        }
    }
    for (u, track, tf) in &units {
        let Some(def) = game.tech.unit(&u.v.def) else { continue };
        if u.kind.hides() && u.v.health < u.v.whole - 0.5 && now(3.0) {
            let b = game.occupied.get(&u.v.hex).and_then(|id| game.view.buildings.iter().find(|b| b.id == *id));
            if b.is_some_and(|b| b.owner == u.v.owner && b.online && game.tech.building(&b.def).is_some_and(|d| d.heals > 0.0)) {
                fx.add(Bit::new(Pic::Glow, Look::Green, tf.translation + any(0.2).with_y(0.25)).going(Vec3::Y * 0.6).size(0.06, 0.015).life(0.9));
            }
        }
        // Static around whoever can't aim any more.
        if u.v.own.as_ref().is_some_and(|o| o.jammed) && now(9.0) {
            let p = tf.translation + any(0.3).with_y(rand::random_range(0.3..0.7));
            fx.add(Bit::new(Pic::Streak, Look::Hot, p).going(any(3.0)).drag(3.0).size(0.012, 0.004).life(0.22));
        }
        // Whoever is held down by sound: the ground trembles round him.
        if u.v.pinned && now(5.0) {
            let p = tf.translation + any(0.12).with_y(0.06);
            fx.add(Bit::new(Pic::Ring, Look::Blue, p).flat().size(0.08, if u.kind == Kind::Vehicle { 0.9 } else { 0.5 }).life(0.45).strength(0.35));
            fx.add(Bit::new(Pic::Smoke, Look::Dust, p).going(any(0.5).with_y(0.25)).drag(2.0).size(0.04, 0.2).life(0.7).strength(0.6));
        }
        if matches!(u.kind, Kind::Vehicle | Kind::Mine) {
            drive_by(&mut fx, &game, u, def, track, tf, dt);
            continue;
        }
        if u.kind == Kind::Flying {
            fly_by(&mut fx, &game, u, def, track, tf, dt);
            continue;
        }
        if !u.kind.is_ship() {
            continue;
        }
        let speed = track.velocity.length();
        let at = |right: f32, ahead: f32| tf.transform_point(Vec3::new(right, 0.0, -ahead)).with_y(WATER_Y + 0.025);
        let (long, wide) = match def.model.as_str() {
            "carrier" => (1.75, 0.42),
            "missile_sub" => (1.6, 0.26),
            "destroyer" => (1.55, 0.34),
            "submarine" => (1.3, 0.2),
            _ => (1.35, 0.3),
        };
        if u.v.under {
            if speed > 0.1 && now(5.0) {
                fx.add(Bit::new(Pic::Ring, Look::Water, at(0.0, 0.3)).flat().size(0.06, 0.4).life(1.3).strength(0.3));
            }
            if now(4.0) {
                fx.add(Bit::new(Pic::Smoke, Look::Water, at(rand::random_range(-0.1..0.1), -long * rand::random_range(0.2..1.0))).flat().size(0.03, 0.16).life(1.0).strength(0.35));
            }
            continue;
        }
        if speed < 0.08 {
            continue;
        }
        let k = (speed / 1.2).min(1.0);
        if now(26.0 * k) {
            let foam = Bit::new(Pic::Smoke, Look::Water, at(rand::random_range(-0.6..0.6) * wide, -long)).flat();
            fx.add(foam.size(0.14, rand::random_range(0.4..0.75)).life(2.4).strength(0.42 * k).spin(rand::random_range(-0.4..0.4)));
        }
        if now(22.0 * k) {
            // The bow wave, on either side.
            let side = if rand::random() { 1.0 } else { -1.0 };
            let out = tf.rotation * Vec3::new(side * 0.32, 0.0, 0.0);
            fx.add(Bit::new(Pic::Smoke, Look::Water, at(side * wide * 0.5, long * 0.78)).going(out * (0.5 + k)).flat().size(0.07, 0.3).life(1.5).strength(0.4 * k));
        }
    }
}

/// Waves of sound from a dish towards `aim`, and what they do to the ground there.
fn hum(fx: &mut Fx, game: &Game, dish: Vec3, aim: Vec2, range: i32, s: f32, dt: f32) {
    let now = |per_second: f32| rand::random::<f32>() < per_second * dt;
    let to = aim.extend(game.map.height_at(aim).max(WATER_Y) + 0.2).xzy();
    let ahead = (to - dish).normalize_or(Vec3::NEG_Z);
    let from = dish + ahead * 0.2 * s;
    let far = reach(range);
    fx.glow(from, 0.34 * s * rand::random_range(0.8..1.2), Vec3::new(0.2, 0.9, 2.6));
    // Rings that widen as they go, each made of short pieces across the way.
    if now(7.0) {
        const SPEED: f32 = 7.5;
        let life = far / SPEED;
        let (side, up) = (ahead.any_orthonormal_vector(), ahead.cross(ahead.any_orthonormal_vector()));
        for i in 0..40 {
            let a = i as f32 / 40.0 * std::f32::consts::TAU;
            let out = side * a.cos() + up * a.sin();
            let b = Bit::new(Pic::Glow, Look::Blue, from + out * 0.16 * s).going(ahead * SPEED + out * 1.15);
            fx.add(b.size(0.05, 0.15).life(life).strength(0.4));
        }
    }
    // Dust jumps up all over where they go.
    if now(16.0) {
        let p = dish.xz() + (Vec2::from_angle(rand::random_range(-0.45..0.45)).rotate(ahead.xz().normalize_or_zero())) * far * rand::random::<f32>().sqrt();
        let p = p.extend(game.map.height_at(p).max(WATER_Y) + 0.05).xzy();
        fx.add(Bit::new(Pic::Ring, Look::Blue, p).flat().size(0.1, 0.8).life(0.5).strength(0.25));
        fx.add(Bit::new(Pic::Smoke, if game.map.height_at(p.xz()) < WATER_Y { Look::Water } else { Look::Dust }, p).going(Vec3::Y * 0.5 + any(0.2)).drag(2.0).size(0.06, 0.32).life(0.8).strength(0.5));
    }
}

/// What vehicles leave behind, and the lights of mines.
fn drive_by(fx: &mut Fx, game: &Game, u: &Unit, def: &UnitDef, track: &Track, tf: &Transform, dt: f32) {
    let now = |per_second: f32| rand::random::<f32>() < per_second * dt;
    let at = |x: f32, y: f32, z: f32| tf.transform_point(Vec3::new(x, y, z));
    let speed = track.velocity.length();
    let ahead = tf.rotation * Vec3::NEG_Z;
    if u.kind == Kind::Mine {
        // For those who know where it is.
        if now(1.1) {
            fx.add(Bit::new(Pic::Glow, Look::Red, at(0.0, 0.1, 0.0)).size(0.24, 0.3).life(0.35).strength(0.8));
        }
        return;
    }
    let bulk = if def.bulk > 0.0 { def.bulk } else { 1.0 };
    let k = (speed / 2.0).min(1.5);
    if speed > 0.15 && now(15.0 * k) {
        let side = if rand::random() { 1.0 } else { -1.0 };
        let p = at(side * 0.34 * bulk, 0.04, 0.6 * bulk);
        let wet = game.map.height_at(p.xz()) < WATER_Y;
        let b = Bit::new(Pic::Smoke, if wet { Look::Water } else { Look::Dust }, p);
        fx.add(b.going(-ahead * 0.35 + Vec3::Y * 0.22 + any(0.15)).drag(1.2).size(0.07, rand::random_range(0.28..0.5) * bulk).life(1.3).strength(0.42));
    }
    // On the spot one track runs ahead and the other back, and both throw up earth.
    let spin = track.turns();
    if speed <= 0.3 && spin.abs() > 0.02 && def.gear.is_some_and(|g| g.on == On::Tracks) && now(22.0) {
        let side = if rand::random() { 1.0 } else { -1.0 };
        let back = side * spin.signum();
        let p = at(side * 0.36 * bulk, 0.04, 0.55 * bulk * back);
        let look = if game.map.height_at(p.xz()) < WATER_Y { Look::Water } else { Look::Dust };
        fx.add(Bit::new(Pic::Smoke, look, p).going(-ahead * 0.5 * back + Vec3::Y * 0.2 + any(0.12)).drag(1.2).size(0.07, rand::random_range(0.26..0.45) * bulk).life(1.2).strength(0.45));
    }
    // Funnels: x, y, z of each.
    let pipes: &[(f32, f32, f32)] = match def.model.as_str() {
        "gatling_tank" => &[(-0.15, 0.62, 0.5), (0.15, 0.62, 0.5)],
        "flak_truck" => &[(-0.2, 0.78, -0.12), (0.2, 0.78, -0.12)],
        "mine_drone" => &[(0.0, 0.4, 0.36)],
        "scrapper" => &[(-0.17, 0.92, -0.015), (0.17, 0.92, -0.015)],
        "heavy_tank" => &[(-0.17, 0.73, 0.55), (0.17, 0.73, 0.55), (-0.17, 0.73, 0.74), (0.17, 0.73, 0.74)],
        "flame_tank" => &[(-0.29, 0.68, 0.68), (0.29, 0.68, 0.68)],
        "tank_hunter" => &[(-0.4, 0.78, 0.84), (0.4, 0.78, 0.84)],
        "artillery_tank" => &[(-0.19, 0.57, -0.4), (0.19, 0.57, -0.4)],
        _ => &[],
    };
    for (x, y, z) in pipes {
        if now(if speed > 0.15 { 7.0 } else { 1.6 }) {
            fx.add(Bit::new(Pic::Smoke, Look::Soot, at(*x, *y, *z)).going(Vec3::Y * 0.6 + any(0.08)).drag(0.4).size(0.04, 0.2).life(1.3).strength(0.5));
        }
    }
    match def.model.as_str() {
        "suppressor" => {
            if let Some(aim) = u.v.aim.map(Vec2::from) {
                hum(fx, game, at(0.0, 0.71, -0.02), aim, def.suppresses, 1.0, dt);
            }
        }
        "scrapper" => {
            // Its cutter throws sparks, and pieces fly onto its bed.
            if let Some(wreck) = u.v.mending.map(Vec2::from) {
                let (here, bed) = (tf.translation.xz(), at(0.0, 0.5, 0.5));
                let spot = here + (wreck - here).clamp_length_max(1.0);
                let claw = spot.extend(game.map.height_at(spot).max(WATER_Y) + 0.3).xzy();
                let beat = rand::random_range(0.5..1.5);
                fx.glow(claw, 0.34 * beat, Vec3::new(6.0, 3.0, 1.0));
                fx.glow(claw, 0.1 * beat, Vec3::new(9.0, 8.5, 7.0));
                if now(75.0) {
                    fx.add(Bit::new(Pic::Streak, Look::Hot, claw).going(any(1.9) + Vec3::Y * 1.3).weight(0.9).bounces().size(0.012, 0.004).long(0.06).life(0.7));
                }
                if now(5.0) {
                    fx.add(Bit::new(Pic::Smoke, Look::Soot, claw).going(Vec3::Y * 0.7 + any(0.15)).drag(0.4).size(0.07, 0.35).life(1.6).strength(0.6));
                    fx.light(claw, Look::Hot, 5.0e5, 3.0, 0.12, 0.0);
                }
                if now(4.5) {
                    // Thrown so that it comes down there.
                    const T: f32 = 0.75;
                    let v = (bed + any(0.12) - claw) / T + Vec3::Y * 4.5 * T;
                    fx.add(Bit::new(Pic::Clod, Look::Brass, claw).going(v).weight(1.0).size(0.05, 0.05).life(T).spin(rand::random_range(-12.0..12.0)));
                }
            }
        }
        "supply_drone" => {
            // A beam from its arm takes a mine apart.
            if let Some(mine) = u.v.mending.map(Vec2::from) {
                let (from, to) = (at(-0.1, 0.4, -0.55), mine.extend(game.map.height_at(mine) + 0.07).xzy());
                let beat = rand::random_range(0.6..1.4);
                fx.streak(from, to, 0.012 * beat, Vec3::new(0.7, 3.2, 8.5));
                fx.glow(to, 0.26 * beat, Vec3::new(0.8, 2.6, 5.0));
                if now(40.0) {
                    fx.add(Bit::new(Pic::Streak, Look::Blue, to).going(any(1.4) + Vec3::Y * 1.1).weight(0.9).bounces().size(0.009, 0.003).life(0.5));
                }
            }
        }
        "plasma_tank" => fx.glow(at(0.0, 0.5, 0.5), 0.3 * rand::random_range(0.9..1.1), Vec3::new(0.9, 0.1, 1.6)),
        "biker" => {
            for x in [-0.15, 0.15] {
                if speed > 0.5 && now(16.0) {
                    fx.add(Bit::new(Pic::Fire, Look::Flame, at(x * 0.7, 0.2, 0.68)).going(-ahead * 1.5 + any(0.15)).drag(3.0).size(0.05, 0.02).life(0.16));
                    fx.add(Bit::new(Pic::Smoke, Look::Soot, at(x * 0.7, 0.2, 0.72)).going(-ahead * 0.6 + Vec3::Y * 0.2).drag(0.8).size(0.03, 0.2).life(0.9).strength(0.6));
                }
            }
        }
        _ => {}
    }
}

/// Half as wide as an aircraft is, more or less.
pub fn bulk(def: &UnitDef) -> f32 {
    if def.bulk > 0.0 { def.bulk } else { 0.5 }
}

/// What aircraft leave in the air and do to the ground below.
fn fly_by(fx: &mut Fx, game: &Game, u: &Unit, def: &UnitDef, track: &Track, tf: &Transform, dt: f32) {
    let now = |per_second: f32| rand::random::<f32>() < per_second * dt;
    let speed = track.velocity.length();
    let ahead = tf.rotation * Vec3::NEG_Z;
    let at = |x: f32, y: f32, z: f32| tf.transform_point(Vec3::new(x, y, z));
    let floor = game.map.height_at(tf.translation.xz());
    // Rotors blow away what is right below them.
    if !def.plane && bulk(def) > 0.9 && tf.translation.y - floor.max(WATER_Y) < 1.3 && now(34.0) {
        let a = Vec2::from_angle(rand::random_range(0.0..std::f32::consts::TAU));
        let p = tf.translation.xz() + a * rand::random_range(0.3..0.9);
        let wet = game.map.height_at(p) < WATER_Y;
        let b = Bit::new(Pic::Smoke, if wet { Look::Water } else { Look::Dust }, p.extend(game.map.height_at(p).max(WATER_Y) + 0.08).xzy());
        fx.add(b.going(Vec3::new(a.x, 0.12, a.y) * 2.4).drag(1.8).size(0.12, 0.55).life(1.0).strength(0.5));
    }
    match def.model.as_str() {
        "bomber" => {
            for x in [-0.295, -0.185, 0.185, 0.295] {
                let p = at(x, -0.075, 1.03);
                let long = (0.16 + speed * 0.055) * rand::random_range(0.8..1.15);
                fx.streak(p - ahead * long, p, 0.036, Vec3::new(0.9, 3.4, 9.0));
                fx.glow(p, 0.13, Vec3::new(0.5, 1.7, 4.4));
            }
            for x in [-1.1, 1.1] {
                if now(speed * 5.0) {
                    fx.add(Bit::new(Pic::Smoke, Look::Steam, at(x, 0.0, 0.85) - ahead * rand::random_range(0.0..speed * dt)).size(0.035, 0.15).life(1.7).strength(0.9));
                }
            }
            // Faster than sound: a cone of vapour, and a clap.
            if u.v.aim.is_some() && speed > 9.0 && now(9.0) {
                fx.add(Bit::new(Pic::Ring, Look::Steam, at(0.0, 0.0, 0.2)).going(ahead * speed * 0.6).size(0.35, 1.7).life(0.4).strength(0.9));
                fx.add(Bit::new(Pic::Smoke, Look::Steam, at(0.0, 0.0, 0.4)).going(ahead * speed * 0.8).size(0.6, 1.0).life(0.2).strength(0.5));
            }
        }
        "zeppelin" | "gatling_drone" | "chinnuk" => {
            let pipes: &[(f32, f32, f32)] = match def.model.as_str() {
                "zeppelin" => &[(-0.95, -0.1, 0.15), (0.95, -0.1, 0.15)],
                "chinnuk" => &[(-0.22, 0.62, 1.02), (0.22, 0.62, 1.02)],
                _ => &[(-0.075, 0.24, 0.26), (0.075, 0.24, 0.26)],
            };
            let s = bulk(def).min(1.6);
            for (x, y, z) in pipes {
                if now(4.5) {
                    fx.add(Bit::new(Pic::Smoke, Look::Soot, at(*x, *y, *z)).going(Vec3::Y * 0.35 - ahead * 0.2 + any(0.08)).drag(0.4).size(0.05 * s, 0.24 * s).life(1.5).strength(0.45));
                }
            }
        }
        "suicide_drone" if u.v.aim.is_some() => {
            let p = at(0.0, 0.0, 0.5);
            fx.streak(p - ahead * 0.5 * rand::random_range(0.7..1.2), p, 0.05, Vec3::new(8.5, 1.8, 0.2));
            if now(40.0) {
                fx.add(Bit::new(Pic::Smoke, Look::Soot, p).going(any(0.15)).size(0.05, 0.22).life(1.0).strength(0.7));
            }
        }
        "plasma_drone" => fx.glow(at(0.0, 0.13, 0.12), 0.26, Vec3::new(1.4, 0.15, 2.4)),
        "jammer" => {
            // Arcs from the ball to the dishes, waves, and static wherever it reaches.
            let ball = at(0.0, 0.385, 0.0);
            fx.glow(ball, 0.3 * rand::random_range(0.8..1.2), Vec3::new(2.6, 1.1, 0.15));
            if now(24.0) {
                let a = rand::random_range(0..4) as f32 * std::f32::consts::FRAC_PI_2;
                let (end, mut from) = (at(a.sin() * 0.28, -0.13, a.cos() * 0.28), ball);
                for i in 1..=5 {
                    let to = ball.lerp(end, i as f32 / 5.0) + if i < 5 { any(0.07) } else { Vec3::ZERO };
                    fx.add(Bit::new(Pic::Streak, Look::Hot, to).going((to - from) * 0.01).long(100.0).size(0.012, 0.008).life(0.09));
                    from = to;
                }
            }
            if now(1.6) {
                fx.add(Bit::new(Pic::Ring, Look::Hot, ball).size(0.1, 1.5).life(0.8).strength(0.03));
            }
            let wide = reach(def.jams);
            if now(70.0) {
                let p = tf.translation.xz() + Vec2::from_angle(rand::random_range(0.0..std::f32::consts::TAU)) * wide * rand::random::<f32>().sqrt();
                let p = p.extend(game.map.height_at(p).max(WATER_Y) + rand::random_range(0.15..2.2)).xzy();
                let long = Vec3::new(rand::random_range(-1.0..1.0), 0.0, rand::random_range(-1.0..1.0));
                fx.add(Bit::new(Pic::Streak, if rand::random() { Look::Hot } else { Look::Steam }, p).going(long * 0.01).long(rand::random_range(12.0..34.0)).size(0.011, 0.011).life(0.12).strength(0.8));
            }
        }
        _ => {}
    }
}

/// Bars over a selected unit, or over a building that is selected or damaged, and
/// the chevrons of a veteran: whose, how many bars, and the level.
#[derive(Component)]
pub struct Bars(Entity, usize, u8);

/// One bar's filled part: 0 health, 1 energy, 2 ammo.
#[derive(Component)]
pub struct Fill(usize);

const BAR: f32 = 46.0;
const RANK: f32 = 16.0;

#[allow(clippy::type_complexity)]
pub fn show_bars(
    mut commands: Commands,
    game: Res<Game>,
    ranks: Res<crate::skin::Ranks>,
    units: Query<(Entity, &Unit, &GlobalTransform, Has<Selected>)>,
    buildings: Query<(Entity, &Building, Has<Selected>)>,
    mut bars: Query<(Entity, &Bars, &mut Node, &Children)>,
    slots: Query<&Children, Without<Bars>>,
    mut fills: Query<(&Fill, &mut Node), Without<Bars>>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    let Ok((cam, cam_tf)) = camera.single() else { return };
    // Whose bars to show, where, and how full each is.
    let mut wanted: Vec<(Entity, Vec3, Vec<f32>, u8)> = vec![];
    for (e, unit, tf, selected) in &units {
        let Some(def) = game.tech.unit(&unit.v.def) else { continue };
        let mut parts = vec![unit.v.health / unit.v.whole];
        if let Some(own) = &unit.v.own {
            // Of others only the basics are known, not what they researched.
            parts.push((own.energy / def.energy).min(1.0));
            if let (Some(have), Some(max)) = (own.ammo, def.ammo) {
                parts.push(have as f32 / max.max(1) as f32);
            }
        }
        if !selected && (parts[0] >= 0.995 || unit.v.own.is_some()) {
            parts.clear();
        }
        if !parts.is_empty() || unit.v.level > 0 {
            wanted.push((e, tf.translation() + Vec3::Y * 0.95, parts, unit.v.level));
        }
    }
    for (e, b, selected) in &buildings {
        // A site is only as sound as it is finished.
        let sound = b.v.site.map_or(1.0, |c| c.progress / c.total);
        let health = b.v.health / game.tech.building(&b.v.def).map_or(1.0, |d| d.health);
        if selected || b.v.seen && health < sound - 0.01 {
            wanted.push((e, b.middle(b.height.min(1.6) + 0.3), vec![health], 0));
        }
    }
    let mut shown = vec![];
    for (e, bar, mut node, children) in &mut bars {
        let Some((_, at, parts, _)) = wanted.iter().find(|w| w.0 == bar.0 && w.2.len() == bar.1 && w.3 == bar.2) else {
            commands.entity(e).despawn();
            continue;
        };
        shown.push(bar.0);
        match cam.world_to_viewport(cam_tf, *at).ok().filter(|p| p.y > 40.0) {
            Some(p) => {
                node.display = Display::Flex;
                node.left = Val::Px(p.x - BAR / 2.0);
                node.top = Val::Px(p.y - 10.0);
            }
            None => node.display = Display::None,
        }
        for c in children.iter().filter_map(|c| slots.get(c).ok()).flatten() {
            if let Ok((fill, mut n)) = fills.get_mut(*c) {
                n.width = Val::Percent(parts.get(fill.0).copied().unwrap_or(0.0).clamp(0.0, 1.0) * 100.0);
            }
        }
    }
    for (e, _, parts, level) in wanted.iter().filter(|w| !shown.contains(&w.0)) {
        let colors = [Color::srgb(0.36, 0.85, 0.38), Color::srgb(1.0, 0.8, 0.25), Color::srgb(0.85, 0.88, 0.92)];
        commands
            .spawn((
                Bars(*e, parts.len(), *level),
                crate::MapEntity,
                Node {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    width: Val::Px(BAR),
                    ..default()
                },
                GlobalZIndex(-1),
                Pickable::IGNORE,
            ))
            .with_children(|b| {
                if let Some(chevrons) = ranks.0.get((*level as usize).wrapping_sub(1)) {
                    // Beside the bars, or where they would be.
                    let (left, top) = if parts.is_empty() { (BAR / 2.0 - RANK / 2.0, 0.0) } else { (-RANK - 2.0, 3.0 * parts.len() as f32 - 1.0 - RANK / 2.0) };
                    b.spawn((
                        Node { position_type: PositionType::Absolute, left: Val::Px(left), top: Val::Px(top), width: Val::Px(RANK), height: Val::Px(RANK), ..default() },
                        ImageNode::new(chevrons.clone()),
                        Pickable::IGNORE,
                    ));
                }
                for (i, color) in colors.into_iter().enumerate().take(parts.len()) {
                    b.spawn((
                        Node { width: Val::Px(BAR), height: Val::Px(4.0), ..default() },
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
                        Pickable::IGNORE,
                    ))
                    .with_children(|slot| {
                        slot.spawn((
                            Fill(i),
                            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                            BackgroundColor(color),
                            Pickable::IGNORE,
                        ));
                    });
                }
            });
    }
}
