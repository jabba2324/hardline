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
use hexfront_sim::rules::yaw;
use hexfront_sim::units::Kind;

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
            let hover = game.tech.unit(&unit.v.def).map_or(1.5, |d| d.hover);
            let mut low = f32::MIN;
            for p in [at, at + velocity * 0.45] {
                let (ground, roof) = floor(p);
                low = low.max(ground + hover).max(roof + 0.45);
            }
            let bob = (time.elapsed_secs_wrapped() * 1.7 + e.index_u32() as f32).sin() * 0.035;
            let y = tf.translation.y + (low + bob - tf.translation.y) * (1.0 - (-dt * 3.0).exp());
            tf.translation = Vec3::new(at.x, y, at.y);
            let lean = Quat::from_rotation_arc(Vec3::Y, Vec3::new(velocity.x, 11.0, velocity.y).normalize());
            tf.rotation = tf.rotation.slerp(lean * turn, (dt * 6.0).min(1.0));
        } else {
            // Sit on the ground, tilted with the slope; boats float level.
            let ground = map.height_at(at);
            let boat = unit.kind.is_ship() || unit.kind.swims() && ground < WATER_Y;
            let mut y = if boat { WATER_Y } else { ground };
            if dt > 0.0 {
                track.velocity = track.velocity.lerp((at - tf.translation.xz()) / dt, 1.0 - (-dt * 6.0).exp());
            }
            if boat && matches!(unit.kind, Kind::Submarine | Kind::Diver) {
                // Its periscopes stay out of the water, for its own side to see.
                let deep = if unit.kind == Kind::Submarine { 0.27 } else { 0.07 };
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
            let rotation = tf.rotation.slerp(Quat::from_rotation_arc(Vec3::Y, up) * turn, (dt * 9.0).min(1.0));
            if tf.rotation != rotation {
                tf.rotation = rotation;
            }
        }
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
            for (range, color) in [(d.purges, Color::srgb(1.0, 0.35, 0.3)), (d.sonar, Color::srgb(0.3, 0.8, 0.9))].into_iter().filter(|r| r.0 > 0) {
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
            gizmos.line(lens, me + Vec3::Y * 0.1, Color::srgb(1.0, 0.1, 0.06));
        }
        let depot = |b: &Building| game.tech.building(&b.v.def).is_some_and(|d| d.supply.is_some());
        if own.loading
            && let Some(from) = nearest(&depot, &|b| b.middle(0.7))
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
    /// As the wind blows.
    Wind,
    /// A piece of wall towards the next tile this way, if there is something to join.
    Arm(Hex),
}

/// Where the moving pieces go; the models are in tools/blender/make_models.py.
pub fn attachments(model: &str) -> Vec<Attachment> {
    use Motion::*;
    let part = |model, at: [f32; 3], motion| Attachment { model, at: at.into(), motion };
    match model {
        "drone" => [(0.34, 0.31, -34.0), (-0.34, 0.31, 34.0), (0.34, -0.31, 34.0), (-0.34, -0.31, -34.0)]
            .map(|(x, z, spin)| part("drone_rotor", [x, 0.075, z], Spin(Vec3::Y * spin)))
            .into(),
        "apc" => vec![part("apc_turret", [0.0, 0.5, 0.02], Turret)],
        "tank" => vec![part("tank_turret", [0.0, 0.38, 0.06], Turret)],
        // On the axis, as high as `MOUNTS` in tools/blender/details.py has them.
        "gatling" => vec![part("gatling_turret", [0.0, 0.42, 0.0], Turret)],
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
        "helicopter" => vec![
            part("helicopter_rotor", [0.0, 0.3, 0.0], Spin(Vec3::Y * 27.0)),
            part("helicopter_tail_rotor", [0.07, 0.3, 1.13], Spin(Vec3::X * 41.0)),
        ],
        _ => vec![],
    }
}

/// Every mesh of a model and its moving pieces, for see-through previews.
pub fn with_attachments<'a>(models: &'a Models, faction: Faction, model: &str) -> Vec<(&'a crate::assets::Part, Transform)> {
    let own = models.of(faction, model).parts.iter().map(|p| (p, Transform::IDENTITY));
    let moving = attachments(model).into_iter().filter(|a| !matches!(a.motion, Motion::Arm(_))).flat_map(|a| models.of(faction, a.model).parts.iter().map(move |p| (p, Transform::from_translation(a.at))));
    own.chain(moving).collect()
}

#[derive(Component)]
pub struct Rotor(pub Vec3);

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
pub fn leave_traces(time: Res<Time>, game: Res<Game>, mut fx: ResMut<Fx>, units: Query<(&Unit, &Track, &Transform)>) {
    let dt = time.delta_secs();
    let now = |per_second: f32| rand::random::<f32>() < per_second * dt;
    for (u, track, tf) in &units {
        let Some(def) = game.tech.unit(&u.v.def) else { continue };
        if u.kind.hides() && u.v.health < def.health - 0.5 && now(3.0) {
            let b = game.occupied.get(&u.v.hex).and_then(|id| game.view.buildings.iter().find(|b| b.id == *id));
            if b.is_some_and(|b| b.owner == u.v.owner && b.online && game.tech.building(&b.def).is_some_and(|d| d.heals > 0.0)) {
                fx.add(Bit::new(Pic::Glow, Look::Green, tf.translation + any(0.2).with_y(0.25)).going(Vec3::Y * 0.6).size(0.06, 0.015).life(0.9));
            }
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

/// Bars over a selected unit, or over a building that is selected or damaged.
#[derive(Component)]
pub struct Bars(Entity);

/// One bar's filled part: 0 health, 1 energy, 2 ammo.
#[derive(Component)]
pub struct Fill(usize);

const BAR: f32 = 46.0;

#[allow(clippy::type_complexity)]
pub fn show_bars(
    mut commands: Commands,
    game: Res<Game>,
    units: Query<(Entity, &Unit, &GlobalTransform, Has<Selected>)>,
    buildings: Query<(Entity, &Building, Has<Selected>)>,
    mut bars: Query<(Entity, &Bars, &mut Node, &Children)>,
    slots: Query<&Children, Without<Bars>>,
    mut fills: Query<(&Fill, &mut Node), Without<Bars>>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    let Ok((cam, cam_tf)) = camera.single() else { return };
    // Whose bars to show, where, and how full each is.
    let mut wanted: Vec<(Entity, Vec3, Vec<f32>)> = vec![];
    for (e, unit, tf, selected) in &units {
        let Some(def) = game.tech.unit(&unit.v.def) else { continue };
        let mut parts = vec![unit.v.health / def.health];
        if let Some(own) = &unit.v.own {
            parts.push(own.energy / def.energy);
            if let (Some(have), Some(max)) = (own.ammo, def.ammo) {
                parts.push(have as f32 / max.max(1) as f32);
            }
        }
        if selected || parts[0] < 0.995 && unit.v.own.is_none() {
            wanted.push((e, tf.translation() + Vec3::Y * 0.95, parts));
        }
    }
    for (e, b, selected) in &buildings {
        // A site is only as sound as it is finished.
        let sound = b.v.site.map_or(1.0, |c| c.progress / c.total);
        let health = b.v.health / game.tech.building(&b.v.def).map_or(1.0, |d| d.health);
        if selected || b.v.seen && health < sound - 0.01 {
            wanted.push((e, b.middle(b.height.min(1.6) + 0.3), vec![health]));
        }
    }
    let mut shown = vec![];
    for (e, bar, mut node, children) in &mut bars {
        let Some((_, at, parts)) = wanted.iter().find(|w| w.0 == bar.0) else {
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
    for (e, _, parts) in wanted.iter().filter(|w| !shown.contains(&w.0)) {
        let colors = [Color::srgb(0.36, 0.85, 0.38), Color::srgb(1.0, 0.8, 0.25), Color::srgb(0.85, 0.88, 0.92)];
        commands
            .spawn((
                Bars(*e),
                crate::MapEntity,
                Node {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                },
                GlobalZIndex(-1),
                Pickable::IGNORE,
            ))
            .with_children(|b| {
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
