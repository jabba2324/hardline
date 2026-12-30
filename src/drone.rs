//! The construction beams of builder drones.

use crate::game::{Building, Unit};
use crate::play::{Entities, Game};
use crate::fx::{Bit, Fx, Look, Pic, any};
use crate::hex::Hex;
use crate::men::{Man, Moves};
use bevy::prelude::*;
use hexfront_sim::rules::orbit;
use hexfront_sim::tech::Round;

/// The construction beam of the drone with this entity.
#[derive(Component)]
pub struct WorkBeam(pub Entity);

/// Point each working drone's beam at the part of the building going up, and each
/// engineer's at what is broken, where it throws sparks. What a medic heals glows.
pub fn aim_beams(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    ids: Res<Entities>,
    (moves, mut fx): (Res<Moves>, ResMut<Fx>),
    drones: Query<(&Unit, &Transform), Without<WorkBeam>>,
    men: Query<(&Unit, &Man, &GlobalTransform)>,
    sites: Query<&Building>,
    mut beams: Query<(Entity, &WorkBeam, &mut Transform, &mut Visibility)>,
) {
    let t = time.elapsed_secs_wrapped();
    let along = |from: Vec3, to: Vec3, thick: f32| {
        Transform::from_translation((from + to) / 2.0)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)))
            .with_scale(Vec3::new(thick, from.distance(to), thick))
    };
    for (e, beam, mut tf, mut vis) in &mut beams {
        if let Ok((unit, man, place)) = men.get(beam.0) {
            // Theirs are drawn with everything else that glows.
            vis.set_if_neq(Visibility::Hidden);
            let Some(at) = unit.v.mending.map(Vec2::from).filter(|_| man.works()) else { continue };
            let from = man.muzzle(&moves, place, Round::Bullet);
            let heals = game.tech.unit(&unit.v.def).and_then(|d| d.mends.as_ref()).is_some_and(|m| m.steel == 0.0);
            let tall = game.occupied.get(&Hex::from_plane(at)).and_then(|b| sites.get(*ids.0.get(b)?).ok()).map_or(0.5, |b| b.height);
            // To and fro over the near side.
            let near = at + (from.xz() - at).normalize_or_zero() * 0.45;
            let sweep = Vec3::new((t * 1.7).sin() * 0.18, (0.3 + 0.18 * (t * 2.3).cos()) * tall.min(1.6), (t * 1.3).cos() * 0.18);
            let to = near.extend(game.map.height_at(near)).xzy() + sweep;
            let now = |per_second: f32| rand::random::<f32>() < time.delta_secs() * per_second;
            let beat = 1.0 + 0.35 * (t * 41.0).sin() * (t * 23.0).cos();
            if heals {
                let on = at.extend(game.map.height_at(at) + 0.38).xzy();
                fx.streak(from, on, 0.016 * beat, Vec3::new(0.35, 4.2, 1.1));
                fx.glow(on, 0.42 * beat, Vec3::new(0.05, 0.7, 0.2));
                if now(16.0) {
                    fx.add(Bit::new(Pic::Glow, Look::Green, on + any(0.24).with_y(-0.25)).going(Vec3::Y * 0.6).size(0.05, 0.015).life(0.9));
                }
                if now(2.0) {
                    fx.add(Bit::new(Pic::Ring, Look::Green, on - Vec3::Y * 0.3).flat().size(0.08, 0.42).life(0.7).strength(0.4));
                }
                continue;
            }
            fx.streak(from, to, 0.009 * beat, Vec3::new(7.5, 3.0, 0.7));
            fx.glow(to, 0.2 * beat, Vec3::new(4.0, 2.2, 1.0));
            if now(45.0) {
                fx.add(Bit::new(Pic::Streak, Look::Hot, to).going(any(1.5) + Vec3::Y * 0.9).weight(0.9).bounces().size(0.009, 0.003).life(0.5));
            }
            if now(5.0) {
                fx.add(Bit::new(Pic::Smoke, Look::Steam, to).going(Vec3::Y * 0.5 + any(0.1)).size(0.04, 0.2).life(1.0));
                fx.light(to, Look::Hot, 3.0e5, 2.5, 0.1, 0.0);
            }
            continue;
        }
        let Ok((drone, at)) = drones.get(beam.0) else {
            commands.entity(e).despawn(); // gone, or out of sight
            continue;
        };
        let job = drone.v.building.and_then(|id| {
            let b = sites.get(*ids.0.get(&id)?).ok()?;
            Some((b, b.v.site?, game.tech.building(&b.v.def)?.footprint))
        });
        let Some((b, site, footprint)) = job else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Visible);
        let from = at.transform_point(Vec3::new(0.0, -0.2, -0.16));
        let sweep = Vec2::new((t * 2.3).sin(), (t * 3.1).cos()) * orbit(footprint) * 0.4;
        let to = b.middle(0.08 + b.height * 0.55 * (site.progress / site.total).clamp(0.0, 1.0)) + sweep.extend(0.0).xzy();
        let flicker = 0.02 + 0.008 * (t * 41.0).sin() * (t * 23.0).cos();
        *tf = along(from, to, flicker);
    }
}
