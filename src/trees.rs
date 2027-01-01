//! Trees and bushes that vehicles drive into. Tracks push them over, and they stay down;
//! wheels brush past, and they swing back. Which forest is gone for good is for the
//! server to say; single trees on open ground count for nothing there, and are only
//! knocked over here.

use crate::fx::{Bit, Fx, Look, Pic, any};
use crate::game::{Track, Unit};
use crate::hex::Hex;
use crate::map::Biome;
use crate::play::Game;
use crate::terrain::Props;
use crate::units::bulk;
use bevy::prelude::*;
use hardline_sim::tech::On;
use hardline_sim::units::Kind;
use std::collections::HashSet;
use std::f32::consts::FRAC_PI_2;

/// One of the pieces of a tree: trunk and crown each have this, and move alike.
#[derive(Component, Clone)]
pub struct Tree {
    /// As it stood.
    rest: Transform,
    /// How tall it is.
    tall: f32,
    /// The piece that makes the noise and the dust.
    first: bool,
    /// Which way it leans or falls, and how far over it is, in radians.
    way: Vec2,
    over: f32,
    /// How fast it falls. 0 while it stands.
    speed: f32,
    state: State,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Stands,
    Falls,
    Lies,
}

impl Tree {
    pub fn new(rest: Transform, tall: f32, first: bool) -> Tree {
        Tree { rest, tall, first, way: Vec2::X, over: 0.0, speed: 0.0, state: State::Stands }
    }

    fn pushed(&mut self, way: Vec2) {
        // Not every one exactly alike, but all pieces of one tree are.
        let askew = (self.rest.translation.x * 7.3 + self.rest.translation.z * 3.1).sin() * 0.45;
        (self.way, self.state) = (Vec2::from_angle(askew).rotate(way.normalize_or(Vec2::X)), State::Falls);
        self.speed = self.speed.max(0.9);
    }

    fn place(&self, lies: f32) -> Transform {
        let axis = Vec3::new(self.way.y, 0.0, -self.way.x);
        // Crushed, or the crown would hold it up in the air.
        let flat = (self.over / FRAC_PI_2).clamp(0.0, 1.0).powi(3);
        let scale = self.rest.scale * Vec3::new(1.0 - 0.42 * flat, 1.0, 1.0 - 0.42 * flat);
        Transform {
            translation: self.rest.translation + Vec3::Y * 0.05 * flat,
            rotation: Quat::from_axis_angle(axis, self.over.min(lies)) * self.rest.rotation,
            scale,
        }
    }
}

/// What has been done already about the forest that is gone.
#[derive(Resource, Default)]
pub struct Cleared(HashSet<Hex>);

/// Trees fall, lean and swing back.
#[allow(clippy::too_many_arguments)]
pub fn push_trees(
    time: Res<Time>,
    game: Res<Game>,
    props: Res<Props>,
    mut cleared: ResMut<Cleared>,
    fog: Option<ResMut<crate::fog::Fog>>,
    mut fx: ResMut<Fx>,
    units: Query<(&Unit, &Track, &Transform), Without<Tree>>,
    mut trees: Query<(&mut Tree, &mut Transform)>,
    mut busy: Local<HashSet<Entity>>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let mut touched = HashSet::new();
    let driving: Vec<(Vec2, Vec2, f32, bool)> = units
        .iter()
        .filter(|(u, track, _)| u.kind == Kind::Vehicle && track.velocity.length() > 0.08)
        .filter_map(|(u, track, tf)| {
            let def = game.tech.unit(&u.v.def)?;
            Some((tf.translation.xz(), track.velocity, bulk(def).max(0.7), def.gear.is_some_and(|g| g.on == On::Tracks)))
        })
        .collect();
    for (at, velocity, size, tracks) in &driving {
        let ahead = velocity.normalize_or(Vec2::X);
        for h in Hex::from_plane(*at).spiral(1) {
            for e in props.0.get(&h).into_iter().flatten() {
                let Ok((mut tree, _)) = trees.get_mut(*e) else { continue };
                let to = tree.rest.translation.xz() - *at;
                let (far, side) = (to.dot(ahead), ahead.perp_dot(to));
                if tree.state != State::Stands || far.abs() > 1.05 * size || side.abs() > 0.55 * size {
                    continue;
                }
                let away = ahead.perp() * if side < 0.0 { -1.0 } else { 1.0 };
                if *tracks {
                    tree.pushed(ahead + away * (side.abs() / size));
                } else {
                    // Out of its way, the more the closer it comes.
                    let near = 1.0 - (side.abs() / (0.55 * size)).powi(2);
                    let want = 0.75 * near * (1.0 - (far.abs() / (1.05 * size)).powi(4));
                    tree.way = (away + ahead * 0.5).normalize();
                    tree.over += (want - tree.over) * (1.0 - (-dt * 9.0).exp());
                    touched.insert(*e);
                }
                busy.insert(*e);
            }
        }
    }

    // The rest of a wood that the server says is gone.
    let fresh: Vec<Hex> = game.view.felled.iter().filter(|h| !cleared.0.contains(*h)).copied().collect();
    for h in &fresh {
        let by = driving.iter().filter(|d| d.0.distance(h.to_plane()) < 4.5).min_by(|a, b| a.0.distance(h.to_plane()).total_cmp(&b.0.distance(h.to_plane())));
        for e in props.0.get(h).into_iter().flatten() {
            let Ok((mut tree, mut tf)) = trees.get_mut(*e) else { continue };
            if tree.state == State::Lies {
                continue;
            }
            match by {
                Some(d) if tree.state == State::Stands => {
                    let to = tree.rest.translation.xz() - d.0;
                    tree.pushed(d.1.normalize_or_zero() + to.normalize_or_zero() * 0.5);
                }
                Some(_) => {}
                // It happened a while ago.
                None => {
                    tree.pushed(Vec2::from_angle(h.q as f32 * 1.7 + h.r as f32));
                    (tree.over, tree.state) = (FRAC_PI_2, State::Lies);
                    *tf = tree.place(1.5);
                    continue;
                }
            }
            busy.insert(*e);
        }
        cleared.0.insert(*h);
    }
    if !fresh.is_empty()
        && let Some(mut fog) = fog
    {
        fog.redraw_land(&game.map);
    }

    busy.retain(|e| {
        let Ok((mut tree, mut tf)) = trees.get_mut(*e) else { return false };
        let at = tree.rest.translation;
        match tree.state {
            State::Stands => {
                if !touched.contains(e) {
                    tree.over *= (-dt * 4.5).exp();
                }
                let done = tree.over < 0.004;
                if done {
                    tree.over = 0.0;
                }
                *tf = tree.place(9.0);
                !done
            }
            State::Falls => {
                let started = tree.over < 0.25;
                tree.speed += (1.2 + 7.0 * tree.over.sin()) * dt / tree.tall.max(0.4).sqrt();
                tree.over += tree.speed * dt;
                if tree.first && started && tree.over >= 0.25 && tree.tall > 0.5 {
                    fx.noise_like("tree_fall", at, 0.0, (tree.tall / 1.6).clamp(0.4, 1.0), (1.5 / tree.tall).clamp(0.85, 1.35));
                }
                // Until it lies on the ground, whichever way that slopes.
                let end = at.xz() + tree.way * tree.tall * 0.7;
                let lies = FRAC_PI_2 - ((game.map.height_at(end) - at.y) / (tree.tall * 0.7)).atan().clamp(-0.6, 0.9) - 0.05;
                let down = tree.over >= lies;
                if down {
                    tree.over = lies;
                    if tree.speed > 1.6 && tree.tall > 0.5 {
                        // It bounces, once.
                        tree.speed = -tree.speed * 0.16;
                    } else {
                        tree.state = State::Lies;
                    }
                    if tree.first && tree.speed < 0.0 {
                        settle(&mut fx, &game, &tree);
                    }
                }
                *tf = tree.place(lies);
                tree.state != State::Lies
            }
            State::Lies => false,
        }
    });
}

/// Dust, and whatever was on the branches.
fn settle(fx: &mut Fx, game: &Game, tree: &Tree) {
    let base = tree.rest.translation;
    for i in 0..5 {
        let p = base.xz() + tree.way * tree.tall * (0.25 + 0.16 * i as f32);
        let on = p.extend(game.map.height_at(p) + 0.08).xzy();
        let look = if game.map.biome == Biome::Tundra { Look::Steam } else { Look::Dust };
        fx.add(Bit::new(Pic::Smoke, look, on).going(any(0.7).with_y(0.35)).drag(2.5).size(0.08, 0.38).life(1.1).strength(0.5));
        fx.add(Bit::new(Pic::Clod, Look::Dirt, on).going(any(0.9).with_y(1.1)).weight(1.0).size(0.02, 0.015).life(0.6));
    }
}
