//! What shots look like: tracers, flashes and blasts, and marks on what the
//! selected units are attacking.

use crate::MapEntity;
use crate::assets::Models;
use crate::game::{Building, Selected, Unit};
use crate::map::WATER_Y;
use crate::play::{Entities, Game};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use hexfront_sim::view::Target;

/// On every unit that can fight.
#[derive(Component)]
pub struct Weapon;

#[derive(Component)]
pub struct Tracer {
    from: Vec3,
    to: Vec3,
    flown: f32,
    damage: f32,
    speed: f32,
}

/// Fire at the muzzle, for a few frames.
#[derive(Component)]
pub struct Flash {
    age: f32,
    size: f32,
}

/// A flash of light that swells and is gone.
#[derive(Component)]
pub struct Blast {
    age: f32,
    size: f32,
}

const BLAST_TIME: f32 = 0.16;
const FLASH_TIME: f32 = 0.07;
/// Slower than this are rockets, which are seen to fly.
const ROCKET: f32 = 50.0;

/// Fire a tracer. The damage is done by the rules; this is only the picture.
pub fn shoot(commands: &mut Commands, models: &Models, from: Vec3, to: Vec3, damage: f32, speed: f32) {
    let look = Transform { rotation: Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)), ..default() };
    commands.spawn((
        Tracer { from, to, flown: 0.0, damage, speed },
        Mesh3d(models.beam.clone()),
        look.with_translation(from).with_scale(Vec3::ZERO),
        MeshMaterial3d(models.tracer.clone()),
        NotShadowCaster,
        MapEntity,
    ));
    // No two flashes look the same.
    let size = (0.42 + damage * 0.014) * rand::random_range(0.8..1.2);
    let turned = look.rotation * Quat::from_rotation_y(rand::random_range(0.0..std::f32::consts::TAU));
    commands.spawn((
        Flash { age: 0.0, size },
        Mesh3d(models.flash.clone()),
        MeshMaterial3d(models.fire.clone()),
        Transform { translation: from, rotation: turned, scale: Vec3::splat(size) },
        PointLight { color: Color::srgb(1.0, 0.72, 0.35), intensity: 1.5e6 * size, range: 5.0, shadow_maps_enabled: false, ..default() },
        NotShadowCaster,
        MapEntity,
    ));
}

/// Let something go up in `wait` seconds.
pub fn blast(commands: &mut Commands, models: &Models, at: Vec3, size: f32, wait: f32) {
    commands.spawn((
        Blast { age: -wait, size },
        Mesh3d(models.pulse.clone()),
        MeshMaterial3d(models.weld.clone()),
        Transform::from_translation(at).with_scale(Vec3::ZERO),
        NotShadowCaster,
        MapEntity,
    ));
}

pub fn fly_tracers(mut commands: Commands, time: Res<Time>, models: Res<Models>, mut tracers: Query<(Entity, &mut Tracer, &mut Transform)>) {
    for (e, mut t, mut tf) in &mut tracers {
        t.flown += time.delta_secs() * t.speed;
        let whole = t.from.distance(t.to);
        if t.flown < whole {
            // A hair-thin streak; rockets are short and thick.
            let (thick, long): (f32, f32) = if t.speed < ROCKET { (0.02, 0.3) } else { (0.0075 + t.damage * 0.0001, 1.1) };
            // It leaves the barrel, rather than reaching back behind it.
            let long = long.min(t.flown * 2.0).min((whole - t.flown) * 2.0).max(0.05);
            tf.translation = t.from.lerp(t.to, t.flown / whole);
            tf.scale = Vec3::new(thick, long, thick);
        } else {
            commands.entity(e).despawn();
            blast(&mut commands, &models, t.to, 0.02 + t.damage * 0.0065, 0.0);
        }
    }
}

pub fn fade_flashes(mut commands: Commands, time: Res<Time>, mut flashes: Query<(Entity, &mut Flash, &mut Transform)>) {
    for (e, mut f, mut tf) in &mut flashes {
        // At full size in the first frame, however long that takes.
        let k = f.age / FLASH_TIME;
        f.age += time.delta_secs();
        if k >= 1.0 {
            commands.entity(e).despawn();
        } else {
            tf.scale = Vec3::splat(f.size * (1.0 - k * k * 0.7));
        }
    }
}

pub fn fade_blasts(mut commands: Commands, time: Res<Time>, mut blasts: Query<(Entity, &mut Blast, &mut Transform)>) {
    for (e, mut b, mut tf) in &mut blasts {
        b.age += time.delta_secs();
        let k = b.age / (BLAST_TIME * (1.0 + b.size));
        if k >= 1.0 {
            commands.entity(e).despawn();
        } else {
            tf.scale = Vec3::splat(b.size * (k.max(0.0) * std::f32::consts::PI).sin());
        }
    }
}

/// Mark what the selected units are attacking.
pub fn mark_targets(
    mut gizmos: Gizmos,
    game: Res<Game>,
    ids: Res<Entities>,
    attackers: Query<&Unit, With<Selected>>,
    units: Query<&GlobalTransform, With<Unit>>,
    buildings: Query<&Building>,
) {
    for u in &attackers {
        let Some(target) = u.v.own.as_ref().and_then(|o| o.attack) else { continue };
        let at = match target {
            Target::Ground(h) => Some(game.map.on_ground(h)),
            Target::Unit(id) => ids.0.get(&id).and_then(|e| units.get(*e).ok()).map(|tf| tf.translation()),
            Target::Building(id) => ids.0.get(&id).and_then(|e| buildings.get(*e).ok()).map(|b| {
                b.v.nearest(u.v.at.into()).extend(b.v.ground + 0.3).xzy()
            }),
        };
        if let Some(p) = at {
            let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
            for r in [0.35, 0.6] {
                gizmos.circle(Isometry3d::new(p.with_y(p.y.max(WATER_Y) + 0.06), flat), r, Color::srgb(1.0, 0.22, 0.15));
            }
        }
    }
}
