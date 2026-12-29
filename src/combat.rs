//! What shots look like: tracers, flashes and blasts, and marks on what the
//! selected units are attacking.

use crate::MapEntity;
use crate::assets::Models;
use crate::camera::MainCamera;
use crate::game::{Building, Selected, Unit};
use crate::map::WATER_Y;
use crate::play::{Entities, Game};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use hexfront_sim::tech::Round;
use hexfront_sim::view::Target;

/// On every unit that can fight.
#[derive(Component)]
pub struct Weapon;

#[derive(Component)]
pub struct Tracer {
    from: Vec3,
    to: Vec3,
    /// Seconds until it leaves; not seen before.
    wait: f32,
    flown: f32,
    damage: f32,
    speed: f32,
    round: Round,
}

/// Fire at the muzzle, for a few frames.
#[derive(Component)]
pub struct Flash {
    age: f32,
    size: f32,
}

/// A flash of light that swells and is gone.
#[derive(Component)]
pub struct Blast {
    age: f32,
    size: f32,
}

/// A cloud of something, which grows, drifts and thins out. Always faces the camera.
#[derive(Component)]
pub struct Puff {
    look: Look,
    age: f32,
    life: f32,
    from: f32,
    to: f32,
    drift: Vec3,
    turn: f32,
    step: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Fire,
    Smoke,
    Soot,
    Dust,
}

impl Look {
    const ALL: [Look; 4] = [Look::Fire, Look::Smoke, Look::Soot, Look::Dust];
}

/// What clouds are made of: one material for each look and how thin it has become,
/// so that any number of them draw together.
#[derive(Resource)]
pub struct Clouds {
    sheet: Handle<Mesh>,
    looks: Vec<Vec<Handle<StandardMaterial>>>,
}

const THIN: usize = 10;
const BLAST_TIME: f32 = 0.16;
const FLASH_TIME: f32 = 0.07;
/// A rocket leaves smoke this often on its way.
const TRAIL: f32 = 0.2;

pub fn make_clouds(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut images: ResMut<Assets<Image>>, mut materials: ResMut<Assets<StandardMaterial>>) {
    let blob = images.add(blob());
    let looks = Look::ALL.map(|look| {
        let shade = (0..THIN).map(|i| {
            let k = 1.0 - i as f32 / THIN as f32;
            let base = StandardMaterial {
                base_color_texture: Some(blob.clone()),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                cull_mode: None,
                ..default()
            };
            materials.add(match look {
                // White-hot, then orange, then a dull red.
                Look::Fire => StandardMaterial {
                    base_color: LinearRgba::new(6.0 * k * k + 0.5, 3.4 * k * k * k + 0.1, 1.1 * k.powi(5), k.sqrt()).into(),
                    unlit: true,
                    ..base
                },
                Look::Smoke => StandardMaterial { base_color: Color::srgba(0.62, 0.61, 0.59, 0.5 * k), ..base },
                Look::Soot => StandardMaterial { base_color: Color::srgba(0.13, 0.12, 0.115, 0.75 * k), ..base },
                Look::Dust => StandardMaterial { base_color: Color::srgba(0.45, 0.39, 0.32, 0.6 * k), ..base },
            })
        });
        shade.collect()
    });
    commands.insert_resource(Clouds { sheet: meshes.add(Rectangle::new(1.0, 1.0)), looks: looks.into() });
}

/// A round cloud with ragged edges: many soft balls together.
fn blob() -> Image {
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    const SIZE: u32 = 64;
    // Middle, radius and how light each one is.
    let balls: Vec<(Vec2, f32, f32)> = (0..15)
        .map(|i| {
            let (a, r) = (i as f32 * 2.4, 0.13 * (i as f32).sqrt());
            (Vec2::from_angle(a) * r, 0.44 - 0.016 * i as f32, 0.78 + 0.22 * ((i * 7 % 15) as f32 / 14.0))
        })
        .collect();
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let p = (Vec2::new(x as f32, y as f32) + 0.5) / SIZE as f32 * 2.0 - 1.0;
            let (mut clear, mut light, mut sum) = (1.0, 0.0, 1e-4);
            for (at, r, l) in &balls {
                let k = (1.0 - p.distance(*at) / r).clamp(0.0, 1.0);
                let k = k * k * (3.0 - 2.0 * k);
                clear *= 1.0 - 0.8 * k;
                light += l * k;
                sum += k;
            }
            let light: f32 = light / sum;
            data.extend([light, light, light, 1.0 - clear].map(|v: f32| (v * 255.0) as u8));
        }
    }
    let size = Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 };
    Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::RENDER_WORLD)
}

/// Let a cloud go: how wide it is at first and at last, and how long it lasts.
pub fn puff(commands: &mut Commands, clouds: &Clouds, look: Look, at: Vec3, (from, to): (f32, f32), life: f32, drift: Vec3, wait: f32) {
    let vary = rand::random_range(0.8..1.25);
    commands.spawn((
        Puff { look, age: -wait, life: life * vary, from, to: to * vary, drift, turn: rand::random_range(0.0..std::f32::consts::TAU), step: 0 },
        Mesh3d(clouds.sheet.clone()),
        MeshMaterial3d(clouds.looks[look as usize][0].clone()),
        Transform::from_translation(at).with_scale(Vec3::ZERO),
        NotShadowCaster,
        NotShadowReceiver,
        MapEntity,
    ));
}

pub fn drift_puffs(
    mut commands: Commands,
    time: Res<Time>,
    clouds: Res<Clouds>,
    camera: Query<&Transform, (With<MainCamera>, Without<Puff>)>,
    mut puffs: Query<(Entity, &mut Puff, &mut Transform, &mut MeshMaterial3d<StandardMaterial>)>,
) {
    let Ok(camera) = camera.single() else { return };
    let dt = time.delta_secs();
    for (e, mut p, mut tf, mut material) in &mut puffs {
        p.age += dt;
        if p.age < 0.0 {
            continue;
        }
        let k = p.age / p.life;
        if k >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        // It bursts out, and then hangs in the air.
        let out = 1.0 - (1.0 - k).powi(3);
        tf.translation += p.drift * dt * (1.0 - k);
        tf.scale = Vec3::splat(p.from + (p.to - p.from) * out);
        tf.rotation = camera.rotation * Quat::from_rotation_z(p.turn + k * 0.4);
        let step = (k * THIN as f32) as usize;
        if step != p.step {
            p.step = step;
            material.0 = clouds.looks[p.look as usize][step].clone();
        }
    }
}

fn any(size: f32) -> Vec3 {
    let r = || rand::random_range(-size..size);
    Vec3::new(r(), r(), r())
}

/// Something blows up: a flash, fire, and smoke that stays a little.
pub fn explode(commands: &mut Commands, models: &Models, clouds: &Clouds, at: Vec3, size: f32, wait: f32) {
    blast(commands, models, at, size * 0.55, wait);
    for _ in 0..3 {
        puff(commands, clouds, Look::Fire, at + any(size * 0.2), (size * 0.4, size * 1.1), 0.34, any(size * 0.8) + Vec3::Y * size, wait);
    }
    for i in 0..3 {
        let look = if i == 0 { Look::Dust } else { Look::Soot };
        let rise = Vec3::Y * size * if i == 0 { 0.2 } else { 0.9 };
        puff(commands, clouds, look, at + any(size * 0.25), (size * 0.5, size * 1.7), 1.3, any(size * 0.35) + rise, wait + 0.05);
    }
}

/// A shot as the rules tell of it; the damage is theirs, this is only the picture.
pub struct Fired {
    pub from: Vec3,
    pub to: Vec3,
    pub damage: f32,
    pub speed: f32,
    pub round: Round,
    /// Seconds until it leaves the hand.
    pub wait: f32,
}

pub fn shoot(commands: &mut Commands, models: &Models, clouds: &Clouds, f: Fired) {
    let Fired { from, to, damage, speed, round, wait } = f;
    let ahead = (to - from).normalize_or(Vec3::Y);
    let look = Transform { rotation: Quat::from_rotation_arc(Vec3::Y, ahead), ..default() };
    let material = if matches!(round, Round::Rocket | Round::Grenade) { &models.casing } else { &models.tracer };
    let mut shot = commands.spawn((
        Tracer { from, to, wait, flown: 0.0, damage, speed, round },
        Mesh3d(models.beam.clone()),
        look.with_translation(from).with_scale(Vec3::ZERO),
        MeshMaterial3d(material.clone()),
        NotShadowCaster,
        MapEntity,
    ));
    match round {
        // Thrown: nothing to see or hear yet.
        Round::Grenade => return,
        Round::Rocket => {
            // Its flame, which is stretched along with it.
            shot.with_child((
                Mesh3d(models.flash.clone()),
                MeshMaterial3d(models.fire.clone()),
                Transform::from_xyz(0.0, -0.5, 0.0).with_rotation(Quat::from_rotation_x(std::f32::consts::PI)).with_scale(Vec3::new(9.0, 1.6, 9.0)),
                NotShadowCaster,
            ));
            // The blast out of the back of the tube.
            for _ in 0..3 {
                puff(commands, clouds, Look::Smoke, from - ahead * 0.35 + any(0.05), (0.12, 0.55), 0.9, -ahead * rand::random_range(0.8..2.0) + any(0.15), 0.0);
            }
        }
        Round::Shell => {
            for _ in 0..2 {
                puff(commands, clouds, Look::Smoke, from + ahead * 0.15, (0.15, 0.6), 0.7, ahead * rand::random_range(0.6..1.4) + any(0.2), 0.0);
            }
        }
        Round::Bullet | Round::Flak => {}
    }
    // No two flashes look the same.
    let kind = match round {
        Round::Shell => 1.5,
        Round::Flak => 1.2,
        _ => 1.0,
    };
    let size = (0.42 + damage.min(60.0) * 0.014) * kind * rand::random_range(0.8..1.2);
    let turned = look.rotation * Quat::from_rotation_y(rand::random_range(0.0..std::f32::consts::TAU));
    commands.spawn((
        Flash { age: 0.0, size },
        Mesh3d(models.flash.clone()),
        MeshMaterial3d(models.fire.clone()),
        Transform { translation: from, rotation: turned, scale: Vec3::splat(size) },
        PointLight { color: Color::srgb(1.0, 0.72, 0.35), intensity: 1.5e6 * size, range: 5.0, shadow_maps_enabled: false, ..default() },
        NotShadowCaster,
        MapEntity,
    ));
}

/// Let something go up in `wait` seconds.
pub fn blast(commands: &mut Commands, models: &Models, at: Vec3, size: f32, wait: f32) {
    commands.spawn((
        Blast { age: -wait, size },
        Mesh3d(models.pulse.clone()),
        MeshMaterial3d(models.weld.clone()),
        Transform::from_translation(at).with_scale(Vec3::ZERO),
        NotShadowCaster,
        MapEntity,
    ));
}

/// How high something thrown goes above the straight line, `k` of the way.
fn arc(round: Round, whole: f32, k: f32) -> f32 {
    if round == Round::Grenade { whole * 0.95 * k * (1.0 - k) } else { 0.0 }
}

pub fn fly_tracers(
    mut commands: Commands,
    time: Res<Time>,
    (models, clouds): (Res<Models>, Res<Clouds>),
    mut tracers: Query<(Entity, &mut Tracer, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (e, mut t, mut tf) in &mut tracers {
        if t.wait > 0.0 {
            t.wait -= dt;
            continue;
        }
        let was = t.flown;
        t.flown += dt * t.speed;
        let whole = t.from.distance(t.to).max(1e-3);
        let place = |flown: f32| {
            let k = (flown / whole).clamp(0.0, 1.0);
            t.from.lerp(t.to, k) + Vec3::Y * arc(t.round, whole, k)
        };
        if matches!(t.round, Round::Rocket | Round::Grenade) {
            let (every, size) = if t.round == Round::Rocket { (TRAIL, (0.07, 0.34)) } else { (0.32, (0.03, 0.12)) };
            for i in (was / every) as i32 + 1..=(t.flown.min(whole) / every) as i32 {
                puff(&mut commands, &clouds, Look::Smoke, place(i as f32 * every), size, 0.8, any(0.08) + Vec3::Y * 0.1, 0.0);
            }
        }
        if t.flown < whole {
            let here = place(t.flown);
            tf.translation = here;
            match t.round {
                Round::Rocket => tf.scale = Vec3::new(0.022, 0.26, 0.022),
                Round::Grenade => {
                    // It tumbles end over end.
                    let side = (t.to - t.from).cross(Vec3::Y).normalize_or(Vec3::X);
                    tf.rotation = Quat::from_axis_angle(side, -t.flown * 4.5);
                    tf.scale = Vec3::new(0.022, 0.13, 0.022);
                }
                round => {
                    // A hair-thin streak; a shell is a glowing dot with a short tail.
                    let (thick, long): (f32, f32) = match round {
                        Round::Shell => (0.02, 0.5),
                        Round::Flak => (0.011, 0.6),
                        _ => (0.0075 + t.damage * 0.0001, 1.1),
                    };
                    // It leaves the barrel, rather than reaching back behind it.
                    let long = long.min(t.flown * 2.0).min((whole - t.flown) * 2.0).max(0.05);
                    tf.scale = Vec3::new(thick, long, thick);
                }
            }
            continue;
        }
        commands.entity(e).despawn();
        match t.round {
            Round::Bullet => blast(&mut commands, &models, t.to, 0.02 + t.damage * 0.0065, 0.0),
            // It need not hit: it bursts close by.
            Round::Flak => {
                let at = t.to + any(0.3);
                blast(&mut commands, &models, at, 0.14, 0.0);
                puff(&mut commands, &clouds, Look::Fire, at, (0.12, 0.34), 0.14, Vec3::ZERO, 0.0);
                puff(&mut commands, &clouds, Look::Soot, at, (0.16, 0.62), 1.1, any(0.12), 0.03);
            }
            Round::Shell | Round::Rocket | Round::Grenade => explode(&mut commands, &models, &clouds, t.to, 0.3 + t.damage.min(90.0) * 0.005, 0.0),
        }
    }
}

pub fn fade_flashes(mut commands: Commands, time: Res<Time>, mut flashes: Query<(Entity, &mut Flash, &mut Transform)>) {
    for (e, mut f, mut tf) in &mut flashes {
        // At full size in the first frame, however long that takes.
        let k = f.age / FLASH_TIME;
        f.age += time.delta_secs();
        if k >= 1.0 {
            commands.entity(e).despawn();
        } else {
            tf.scale = Vec3::splat(f.size * (1.0 - k * k * 0.7));
        }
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
