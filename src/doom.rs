//! Super weapons as they look: the missile in its silo and in the air, plasma from
//! orbit, what both do to the ground, and the radiation afterwards.

use crate::MapEntity;
use crate::assets::Models;
use crate::camera::MainCamera;
use crate::combat::{Boom, explode};
use crate::faction::Faction;
use crate::fx::{Bit, Fx, Look, Pic, any, way};
use crate::game::Building;
use crate::lighting::Clock;
use crate::map::{GameMap, WATER_Y};
use crate::play::Game;
use bevy::prelude::*;
use hardline_sim::Id;
use hardline_sim::hex::HEX_WIDTH;
use hardline_sim::tech::Round;
use rand::random_range;
use std::f32::consts::{PI, TAU};

/// Seconds until a missile that was fired is out of the picture.
const CLIMB: f32 = 3.4;
/// Seconds before the hit at which it comes back into it.
const DIVE: f32 = 1.25;
/// For how long the beam from orbit stands.
const BEAM: f32 = 1.7;
/// How long the bomb of the stealth bomber falls, from how high up.
const DROP: f32 = 1.1;
const HIGH: f32 = 6.5;
/// For how long lightning runs over the ground after an EMP, and when the bomber is
/// out of the picture.
const CRAWL: f32 = 1.6;
const AWAY: f32 = 5.0;

/// A strike on its way, until the last of it is over.
#[derive(Component)]
pub struct Doom {
    by: Id,
    from: Vec3,
    to: Vec3,
    round: Round,
    pub delay: f32,
    /// How far it hurts.
    wide: f32,
    pub age: f32,
    hit: bool,
}

/// What stands in a silo.
#[derive(Component)]
pub struct Warhead;

/// Half of a silo's lid, on this side of it, and how far open it is, 0..1.
#[derive(Component)]
pub struct Lid(pub f32, pub f32);

/// The bomb on its way down.
#[derive(Component)]
pub struct Bomb {
    from: Vec3,
    to: Vec3,
    /// Seconds until it is let go, and since.
    age: f32,
}

/// Where the bomber is at a time, and which way it flies. From an airfield nearby it
/// would hardly be seen to come, so it comes from further away.
fn flight(from: Vec3, to: Vec3, delay: f32, age: f32) -> (Vec3, Vec3) {
    let way = (to - from).with_y(0.0);
    let (ahead, far) = (way.normalize_or(Vec3::X), way.length());
    let starts = far > 30.0;
    let far = far.max(60.0);
    // It lets go a little before it is above it.
    let over = delay - DROP + 0.15;
    let k = age / over;
    let gone = if k < 1.0 { far * (0.3 * k + 0.7 * k * k) } else { far * (1.0 + 1.7 * (k - 1.0)) };
    let up = if starts { let u = (k * 2.5).clamp(0.0, 1.0); u * u * (3.0 - 2.0 * u) } else { 1.0 };
    let low = if starts { from.y + 0.3 } else { to.y + HIGH };
    (to.with_y(low + (to.y + HIGH - low) * up) + ahead * (gone - far), ahead)
}

pub fn strike(commands: &mut Commands, models: &Models, map: &GameMap, by: Id, from: [f32; 2], to: [f32; 2], round: Round, delay: f32, wide: f32) {
    let on_map = |p: [f32; 2]| Vec2::from(p).extend(map.height_at(p.into()).max(WATER_Y)).xzy();
    let doom = Doom { by, from: on_map(from), to: on_map(to), round, delay, wide: wide * HEX_WIDTH, age: 0.0, hit: false };
    let mut e = commands.spawn((doom, Transform::from_translation(on_map(from)), Visibility::Hidden, MapEntity));
    if round == Round::Emp {
        e.with_children(|c| {
            for part in &models.get("stealth").parts {
                c.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), Transform::from_scale(Vec3::splat(1.35))));
            }
        });
        let (from, to) = (on_map(from), on_map(to) + Vec3::Y * 0.9);
        let let_go = flight(from, to, delay, delay - DROP).0;
        commands.spawn((Bomb { from: let_go, to, age: DROP - delay }, Transform::default(), Visibility::Hidden, MapEntity)).with_children(|c| {
            for part in &models.get("emp_bomb").parts {
                c.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), Transform::from_scale(Vec3::splat(2.0))));
            }
        });
    } else if round == Round::Nuclear {
        e.with_children(|c| {
            for part in &models.of(Faction::StarFederation, "nuke").parts {
                c.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone())));
            }
        });
    }
}

/// Fire and smoke behind a missile.
fn burn(fx: &mut Fx, tail: Vec3, ahead: Vec3, dt: f32, s: f32) {
    let flicker = random_range(0.8..1.25);
    fx.streak(tail - ahead * 2.1 * s * flicker, tail, 0.2 * s, Vec3::new(9.0, 3.2, 0.5));
    fx.glow(tail - ahead * 0.2, 1.1 * s * flicker, Vec3::new(4.5, 1.5, 0.2));
    fx.light(tail - ahead, Look::Hot, 3.0e6 * s, 9.0, 0.04, 0.0);
    for _ in 0..(dt * 90.0).ceil() as i32 {
        let p = tail - ahead * random_range(0.2..1.6) * s;
        fx.add(Bit::new(Pic::Smoke, Look::Soot, p + any(0.12)).going(-ahead * 1.3 + any(0.5)).drag(1.2).size(0.22 * s, 0.95 * s).life(3.0).spin(random_range(-0.5..0.5)).strength(0.75));
        fx.add(Bit::new(Pic::Fire, Look::Fire, p).going(-ahead * 3.0 + any(0.6)).drag(2.0).size(0.17 * s, 0.32 * s).life(0.24));
    }
}

pub fn fly(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    mut fx: ResMut<Fx>,
    mut clock: ResMut<Clock>,
    mut dooms: Query<(Entity, &mut Doom, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let now = |per_second: f32| rand::random::<f32>() < per_second * dt;
    for (e, mut d, mut tf, mut seen) in &mut dooms {
        let fx = &mut *fx;
        let fired = d.by != Id::MAX;
        if d.age == 0.0 {
            match d.round {
                Round::Nuclear => {
                    fx.ui("siren");
                    if fired {
                        fx.noise("door", d.from, 0.0);
                        fx.noise("missile_launch", d.from, 0.1);
                    }
                }
                Round::Emp => fx.ui("alert"),
                _ => {
                    fx.ui("alert");
                    // It takes five seconds to gather, and that is what it sounds like.
                    fx.noise("orbital_gather", d.to, (d.delay - 5.0).max(0.0));
                }
            }
        }
        d.age += dt;
        let (age, left) = (d.age, d.delay - d.age);
        // As long as its fall is heard.
        const FALL: f32 = 1.35;
        if d.round == Round::Nuclear && left <= FALL && left + dt > FALL {
            fx.noise("missile_fall", d.to, 0.0);
        }
        // As long as it takes to get loud.
        const PASS: f32 = 2.6;
        if d.round == Round::Emp && left <= PASS && left + dt > PASS {
            fx.noise("bomber_pass", d.to, 0.0);
        }
        let map = &game.map;
        match d.round {
            Round::Emp => {
                let (at, ahead) = flight(d.from, d.to, d.delay, age);
                // It pulls away in a curve.
                let late = (age - d.delay + 0.6).max(0.0);
                let side = ahead.cross(Vec3::Y);
                tf.translation = at + side * late * late * 1.6 + Vec3::Y * late * late * 0.5;
                tf.look_to(ahead + side * late * 0.25 + Vec3::Y * late * 0.06, Vec3::Y + side * (late * 0.5).min(0.6));
                seen.set_if_neq(Visibility::Inherited);
                for x in [-0.62, 0.62] {
                    let jet = tf.transform_point(Vec3::new(x, 0.04, 0.45));
                    fx.streak(jet + tf.back() * 1.5, jet, 0.07, Vec3::new(1.6, 0.5, 4.0));
                    fx.glow(jet, 0.28, Vec3::new(2.4, 0.8, 5.0));
                }
                if !d.hit && left <= 0.0 {
                    d.hit = true;
                    clock.flash = 1.0;
                    fx.noise("emp", d.to, 0.0);
                    pulse(fx, map, d.to, d.wide);
                }
                if d.hit && -left < CRAWL {
                    // Lightning runs outwards over everything.
                    let k = -left / CRAWL;
                    for _ in 0..(1.0 + 7.0 * (1.0 - k)) as i32 {
                        let a = Vec2::from_angle(random_range(0.0..TAU));
                        let (near, far) = (d.wide * (k * 1.1 - 0.25).clamp(0.02, 0.9), d.wide * random_range(0.5..1.0) * (0.35 + 0.9 * k).min(1.0));
                        bolt(fx, map, d.to, a, near, far, 1.0 - 0.7 * k);
                    }
                    fx.glow(d.to + Vec3::Y * 1.2, 4.0 * (1.0 - k) * random_range(0.7..1.1), Vec3::new(0.5, 1.1, 2.6));
                    fx.light(d.to + Vec3::Y * 2.5, Look::Blue, 1.6e7 * (1.0 - k) * random_range(0.4..1.2), 24.0, 0.05, 0.0);
                }
                if left < -AWAY {
                    commands.entity(e).despawn();
                }
            }
            Round::Nuclear => {
                let flies = if fired && age < CLIMB {
                    // Slowly at first, out of its own smoke.
                    let up = 0.55 * age.powi(2) + 0.9 * age.powi(3);
                    let lean = ((age - 1.2) * 0.12).max(0.0);
                    let away = (d.to - d.from).with_y(0.0).normalize_or(Vec3::X);
                    let ahead = (Vec3::Y + away * lean).normalize();
                    tf.translation = d.from + Vec3::new(0.0, 0.1 + up, -0.12) + away * up * lean * 0.5;
                    if age < 1.6 {
                        for i in 0..(dt * 70.0).ceil() as i32 {
                            let a = Vec2::from_angle(i as f32 * 2.4 + age * 31.0);
                            let p = d.from + Vec3::new(a.x * 0.6, 0.85, a.y * 0.6 - 0.12);
                            fx.add(Bit::new(Pic::Smoke, Look::Steam, p).going(Vec3::new(a.x * 2.4, 0.7, a.y * 2.4)).drag(1.4).size(0.3, 1.2).life(2.4).strength(0.8));
                            fx.add(Bit::new(Pic::Fire, Look::Fire, p).going(Vec3::new(a.x, 1.6, a.y)).drag(1.5).size(0.2, 0.5).life(0.6));
                        }
                    }
                    Some(ahead)
                } else if !d.hit && left < DIVE {
                    let k = (1.0 - left / DIVE).clamp(0.0, 1.0);
                    let back = (d.from - d.to).with_y(0.0).normalize_or(Vec3::X);
                    let high = d.to + back * 17.0 + Vec3::Y * 46.0;
                    tf.translation = high.lerp(d.to, k * (0.6 + 0.4 * k));
                    Some((d.to - high).normalize())
                } else {
                    None
                };
                if let Some(ahead) = flies {
                    tf.rotation = Quat::from_rotation_arc(Vec3::Y, ahead);
                    burn(fx, tf.translation, ahead, dt, 1.0);
                }
                seen.set_if_neq(if flies.is_some() { Visibility::Inherited } else { Visibility::Hidden });
                if !d.hit && left <= 0.0 {
                    d.hit = true;
                    clock.flash = 1.4;
                    fx.noise("nuke", d.to, 0.0);
                    mushroom(fx, map, d.to, d.wide);
                }
                if d.hit && left < -0.5 {
                    commands.entity(e).despawn();
                }
            }
            _ => {
                if fired && age < 1.5 {
                    // The dish calls it.
                    let k = (age * 2.0).min(1.0) * ((1.5 - age) * 2.0).min(1.0) * random_range(0.8..1.2);
                    let dish = d.from + Vec3::Y * 2.5;
                    fx.streak(dish, dish + Vec3::new(3.0, 46.0, 3.0), 0.13 * k, Vec3::new(4.0, 1.0, 8.0));
                    fx.streak(dish, dish + Vec3::new(3.0, 46.0, 3.0), 0.04 * k, Vec3::new(9.0, 8.0, 12.0));
                    fx.glow(dish, 1.0 * k, Vec3::new(2.6, 0.4, 5.0));
                    fx.light(dish, Look::Violet, 2.0e6 * k, 8.0, 0.04, 0.0);
                }
                if !d.hit {
                    // It closes in on the place, with a thin beam that finds it.
                    let k = (age / d.delay).clamp(0.0, 1.0);
                    if now(2.0 + 3.0 * k) {
                        let from = d.wide * (1.15 - 0.4 * k);
                        fx.add(Bit::new(Pic::Ring, Look::Violet, d.to + Vec3::Y * 0.1).flat().size(from, from * 0.12).life(0.75).strength(0.05 + 0.11 * k));
                    }
                    if now(30.0 * k) {
                        let p = d.to + way().with_y(0.0) * d.wide * random_range(0.1..0.8);
                        fx.add(Bit::new(Pic::Streak, Look::Violet, map.on(p)).going(Vec3::Y * random_range(2.0..6.0)).long(0.1).size(0.02, 0.006).life(0.7));
                    }
                    if k > 0.45 {
                        let thin = 0.03 + 0.05 * (k - 0.45) * random_range(0.4..1.4);
                        fx.streak(d.to, d.to + Vec3::Y * 48.0, thin, Vec3::new(4.0, 1.2, 8.0));
                        fx.glow(d.to + Vec3::Y * 0.2, 0.5 + k, Vec3::new(1.8, 0.3, 3.6) * k);
                    }
                    if left <= 0.0 {
                        d.hit = true;
                        clock.flash = 1.2;
                        fx.noise("orbital_beam", d.to, 0.0);
                        impact(fx, map, d.to, d.wide);
                    }
                    continue;
                }
                let since = -left;
                if since > BEAM {
                    commands.entity(e).despawn();
                    continue;
                }
                let k = (1.0 - (since / BEAM).powi(3)) * random_range(0.88..1.1);
                let top = d.to + Vec3::Y * 48.0;
                fx.streak(d.to - Vec3::Y * 2.0, top, 1.7 * k, Vec3::new(1.0, 0.07, 2.4));
                fx.streak(d.to - Vec3::Y * 2.0, top, 0.8 * k, Vec3::new(2.6, 0.45, 6.0));
                fx.streak(d.to - Vec3::Y * 2.0, top, 0.26 * k, Vec3::new(9.0, 7.0, 13.0));
                // Three strands wind round it.
                for i in 0..3 {
                    let strand = |y: f32| {
                        let a = Vec2::from_angle(i as f32 * TAU / 3.0 + y * 0.7 - since * 13.0) * (1.0 + 0.25 * (y * 1.7).sin()) * k;
                        d.to + Vec3::new(a.x, y, a.y)
                    };
                    for s in 0..26 {
                        fx.streak(strand(s as f32 * 0.55), strand((s + 1) as f32 * 0.55), 0.05, Vec3::new(2.6, 0.9, 9.0));
                    }
                }
                fx.glow(d.to + Vec3::Y * 0.6, 2.6 * k, Vec3::new(1.1, 0.12, 2.3));
                fx.light(d.to + Vec3::Y * 2.5, Look::Violet, 2.4e7 * k, 26.0, 0.05, 0.0);
                for _ in 0..(dt * 70.0).ceil() as i32 {
                    let a = way().with_y(0.0).normalize_or(Vec3::X);
                    let v = a * random_range(3.0..11.0) + Vec3::Y * random_range(0.2..2.4);
                    fx.add(Bit::new(Pic::Fire, Look::Plasma, d.to + a * 0.6 + Vec3::Y * 0.3).going(v).drag(2.0).size(0.4, random_range(0.9..1.7)).life(1.0).spin(random_range(-1.5..1.5)));
                }
                if now(14.0) {
                    let p = map.on(d.to + way().with_y(0.0) * d.wide * random_range(0.3..0.9));
                    explode(fx, map, p, random_range(0.45..0.8), Boom::Plasma, 0.0);
                }
            }
        }
    }
}

/// The bomb of the stealth bomber falls, turning about itself.
pub fn drop_bombs(mut commands: Commands, time: Res<Time>, mut fx: ResMut<Fx>, mut bombs: Query<(Entity, &mut Bomb, &mut Transform, &mut Visibility)>) {
    for (e, mut b, mut tf, mut seen) in &mut bombs {
        b.age += time.delta_secs();
        if b.age < 0.0 {
            continue;
        }
        let k = b.age / DROP;
        if k >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        let at = |k: f32| b.from.lerp(b.to, k).with_y(b.from.y + (b.to.y - b.from.y) * k * k);
        let way = at(k + 0.05) - at(k);
        *tf = Transform::from_translation(at(k)).looking_to(way, Vec3::X).with_scale(tf.scale);
        tf.rotate_local_z(b.age * 7.0);
        seen.set_if_neq(Visibility::Inherited);
        // It charges up on the way.
        fx.glow(at(k), 0.3 + 0.9 * k, Vec3::new(0.5, 1.6, 4.0) * (0.4 + k));
        for _ in 0..2 {
            let p = at(k) + any(0.25);
            fx.streak(p, p + any(0.5 * k + 0.1), 0.02, Vec3::new(2.0, 5.0, 10.0));
        }
    }
}

/// A jagged line of lightning along the ground, for a moment.
fn bolt(fx: &mut Fx, map: &GameMap, at: Vec3, way: Vec2, near: f32, far: f32, k: f32) {
    let side = way.perp();
    let n = 7;
    let mut last = None;
    for i in 0..=n {
        let r = near + (far - near) * i as f32 / n as f32;
        let p = at.xz() + way * r + side * random_range(-0.45..0.45);
        let p = p.extend(map.height_at(p).max(WATER_Y) + random_range(0.1..0.55)).xzy();
        if let Some(q) = last {
            fx.streak(q, p, 0.13 * k, Vec3::new(0.25, 0.9, 2.8));
            fx.streak(q, p, 0.035 * k, Vec3::new(5.0, 8.0, 13.0));
        }
        last = Some(p);
    }
}

/// An EMP: a dome of blue light, and sparks out of everything.
fn pulse(fx: &mut Fx, map: &GameMap, at: Vec3, wide: f32) {
    let up = |y: f32| at + Vec3::Y * y;
    fx.add(Bit::new(Pic::Glow, Look::Blue, up(1.0)).size(5.0, 11.0).life(0.4).strength(0.9));
    fx.add(Bit::new(Pic::Star, Look::Blue, up(1.0)).size(5.0, 10.0).life(0.35).strength(0.9));
    fx.light(up(3.0), Look::Blue, 6.0e7, 40.0, 0.9, 0.0);
    for (from, to, life) in [(0.1, 1.0, 0.7), (0.05, 0.8, 0.55), (0.02, 0.5, 0.4)] {
        fx.add(Bit::new(Pic::Bubble, Look::Blue, at).size(wide * from, wide * to).life(life).strength(0.55));
    }
    for i in 0..5 {
        let wait = 0.12 * i as f32;
        fx.add(Bit::new(Pic::Ring, if i % 2 == 0 { Look::Blue } else { Look::Violet }, up(0.15)).flat().size(0.5, wide * 1.12).life(0.8).wait(wait).strength(0.8 - 0.1 * i as f32));
    }
    for i in 0..110 {
        let a = Vec2::from_angle(i as f32 * 2.399);
        let far = wide * (i as f32 / 110.0).sqrt();
        let p = map.on(at + Vec3::new(a.x, 0.0, a.y) * far);
        let wait = 0.5 * far / wide;
        fx.add(Bit::new(Pic::Streak, if i % 4 == 0 { Look::Violet } else { Look::Blue }, p).going(Vec3::new(a.x, 0.0, a.y) * random_range(0.5..3.0) + Vec3::Y * random_range(2.0..6.5)).weight(0.7).drag(0.5).bounces().size(0.035, 0.008).long(0.06).life(1.3).wait(wait));
        if i % 5 == 0 {
            fx.add(Bit::new(Pic::Glow, Look::Blue, p + Vec3::Y * 0.3).size(1.2, 0.2).life(0.35).wait(wait).strength(0.8));
        }
    }
}

trait Ground {
    fn on(&self, p: Vec3) -> Vec3;
}

impl Ground for GameMap {
    fn on(&self, p: Vec3) -> Vec3 {
        p.with_y(self.height_at(p.xz()).max(WATER_Y) + 0.1)
    }
}

/// Plasma from orbit arrives.
fn impact(fx: &mut Fx, map: &GameMap, at: Vec3, wide: f32) {
    explode(fx, map, at + Vec3::Y * 0.3, 2.3, Boom::Plasma, 0.0);
    for i in 0..4 {
        let wait = 0.13 * i as f32;
        fx.add(Bit::new(Pic::Ring, Look::Violet, at + Vec3::Y * 0.12).flat().size(0.6, wide * 1.2).life(0.75).wait(wait).strength(0.75 - 0.12 * i as f32));
    }
    for (from, to, life) in [(0.15, 0.95, 0.75), (0.1, 0.65, 0.5)] {
        fx.add(Bit::new(Pic::Bubble, Look::Violet, at).size(wide * from, wide * to).life(life).strength(0.6));
    }
    dust(fx, at, wide, 60);
    for i in 0..60 {
        let a = Vec2::from_angle(i as f32 * 2.399);
        let v = Vec3::new(a.x, 0.0, a.y) * random_range(2.0..9.0) + Vec3::Y * random_range(4.0..11.0);
        fx.add(Bit::new(Pic::Streak, if i % 3 == 0 { Look::Blue } else { Look::Violet }, at).going(v).weight(0.7).drag(0.5).bounces().size(0.04, 0.01).long(0.07).life(1.7).wait(random_range(0.0..0.6)));
    }
    ruin(fx, map, at, wide, 10);
    for _ in 0..14 {
        let p = map.on(at + way().with_y(0.0) * wide * random_range(0.0..0.8));
        fx.add(Bit::new(Pic::Embers, Look::Violet, p - Vec3::Y * 0.03).flat().size(0.9, 1.0).life(5.0).wait(0.4).strength(0.5));
    }
}

/// A wave of dust that runs over the ground.
fn dust(fx: &mut Fx, at: Vec3, wide: f32, n: usize) {
    for i in 0..n {
        let a = Vec2::from_angle(i as f32 * TAU / n as f32 + random_range(-0.03..0.03));
        let p = at + Vec3::new(a.x, 0.0, a.y) * 0.8 + Vec3::Y * 0.3;
        let v = Vec3::new(a.x, 0.05, a.y) * wide * random_range(1.7..2.3);
        fx.add(Bit::new(Pic::Smoke, Look::Dust, p).going(v).drag(1.9).size(0.35, random_range(1.2..1.9)).life(2.3).spin(random_range(-0.5..0.5)).strength(0.8));
    }
}

/// Burnt ground, and fires all over it.
fn ruin(fx: &mut Fx, map: &GameMap, at: Vec3, wide: f32, fires: usize) {
    fx.scorch(at, wide * 0.55, 0.1);
    for i in 0..9 {
        let a = Vec2::from_angle(i as f32 * TAU / 9.0 + random_range(-0.2..0.2)) * wide * random_range(0.42..0.72);
        fx.scorch(at + Vec3::new(a.x, 0.0, a.y), wide * random_range(0.26..0.4), 0.2);
    }
    for _ in 0..fires {
        let p = at + way().with_y(0.0) * wide * random_range(0.15..0.85);
        if map.height_at(p.xz()) > WATER_Y {
            fx.burn(map.on(p), random_range(0.35..0.7), random_range(9.0..20.0), random_range(0.3..1.2));
        }
    }
}

/// The bomb: a flash, a ball of deep red fire, a wave along the ground, and a cloud
/// on a stem that rolls outwards at the top.
fn mushroom(fx: &mut Fx, map: &GameMap, at: Vec3, wide: f32) {
    let up = |y: f32| at + Vec3::Y * y;
    fx.add(Bit::new(Pic::Glow, Look::Hot, up(1.5)).size(9.0, 13.0).life(0.35).strength(0.85));
    fx.add(Bit::new(Pic::Star, Look::Hot, up(1.5)).size(7.0, 12.0).life(0.3).strength(0.8));
    fx.light(up(5.0), Look::Hot, 9.0e7, 46.0, 1.4, 0.0);
    fx.light(up(7.0), Look::Red, 5.0e7, 40.0, 4.2, 0.6);
    for (look, wait) in [(Look::Hot, 0.0), (Look::Red, 0.12), (Look::Red, 0.3)] {
        fx.add(Bit::new(Pic::Ring, look, up(0.15)).flat().size(1.0, wide * 1.35).life(0.9).wait(wait).strength(0.7));
    }
    fx.add(Bit::new(Pic::Bubble, Look::Red, at).size(1.0, wide * 0.85).life(0.55).strength(0.45));
    dust(fx, at, wide * 1.15, 90);
    // The ball.
    for _ in 0..60 {
        let out = way() * Vec3::new(1.0, 0.7, 1.0);
        fx.add(Bit::new(Pic::Fire, Look::Fire, up(0.8) + out * 0.8).going(out * random_range(2.0..7.5) + Vec3::Y * 2.2).drag(2.2).size(0.9, random_range(1.7..2.7)).life(2.0).wait(random_range(0.0..0.12)).spin(random_range(-0.9..0.9)));
    }
    // The stem goes up for a while.
    for i in 0..90 {
        let k = i as f32 / 90.0;
        let p = at + way().with_y(0.0) * random_range(0.0..0.75) + Vec3::Y * 0.4;
        let look = if i % 3 == 0 { Look::Soot } else { Look::Fire };
        let pic = if i % 3 == 0 { Pic::Smoke } else { Pic::Fire };
        fx.add(Bit::new(pic, look, p).going(Vec3::Y * random_range(3.3..4.6) + any(0.25)).drag(0.45).size(0.75, random_range(1.0..1.5)).life(2.7).wait(0.1 + k * 2.6).spin(random_range(-0.8..0.8)));
    }
    // The cap: rings of it, the later ones higher.
    for i in 0..110 {
        let k = i as f32 / 110.0;
        let a = Vec2::from_angle(i as f32 * 2.399);
        let out = random_range(0.6..3.1);
        let p = up(3.7 + 1.5 * k) + Vec3::new(a.x, 0.0, a.y) * 0.7;
        let b = Bit::new(Pic::Fire, Look::Fire, p).going(Vec3::new(a.x * out, 1.7 - out * 0.32, a.y * out)).drag(0.75);
        fx.add(b.size(1.2, random_range(1.8..2.8)).life(3.4).wait(0.75 + 1.3 * k).spin(random_range(-0.7..0.7)));
    }
    for i in 0..80 {
        let k = i as f32 / 80.0;
        let a = Vec2::from_angle(i as f32 * 2.399 + 1.0);
        let out = random_range(0.8..3.0);
        let b = Bit::new(Pic::Smoke, Look::Soot, up(4.5 + 1.7 * k) + Vec3::new(a.x, 0.0, a.y) * out * 0.7).going(Vec3::new(a.x * out * 0.8, 0.8, a.y * out * 0.8)).drag(0.5);
        fx.add(b.size(1.4, random_range(2.2..3.2)).life(6.0).wait(1.9 + 1.6 * k).spin(random_range(-0.3..0.3)).strength(0.7));
    }
    // What it threw up comes down again, burning.
    for _ in 0..110 {
        let v = way().with_y(0.0) * random_range(1.0..8.0) + Vec3::Y * random_range(6.0..13.0);
        fx.add(Bit::new(Pic::Streak, Look::Red, up(0.6)).going(v).weight(0.55).drag(0.3).bounces().size(0.045, 0.015).long(0.06).life(3.2).wait(random_range(0.0..0.5)));
    }
    for i in 0..9 {
        let p = map.on(at + way().with_y(0.0) * wide * random_range(0.3..0.95));
        explode(fx, map, p, random_range(0.5..0.95), Boom::Fire, 0.12 + 0.09 * i as f32);
    }
    ruin(fx, map, at, wide, 22);
}

/// Radiation: a sickly haze close to the ground, which gets thinner.
pub fn glow_on(time: Res<Time>, game: Res<Game>, mut fx: ResMut<Fx>, mut gizmos: Gizmos) {
    let dt = time.delta_secs();
    for f in &game.view.fallout {
        let k = (f.left / f.seconds).clamp(0.0, 1.0).sqrt();
        let (at, wide) = (Vec2::from(f.at), f.wide * HEX_WIDTH);
        let spot = || {
            let p = at + Vec2::from_angle(random_range(0.0..TAU)) * wide * rand::random::<f32>().sqrt();
            p.extend(game.map.height_at(p).max(WATER_Y)).xzy()
        };
        let times = |per_second: f32| {
            let n = per_second * dt;
            n as i32 + (rand::random::<f32>() < n.fract()) as i32
        };
        // A small cloud has fewer and smaller puffs, but not as few as its size asks for.
        let small = (f.wide / 4.5).clamp(0.0, 1.0);
        let (many, large) = (small.powf(1.2), 0.3 + 0.7 * small);
        for _ in 0..times(34.0 * k * many) {
            fx.add(Bit::new(Pic::Smoke, Look::Sick, spot() + Vec3::Y * 0.25 * large).going(Vec3::new(0.25, 0.16, 0.1) * large + any(0.12)).size(0.5 * large, random_range(1.1..1.8) * large).life(3.0).spin(random_range(-0.3..0.3)).strength(0.25 + 0.5 * k));
        }
        for _ in 0..times(26.0 * k * many) {
            fx.add(Bit::new(Pic::Glow, Look::Green, spot() + Vec3::Y * 0.1).going(Vec3::Y * random_range(0.3..0.9) + any(0.15)).size(0.05, 0.015).life(1.8));
        }
        if rand::random::<f32>() < 2.0 * dt {
            fx.light(spot() + Vec3::Y * 0.8, Look::Green, 9.0e5 * k * large, 6.0 * large, 1.2, 0.0);
        }
        if !game.is_show() {
            circle(&mut gizmos, &game.map, at, wide, Color::linear_rgba(0.5, 2.6, 0.4, 0.15 + 0.4 * k));
        }
    }
}

/// A circle draped over the ground.
pub fn circle(gizmos: &mut Gizmos, map: &GameMap, at: Vec2, wide: f32, color: Color) {
    let pts = (0..=96).map(|i| {
        let p = at + Vec2::from_angle(i as f32 / 96.0 * TAU) * wide;
        Vec3::new(p.x, map.height_at(p).max(WATER_Y) + 0.08, p.y)
    });
    gizmos.linestrip(pts, color);
}

/// Where a strike is going to hit, for everybody to see.
pub fn mark_strikes(mut gizmos: Gizmos, game: Res<Game>, dooms: Query<&Doom>) {
    for d in dooms.iter().filter(|d| !d.hit) {
        let beat = 0.5 + 0.5 * (d.age * (5.0 + 9.0 * d.age / d.delay)).sin();
        let red = if d.round == Round::Emp { Color::linear_rgba(0.3, 2.2, 8.0, 0.35 + 0.65 * beat) } else { Color::linear_rgba(7.0, 0.35, 0.1, 0.35 + 0.65 * beat) };
        let to = d.to.xz();
        for wide in [1.0, 0.985, 0.5 * (1.0 - d.age / d.delay) + 0.02] {
            circle(&mut gizmos, &game.map, to, d.wide * wide, red);
        }
        for i in 0..4 {
            let a = Vec2::from_angle(i as f32 * TAU / 4.0 + PI / 4.0);
            let on = |far: f32| (to + a * d.wide * far).extend(game.map.height_at(to + a * d.wide * far).max(WATER_Y) + 0.1).xzy();
            gizmos.line(on(0.8), on(1.15), red);
        }
    }
}

/// The lid of a silo opens when its missile is ready, and that comes up with the
/// charge. The dish of an uplink glows.
#[allow(clippy::type_complexity)]
pub fn ready_weapons(
    time: Res<Time>,
    game: Res<Game>,
    mut fx: ResMut<Fx>,
    buildings: Query<(&Building, &Transform), (Without<Lid>, Without<Warhead>)>,
    dooms: Query<&Doom>,
    mut lids: Query<(&ChildOf, &mut Lid, &mut Transform), Without<Warhead>>,
    mut heads: Query<(&ChildOf, &mut Transform), (With<Warhead>, Without<Lid>)>,
) {
    let dt = time.delta_secs();
    // How far it is, 0..1. What an enemy has done nobody knows.
    let charged = |b: &Building| game.tech_strike(&b.v.def).map_or(0.0, |s| (b.v.charge.unwrap_or(0.0) / s.charge).clamp(0.0, 1.0));
    let fired = |b: &Building| dooms.iter().find(|d| d.by == b.v.id && d.age < CLIMB).map(|d| d.age);
    for (parent, mut lid, mut tf) in &mut lids {
        let Ok((b, _)) = buildings.get(parent.parent()) else { continue };
        let open = b.v.site.is_none() && (charged(b) >= 1.0 || fired(b).is_some());
        lid.1 = if open { (lid.1 + dt * if fired(b).is_some() { 4.0 } else { 0.5 }).min(1.0) } else { (lid.1 - dt * 0.5).max(0.0) };
        let k = lid.1 * lid.1 * (3.0 - 2.0 * lid.1);
        tf.translation.x = lid.0 * 0.58 * k;
    }
    for (parent, mut tf) in &mut heads {
        let Ok((b, _)) = buildings.get(parent.parent()) else { continue };
        let k = if fired(b).is_some() || b.v.site.is_some() { 0.0 } else { ((charged(b) - 0.75) * 4.0).clamp(0.0, 1.0) };
        tf.translation.y = if fired(b).is_some() { -2.6 } else { -2.6 + 2.05 * k * k * (3.0 - 2.0 * k) };
    }
    for (b, tf) in buildings.iter().filter(|b| b.0.v.site.is_none() && b.0.v.online && !b.0.v.off) {
        let Some(s) = game.tech_strike(&b.v.def).filter(|s| s.round == Round::Orbital) else { continue };
        let k = charged(b);
        let dish = tf.translation + Vec3::Y * 2.55;
        let beat = 0.8 + 0.2 * (time.elapsed_secs_wrapped() * (1.5 + 5.0 * k)).sin();
        fx.glow(dish, (0.2 + 0.6 * k) * beat, Vec3::new(1.6, 0.25, 3.2) * (0.3 + 0.7 * k));
        if k >= 1.0 && s.charge > 0.0 && rand::random::<f32>() < 9.0 * dt {
            fx.add(Bit::new(Pic::Streak, Look::Violet, dish + any(0.5)).going(Vec3::Y * random_range(1.0..3.0)).size(0.014, 0.004).life(0.8));
        }
    }
}

/// How long a super weapon still takes, over the building.
#[derive(Component)]
pub struct ChargeLabel(Entity);

pub fn label_charge(
    mut commands: Commands,
    game: Res<Game>,
    buildings: Query<(Entity, &Building)>,
    mut labels: Query<(Entity, &ChargeLabel, &mut Node, &Children)>,
    mut texts: Query<(&mut Text, &mut TextColor)>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    let Ok((cam, cam_tf)) = camera.single() else { return };
    let left = |b: &Building| Some((game.tech_strike(&b.v.def)?.charge - b.v.charge?).max(0.0));
    let mut done = vec![];
    for (e, label, mut node, children) in &mut labels {
        let Some((left, (_, b))) = buildings.get(label.0).ok().and_then(|b| Some((left(b.1)?, b))) else {
            commands.entity(e).despawn();
            continue;
        };
        done.push(label.0);
        match cam.world_to_viewport(cam_tf, b.middle(3.5)).ok().filter(|p| p.x < 1e4 && p.y > 40.0) {
            Some(p) => (node.display, node.left, node.top) = (Display::Flex, Val::Px(p.x - 40.0), Val::Px(p.y - 14.0)),
            None => node.display = Display::None,
        }
        for c in children.iter() {
            if let Ok((mut t, mut color)) = texts.get_mut(c) {
                let (text, look) = if left > 0.0 { (countdown(left), Color::srgb(0.96, 0.9, 1.0)) } else { (hardline_sim::texts::text("side_panel.ready").into(), Color::srgb(1.0, 0.45, 0.3)) };
                if t.0 != text {
                    t.0 = text;
                }
                color.set_if_neq(TextColor(look));
            }
        }
    }
    for (e, _) in buildings.iter().filter(|(e, b)| !done.contains(e) && left(b).is_some()) {
        commands
            .spawn((
                ChargeLabel(e),
                MapEntity,
                Node { position_type: PositionType::Absolute, display: Display::None, width: Val::Px(80.0), justify_content: JustifyContent::Center, padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)), border_radius: BorderRadius::all(Val::Px(3.0)), ..default() },
                BackgroundColor(Color::srgba(0.05, 0.03, 0.09, 0.8)),
                GlobalZIndex(-1),
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                c.spawn((Text::new(""), TextFont { font_size: FontSize::Px(15.0), ..default() }, TextColor(Color::WHITE), Pickable::IGNORE));
            });
    }
}

pub fn countdown(seconds: f32) -> String {
    let s = seconds.ceil() as i32;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_left_reads_like_a_clock() {
        assert_eq!([239.2, 60.0, 0.4].map(countdown), ["4:00", "1:00", "0:01"]);
    }
}
