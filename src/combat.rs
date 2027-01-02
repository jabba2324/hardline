//! What shots and blasts look like: which flash, trail and explosion each weapon
//! has, made of the small pictures of fx.rs. Also the marks on what the selected
//! units are attacking.

use crate::MapEntity;
use crate::assets::Models;
use crate::faction::Faction;
use crate::fx::{Bit, Fx, Look, Pic, any, way};
use crate::game::{Building, Selected, Unit};
use crate::map::{GameMap, WATER_Y};
use crate::play::{Entities, Game};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use hardline_sim::tech::Round;
use hardline_sim::units::Kind;
use hardline_sim::view::Target;
use rand::random_range;
use std::f32::consts::TAU;

/// On every unit that can fight.
#[derive(Component)]
pub struct Weapon;

/// The colour of what a side fires: NeoAlliance rounds burn blue and white,
/// StarFederation ones red and orange.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hue {
    Blue,
    Red,
}

impl Hue {
    pub fn of(faction: Faction) -> Self {
        match faction {
            Faction::NeoAlliance => Hue::Blue,
            Faction::StarFederation => Hue::Red,
        }
    }

    fn look(self) -> Look {
        match self {
            Hue::Blue => Look::Blue,
            Hue::Red => Look::Red,
        }
    }

    /// Of a round on its way.
    fn round(self) -> Vec3 {
        match self {
            Hue::Blue => Vec3::new(0.7, 2.8, 8.5),
            Hue::Red => Vec3::new(8.5, 1.3, 0.12),
        }
    }
}

/// What kind of blast.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Boom {
    Fire,
    /// With a wave and sparks in this side's colour.
    Of(Hue),
    Plasma,
}

/// Something blows up. `s` is how far its fire reaches.
pub fn explode(fx: &mut Fx, map: &GameMap, at: Vec3, s: f32, boom: Boom, wait: f32) {
    let ground = map.height_at(at.xz());
    let (wet, floor) = (ground < WATER_Y - 0.02, ground.max(WATER_Y));
    let low = at.y - floor < s * 0.7 + 0.35;
    let plasma = boom == Boom::Plasma;
    let (shine, sparks) = match boom {
        Boom::Fire => (Look::Hot, Look::Hot),
        Boom::Of(h) => (Look::Hot, h.look()),
        Boom::Plasma => (Look::Violet, Look::Violet),
    };
    let later = |most: f32| wait + random_range(0.0..most);
    let noise = match s {
        _ if plasma => "boom_plasma",
        ..0.62 => "boom_small",
        ..1.02 => "boom_medium",
        _ => "boom_large",
    };
    // The small ones are higher, too.
    fx.noise_like(noise, at, wait, (0.35 + s).min(1.1), 1.0 + (0.62 - s).clamp(-0.1, 0.25));

    // The flash.
    // A great one must not blind whoever looks at it.
    let flash = s.min(0.5 + s * 0.35);
    fx.add(Bit::new(Pic::Glow, shine, at).size(flash * 2.0, flash * 3.0).life(0.12).wait(wait).strength(0.6 / (0.6 + s)));
    fx.add(Bit::new(Pic::Star, shine, at).size(flash * 1.6, flash * 2.7).life(0.12).wait(wait).strength(1.1 / (0.8 + s)));
    fx.light(at + Vec3::Y * s * 0.4, if plasma { Look::Violet } else { Look::Hot }, 3.2e6 * flash, 3.5 + 6.0 * flash, 0.4 + 0.3 * s, wait);
    if low {
        fx.add(Bit::new(Pic::Ring, if plasma { Look::Violet } else { sparks }, at.with_y(floor + 0.07)).flat().size(s * 0.4, s * 2.9).life(0.36).wait(wait).strength(0.42));
    }
    if plasma {
        for (from, to, life) in [(0.2, 1.5, 0.34), (0.1, 0.95, 0.24)] {
            fx.add(Bit::new(Pic::Bubble, Look::Violet, at).size(s * from, s * to).life(life).wait(wait).strength(0.55));
        }
    }

    // The fire: out in all directions, and then up.
    let fire = if plasma { Look::Plasma } else { Look::Fire };
    for i in 0..7 + (s * 7.0) as i32 {
        let out = way() * Vec3::new(1.0, 0.75, 1.0);
        let up = if low { 0.9 } else { 0.0 };
        let b = Bit::new(Pic::Fire, fire, at + out * s * 0.28).going((out * random_range(0.7..2.7) + Vec3::Y * up) * s);
        fx.add(b.drag(3.4).size(s * 0.32, s * random_range(0.6..1.05)).life(0.62 + 0.24 * s).wait(wait + 0.012 * i as f32).spin(random_range(-1.6..1.6)));
    }
    if s > 0.75 && !plasma {
        // A great one stands on a stem, with a cap that rolls outwards.
        for i in 0..(9.0 * s) as i32 {
            let a = Vec2::from_angle(i as f32 * 2.4) * random_range(0.1..0.7) * s;
            let rise = random_range(1.5..2.7) * s;
            let b = Bit::new(Pic::Fire, Look::Fire, at + Vec3::new(a.x, s * 0.2, a.y) * 0.5).going(Vec3::new(a.x * 0.9, rise, a.y * 0.9)).drag(1.5);
            fx.add(b.size(s * 0.35, s * random_range(0.55..0.85)).life(0.95 + 0.25 * s).wait(later(0.16) + 0.06).spin(random_range(-1.2..1.2)));
        }
    }
    let smoke = if plasma { Look::Plasma } else { Look::Soot };
    for _ in 0..4 + (s * 4.5) as i32 {
        let b = Bit::new(Pic::Smoke, smoke, at + way() * s * 0.4).going(way() * s * 0.9 + Vec3::Y * s * random_range(0.8..2.0) + Vec3::new(0.3, 0.0, 0.13)).drag(1.1);
        fx.add(b.size(s * 0.4, s * random_range(1.0..1.5)).life(1.5 + 0.45 * s).wait(later(0.25) + 0.12).spin(random_range(-0.5..0.5)).strength(if plasma { 0.5 } else { 0.95 - 0.25 * s.min(1.4) }));
    }

    // What flies apart.
    for _ in 0..12 + (s * 22.0) as i32 {
        let v = (way() * random_range(2.0..7.0) + Vec3::Y * 2.6) * (0.5 + s * 0.75);
        fx.add(Bit::new(Pic::Streak, if rand::random::<f32>() < 0.6 { sparks } else { shine }, at).going(v).weight(if plasma { 0.25 } else { 0.85 }).drag(1.0).bounces().size(0.018 + 0.012 * s, 0.006).long(0.055).life(0.55 + 0.4 * s).wait(wait));
    }
    if !low {
        return;
    }
    if wet {
        fx.noise_like("splash_big", at, wait, (0.3 + s).min(1.0), 1.15 - 0.2 * s.min(1.2));
        splash(fx, at.with_y(WATER_Y), s, wait);
        return;
    }
    for _ in 0..3 + (s * 7.0) as i32 {
        let v = (way().with_y(0.0) * random_range(0.8..2.6) + Vec3::Y * random_range(2.0..5.0)) * (0.45 + s * 0.7);
        let b = Bit::new(Pic::Clod, Look::Dirt, at).going(v).weight(1.0).bounces().size(random_range(0.02..0.05) * (0.6 + s), 0.02).life(1.3).wait(wait).spin(random_range(-14.0..14.0));
        fx.add(if rand::random::<f32>() < 0.45 { b.trail(Look::Soot) } else { b });
    }
    // Dust runs outwards along the ground.
    for i in 0..8 + (s * 6.0) as i32 {
        let a = Vec2::from_angle(i as f32 * 2.399);
        let p = at.with_y(floor + s * 0.12) + Vec3::new(a.x, 0.0, a.y) * s * 0.4;
        fx.add(Bit::new(Pic::Smoke, Look::Dust, p).going(Vec3::new(a.x, 0.1, a.y) * s * random_range(2.4..4.2)).drag(3.0).size(s * 0.2, s * random_range(0.6..0.95)).life(1.3 + 0.4 * s).wait(wait + 0.03).spin(random_range(-0.6..0.6)).strength(0.75));
    }
    fx.scorch(at, s * 1.35, wait + 0.1);
    fx.add(Bit::new(Pic::Embers, if plasma { Look::Violet } else { Look::Red }, at.with_y(ground + 0.06)).flat().size(s * 0.95, s).life(2.6).wait(wait + 0.15).strength(0.35));
}

/// Water thrown up.
fn splash(fx: &mut Fx, at: Vec3, s: f32, wait: f32) {
    for _ in 0..14 + (s * 26.0) as i32 {
        let v = (way().with_y(0.0) * 0.5 + Vec3::Y * random_range(2.0..5.5)) * (0.5 + s * 0.6);
        fx.add(Bit::new(Pic::Smoke, Look::Water, at).going(v).weight(1.0).size(0.05 * (1.0 + s), 0.2 * (0.5 + s)).life(0.85).wait(wait).strength(0.7));
    }
    for i in 0..3 {
        fx.add(Bit::new(Pic::Ring, Look::Water, at + Vec3::Y * 0.04).flat().size(s * 0.3, s * (1.6 + 0.7 * i as f32)).life(1.1 + 0.3 * i as f32).wait(wait + 0.12 * i as f32).strength(0.4));
    }
}

/// A vehicle, a ship or an aircraft is lost: it goes up, its ammunition goes off, and
/// what is left burns for a while.
pub fn wreck(fx: &mut Fx, map: &GameMap, at: Vec3, s: f32, wait: f32) {
    explode(fx, map, at, s, Boom::Fire, wait);
    fx.noise("crash", at, wait + 0.3);
    for i in 0..3 {
        explode(fx, map, at + any(s * 0.5).with_y(0.1), s * random_range(0.25..0.45), Boom::Fire, wait + 0.22 + 0.25 * i as f32 + random_range(0.0..0.2));
    }
    let ground = map.height_at(at.xz());
    if ground > WATER_Y && at.y - ground < 1.0 {
        fx.burn(at.with_y(ground + 0.05), s * 0.42, 7.0, wait + 0.3);
    }
}

/// A building comes down: blasts run through it, then all of it goes.
pub fn collapse(fx: &mut Fx, map: &GameMap, tiles: &[Vec3], tall: f32, wait: f32) {
    let middle = tiles.iter().sum::<Vec3>() / tiles.len().max(1) as f32;
    let whole = 0.95 + 0.17 * tiles.len() as f32;
    fx.noise_like("collapse", middle, wait + 0.2, whole.min(1.3), 1.25 - 0.2 * whole.min(2.0));
    for i in 0..3 + tiles.len() {
        let p = tiles[i % tiles.len()] + any(0.45).with_y(random_range(0.1..0.8) * tall.min(2.0));
        explode(fx, map, p, random_range(0.35..0.6), Boom::Fire, wait + i as f32 * 0.09);
    }
    let late = wait + 0.12 * tiles.len() as f32 + 0.22;
    explode(fx, map, middle + Vec3::Y * 0.35, whole, Boom::Of(Hue::Red), late);
    // Embers rain down for a while, and the ruins burn.
    for _ in 0..(30.0 * whole) as i32 {
        let v = way().with_y(0.0) * random_range(0.4..2.6) * whole + Vec3::Y * random_range(3.0..7.0);
        fx.add(Bit::new(Pic::Streak, Look::Red, middle).going(v).weight(0.38).drag(0.55).bounces().size(0.022, 0.009).long(0.05).life(2.3).wait(late + random_range(0.0..0.2)));
    }
    for t in tiles {
        if rand::random::<f32>() < 0.75 || tiles.len() == 1 {
            fx.burn(map.on_the_ground(t.xz()) + Vec3::Y * 0.1, random_range(0.35..0.55), random_range(9.0..16.0), late);
        }
    }
}

/// A house comes down: hardly any fire, but a great cloud of dust.
pub fn house_falls(fx: &mut Fx, map: &GameMap, at: Vec3, tall: f32) {
    let big = (tall / 2.2).clamp(0.7, 1.5);
    fx.noise_like("collapse", at, 0.0, 0.8 + 0.2 * big, 1.2 - 0.15 * big);
    for i in 0..3 {
        explode(fx, map, at + any(0.5).with_y(random_range(0.2..0.7) * tall), random_range(0.25..0.42), Boom::Fire, i as f32 * 0.12);
    }
    for i in 0..(70.0 * big) as i32 {
        // Out of every floor first, then rolling away over the ground.
        let low = i % 2 == 0;
        let out = way().with_y(0.0);
        let p = at + out * random_range(0.3..0.8) + Vec3::Y * if low { 0.15 } else { random_range(0.2..1.0) * tall };
        let v = out * if low { random_range(1.2..3.2) * big } else { random_range(0.3..1.2) } + Vec3::Y * random_range(0.15..0.7);
        let wait = if low { random_range(0.5..1.5) } else { random_range(0.0..1.1) };
        fx.add(Bit::new(Pic::Smoke, Look::Dust, p).going(v).drag(1.5).size(0.35, random_range(0.9..1.7) * big).life(random_range(2.2..4.6)).wait(wait).strength(0.85));
    }
    for _ in 0..(40.0 * big) as i32 {
        let out = way().with_y(0.0);
        let p = at + out * 0.6 + Vec3::Y * random_range(0.3..1.0) * tall;
        fx.add(Bit::new(Pic::Clod, Look::Dirt, p).going(out * random_range(0.6..2.8) + Vec3::Y * random_range(0.2..2.6)).weight(1.0).bounces().size(random_range(0.03..0.09), 0.03).life(1.9).wait(random_range(0.0..0.9)));
    }
    fx.burn(at + Vec3::Y * 0.35, 0.3, 9.0, 1.2);
}

trait Ground {
    fn on_the_ground(&self, p: Vec2) -> Vec3;
}

impl Ground for GameMap {
    fn on_the_ground(&self, p: Vec2) -> Vec3 {
        p.extend(self.height_at(p).max(WATER_Y)).xzy()
    }
}

/// A shot as the rules tell of it; the damage is theirs, this is only the picture.
#[derive(Clone, Debug)]
pub struct Fired {
    pub from: Vec3,
    pub to: Vec3,
    pub damage: f32,
    /// How long it is on its way, in seconds.
    pub flight: f32,
    pub round: Round,
    pub hue: Hue,
    /// Seconds until it leaves the hand.
    pub wait: f32,
    /// How long the ground burns where it lands.
    pub burns: f32,
    /// What it sounds like when it hits something.
    pub hits: &'static str,
}

/// Something on its way.
#[derive(Component)]
pub struct Tracer {
    shot: Fired,
    /// Seconds since it left, or below 0 until then.
    age: f32,
    /// How much of its trail it still has to leave.
    owed: f32,
    twist: f32,
}

/// Fire at a muzzle: a tongue ahead, others to the sides, and a flash.
fn muzzle(fx: &mut Fx, at: Vec3, ahead: Vec3, s: f32, look: Look) {
    let s = s * random_range(0.8..1.2);
    let tongue = |v: Vec3, wide: f32| Bit::new(Pic::Tongue, look, at).going(v).long(1.0).size(wide, wide * 0.6).life(0.06);
    fx.add(tongue(ahead * s, s * 0.3));
    let (side, up) = (ahead.any_orthonormal_vector(), ahead.cross(ahead.any_orthonormal_vector()));
    let first = random_range(0.0..TAU);
    for i in 0..3 {
        let a = first + i as f32 * TAU / 3.0;
        fx.add(tongue((ahead * 0.45 + (side * a.cos() + up * a.sin()) * 0.5) * s * 0.75, s * 0.15).strength(0.8));
    }
    fx.add(Bit::new(Pic::Star, look, at + ahead * s * 0.15).size(s * 0.45, s * 0.6).life(0.05));
    fx.add(Bit::new(Pic::Glow, look, at + ahead * s * 0.2).size(s * 0.9, s * 1.1).life(0.07).strength(0.28));
    fx.light(at + ahead * 0.2, look, 9.0e5 * s, 2.5 + 3.0 * s, 0.09, 0.0);
}

/// Smoke blown out along a way.
fn blow(fx: &mut Fx, look: Look, at: Vec3, way: Vec3, n: i32, s: f32) {
    for _ in 0..n {
        fx.add(Bit::new(Pic::Smoke, look, at + any(s * 0.1)).going(way * random_range(0.4..1.0) + any(s * 0.5)).drag(2.2).size(s * 0.16, s * random_range(0.6..1.0)).life(1.1 + s * 0.6).spin(random_range(-0.8..0.8)));
    }
}

pub fn shoot(commands: &mut Commands, models: &Models, fx: &mut Fx, map: &GameMap, shot: Fired) {
    let (from, to, hue) = (shot.from, shot.to, shot.hue);
    let ahead = (to - from).normalize_or(Vec3::Y);
    let hot = match hue {
        Hue::Blue => Look::Blue,
        Hue::Red => Look::Hot,
    };
    let kicked = |fx: &mut Fx, s: f32| {
        let p = map.on_the_ground(from.xz());
        if p.y > WATER_Y + 0.01 && from.y - p.y < 1.2 {
            blow(fx, Look::Dust, p + ahead.with_y(0.0) * 0.3, ahead.with_y(0.1), 3, s);
        }
    };
    match shot.round {
        Round::Bullet => {
            muzzle(fx, from, ahead, 0.36 + shot.damage.min(60.0) * 0.012, hot);
            if rand::random::<f32>() < 0.55 {
                let out = ahead.cross(Vec3::Y).normalize_or(Vec3::X) * 0.9 + Vec3::Y * 1.3 + any(0.3);
                fx.add(Bit::new(Pic::Streak, Look::Brass, from - ahead * 0.22).going(out).weight(1.0).bounces().size(0.007, 0.007).long(0.014).life(0.9));
            }
            if rand::random::<f32>() < 0.3 {
                blow(fx, Look::Smoke, from, ahead * 0.5 + Vec3::Y * 0.2, 1, 0.16);
            }
        }
        Round::Autocannon => {
            // Every round kicks: a long flash, a ring of gas and a case as long as a hand.
            let s = 0.5 + shot.damage.min(40.0) * 0.016;
            muzzle(fx, from, ahead, s, hot);
            fx.add(Bit::new(Pic::Ring, hot, from + ahead * 0.06).size(0.03, 0.34 * s).life(0.13).strength(0.55));
            let side = ahead.cross(Vec3::Y).normalize_or(Vec3::X);
            let out = side * random_range(0.8..1.2) + Vec3::Y * 1.4 + any(0.25);
            fx.add(Bit::new(Pic::Streak, Look::Brass, from - ahead * 0.55).going(out).weight(1.0).bounces().size(0.012, 0.012).long(0.024).life(1.1));
            for s in [-1.0, 1.0] {
                blow(fx, Look::Smoke, from - ahead * 0.04, side * s * 0.9 + ahead * 0.3, 1, 0.17);
            }
            kicked(fx, 0.22);
        }
        Round::Slug => {
            muzzle(fx, from, ahead, 1.15, hot);
            fx.add(Bit::new(Pic::Ring, hot, from + ahead * 0.1).size(0.04, 0.42).life(0.22).strength(0.6));
            // It hangs in the air: light first, then a thread of vapour.
            let whole = from.distance(to);
            for (wide, life, strength) in [(0.055, 0.32, 0.5), (0.016, 0.75, 1.0)] {
                fx.add(Bit::new(Pic::Streak, hot, to).going(ahead * 0.01).long(whole * 100.0).size(wide, wide * 0.3).life(life).strength(strength));
            }
            for i in 0..(whole / 0.16) as i32 {
                let a = i as f32 * 0.55;
                let round = (ahead.any_orthonormal_vector() * a.cos() + ahead.cross(ahead.any_orthonormal_vector()) * a.sin()) * 0.05;
                fx.add(Bit::new(Pic::Smoke, Look::Steam, from + ahead * i as f32 * 0.16 + round).going(round * 2.2).size(0.035, 0.12).life(1.5).strength(0.75));
            }
            kicked(fx, 0.4);
        }
        Round::Shell => {
            muzzle(fx, from, ahead, 1.35, Look::Hot);
            for _ in 0..4 {
                fx.add(Bit::new(Pic::Fire, Look::Fire, from + ahead * 0.12).going(ahead * random_range(1.0..3.4) + any(0.3)).drag(5.0).size(0.08, 0.3).life(0.32));
            }
            blow(fx, Look::Smoke, from + ahead * 0.2, ahead * 2.2, 5, 0.42);
            kicked(fx, 0.6);
        }
        Round::Uranium => {
            // A dirty yellow blast with green in it.
            muzzle(fx, from, ahead, 2.0, Look::Hot);
            for i in 1..4 {
                fx.add(Bit::new(Pic::Ring, Look::Green, from + ahead * 0.2 * i as f32).size(0.08, 0.85 - 0.16 * i as f32).life(0.3).wait(0.03 * i as f32).strength(0.8));
            }
            for _ in 0..9 {
                fx.add(Bit::new(Pic::Fire, Look::Fire, from + ahead * 0.12).going(ahead * random_range(1.0..4.2) + any(0.5)).drag(5.0).size(0.12, 0.42).life(0.38));
                fx.add(Bit::new(Pic::Streak, Look::Green, from).going(ahead * random_range(1.0..5.0) + any(1.4)).drag(1.6).size(0.016, 0.005).life(0.6));
            }
            blow(fx, Look::Sick, from + ahead * 0.2, ahead * 2.6, 5, 0.55);
            blow(fx, Look::Smoke, from + ahead * 0.2, ahead * 1.8, 4, 0.5);
            fx.light(from, Look::Green, 1.6e6, 7.0, 0.2, 0.0);
            kicked(fx, 0.95);
        }
        Round::Flak => {
            muzzle(fx, from, ahead, 0.95, Look::Hot);
            blow(fx, Look::Smoke, from, ahead * 1.2, 1, 0.3);
        }
        Round::Rocket | Round::Cruise | Round::Warhead => {
            // Out of the back of the tube.
            let s = if matches!(shot.round, Round::Cruise | Round::Warhead) { 1.5 } else { 0.8 };
            let tail = from - ahead * 0.38 * s;
            muzzle(fx, tail, -ahead, s, Look::Hot);
            muzzle(fx, from, ahead, s * 0.6, hot);
            for _ in 0..(5.0 * s) as i32 {
                fx.add(Bit::new(Pic::Fire, Look::Fire, tail).going(-ahead * random_range(1.0..4.0) * s + any(0.4 * s)).drag(5.0).size(0.07 * s, 0.32 * s).life(0.35));
            }
            blow(fx, Look::Smoke, tail, -ahead * 3.4 * s, (8.0 * s) as i32, 0.55 * s);
            kicked(fx, 0.55 * s);
        }
        // Out of a launcher.
        Round::Grenade if shot.wait == 0.0 => {
            muzzle(fx, from, ahead, 0.5, Look::Hot);
            blow(fx, Look::Smoke, from, ahead * 1.6, 3, 0.22);
            kicked(fx, 0.25);
        }
        // Thrown: nothing to see or hear yet.
        Round::Grenade => {}
        // They just fall out.
        Round::Bite => {
            bite(fx, &shot, ahead);
            return;
        }
        Round::Crush => {
            crush(fx, map, &shot);
            return;
        }
        Round::Bomb => {}
        Round::Napalm => blow(fx, Look::Soot, from, Vec3::NEG_Y * 0.4, 2, 0.3),
        // It fires for itself once it is there.
        Round::Drone | Round::Orbital | Round::Nuclear | Round::Radiation | Round::Emp => return,
        Round::Howitzer => {
            let up = (ahead.with_y(0.0) + Vec3::Y * 0.35).normalize();
            muzzle(fx, from, up, 2.6, Look::Hot);
            for i in 0..16 {
                // Fire out of the brake, to both sides, then a ring of smoke.
                let side = up.cross(Vec3::Y).normalize_or(Vec3::X) * if i % 2 == 0 { 1.0 } else { -1.0 };
                fx.add(Bit::new(Pic::Fire, Look::Fire, from - up * 0.08).going(side * random_range(1.5..4.5) + up * random_range(0.0..2.0) + any(0.5)).drag(5.0).size(0.12, 0.5).life(0.42));
                let a = i as f32 / 16.0 * TAU;
                fx.add(Bit::new(Pic::Smoke, Look::Smoke, from).going(Vec3::new(a.cos(), 0.15, a.sin()) * 2.2).drag(2.4).size(0.14, 0.75).life(1.9).strength(0.8));
            }
            blow(fx, Look::Smoke, from, up * 4.2, 9, 0.8);
            fx.light(from, Look::Hot, 3.5e6, 9.0, 0.16, 0.0);
            kicked(fx, 1.1);
        }
        Round::Torpedo => {
            let p = from.with_y(WATER_Y + 0.03);
            for _ in 0..9 {
                fx.add(Bit::new(Pic::Smoke, Look::Water, p).going(ahead.with_y(0.0) * random_range(0.4..1.8) + any(0.4) + Vec3::Y * random_range(0.4..1.6)).weight(0.9).size(0.04, 0.2).life(0.7).strength(0.7));
            }
            fx.add(Bit::new(Pic::Ring, Look::Water, p).flat().size(0.1, 0.8).life(0.9).strength(0.5));
        }
        Round::Mortar => {
            let up = (ahead.with_y(0.0) * 0.5 + Vec3::Y).normalize();
            muzzle(fx, from, up, 1.15, Look::Hot);
            for i in 0..12 {
                let a = i as f32 / 12.0 * TAU;
                fx.add(Bit::new(Pic::Smoke, Look::Smoke, from).going(Vec3::new(a.cos(), 0.25, a.sin()) * 1.3).drag(2.6).size(0.06, 0.34).life(1.2));
            }
            blow(fx, Look::Smoke, from, up * 2.8, 4, 0.4);
            kicked(fx, 0.55);
        }
        Round::Flame => {
            // Burning fuel: narrow and blue at the mouth, wide and red where it lands.
            fx.hum_for("flame", from.lerp(to, 0.4), 0.8, 0.24);
            let reach = from.distance(to);
            // It slows down so that it goes no further than it burns.
            const DRAG: f32 = 5.0;
            let flight = shot.flight.max(0.1);
            let life = flight + 0.22;
            let speed = reach * DRAG / (1.0 - (-DRAG * flight).exp());
            for i in 0..8 {
                let v = ahead * speed * random_range(0.8..1.12) + any(speed * 0.07);
                let b = Bit::new(Pic::Fire, Look::Flame, from + ahead * 0.05).going(v).drag(DRAG).weight(-0.1).size(0.06, random_range(0.28..0.52));
                fx.add(b.life(life).wait(i as f32 * 0.015).spin(random_range(-3.0..3.0)));
            }
            fx.add(Bit::new(Pic::Smoke, Look::Soot, to + any(0.25)).going(Vec3::Y * 1.1 + any(0.3)).drag(0.5).size(0.2, 0.75).life(1.7).wait(shot.flight + 0.15).strength(0.55));
            fx.add(Bit::new(Pic::Streak, Look::Hot, from).going(ahead * reach / flight + any(1.3)).weight(0.6).bounces().size(0.012, 0.005).life(0.8));
            fx.light(from.lerp(to, 0.6) + Vec3::Y * 0.3, Look::Hot, 9.0e5, 4.0, 0.2, 0.0);
            if rand::random::<f32>() < 0.09 {
                fx.burn(map.on_the_ground(to.xz()) + any(0.3).with_y(0.03), 0.17, 2.4, shot.flight);
                fx.scorch(to, 0.55, shot.flight);
            }
            return;
        }
        Round::Plasma => {
            let s = heavy(&shot);
            muzzle(fx, from, ahead, s, Look::Violet);
            fx.add(Bit::new(Pic::Ring, Look::Violet, from + ahead * 0.12).size(0.05, 0.5 * s).life(0.24).strength(0.8));
            if s > 1.2 {
                // A cannon: rings ahead of each other, and arcs back along the rails.
                for i in 1..4 {
                    fx.add(Bit::new(Pic::Ring, Look::Violet, from + ahead * 0.22 * i as f32).size(0.08, 0.9 - 0.16 * i as f32).life(0.3).wait(0.03 * i as f32).strength(0.7));
                }
                for _ in 0..14 {
                    fx.add(Bit::new(Pic::Streak, Look::Violet, from - ahead * random_range(0.0..0.7)).going(any(2.4)).drag(3.0).size(0.014, 0.004).life(0.3));
                }
                blow(fx, Look::Plasma, from, ahead * 1.4, 4, 0.5);
            }
            for _ in 0..8 {
                fx.add(Bit::new(Pic::Streak, Look::Violet, from).going(ahead * random_range(1.0..4.0) + any(1.6)).drag(2.0).size(0.012, 0.004).life(0.35));
            }
        }
        Round::Charge => {
            if shot.flight <= 0.0 {
                // Whoever carried it is right there.
                explode(fx, map, to.lerp(from, 0.5), 1.3, Boom::Of(Hue::Red), 0.0);
                for i in 0..5 {
                    let a = Vec2::from_angle(i as f32 * TAU / 5.0) * 0.6;
                    explode(fx, map, to + Vec3::new(a.x, 0.1, a.y), 0.4, Boom::Fire, 0.05 + 0.03 * i as f32);
                }
                return;
            }
        }
    }
    let body = match shot.round {
        Round::Rocket => Some(("missile", 0.55)),
        Round::Cruise => Some(("missile", 1.0)),
        Round::Warhead => Some(("missile", 1.35)),
        Round::Mortar => Some(("bomb", 1.0)),
        Round::Howitzer | Round::Uranium => Some(("bomb", 1.9)),
        Round::Grenade => Some(("grenade", 1.0)),
        Round::Charge => Some(("charge", 1.0)),
        Round::Bomb => Some(("bomb", 1.8)),
        Round::Napalm => Some(("bomb", 2.4)),
        _ => None,
    };
    let twist = random_range(0.0..TAU);
    let mut e = commands.spawn((Tracer { age: -shot.wait, owed: 0.0, twist, shot }, Transform::from_translation(from).with_scale(Vec3::ZERO), Visibility::default(), MapEntity));
    if let Some((model, size)) = body {
        e.with_children(|p| {
            for part in &models.get(model).parts {
                p.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), Transform::from_scale(Vec3::splat(size)), NotShadowCaster));
            }
        });
    }
}

/// Teeth, claws or a sting: three slashes across, and what comes off.
fn bite(fx: &mut Fx, shot: &Fired, ahead: Vec3) {
    let (at, wait) = (shot.to, shot.wait);
    let metal = shot.hits == "hit_metal";
    let s = 0.55 + shot.damage.min(120.0) * 0.005;
    let side = ahead.cross(Vec3::Y).normalize_or(Vec3::X) * if rand::random() { 1.0 } else { -1.0 };
    for i in -1..2 {
        let p = at - side * 0.32 * s + Vec3::Y * (0.2 + 0.11 * i as f32) * s - ahead * 0.12;
        let v = (side * 1.25 - Vec3::Y * 0.75) * 7.0 * s;
        fx.add(Bit::new(Pic::Streak, if metal { Look::Hot } else { Look::Red }, p).going(v).size(0.05 * s, 0.012).long(0.07).life(0.13).wait(wait + 0.02 * (i + 1) as f32));
    }
    fx.add(Bit::new(Pic::Star, if metal { Look::Hot } else { Look::Red }, at).size(0.35 * s, 0.5 * s).life(0.09).wait(wait));
    fx.light(at, if metal { Look::Hot } else { Look::Red }, 5.0e5 * s, 3.0, 0.12, wait);
    for _ in 0..(if metal { 26.0 } else { 16.0 } * s) as i32 {
        let v = (way() + side * 0.9 + Vec3::Y * 0.7) * random_range(0.8..3.0) * s;
        if metal {
            fx.add(Bit::new(Pic::Streak, Look::Hot, at).going(v).weight(0.9).bounces().size(0.014, 0.004).long(0.05).life(0.6).wait(wait));
        } else {
            fx.add(Bit::new(Pic::Streak, Look::Red, at).going(v * 0.8).weight(1.0).size(0.02, 0.008).long(0.04).life(0.5).wait(wait).strength(0.7));
        }
    }
    if at.y < WATER_Y + 0.35 && shot.hits != "hit_dirt" {
        splash(fx, at.with_y(WATER_Y), 0.3 * s, wait);
    }
    fx.noise_like(if metal { "claws" } else { "bite" }, at, wait, s.min(1.2), 1.25 - 0.3 * s);
}

/// Something huge closes round a ship: the sea boils, and the hull gives.
fn crush(fx: &mut Fx, map: &GameMap, shot: &Fired) {
    let (at, wait) = (map.on_the_ground(shot.to.xz()), shot.wait);
    splash(fx, at, 0.95, (wait - 0.3).max(0.0));
    fx.noise("splash_big", at, (wait - 0.3).max(0.0));
    for i in 0..10 {
        // Where the arms come up.
        let a = Vec2::from_angle(i as f32 * TAU / 10.0 + random_range(-0.2..0.2)) * random_range(0.7..1.1);
        let p = at + Vec3::new(a.x, 0.02, a.y);
        for _ in 0..5 {
            fx.add(Bit::new(Pic::Smoke, Look::Water, p).going(Vec3::new(-a.x * 0.5, random_range(1.5..4.2), -a.y * 0.5) + any(0.4)).weight(0.9).size(0.05, 0.22).life(0.9).wait((wait - 0.25).max(0.0) + random_range(0.0..0.2)).strength(0.75));
        }
    }
    for _ in 0..34 {
        let v = way().with_y(0.0) * random_range(0.6..2.8) + Vec3::Y * random_range(0.8..3.6);
        fx.add(Bit::new(Pic::Streak, Look::Hot, shot.to).going(v).weight(0.9).size(0.02, 0.005).long(0.05).life(0.8).wait(wait));
    }
    for _ in 0..14 {
        let v = way().with_y(0.0) * random_range(0.4..1.8) + Vec3::Y * random_range(1.0..3.2);
        fx.add(Bit::new(Pic::Clod, Look::Soot, shot.to).going(v).weight(1.0).size(random_range(0.03..0.08), 0.03).life(1.2).wait(wait).spin(random_range(-9.0..9.0)));
    }
    fx.light(shot.to, Look::Hot, 8.0e5, 4.0, 0.2, wait);
    fx.noise_like("claws", shot.to, wait, 1.4, 0.55);
}

/// Uranium going off: fire, and then a green cloud.
fn fission(fx: &mut Fx, map: &GameMap, to: Vec3) {
    explode(fx, map, to, 1.0, Boom::Fire, 0.0);
    fountain(fx, map, to, 1.0);
    let at = map.on_the_ground(to.xz());
    for (wide, wait) in [(1.6, 0.0), (2.5, 0.09)] {
        fx.add(Bit::new(Pic::Ring, Look::Green, at + Vec3::Y * 0.12).flat().size(0.2, wide).life(0.55).wait(wait).strength(0.9));
    }
    for _ in 0..22 {
        let v = way().with_y(0.0) * random_range(0.6..3.2) + Vec3::Y * random_range(0.6..3.4);
        fx.add(Bit::new(Pic::Streak, Look::Green, at + Vec3::Y * 0.1).going(v).weight(0.8).bounces().size(0.018, 0.006).life(1.3));
    }
    for i in 0..14 {
        // The cloud rolls out before it settles.
        let a = Vec2::from_angle(i as f32 * TAU / 14.0) * random_range(1.2..2.6);
        fx.add(Bit::new(Pic::Smoke, Look::Sick, at + Vec3::Y * 0.2).going(Vec3::new(a.x, random_range(0.2..0.9), a.y)).drag(1.9).size(0.3, random_range(0.8..1.2)).life(2.2).strength(0.8));
    }
    fx.light(at + Vec3::Y * 0.6, Look::Green, 2.6e6, 8.0, 0.5, 0.0);
}

/// A small mushroom: a stem that climbs, and a cap that rolls over it.
fn mushroom(fx: &mut Fx, at: Vec3) {
    fx.glow(at + Vec3::Y * 0.5, 3.0, Vec3::new(9.0, 8.0, 4.5));
    for i in 0..12 {
        let k = i as f32 / 11.0;
        fx.add(Bit::new(Pic::Fire, Look::Fire, at + any(0.16)).going(Vec3::Y * (0.8 + 2.4 * k)).drag(0.9).size(0.3, 0.6).life(0.8 + 0.5 * k));
        fx.add(Bit::new(Pic::Smoke, Look::Soot, at + any(0.14)).going(Vec3::Y * (0.6 + 2.5 * k)).drag(0.9).size(0.25, 0.65).life(2.6).wait(0.12).strength(0.9));
    }
    for i in 0..18 {
        let a = Vec2::from_angle(i as f32 * TAU / 18.0) * random_range(0.7..1.0);
        let up = at + Vec3::Y * 1.9;
        fx.add(Bit::new(Pic::Fire, Look::Fire, up).going(Vec3::new(a.x, 0.5, a.y) * 1.3).drag(1.6).size(0.3, 0.75).life(0.9).wait(0.4));
        fx.add(Bit::new(Pic::Smoke, if i % 3 == 0 { Look::Sick } else { Look::Smoke }, up).going(Vec3::new(a.x, 0.55, a.y) * 1.3).drag(1.5).size(0.35, 0.95).life(2.8).wait(0.5).strength(0.9));
    }
}

/// Where a shot is, `k` of the way.
fn place(shot: &Fired, twist: f32, k: f32) -> Vec3 {
    let whole = shot.from.distance(shot.to);
    let line = shot.from.lerp(shot.to, k);
    let bow = 4.0 * k * (1.0 - k);
    match shot.round {
        Round::Grenade => line + Vec3::Y * whole * 0.24 * bow,
        Round::Mortar => line + Vec3::Y * whole * 0.62 * bow,
        Round::Howitzer | Round::Uranium => line + Vec3::Y * (whole * 0.42).min(6.0) * bow,
        // Slowly at first.
        Round::Bomb | Round::Napalm => line.with_y(shot.from.y + (shot.to.y - shot.from.y) * k * k),
        // Down to its depth at once, and up to the hull at the end.
        Round::Torpedo => line.with_y(WATER_Y - 0.06),
        // Up at once, and down onto it from above.
        Round::Cruise | Round::Warhead => {
            let far = k.powf(1.35);
            shot.from.lerp(shot.to, far) + Vec3::Y * (whole * 0.42).min(3.8) * (1.0 - (2.0 * k.powf(0.8) - 1.0).powi(4)) * if k > 0.0 { 1.0 } else { 0.0 }
        }
        // Not quite straight: it hunts about its line.
        Round::Rocket => {
            let ahead = (shot.to - shot.from).normalize_or(Vec3::Y);
            let side = ahead.any_orthonormal_vector();
            let a = twist + k * whole * 2.1;
            line + (side * a.cos() + ahead.cross(side) * a.sin()) * 0.055 * bow
        }
        _ => line,
    }
}

pub fn fly_tracers(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    mut fx: ResMut<Fx>,
    mut tracers: Query<(Entity, &mut Tracer, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let fx = &mut *fx;
    for (e, mut t, mut tf) in &mut tracers {
        let was = t.age.max(0.0);
        t.age += dt;
        if t.age <= 0.0 {
            continue;
        }
        let t = &mut *t;
        let shot = &t.shot;
        let flight = shot.flight.max(1e-3);
        let (k, before) = ((t.age / flight).min(1.0), (was / flight).min(1.0));
        let whole = shot.from.distance(shot.to).max(1e-3);
        let (here, then) = (place(shot, t.twist, k), place(shot, t.twist, before));
        let ahead = (place(shot, t.twist, (k + 0.02).min(1.0)) - place(shot, t.twist, (k - 0.02).max(0.0))).normalize_or(Vec3::Y);
        let colour = shot.hue.round();

        // Its trail: so many pieces for every length of the way, however long the frame.
        let every = match shot.round {
            Round::Rocket => 0.07,
            Round::Cruise | Round::Warhead => 0.09,
            Round::Mortar => 0.14,
            Round::Grenade => 0.09,
            Round::Plasma => 0.06,
            Round::Shell => 0.13,
            Round::Howitzer | Round::Uranium => 0.16,
            Round::Torpedo => 0.045,
            Round::Napalm => 0.11,
            _ => f32::MAX,
        };
        let gone = then.distance(here);
        t.owed += gone;
        while t.owed >= every && gone > 0.0 {
            t.owed -= every;
            let p = here.lerp(then, (t.owed / gone).clamp(0.0, 1.0)) - ahead * 0.12;
            match shot.round {
                Round::Rocket | Round::Cruise | Round::Warhead => {
                    let s = if matches!(shot.round, Round::Cruise | Round::Warhead) { 1.75 } else { 1.0 };
                    fx.add(Bit::new(Pic::Fire, Look::Flame, p).going(-ahead * 1.2 + any(0.12)).drag(3.0).size(0.05 * s, 0.1 * s).life(0.2));
                    fx.add(Bit::new(Pic::Smoke, Look::Smoke, p - ahead * 0.06).going(any(0.14) - ahead * 0.5 + Vec3::new(0.12, 0.09, 0.06)).drag(1.0).size(0.06 * s, random_range(0.22..0.36) * s).life(1.7 * s).spin(random_range(-0.7..0.7)).strength(0.9));
                    if rand::random::<f32>() < 0.3 {
                        fx.add(Bit::new(Pic::Streak, shot.hue.look(), p).going(-ahead * 2.0 + any(0.9)).weight(0.4).size(0.012, 0.004).life(0.45));
                    }
                }
                Round::Uranium => fx.add(Bit::new(Pic::Smoke, Look::Sick, p).going(any(0.08)).size(0.07, 0.34).life(1.8).strength(0.7)),
                Round::Howitzer => fx.add(Bit::new(Pic::Smoke, Look::Smoke, p).going(any(0.06)).size(0.06, 0.26).life(1.6).strength(0.6)),
                Round::Torpedo => {
                    // A white line on the water that widens and fades.
                    let p = p.with_y(WATER_Y + 0.022);
                    fx.add(Bit::new(Pic::Smoke, Look::Water, p + any(0.03).with_y(0.0)).flat().size(0.05, 0.2).life(1.9).strength(0.62));
                    if rand::random::<f32>() < 0.25 {
                        fx.add(Bit::new(Pic::Smoke, Look::Water, p).going(Vec3::Y * 0.5 + any(0.3)).weight(0.7).size(0.02, 0.06).life(0.35).strength(0.7));
                    }
                }
                Round::Mortar => fx.add(Bit::new(Pic::Smoke, Look::Smoke, p).going(any(0.05)).size(0.035, 0.13).life(1.2).strength(0.7)),
                Round::Napalm => fx.add(Bit::new(Pic::Fire, Look::Blaze, p).going(any(0.15)).size(0.09, 0.16).life(0.45)),
                Round::Grenade => {
                    fx.add(Bit::new(Pic::Streak, Look::Red, p).going(any(0.5) + Vec3::Y * 0.3).weight(0.4).size(0.01, 0.004).life(0.35));
                    fx.add(Bit::new(Pic::Smoke, Look::Smoke, p).going(any(0.05)).size(0.02, 0.09).life(0.7).strength(0.6));
                }
                Round::Plasma => {
                    fx.add(Bit::new(Pic::Fire, Look::Plasma, p).going(any(0.2)).drag(1.5).size(0.13, 0.05).life(0.4));
                    fx.add(Bit::new(Pic::Streak, Look::Violet, p).going(any(1.2)).drag(1.5).size(0.012, 0.003).life(0.4));
                }
                _ => fx.add(Bit::new(Pic::Smoke, Look::Smoke, p).going(any(0.06)).size(0.03, 0.12).life(0.6).strength(0.5)),
            }
        }

        if k < 1.0 {
            tf.translation = here;
            tf.scale = Vec3::ONE;
            // It leaves the barrel, rather than reaching back behind it.
            let tail = |long: f32| here - ahead * long.min(k * whole);
            match shot.round {
                Round::Bullet => fx.streak(tail(0.95), here, 0.011 + shot.damage.min(40.0) * 0.0002, colour),
                // A short bolt with a white-hot core.
                Round::Autocannon => {
                    fx.streak(tail(0.5), here, 0.026, colour);
                    fx.streak(tail(0.24), here, 0.013, Vec3::splat(9.0));
                    fx.glow(here, 0.16, colour * 0.35);
                }
                Round::Flak => fx.streak(tail(0.6), here, 0.018, Vec3::new(9.0, 3.4, 0.5)),
                Round::Shell => {
                    fx.streak(tail(0.7), here, 0.034, Vec3::new(9.0, 3.0, 0.35));
                    fx.glow(here, 0.3, Vec3::new(3.0, 0.9, 0.1));
                }
                Round::Uranium => {
                    let beat = 1.0 + 0.2 * (t.age * 60.0).sin();
                    fx.streak(tail(1.1), here, 0.05, Vec3::new(1.2, 6.5, 0.9));
                    fx.glow(here, 0.5 * beat, Vec3::new(0.5, 3.4, 0.4));
                    fx.glow(here, 0.15, Vec3::new(7.0, 11.0, 4.0));
                    fx.light(here, Look::Green, 4.0e5, 3.5, 0.03, 0.0);
                }
                Round::Slug => fx.streak(tail(1.6), here, 0.03, colour),
                Round::Plasma => {
                    let beat = heavy(shot) * (1.0 + 0.16 * (t.age * 70.0).sin());
                    fx.glow(here, 0.5 * beat, Vec3::new(2.4, 0.2, 4.2));
                    fx.glow(here, 0.24 * beat, Vec3::new(4.5, 2.5, 9.0));
                    fx.glow(here, 0.11 * beat, Vec3::new(7.0, 11.0, 12.0));
                    // Small arcs that jump about it.
                    for _ in 0..2 {
                        fx.streak(here + way() * 0.16, here + way() * 0.2, 0.006, Vec3::new(4.0, 2.0, 9.0));
                    }
                    fx.light(here, Look::Violet, 5.0e5, 3.5, 0.03, 0.0);
                }
                Round::Rocket | Round::Cruise | Round::Warhead => {
                    let s = if matches!(shot.round, Round::Cruise | Round::Warhead) { 1.8 } else { 1.0 };
                    tf.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, ahead);
                    let nozzle = here - ahead * 0.14 * s;
                    let flicker = random_range(0.75..1.2);
                    fx.streak(nozzle - ahead * 0.42 * s * flicker, nozzle, 0.032 * s, Vec3::new(8.0, 2.7, 0.35));
                    fx.glow(nozzle, 0.3 * s * flicker, Vec3::new(3.2, 1.0, 0.12) * 0.8);
                    fx.light(nozzle, Look::Hot, 4.0e5 * s, 3.0 * s, 0.03, 0.0);
                    if shot.round == Round::Warhead {
                        fx.glow(here + ahead * 0.16, 0.42, Vec3::new(0.5, 3.4, 0.4));
                    }
                }
                Round::Mortar | Round::Bomb | Round::Napalm => tf.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, ahead),
                Round::Howitzer => {
                    tf.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, ahead);
                    fx.streak(tail(0.8), here, 0.03, Vec3::new(7.0, 2.0, 0.3));
                    fx.glow(here, 0.22, Vec3::new(2.6, 0.7, 0.1));
                }
                Round::Grenade => {
                    // It tumbles end over end.
                    let side = (shot.to - shot.from).cross(Vec3::Y).normalize_or(Vec3::X);
                    tf.rotation = Quat::from_axis_angle(side, -t.age * 15.0);
                }
                Round::Charge => {
                    tf.translation = shot.to;
                    // It blinks, faster and faster.
                    let left = (shot.flight - t.age).max(0.0);
                    let beat = (left + 0.35).ln() * 5.5;
                    if beat.rem_euclid(1.0) > 0.55 {
                        let lamp = shot.to + Vec3::Y * 0.13;
                        fx.glow(lamp, 0.22, Vec3::new(7.0, 0.25, 0.1));
                        fx.glow(lamp, 0.06, Vec3::new(12.0, 4.0, 3.0));
                        fx.light(lamp, Look::Red, 3.0e5, 2.5, 0.03, 0.0);
                    }
                }
                Round::Flame | Round::Torpedo | Round::Drone | Round::Orbital | Round::Nuclear | Round::Radiation | Round::Emp | Round::Bite | Round::Crush => {}
            }
            continue;
        }
        commands.entity(e).despawn();
        let map = &game.map;
        match shot.round {
            Round::Bullet => land(fx, map, shot, ahead, 0.6 + shot.damage.min(40.0) * 0.02),
            // It goes in, and throws sparks back out.
            Round::Autocannon => {
                land(fx, map, shot, ahead, 1.35);
                fx.add(Bit::new(Pic::Star, shot.hue.look(), shot.to).size(0.22, 0.34).life(0.07));
                fx.add(Bit::new(Pic::Fire, Look::Fire, shot.to).going(-ahead * 0.5 + any(0.3)).drag(3.0).size(0.06, 0.17).life(0.22));
                for _ in 0..4 {
                    let v = -ahead * random_range(1.2..3.0) + way() * 1.3 + Vec3::Y * 0.7;
                    fx.add(Bit::new(Pic::Streak, Look::Hot, shot.to).going(v).weight(0.9).bounces().size(0.012, 0.004).long(0.06).life(0.45));
                }
                fx.light(shot.to - ahead * 0.1, shot.hue.look(), 2.5e5, 2.0, 0.08, 0.0);
            }
            Round::Slug => {
                land(fx, map, shot, ahead, 1.7);
                fx.add(Bit::new(Pic::Star, shot.hue.look(), shot.to).size(0.35, 0.5).life(0.09));
            }
            // It need not hit: it bursts close by, in a black cloud.
            Round::Flak => {
                let at = shot.to + any(0.3);
                fx.noise("flak_burst", at, 0.0);
                fx.add(Bit::new(Pic::Glow, Look::Hot, at).size(0.5, 0.7).life(0.09));
                fx.add(Bit::new(Pic::Star, Look::Hot, at).size(0.4, 0.55).life(0.08));
                for _ in 0..3 {
                    fx.add(Bit::new(Pic::Fire, Look::Fire, at).going(way() * 0.9).drag(3.0).size(0.08, 0.26).life(0.32));
                    fx.add(Bit::new(Pic::Smoke, Look::Soot, at + any(0.08)).going(any(0.35) + Vec3::new(0.25, 0.0, 0.1)).drag(1.0).size(0.12, 0.42).life(1.9).wait(0.05));
                }
                for _ in 0..9 {
                    fx.add(Bit::new(Pic::Streak, Look::Red, at).going(way() * random_range(2.0..4.5)).weight(0.5).drag(1.5).size(0.013, 0.004).life(0.4));
                }
                fx.light(at, Look::Hot, 8.0e5, 4.0, 0.14, 0.0);
            }
            Round::Shell => explode(fx, map, shot.to, 0.42 + shot.damage.min(90.0) * 0.003, Boom::Fire, 0.0),
            Round::Uranium => fission(fx, map, shot.to),
            Round::Warhead => {
                fission(fx, map, shot.to);
                mushroom(fx, map.on_the_ground(shot.to.xz()));
            }
            Round::Rocket => explode(fx, map, shot.to, 0.45 + shot.damage.min(90.0) * 0.003, Boom::Of(shot.hue), 0.0),
            Round::Grenade => explode(fx, map, shot.to, 0.5, Boom::Of(shot.hue), 0.0),
            Round::Plasma => {
                let s = heavy(shot);
                explode(fx, map, shot.to, 0.55 * s, Boom::Plasma, 0.0);
                if s > 1.2 {
                    fountain(fx, map, shot.to, 0.7);
                }
            }
            Round::Howitzer => {
                explode(fx, map, shot.to, 1.05, Boom::Of(shot.hue), 0.0);
                fountain(fx, map, shot.to, 1.5);
            }
            Round::Bomb => {
                explode(fx, map, shot.to, 0.95, Boom::Of(shot.hue), 0.0);
                fountain(fx, map, shot.to, 1.2);
            }
            Round::Napalm => napalm(fx, map, shot),
            Round::Torpedo => {
                // A column of water, with the fire inside it.
                let at = shot.to.with_y(shot.to.y.max(WATER_Y));
                explode(fx, map, at, 0.6, Boom::Of(shot.hue), 0.0);
                splash(fx, at.with_y(WATER_Y), 1.5, 0.03);
                for _ in 0..16 {
                    let v = way().with_y(0.0) * random_range(0.0..0.4) + Vec3::Y * random_range(3.0..7.5);
                    fx.add(Bit::new(Pic::Smoke, Look::Water, at).going(v).weight(1.0).size(0.12, 0.5).life(1.15).wait(random_range(0.0..0.08)).strength(0.75));
                }
            }
            Round::Mortar => {
                explode(fx, map, shot.to, 0.72, Boom::Of(shot.hue), 0.0);
                fountain(fx, map, shot.to, 1.0);
            }
            Round::Cruise => {
                explode(fx, map, shot.to, 1.15, Boom::Of(shot.hue), 0.0);
                fountain(fx, map, shot.to, 1.3);
            }
            Round::Charge => {
                let s = if shot.damage > 200.0 { 1.9 } else { 1.35 };
                explode(fx, map, shot.to + Vec3::Y * 0.2, s, Boom::Fire, 0.0);
                for i in 0..4 {
                    explode(fx, map, shot.to + any(0.7).with_y(random_range(0.1..0.9)), random_range(0.4..0.6), Boom::Of(Hue::Red), 0.08 + 0.09 * i as f32);
                }
                fountain(fx, map, shot.to, 1.2);
            }
            Round::Flame | Round::Drone | Round::Orbital | Round::Nuclear | Round::Radiation | Round::Emp | Round::Bite | Round::Crush => {}
        }
    }
}

/// How much larger than a soldier's gun the one is that fired this ball of plasma.
fn heavy(shot: &Fired) -> f32 {
    (shot.damage / 60.0).sqrt().clamp(1.0, 1.75)
}

/// A canister bursts: liquid fire rolls out over the ground, and stays there.
fn napalm(fx: &mut Fx, map: &GameMap, shot: &Fired) {
    let at = map.on_the_ground(shot.to.xz());
    explode(fx, map, at + Vec3::Y * 0.1, 0.62, Boom::Fire, 0.0);
    for i in 0..46 {
        let a = Vec2::from_angle(i as f32 * 2.399);
        let far = random_range(1.2..5.4);
        let v = Vec3::new(a.x * far, random_range(0.1..1.5), a.y * far);
        let b = Bit::new(Pic::Fire, Look::Fire, at + Vec3::Y * 0.15).going(v).drag(2.9).size(0.2, random_range(0.45..0.85));
        fx.add(b.life(random_range(0.8..1.5)).wait(random_range(0.0..0.08)).spin(random_range(-1.6..1.6)));
    }
    for _ in 0..26 {
        // Gobs of it, that burn as they fly.
        let v = way().with_y(0.0) * random_range(1.0..4.2) + Vec3::Y * random_range(2.0..5.2);
        fx.add(Bit::new(Pic::Fire, Look::Blaze, at).going(v).weight(0.9).bounces().size(0.07, 0.03).life(1.4).trail(Look::Soot));
    }
    fx.light(at + Vec3::Y * 1.2, Look::Red, 5.0e6, 12.0, 0.9, 0.0);
    if shot.burns > 0.0 {
        for i in 0..9 {
            let out = if i == 0 { Vec2::ZERO } else { Vec2::from_angle(i as f32 * TAU / 8.0 + random_range(-0.3..0.3)) * random_range(0.7..1.55) };
            let p = map.on_the_ground(at.xz() + out);
            fx.burn_clean(p + Vec3::Y * 0.04, random_range(0.42..0.66), shot.burns, 0.12 + out.length() * 0.12);
        }
        fx.scorch(at, 2.0, 0.2);
    }
}

/// An aircraft that was shot down, on its way to the ground.
#[derive(Component)]
pub struct Falling {
    velocity: Vec3,
    spin: Vec3,
    size: f32,
    owed: f32,
}

impl Falling {
    /// The bulky ones go down slowly, by the nose; small ones tumble.
    pub fn new(velocity: Vec2, bulk: f32) -> Self {
        let side = if rand::random() { 1.0 } else { -1.0 };
        let wild = 1.0 / bulk.max(0.6);
        let spin = Vec3::new(random_range(-1.4..-0.4) * wild * wild, side * random_range(1.6..3.6) * wild, side * random_range(0.4..1.8) * wild * wild);
        Self { velocity: velocity.extend(0.0).xzy() * 0.8, spin, size: 0.62 + 0.3 * bulk, owed: 0.0 }
    }
}

pub fn fall_down(mut commands: Commands, time: Res<Time>, game: Res<Game>, mut fx: ResMut<Fx>, mut falling: Query<(Entity, &mut Falling, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut f, mut tf) in &mut falling {
        let pull = 5.2 / f.size.max(0.7).powi(2);
        f.velocity.y -= pull * dt;
        f.velocity *= (-dt * 0.25).exp();
        tf.translation += f.velocity * dt;
        tf.rotate_local(Quat::from_scaled_axis(f.spin * dt));
        let (at, s) = (tf.translation, f.size);
        f.owed += dt * 34.0;
        while f.owed >= 1.0 {
            f.owed -= 1.0;
            let p = at + any(0.3 * s);
            fx.add(Bit::new(Pic::Fire, Look::Fire, p).going(any(0.4) + Vec3::Y * 0.4).drag(1.0).size(0.13 * s, 0.4 * s).life(0.6).spin(random_range(-1.5..1.5)));
            fx.add(Bit::new(Pic::Smoke, Look::Soot, p).going(any(0.25) + Vec3::Y * 0.5).drag(0.6).size(0.2 * s, 0.7 * s).life(2.3).wait(0.1).spin(random_range(-0.5..0.5)).strength(0.85));
        }
        if s > 1.1 && rand::random::<f32>() < dt * 2.6 {
            explode(&mut fx, &game.map, at + any(1.0) * s * Vec3::new(1.0, 0.3, 1.0), random_range(0.35..0.6), Boom::Fire, 0.0);
        }
        // It whines as it goes down, lower and lower.
        fx.hum("rotor_slow", at, 0.7, 1.5 + 0.12 * f.velocity.y.clamp(-7.0, 0.0));
        if at.y <= game.map.on_the_ground(at.xz()).y + 0.15 {
            wreck(&mut fx, &game.map, at, s, 0.0);
            commands.entity(e).despawn();
        }
    }
}

/// Earth thrown straight up.
fn fountain(fx: &mut Fx, map: &GameMap, at: Vec3, s: f32) {
    let p = map.on_the_ground(at.xz());
    if p.y <= WATER_Y + 0.01 {
        return;
    }
    for _ in 0..(20.0 * s) as i32 {
        let v = (way().with_y(0.0) * random_range(0.1..1.0) + Vec3::Y * random_range(3.5..7.5)) * s;
        fx.add(Bit::new(Pic::Clod, Look::Dirt, p).going(v).weight(1.1).bounces().size(random_range(0.02..0.055) * s, 0.02).life(1.5).spin(random_range(-12.0..12.0)));
    }
    for _ in 0..(9.0 * s) as i32 {
        let v = (way().with_y(0.0) * random_range(0.1..0.5) + Vec3::Y * random_range(1.6..4.4)) * s;
        fx.add(Bit::new(Pic::Smoke, Look::Dust, p).going(v).weight(0.22).drag(1.3).size(0.14 * s, 0.6 * s).life(1.7).spin(random_range(-0.6..0.6)));
    }
}

/// A bullet hits something: sparks fly back, and a little dust.
fn land(fx: &mut Fx, map: &GameMap, shot: &Fired, ahead: Vec3, s: f32) {
    let floor = map.height_at(shot.to.xz());
    fx.add(Bit::new(Pic::Glow, shot.hue.look(), shot.to).size(0.14 * s, 0.2 * s).life(0.07));
    for _ in 0..(3.0 + 4.0 * s) as i32 {
        let v = (way() - ahead * 0.7 + Vec3::Y * 0.4) * random_range(0.8..2.8) * s.sqrt();
        fx.add(Bit::new(Pic::Streak, shot.hue.look(), shot.to).going(v).weight(0.8).size(0.009, 0.003).long(0.05).life(0.3));
    }
    if floor < WATER_Y && shot.to.y < WATER_Y + 0.25 {
        fx.noise("splash_small", shot.to, 0.0);
        splash(fx, shot.to.with_y(WATER_Y), 0.12, 0.0);
        return;
    }
    fx.noise_like(shot.hits, shot.to, 0.0, s.min(1.6), 1.0);
    if rand::random::<f32>() < 0.6 {
        fx.add(Bit::new(Pic::Smoke, Look::Dust, shot.to).going(-ahead * 0.5 + Vec3::Y * 0.5 + any(0.2)).drag(2.0).size(0.04 * s, 0.17 * s).life(0.7));
    }
}

/// What is badly damaged smokes, and in the end burns.
pub fn smoulder(time: Res<Time>, game: Res<Game>, mut fx: ResMut<Fx>, buildings: Query<&Building>, units: Query<(&Unit, &GlobalTransform)>) {
    let dt = time.delta_secs();
    let now = |per_second: f32| rand::random::<f32>() < per_second * dt;
    for b in &buildings {
        let Some(def) = game.tech.building(&b.v.def) else { continue };
        // What is only half up is half as sound at best, and half as high.
        let up = crate::play::built(&b.v);
        let sound = b.v.health / (def.health * (0.1 + 0.9 * up)).max(1.0);
        if up < 0.15 || !b.v.seen || sound > 0.6 {
            continue;
        }
        // The same few places every time, more of them as it gets worse.
        let places = 1 + ((0.6 - sound) * 6.0) as usize;
        for i in 0..places {
            let a = (b.v.id as f32 * 1.7 + i as f32 * 2.4).sin_cos();
            let wide = if b.v.tiles.len() > 1 { 1.1 } else { 0.35 };
            let p = b.middle(b.height.min(1.8) * up * (0.45 + 0.35 * a.0.abs())) + Vec3::new(a.0, 0.0, a.1) * wide;
            if now(5.0) {
                fx.add(Bit::new(Pic::Smoke, Look::Soot, p).going(Vec3::Y * 1.1 + Vec3::new(0.3, 0.0, 0.14) + any(0.15)).drag(0.2).size(0.13, 0.7).life(2.6).strength(0.8));
            }
            if sound < 0.33 && now(16.0) {
                fx.lick(p + any(0.12), 0.32, false);
            }
        }
    }
    for (u, tf) in &units {
        let Some(def) = game.tech.unit(&u.v.def) else { continue };
        let sound = u.v.health / u.v.whole;
        let machine = matches!(def.kind, Kind::Vehicle | Kind::Boat | Kind::Submarine | Kind::Flying | Kind::Heavy) && !u.v.under && !def.beast;
        if machine && sound < 0.4 {
            let p = tf.translation() + Vec3::Y * 0.35 + any(0.1);
            if now(7.0) {
                fx.add(Bit::new(Pic::Smoke, Look::Soot, p).going(Vec3::Y * 0.9 + any(0.15)).drag(0.3).size(0.08, 0.42).life(1.7).strength(0.75));
            }
            if sound < 0.2 && now(14.0) {
                fx.lick(p, 0.2, false);
            }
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
