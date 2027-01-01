//! Storms as they look: what falls or blows, lightning, and the windmills and
//! Tesla coils that live off them. When there is one is up to the match.

use crate::MapEntity;
use crate::assets::Models;
use crate::camera::CameraRig;
use crate::combat::{Boom, Hue, explode};
use crate::fx::Fx;
use crate::game::Building;
use crate::lighting::Clock;
use crate::map::{Biome, WATER_Y};
use crate::play::Game;
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::TAU;

/// The blades of a windmill, and how fast they turn now.
#[derive(Component, Default)]
pub struct Sail(f32);

/// Radians per second in fair weather and in a storm.
const BREEZE: f32 = 1.1;
const GALE: f32 = 7.5;

pub fn turn_sails(time: Res<Time>, clock: Res<Clock>, buildings: Query<&Building>, mut sails: Query<(&mut Sail, &ChildOf, &mut Transform)>) {
    let dt = time.delta_secs();
    for (mut sail, of, mut tf) in &mut sails {
        let runs = buildings.get(of.parent()).is_ok_and(|b| b.v.online && !b.v.off);
        let goal = if runs { BREEZE + (GALE - BREEZE) * clock.clouds } else { 0.0 };
        sail.0 += (goal - sail.0) * (dt * 0.7).min(1.0);
        tf.rotate_local_z(sail.0 * dt);
    }
}

/// Where on a Tesla coil the ring is that throws sparks, and its tip.
const RING: (f32, f32) = (0.3, 1.83);
const TIP: f32 = 2.32;

/// A flash of lightning, or a spark.
#[derive(Component)]
pub struct Bolt {
    age: f32,
    life: f32,
}

#[derive(Resource)]
pub struct Sparks {
    lightning: Handle<StandardMaterial>,
    spark: Handle<StandardMaterial>,
    /// Seconds to the next stroke of lightning.
    next: f32,
    /// How many have hit a coil; for the playtest.
    pub hits: u32,
}

pub fn make_sparks(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    let mut glow = |c: LinearRgba| materials.add(StandardMaterial { base_color: c.into(), unlit: true, alpha_mode: AlphaMode::Blend, ..default() });
    commands.insert_resource(Sparks {
        lightning: glow(LinearRgba::new(14.0, 17.0, 26.0, 1.0)),
        spark: glow(LinearRgba::new(5.0, 6.5, 16.0, 0.95)),
        next: 2.0,
        hits: 0,
    });
}

fn any(size: f32) -> Vec3 {
    let r = || rand::random_range(-size..=size);
    Vec3::new(r(), r(), r())
}

/// A jagged line from one place to another, by halving it again and again.
fn jagged(from: Vec3, to: Vec3, halvings: u32, wild: f32) -> Vec<Vec3> {
    let mut line = vec![from, to];
    let mut stray = from.distance(to) * wild;
    for _ in 0..halvings {
        let mut next = vec![line[0]];
        for w in line.windows(2) {
            next.extend([(w[0] + w[1]) / 2.0 + any(stray), w[1]]);
        }
        line = next;
        stray *= 0.52;
    }
    line
}

fn bolt(commands: &mut Commands, models: &Models, material: &Handle<StandardMaterial>, lines: &[(Vec<Vec3>, f32)], life: f32) {
    commands.spawn((Bolt { age: 0.0, life }, Transform::default(), Visibility::default(), MapEntity)).with_children(|c| {
        for (line, thick) in lines {
            for w in line.windows(2) {
                let way = w[1] - w[0];
                c.spawn((
                    Mesh3d(models.beam.clone()),
                    MeshMaterial3d(material.clone()),
                    Transform::from_translation((w[0] + w[1]) / 2.0)
                        .with_rotation(Quat::from_rotation_arc(Vec3::Y, way.normalize_or(Vec3::Y)))
                        .with_scale(Vec3::new(*thick, way.length() * 1.04, *thick)),
                    NotShadowCaster,
                    NotShadowReceiver,
                ));
            }
        }
    });
}

/// Lightning out of the clouds, with a branch or two. It comes from behind what
/// it hits, so that it never passes close by the camera.
fn lightning(commands: &mut Commands, models: &Models, sparks: &Sparks, rig: &CameraRig, to: Vec3) {
    let thick = rig.distance / 20.0;
    let away = Quat::from_rotation_y(rig.yaw) * Vec3::new(rand::random_range(-7.0..7.0), 0.0, -rand::random_range(6.0..14.0));
    let from = to + away + Vec3::Y * 22.0;
    let main = jagged(from, to, 6, 0.085);
    let mut lines = vec![];
    for _ in 0..3 {
        let at = main[rand::random_range(20..54)];
        let end = at + Vec3::new(rand::random_range(-4.0..4.0), rand::random_range(-4.0..-1.0), rand::random_range(-3.0..3.0));
        lines.push((jagged(at, end, 4, 0.12), 0.009 * thick));
    }
    lines.push((main, 0.022 * thick));
    bolt(commands, models, &sparks.lightning, &lines, 0.34);
}

/// A spark from the ring of a coil into the air, or down to its foot.
fn spark(commands: &mut Commands, models: &Models, sparks: &Sparks, coil: &Transform) {
    let way = Vec2::from_angle(rand::random_range(0.0..TAU));
    let at = |r: f32, y: f32| coil.transform_point(Vec3::new(way.x * r, y, way.y * r));
    let to = if rand::random::<f32>() < 0.3 { at(0.42, 0.5) } else { at(rand::random_range(0.55..0.95), rand::random_range(1.3..2.4)) + any(0.12) };
    bolt(commands, models, &sparks.spark, &[(jagged(at(RING.0, RING.1), to, 3, 0.12), 0.008)], 0.13);
}

#[allow(clippy::too_many_arguments)]
pub fn strike(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    rig: Res<CameraRig>,
    (models, mut fx): (Res<Models>, ResMut<Fx>),
    mut clock: ResMut<Clock>,
    mut sparks: ResMut<Sparks>,
    buildings: Query<(&Building, &Transform)>,
) {
    let dt = time.delta_secs();
    let storm = game.view.weather.storm;
    let coils = || buildings.iter().filter(|(b, _)| b.v.def == "tesla" && b.v.online && !b.v.off && b.v.seen);
    for (_, tf) in coils() {
        if rand::random::<f32>() < dt * if storm { 6.0 } else { 0.4 } {
            spark(&mut commands, &models, &sparks, tf);
        }
    }
    if !storm || dt == 0.0 {
        return;
    }
    sparks.next -= dt;
    if sparks.next > 0.0 {
        return;
    }
    sparks.next = rand::random_range(1.3..5.5);
    clock.flash = 1.0;
    let near: Vec<&Transform> = coils().map(|c| c.1).filter(|t| t.translation.distance(rig.focus) < rig.distance * 1.2 + 6.0).collect();
    if !near.is_empty() && rand::random::<f32>() < 0.4 {
        let coil = near[rand::random_range(0..near.len())];
        lightning(&mut commands, &models, &sparks, &rig, coil.transform_point(Vec3::Y * TIP));
        fx.noise("thunder", coil.translation, 0.05);
        // It runs round the ring, over and under.
        let round = |wide: f32| -> Vec<Vec3> {
            let points = (0..=22).map(|i| (Vec2::from_angle(i as f32 / 22.0 * TAU) * wide).extend(RING.1).xzy() + any(0.05));
            points.map(|p| coil.transform_point(p)).collect()
        };
        bolt(&mut commands, &models, &sparks.lightning, &[(round(0.36), 0.013), (round(0.33), 0.009), (round(0.27), 0.009)], 0.3);
        for _ in 0..12 {
            spark(&mut commands, &models, &sparks, coil);
        }
        sparks.hits += 1;
        return;
    }
    // Somewhere in the country, and only for show.
    let at = rig.focus.xz() + Vec2::from_angle(rand::random_range(0.0..TAU)) * rig.distance * rand::random_range(0.25..0.9);
    // It takes its time, as it does.
    let far = at.distance(rig.focus.xz()) * 0.05;
    fx.noise_like("thunder", at.extend(0.0).xzy(), far, rand::random_range(0.5..1.0), 1.0);
    let size = game.map.world_size();
    if at.cmpgt(Vec2::ZERO).all() && at.cmplt(size).all() && !game.occupied.contains_key(&crate::hex::Hex::from_plane(at)) {
        let to = at.extend(game.map.height_at(at).max(WATER_Y)).xzy();
        lightning(&mut commands, &models, &sparks, &rig, to);
        explode(&mut fx, &game.map, to, 0.35, Boom::Of(Hue::Blue), 0.0);
    }
}

/// Slow swerving to and fro, about -1..1.
pub fn roam(t: f32) -> f32 {
    (t * 1.7).sin() * 0.6 + (t * 3.1 + 1.0).sin() * 0.4
}

/// It flickers and is gone.
pub fn fade_bolts(mut commands: Commands, time: Res<Time>, mut clock: ResMut<Clock>, mut bolts: Query<(Entity, &mut Bolt, &mut Visibility)>) {
    clock.flash = (clock.flash - time.delta_secs() * 2.6).max(0.0);
    for (e, mut b, mut vis) in &mut bolts {
        b.age += time.delta_secs();
        if b.age >= b.life {
            commands.entity(e).despawn();
            continue;
        }
        let k = b.age / b.life;
        vis.set_if_neq(if (0.4..0.55).contains(&k) { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// What the wind carries: rain, snow, or dust where there is no water in the air.
struct Fall {
    drops: usize,
    /// Metres per second, as it crosses the picture.
    way: Vec2,
    length: f32,
    width: f32,
    color: Vec4,
}

impl Fall {
    fn of(biome: Biome) -> Fall {
        let rain = Fall { drops: 5000, way: Vec2::new(-2.6, -17.0), length: 0.5, width: 0.011, color: Vec4::new(0.62, 0.69, 0.78, 0.3) };
        match biome {
            Biome::Alpine | Biome::City => rain,
            Biome::Desert => Fall { drops: 3200, color: Vec4::new(0.70, 0.68, 0.64, 0.32), ..rain },
            Biome::Tundra => Fall { drops: 5000, way: Vec2::new(-3.4, -3.8), length: 0.05, width: 0.04, color: Vec4::new(0.9, 0.93, 0.97, 0.75) },
            Biome::Moon => Fall { drops: 3000, way: Vec2::new(-15.0, -0.8), length: 1.1, width: 0.012, color: Vec4::new(0.72, 0.71, 0.68, 0.28) },
        }
    }

    /// Half the width and depth, and the height, of what is filled with it.
    const ROOM: Vec3 = Vec3::new(17.0, 7.5, 13.0);
    /// How far it is moved away from the camera.
    const BEYOND: f32 = 5.0;

    /// Seconds after which it looks the same again.
    fn period(&self) -> f32 {
        (2.0 * Self::ROOM.x / self.way.x.abs()).min(Self::ROOM.y / self.way.y.abs())
    }

    /// Every drop is there twice, a period apart, so that the start and the end
    /// of one look the same.
    fn mesh(&self) -> Mesh {
        let ahead = self.way.normalize();
        let (long, wide) = (ahead.extend(0.0) * self.length / 2.0, Vec3::new(-ahead.y, ahead.x, 0.0) * self.width / 2.0);
        let (mut at, mut index) = (vec![], vec![]);
        for _ in 0..self.drops {
            let r = Self::ROOM;
            let p = Vec3::new(rand::random_range(-r.x..r.x), rand::random_range(0.0..r.y), rand::random_range(-r.z..r.z) - Self::BEYOND);
            for p in [p, p - self.way.extend(0.0) * self.period()] {
                let n = at.len() as u32;
                at.extend([p - long - wide, p - long + wide, p + long + wide, p + long - wide].map(|v| v.to_array()));
                index.extend([0, 1, 2, 0, 2, 3].map(|i| n + i));
            }
        }
        let up = vec![[0.0, 1.0, 0.0]; at.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
            .with_inserted_indices(Indices::U32(index))
    }
}

/// All of it, which moves with the camera.
#[derive(Component)]
pub struct Curtain {
    fall: Fall,
    age: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn let_it_rain(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    clock: Res<Clock>,
    rig: Res<CameraRig>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut there: Query<(Entity, &mut Curtain, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
) {
    // It starts once the sky is half covered.
    let much = ((clock.clouds - 0.5) * 2.0).clamp(0.0, 1.0);
    let Ok((e, mut c, mut tf, material)) = there.single_mut() else {
        if much > 0.0 {
            let fall = Fall::of(game.map.biome);
            commands.spawn((
                Mesh3d(meshes.add(fall.mesh())),
                MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::NONE, unlit: true, alpha_mode: AlphaMode::Blend, cull_mode: None, ..default() })),
                Transform::from_scale(Vec3::ZERO),
                Curtain { fall, age: 0.0 },
                NoFrustumCulling,
                NotShadowCaster,
                NotShadowReceiver,
                MapEntity,
            ));
        }
        return;
    };
    if much == 0.0 {
        commands.entity(e).despawn();
        return;
    }
    c.age = (c.age + time.delta_secs()) % c.fall.period();
    // As dense in the picture from far away as from near.
    let scale = rig.distance / 20.0;
    let turn = Quat::from_rotation_y(rig.yaw);
    *tf = Transform { translation: rig.focus + turn * (c.fall.way * c.age * scale).extend(0.0), rotation: turn, scale: Vec3::splat(scale) };
    if let Some(mut m) = materials.get_mut(&material.0) {
        // Lit by what light there is.
        let k = 0.25 + 0.75 * (1.0 - clock.darkness()) + clock.flash;
        let v = c.fall.color;
        m.base_color = LinearRgba::new(v.x * k, v.y * k, v.z * k, v.w * much).into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_falls_starts_again_unseen() {
        for biome in Biome::ALL {
            let f = Fall::of(biome);
            assert!(f.period() > 0.3, "{biome:?}");
            // Nothing drifts out of the room it fills meanwhile.
            let gone = f.way * f.period();
            assert!(gone.x.abs() <= 2.0 * Fall::ROOM.x + 0.01 && gone.y.abs() <= Fall::ROOM.y + 0.01, "{biome:?}: {gone}");
        }
    }

    #[test]
    fn lightning_gets_where_it_should() {
        let (a, b) = (Vec3::new(0.0, 20.0, 0.0), Vec3::new(3.0, 0.0, 1.0));
        let line = jagged(a, b, 5, 0.08);
        assert!(line.len() == 33 && line[0] == a && line[32] == b);
        assert!(line.iter().all(|p| p.distance(a) + p.distance(b) < a.distance(b) * 1.5));
    }
}
