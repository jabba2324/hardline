//! Units on the move: they glide from one view of the match to the next, over
//! the ground, on the water or through the air. Also their moving parts, and the
//! bars that show how they are doing.

use crate::assets::Models;
use crate::camera::MainCamera;
use crate::faction::Faction;
use crate::game::{Building, Selected, Track, Unit, draw_reach};
use crate::hex::Hex;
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
            let boat = unit.kind == Kind::Boat || unit.kind == Kind::Swimmer && ground < WATER_Y;
            let mut y = if boat { WATER_Y } else { ground };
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
            for (range, color) in [(d.purges, Color::srgb(1.0, 0.35, 0.3))].into_iter().filter(|r| r.0 > 0) {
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
        "gatling" => vec![part("gatling_turret", [0.0, 0.42, 0.0], Turret)],
        "windmill" => vec![part("windmill_rotor", [0.0, 1.99, -0.28], Wind)],
        "gunboat" => vec![part("gunboat_turret", [0.0, 0.2, -0.62], Turret)],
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
    let moving = attachments(model).into_iter().flat_map(|a| models.of(faction, a.model).parts.iter().map(move |p| (p, Transform::from_translation(a.at))));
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
