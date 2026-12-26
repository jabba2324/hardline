//! The construction beams of builder drones.

use crate::game::{Building, Unit};
use crate::play::{Entities, Game};
use bevy::prelude::*;
use hexfront_sim::rules::orbit;

/// The construction beam of the drone with this entity.
#[derive(Component)]
pub struct WorkBeam(pub Entity);

/// Point each working drone's beam at the part of the building going up.
pub fn aim_beams(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    ids: Res<Entities>,
    drones: Query<(&Unit, &Transform), Without<WorkBeam>>,
    sites: Query<&Building>,
    mut beams: Query<(Entity, &WorkBeam, &mut Transform, &mut Visibility)>,
) {
    let t = time.elapsed_secs_wrapped();
    for (e, beam, mut tf, mut vis) in &mut beams {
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
        *tf = Transform::from_translation((from + to) / 2.0)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)))
            .with_scale(Vec3::new(flicker, from.distance(to), flicker));
    }
}
