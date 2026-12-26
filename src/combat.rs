//! Weapons: attack orders, closing in, aiming, and what a shot costs and does.
//!
//! There is no enemy yet, so units only fire when ordered to (Ctrl + right
//! click), at any unit, building or spot on the ground. Each shot uses one round
//! and some energy. Supply depots reload units; see `resupply` in units.rs.

use crate::assets::Models;
use crate::game::{Building, GridPos, Heading, Hologram, Hull, Occupancy, Path, Selected, Toast, Unit};
use crate::hex::{HEX_WIDTH, Hex};
use crate::map::WATER_Y;
use crate::pathfind::find_path;
use crate::tech::{TechTree, WeaponDef};
use crate::terrain::Props;
use crate::units::{Kind, Turret, Vitals};
use crate::{GameMapRes, MapEntity};
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Unit(Entity),
    Building(Entity),
    Ground(Vec3),
}

/// What can be shot at.
#[derive(SystemParam)]
pub struct Targets<'w, 's> {
    units: Query<'w, 's, &'static GlobalTransform, With<Unit>>,
    buildings: Query<'w, 's, &'static Building>,
}

impl Targets<'_, '_> {
    /// Where to aim from `from`; `None` if the target no longer exists. For a
    /// building it is the nearest part of it.
    fn point(&self, target: Target, from: Vec2) -> Option<Vec3> {
        match target {
            Target::Ground(p) => Some(p),
            Target::Unit(e) => self.units.get(e).ok().map(|tf| tf.translation() + Vec3::Y * 0.25),
            Target::Building(e) => {
                let b = self.buildings.get(e).ok()?;
                let near = |h: &Hex| h.to_plane().distance(from);
                let tile = b.tiles.iter().min_by(|a, b| near(a).total_cmp(&near(b)))?;
                Some(tile.to_plane().extend(b.ground + 0.3 * b.height.min(1.5)).xzy())
            }
        }
    }
}

/// Orders to attack; gone once the target is destroyed or a new order comes in.
#[derive(Component)]
pub struct Attack {
    pub target: Target,
    /// Where the target was when the way there was worked out.
    planned: Option<Hex>,
}

impl Attack {
    pub fn new(target: Target) -> Self {
        Self { target, planned: None }
    }
}

/// On every unit that can fight.
#[derive(Component, Default)]
pub struct Weapon {
    cooldown: f32,
    /// What it is aiming at right now, while in range.
    pub aim: Option<Vec3>,
}

/// Why a weapon can't fire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Empty {
    Ammo,
    Energy,
}

/// Use up one round and the energy to fire it.
pub fn spend_shot(v: &mut Vitals, weapon: &WeaponDef) -> Result<(), Empty> {
    let rounds = v.ammo.filter(|n| *n > 0).ok_or(Empty::Ammo)?;
    if v.energy < weapon.energy {
        return Err(Empty::Energy);
    }
    v.ammo = Some(rounds - 1);
    v.energy -= weapon.energy;
    Ok(())
}

/// Yaw that points a model (front = -Z) along `to`.
fn yaw(to: Vec2) -> Quat {
    Quat::from_rotation_y((-to.x).atan2(-to.y))
}

#[derive(Component)]
pub struct Tracer {
    from: Vec3,
    to: Vec3,
    flown: f32,
    target: Target,
    damage: f32,
}

/// A flash of light that swells and is gone.
#[derive(Component)]
pub struct Blast {
    age: f32,
    size: f32,
}

const TRACER_SPEED: f32 = 34.0;
const BLAST_TIME: f32 = 0.16;

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn fight(
    mut commands: Commands,
    time: Res<Time>,
    tech: Res<TechTree>,
    map: Res<GameMapRes>,
    occupancy: Res<Occupancy>,
    models: Res<Models>,
    mut toast: ResMut<Toast>,
    targets: Targets,
    mut turrets: Query<(&ChildOf, &GlobalTransform, &mut Transform), With<Turret>>,
    mut units: Query<(Entity, &Unit, &GridPos, &mut Path, &mut Heading, &mut Vitals, &mut Weapon, Option<&mut Attack>)>,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    for (e, unit, pos, mut path, mut heading, mut vitals, mut weapon, attack) in &mut units {
        weapon.cooldown = (weapon.cooldown - dt).max(0.0);
        weapon.aim = None;
        let Some((def, arms)) = tech.unit(&unit.def).and_then(|d| Some((d, d.weapon.as_ref()?))) else { continue };
        let Ok(me) = targets.units.get(e) else { continue };
        let mut turret = turrets.iter_mut().find(|t| t.0.parent() == e);

        let goal = attack.as_ref().and_then(|a| targets.point(a.target, me.translation().xz()));
        let (Some(mut attack), Some(goal)) = (attack, goal) else {
            // No orders, or the target is gone.
            commands.entity(e).remove::<Attack>();
            if let Some((.., tf)) = &mut turret {
                tf.rotation = tf.rotation.slerp(Quat::IDENTITY, (dt * 2.0).min(1.0));
            }
            continue;
        };
        let to = goal.xz() - me.translation().xz();
        if to.length() > (arms.range as f32 + 0.3) * HEX_WIDTH {
            // Close in. A path to somewhere out of reach ends as near as it gets.
            let hex = Hex::from_plane(goal.xz());
            if attack.planned.is_none_or(|p| p.distance(hex) > 1) {
                attack.planned = Some(hex);
                path.steps = if unit.kind == Kind::Flying {
                    [hex].into()
                } else {
                    let blocked = occupancy.0.keys().copied().collect();
                    find_path(&map.0, unit.kind, &blocked, pos.0, hex).unwrap_or_default().into()
                };
                path.goal = path.steps.back().copied();
            } else if path.steps.is_empty() {
                toast.show(format!("{} can't get in range", def.name));
                commands.entity(e).remove::<Attack>();
            }
            continue;
        }

        // In range: stop at the next hex, aim and fire.
        if !path.steps.is_empty() {
            path.steps.truncate(if unit.kind == Kind::Flying { 0 } else { 1 });
            path.goal = path.steps.back().copied();
        }
        attack.planned = None;
        weapon.aim = Some(goal);
        let facing = if let Some((_, _, tf)) = &mut turret {
            let want = heading.0.inverse() * yaw(to);
            tf.rotation = tf.rotation.slerp(want, (dt * 7.0).min(1.0));
            heading.0 * tf.rotation
        } else {
            if unit.kind != Kind::Flying && path.steps.is_empty() {
                heading.0 = heading.0.slerp(yaw(to), (dt * 7.0).min(1.0));
            }
            heading.0
        };
        if weapon.cooldown > 0.0 || facing.angle_between(yaw(to)) > 0.15 {
            continue;
        }
        if let Err(empty) = spend_shot(&mut vitals, arms) {
            toast.show(match empty {
                Empty::Ammo => format!("{} is out of ammo", def.name),
                Empty::Energy => format!("{} has no energy to fire. Charge it near a relay post", def.name),
            });
            commands.entity(e).remove::<Attack>();
            continue;
        }
        weapon.cooldown = arms.every;
        let muzzle = Vec3::from(arms.muzzle);
        let from = turret.map_or(me.transform_point(muzzle), |(_, tf, _)| tf.transform_point(muzzle));
        let look = Transform { rotation: Quat::from_rotation_arc(Vec3::Y, (goal - from).normalize_or(Vec3::Y)), ..default() };
        let glow = || (MeshMaterial3d(models.weld.clone()), NotShadowCaster, MapEntity);
        commands.spawn((
            Tracer { from, to: goal, flown: 0.0, target: attack.target, damage: arms.damage },
            Mesh3d(models.beam.clone()),
            look.with_translation(from).with_scale(Vec3::ZERO),
            glow(),
        ));
        let flash = Transform::from_translation(from).with_scale(Vec3::ZERO);
        commands.spawn((Blast { age: 0.0, size: 0.05 + arms.damage * 0.002 }, Mesh3d(models.pulse.clone()), flash, glow()));
    }
}

/// What has to be tidied up when a building goes.
#[derive(SystemParam)]
pub struct Ruins<'w, 's> {
    map: Res<'w, GameMapRes>,
    occupancy: ResMut<'w, Occupancy>,
    props: ResMut<'w, Props>,
    holograms: Query<'w, 's, (Entity, &'static Hologram)>,
}

impl Ruins<'_, '_> {
    /// Remove a building and leave rubble in its place, which counts as scenery:
    /// it can be driven over and built on. The relay network notices by itself.
    fn raze(&mut self, commands: &mut Commands, models: &Models, e: Entity, b: &Building) {
        commands.entity(e).despawn();
        for (h, _) in self.holograms.iter().filter(|(_, h)| h.0 == e) {
            commands.entity(h).despawn();
        }
        for (i, h) in b.tiles.iter().enumerate() {
            self.occupancy.0.remove(h);
            if self.map.0.get(*h).is_none_or(|t| t.terrain.is_water()) {
                continue;
            }
            let at = Transform::from_translation(self.map.0.on_ground(*h)).with_rotation(Quat::from_rotation_y(i as f32 * 2.4));
            let rubble = commands
                .spawn((at, Visibility::default(), MapEntity))
                .with_children(|c| {
                    for part in &models.get("rubble").parts {
                        c.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone())));
                    }
                })
                .id();
            self.props.0.entry(*h).or_default().push(rubble);
        }
    }
}

/// Fly the tracers; whatever they were fired at takes the damage on arrival.
pub fn fly_tracers(
    mut commands: Commands,
    time: Res<Time>,
    tech: Res<TechTree>,
    models: Res<Models>,
    mut toast: ResMut<Toast>,
    mut ruins: Ruins,
    mut tracers: Query<(Entity, &mut Tracer, &mut Transform)>,
    mut units: Query<(&Unit, &GlobalTransform, &mut Vitals)>,
    mut hulls: Query<(&Building, &mut Hull)>,
) {
    // Where, how big, and how long from now.
    let mut blasts = vec![];
    for (e, mut t, mut tf) in &mut tracers {
        t.flown += time.delta_secs() * TRACER_SPEED;
        let whole = t.from.distance(t.to);
        if t.flown < whole {
            let length = (0.35 + t.damage * 0.012).min(whole);
            tf.translation = t.from.lerp(t.to, t.flown / whole);
            tf.scale = Vec3::new(0.012 + t.damage * 0.0004, length, 0.012 + t.damage * 0.0004);
            continue;
        }
        commands.entity(e).despawn();
        blasts.push((t.to, 0.08 + t.damage * 0.006, 0.0));
        if let Target::Building(hit) = t.target
            && let Ok((b, mut hull)) = hulls.get_mut(hit)
            && hull.health > 0.0
        {
            hull.health = (hull.health - t.damage).max(0.0);
            if hull.health == 0.0 {
                toast.show(format!("{} destroyed", tech.building(&b.def).map_or("Building", |d| &d.name)));
                for (i, h) in b.tiles.iter().enumerate() {
                    let at = h.to_plane().extend(b.ground + 0.25).xzy();
                    blasts.push((at, 1.0, i as f32 * 0.09));
                }
                ruins.raze(&mut commands, &models, hit, b);
            }
        }
        if let Target::Unit(hit) = t.target
            && let Ok((unit, at, mut v)) = units.get_mut(hit)
            && v.health > 0.0
        {
            v.health = (v.health - t.damage).max(0.0);
            if v.health == 0.0 {
                blasts.push((at.translation(), 0.9, 0.0));
                toast.show(format!("{} destroyed", tech.unit(&unit.def).map_or("Unit", |d| &d.name)));
                commands.entity(hit).despawn();
            }
        }
    }
    for (at, size, wait) in blasts {
        commands.spawn((
            Blast { age: -wait, size },
            Mesh3d(models.pulse.clone()),
            MeshMaterial3d(models.weld.clone()),
            Transform::from_translation(at).with_scale(Vec3::ZERO),
            NotShadowCaster,
            MapEntity,
        ));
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
pub fn mark_targets(mut gizmos: Gizmos, attackers: Query<(&Attack, &GlobalTransform), With<Selected>>, targets: Targets) {
    for (a, me) in &attackers {
        if let Some(p) = targets.point(a.target, me.translation().xz()) {
            let flat = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
            let at = p.with_y(p.y.max(WATER_Y) + 0.06);
            for r in [0.35, 0.6] {
                gizmos.circle(Isometry3d::new(at, flat), r, Color::srgb(1.0, 0.22, 0.15));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shots_use_ammo_and_energy_until_either_runs_out() {
        let tech = TechTree::embedded();
        let def = tech.unit("apc").unwrap();
        let arms = def.weapon.as_ref().unwrap();
        let mut v = Vitals::full(def);
        assert_eq!(spend_shot(&mut v, arms), Ok(()));
        assert_eq!(v.ammo, Some(def.ammo.unwrap() - 1));
        assert!((def.energy - v.energy - arms.energy).abs() < 1e-3);

        v.energy = arms.energy * 0.5;
        assert_eq!(spend_shot(&mut v, arms), Err(Empty::Energy));
        assert_eq!(v.ammo, Some(def.ammo.unwrap() - 1), "a shot not fired costs nothing");
        v.ammo = Some(0);
        assert_eq!(spend_shot(&mut v, arms), Err(Empty::Ammo));
    }

    #[test]
    fn yaw_points_the_front_at_the_target() {
        for to in [Vec2::X, Vec2::Y, Vec2::new(-0.6, 0.8)] {
            assert!((yaw(to) * Vec3::NEG_Z).xz().distance(to) < 1e-5);
        }
    }
}
