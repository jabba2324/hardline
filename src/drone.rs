//! The construction beams of builder drones.

use crate::game::{Building, Unit};
use crate::play::{Entities, Game};
use crate::assets::Models;
use crate::combat::{Clouds, Look, blast, puff};
use crate::hex::Hex;
use crate::men::{Man, Moves};
use bevy::prelude::*;
use hexfront_sim::rules::orbit;

/// The construction beam of the drone with this entity.
#[derive(Component)]
pub struct WorkBeam(pub Entity);

/// Point each working drone's beam at the part of the building going up, and each
/// engineer's at what is broken, where it throws sparks.
pub fn aim_beams(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    ids: Res<Entities>,
    (models, moves, clouds): (Res<Models>, Res<Moves>, Res<Clouds>),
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
            let Some(at) = unit.v.mending.map(Vec2::from).filter(|_| man.works()) else {
                vis.set_if_neq(Visibility::Hidden);
                continue;
            };
            vis.set_if_neq(Visibility::Visible);
            let from = man.muzzle(&moves, place);
            let tall = game.occupied.get(&Hex::from_plane(at)).and_then(|b| sites.get(*ids.0.get(b)?).ok()).map_or(0.5, |b| b.height);
            // To and fro over the near side.
            let near = at + (from.xz() - at).normalize_or_zero() * 0.45;
            let sweep = Vec3::new((t * 1.7).sin() * 0.18, (0.3 + 0.18 * (t * 2.3).cos()) * tall.min(1.6), (t * 1.3).cos() * 0.18);
            let to = near.extend(game.map.height_at(near)).xzy() + sweep;
            *tf = along(from, to, 0.008 + 0.004 * (t * 41.0).sin() * (t * 23.0).cos());
            if rand::random::<f32>() < time.delta_secs() * 14.0 {
                let any = || rand::random_range(-1.0..1.0f32);
                let fly = Vec3::new(any(), any() + 0.8, any()) * 0.9;
                puff(&mut commands, &clouds, Look::Fire, to, (0.07, 0.02), 0.25, fly, 0.0);
                if any() > 0.6 {
                    blast(&mut commands, &models, to, 0.07, 0.0);
                }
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
