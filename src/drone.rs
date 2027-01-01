//! What builder drones, engineers and medics do their work with.

use crate::faction::Faction;
use crate::construct::Site;
use crate::game::{Building, Unit};
use crate::play::{Entities, Game};
use crate::fx::{Bit, Fx, Look, Pic, any};
use crate::hex::Hex;
use crate::men::{Man, Moves};
use bevy::prelude::*;
use hardline_sim::rules::orbit;
use hardline_sim::tech::Round;

/// So many beams in a drone's fan, and how often in a second each one jumps.
const FAN: usize = 22;
const JUMPS: f32 = 19.0;

/// Always the same number, 0..1, for the same three.
fn chance(a: u32, b: u32, c: u32) -> f32 {
    let mut h = a.wrapping_mul(374_761_393) ^ b.wrapping_mul(668_265_263) ^ c.wrapping_mul(1_274_126_177);
    h = (h ^ (h >> 13)).wrapping_mul(1_103_515_245);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Each working drone scans the part of the building going up with a fan of thin,
/// flickering beams, like the stripes of a bar code. Each engineer mends what is
/// broken, where it throws sparks. What a medic heals glows.
pub fn aim_beams(
    time: Res<Time>,
    game: Res<Game>,
    ids: Res<Entities>,
    (moves, mut fx): (Res<Moves>, ResMut<Fx>),
    drones: Query<(&Unit, &Transform), Without<Man>>,
    men: Query<(&Unit, &Man, &GlobalTransform)>,
    sites: Query<(&Building, &Transform, Option<&Site>), Without<Man>>,
) {
    let t = time.elapsed_secs_wrapped();
    let now = |per_second: f32| rand::random::<f32>() < time.delta_secs() * per_second;
    for (unit, man, place) in &men {
        let Some(at) = unit.v.mending.map(Vec2::from).filter(|_| man.works()) else { continue };
        let from = man.muzzle(&moves, place, Round::Bullet);
        let heals = game.tech.unit(&unit.v.def).and_then(|d| d.mends.as_ref()).is_some_and(|m| m.steel == 0.0);
        let tall = game.occupied.get(&Hex::from_plane(at)).and_then(|b| sites.get(*ids.0.get(b)?).ok()).map_or(0.5, |b| b.0.height);
        // To and fro over the near side.
        let near = at + (from.xz() - at).normalize_or_zero() * 0.45;
        let sweep = Vec3::new((t * 1.7).sin() * 0.18, (0.3 + 0.18 * (t * 2.3).cos()) * tall.min(1.6), (t * 1.3).cos() * 0.18);
        let to = near.extend(game.map.height_at(near)).xzy() + sweep;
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
    }
    for (drone, at) in &drones {
        let job = drone.v.building.and_then(|id| {
            let (b, place, site) = sites.get(*ids.0.get(&id)?).ok()?;
            Some((b.v.site.and(site)?, place, game.tech.building(&b.v.def)?.footprint))
        });
        let Some((site, place, footprint)) = job else { continue };
        let blue = game.view.players.get(drone.v.owner as usize).is_some_and(|p| p.faction == Faction::NeoAlliance);
        let (color, look) = if blue { (Vec3::new(1.0, 5.2, 13.0), Look::Blue) } else { (Vec3::new(13.0, 4.0, 0.5), Look::Hot) };
        let from = at.transform_point(Vec3::new(0.0, -0.2, -0.16));
        // On the panel that is being fitted, or all over the ground.
        let middle = place.transform_point(site.work);
        let reach = orbit(footprint).min(2.2) * 0.55 * site.reach;
        let ahead = (middle - from).with_y(0.0).normalize_or(Vec3::Z);
        let side = ahead.cross(Vec3::Y);
        // The line they fall on goes to and fro, a little askew.
        let line = middle + ahead * (t * 1.9).sin() * reach * 0.75;
        let tilt = (t * 0.8).sin() * 0.25;
        let id = drone.v.id;
        for i in 0..FAN {
            // Each in a time of its own, so that they don't all jump at once.
            let tick = (t * JUMPS + chance(id, i as u32, 0) * 7.0) as u32;
            let dice = |n: u32| chance(id.wrapping_mul(31).wrapping_add(i as u32), tick, n);
            if dice(1) < 0.38 {
                continue;
            }
            let u = (i as f32 + 0.5) / FAN as f32 * 2.0 - 1.0 + (dice(2) - 0.5) * 0.16;
            let to = line + side * u * reach + ahead * (u * tilt + (dice(3) - 0.5) * 0.14) * reach + Vec3::Y * (dice(4) - 0.5) * 0.12;
            // Broad and narrow ones, as on a label.
            let (thick, bright) = (if dice(5) > 0.75 { 0.017 } else { 0.007 }, 0.35 + 0.65 * dice(6));
            fx.streak(from, to, thick, color * bright);
            fx.glow(to, 0.07 + 0.07 * bright, color * 0.4 * bright);
        }
        // Where they fall, a line of light lies across the site.
        let end = |u: f32| line + (side * u + ahead * u * tilt) * reach;
        fx.streak(end(-1.0), end(1.0), 0.02, color * (0.45 + 0.15 * (t * 31.0).sin()));
        fx.glow(from, 0.13 + 0.03 * (t * 37.0).sin(), color * 0.6);
        if now(14.0) {
            let to = line + side * rand::random_range(-1.0..1.0) * reach;
            fx.add(Bit::new(Pic::Streak, look, to).going(any(0.8) + Vec3::Y * 0.9).weight(0.8).size(0.007, 0.002).life(0.45));
        }
    }
}
