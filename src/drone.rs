//! How aircraft fly, and the builder drones: nothing gets built without one. A
//! site takes the nearest idle drone, or whichever drones the player sends to it.

use crate::GameMapRes;
use crate::combat::Weapon;
use crate::game::{Building, Construction, GridPos, Heading, Occupancy, Path, Unit};
use crate::hex::{HEX_WIDTH, Hex};
use crate::map::WATER_Y;
use crate::tech::Footprint;
use crate::units::Vitals;
use bevy::prelude::*;
use std::collections::HashSet;

/// Anything that flies.
#[derive(Component)]
pub struct Flyer {
    pub hover: f32,
    /// Half the gap it keeps from other flyers.
    pub room: f32,
    velocity: Vec2,
}

impl Flyer {
    pub fn new(hover: f32, room: f32) -> Self {
        Self { hover, room, velocity: Vec2::ZERO }
    }
}

/// A flyer that constructs buildings.
#[derive(Component, Default)]
pub struct Drone {
    /// The site it is building, or on its way to.
    pub job: Option<Entity>,
    /// Close enough to the site to build.
    pub working: bool,
}

/// The construction beam of the drone with this entity.
#[derive(Component)]
pub struct WorkBeam(pub Entity);

/// How far from the middle of a site a drone circles.
fn orbit(b: &Building) -> f32 {
    match b.node.footprint {
        Footprint::Small => 1.15,
        Footprint::Large => 2.95,
    }
}

/// Which idle drone goes to which waiting site: oldest site first, nearest
/// drone first.
pub fn assign<S: Copy, D: Copy>(sites: &[(S, Vec2)], idle: &[(D, Vec2)]) -> Vec<(D, S)> {
    let mut free = idle.to_vec();
    let mut jobs = vec![];
    for (site, at) in sites {
        let nearest = (0..free.len()).min_by(|a, b| free[*a].1.distance(*at).total_cmp(&free[*b].1.distance(*at)));
        let Some(i) = nearest else { break };
        jobs.push((free.swap_remove(i).0, *site));
    }
    jobs
}

pub fn assign_drones(
    sites: Query<(Entity, &Building, &Construction)>,
    mut drones: Query<(Entity, &mut Drone, &Path, &Transform)>,
) {
    let mut taken = HashSet::new();
    let mut idle = vec![];
    for (e, mut d, path, tf) in &mut drones {
        if d.job.is_some_and(|j| !sites.contains(j)) {
            d.job = None;
        }
        match d.job {
            Some(j) => drop(taken.insert(j)),
            None if path.steps.is_empty() => idle.push((e, tf.translation.xz())),
            None => {}
        }
    }
    if idle.is_empty() {
        return;
    }
    let mut waiting: Vec<_> = sites.iter().filter(|(e, _, c)| !c.unaided && !taken.contains(e)).collect();
    waiting.sort_by(|a, b| a.2.placed.total_cmp(&b.2.placed));
    let waiting: Vec<_> = waiting.iter().map(|(e, b, _)| (*e, b.origin.to_plane())).collect();
    for (drone, site) in assign(&waiting, &idle) {
        if let Ok((_, mut d, ..)) = drones.get_mut(drone) {
            d.job = Some(site);
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn fly(
    time: Res<Time>,
    map: Res<GameMapRes>,
    occupancy: Res<Occupancy>,
    buildings: Query<&Building>,
    mut flyers: Query<(
        Entity,
        (&Unit, Option<&Weapon>),
        &mut Vitals,
        (&mut Flyer, Option<&mut Drone>),
        &mut Path,
        &mut GridPos,
        &mut Heading,
        &mut Transform,
    )>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let others: Vec<(Entity, Vec2, f32)> = flyers.iter().map(|d| (d.0, d.7.translation.xz(), d.3.0.room)).collect();
    // The height to clear at a point: ground, water or a roof.
    let floor = |p: Vec2| {
        let ground = map.0.height_at(p).max(WATER_Y);
        let roof = occupancy.0.get(&Hex::from_plane(p)).and_then(|e| buildings.get(*e).ok());
        (ground, roof.map_or(ground, |b| b.ground + b.height))
    };
    for (me, (unit, weapon), mut vitals, (mut d, mut drone), mut path, mut pos, mut heading, mut tf) in &mut flyers {
        let here = tf.translation.xz();
        let site = drone.as_ref().and_then(|d| buildings.get(d.job?).ok());
        let mut working = false;
        let mut look = weapon.and_then(|w| Some(w.aim?.xz() - here));
        let target = if let Some(b) = site {
            // Circle the site slowly, facing it.
            let centre = b.origin.to_plane();
            let away = (here - centre).normalize_or(Vec2::Y);
            working = here.distance(centre) < orbit(b) + 0.5;
            if working {
                look = Some(centre - here);
            }
            centre + Vec2::from_angle(if working { 0.35 } else { 0.0 }).rotate(away) * orbit(b)
        } else {
            path.steps.back().map_or(here, |h| h.to_plane())
        };

        if let Some(drone) = &mut drone {
            drone.working = working;
        }

        // Fly there, slowing down on arrival; long frames must not overshoot.
        let to = target - here;
        let top = unit.speed * vitals.pace() * HEX_WIDTH * if working { 0.3 } else { 1.0 };
        let want = to.clamp_length_max((to.length() * 2.5).min(top));
        let want = if to.length() * 2.5 < top { to * 2.5 } else { want };
        let ease = 1.0 - (-dt * 4.0).exp();
        d.velocity = d.velocity.lerp(want, ease);
        let mut moved = (d.velocity * dt).clamp_length_max(to.length().max(1e-4));
        // Hovering and circling a site are free; travelling is not.
        if !working {
            vitals.travel(moved.length() / HEX_WIDTH);
        }
        // Keep clear of other flyers.
        for (_, p, room) in others.iter().filter(|o| o.0 != me) {
            let (gap, clear) = (here - *p, room + d.room);
            if gap.length() < clear {
                let push = gap.normalize_or(Vec2::from_angle(me.index_u32() as f32));
                moved += push * (clear - gap.length()) * (dt * 2.5).min(0.5);
            }
        }
        let new = here + moved;

        let mut ground = f32::MIN;
        for p in [new, new + d.velocity * 0.45] {
            let (g, roof) = floor(p);
            ground = ground.max(g + d.hover).max(roof + 0.45);
        }
        let bob = (time.elapsed_secs_wrapped() * 1.7 + me.index_u32() as f32).sin() * 0.035;
        let y = tf.translation.y + (ground + bob - tf.translation.y) * (1.0 - (-dt * 3.0).exp());
        tf.translation = Vec3::new(new.x, y, new.y);

        let look = look.unwrap_or(d.velocity);
        if look.length() > 0.15 {
            let want = Quat::from_rotation_y((-look.x).atan2(-look.y));
            heading.0 = heading.0.slerp(want, (dt * 5.0).min(1.0));
        }
        let lean = Quat::from_rotation_arc(Vec3::Y, Vec3::new(d.velocity.x, 11.0, d.velocity.y).normalize());
        tf.rotation = tf.rotation.slerp(lean * heading.0, (dt * 6.0).min(1.0));

        let hex = Hex::from_plane(new);
        if pos.0 != hex {
            pos.0 = hex;
        }
        if site.is_none() && !path.steps.is_empty() && new.distance(target) < 0.12 {
            path.steps.clear();
            path.goal = None;
        }
    }
}

/// Point each working drone's beam at the part of the building going up.
pub fn aim_beams(
    mut commands: Commands,
    time: Res<Time>,
    drones: Query<(&Drone, &Transform), Without<WorkBeam>>,
    sites: Query<(&Building, &Construction)>,
    mut beams: Query<(Entity, &WorkBeam, &mut Transform, &mut Visibility)>,
) {
    let t = time.elapsed_secs_wrapped();
    for (e, beam, mut tf, mut vis) in &mut beams {
        if !drones.contains(beam.0) {
            commands.entity(e).despawn(); // shot down
            continue;
        }
        let job = drones.get(beam.0).ok().filter(|(d, _)| d.working).and_then(|(d, at)| Some((at, sites.get(d.job?).ok()?)));
        let Some((at, (b, c))) = job else {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        };
        vis.set_if_neq(Visibility::Visible);
        let from = at.transform_point(Vec3::new(0.0, -0.2, -0.16));
        let sweep = Vec2::new((t * 2.3).sin(), (t * 3.1).cos()) * orbit(b) * 0.4;
        let p = b.origin.to_plane() + sweep;
        let to = Vec3::new(p.x, b.ground + 0.08 + b.height * 0.55 * (c.progress / c.total).clamp(0.0, 1.0), p.y);
        let flicker = 0.02 + 0.008 * (t * 41.0).sin() * (t * 23.0).cos();
        *tf = Transform::from_translation((from + to) / 2.0)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)))
            .with_scale(Vec3::new(flicker, from.distance(to), flicker));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_idle_drone_takes_the_oldest_site() {
        let at = |x: f32| Vec2::new(x, 0.0);
        let sites = [("old", at(10.0)), ("new", at(0.0))];
        assert_eq!(assign(&sites, &[("a", at(1.0)), ("b", at(9.0))]), [("b", "old"), ("a", "new")]);
        assert_eq!(assign(&sites, &[("a", at(1.0))]), [("a", "old")]);
        assert!(assign::<_, &str>(&sites, &[]).is_empty());
    }
}
