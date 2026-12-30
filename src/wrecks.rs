//! What is left of vehicles, aircraft and buildings, for as long as there is steel
//! in it. It gets smaller the more of that somebody takes out.

use crate::MapEntity;
use crate::assets::{Models, Surfaces};
use crate::map::WATER_Y;
use crate::play::Game;
use crate::units::with_attachments;
use bevy::prelude::*;
use hardline_sim::Id;
use hardline_sim::units::Kind;
use hardline_sim::view::WreckView;

/// Seconds until an aircraft that was shot down lies there.
const FALL: f32 = 1.7;
/// Seconds in which what nobody left anything of sinks into the ground.
const SINK: f32 = 1.4;

#[derive(Component)]
pub struct Wreck {
    id: Id,
    /// How large it is with all its steel.
    size: f32,
    ground: f32,
    /// Seconds until it can be seen.
    wait: f32,
    /// Seconds since it was no longer there.
    gone: f32,
}

/// How large it still is, across and upwards.
fn left(steel: f32, whole: f32) -> Vec3 {
    let k = (steel / whole.max(0.1)).clamp(0.0, 1.0).sqrt();
    Vec3::new(0.72 + 0.28 * k, 0.3 + 0.7 * k, 0.72 + 0.28 * k)
}

pub fn show_wrecks(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    (models, surfaces): (Res<Models>, Res<Surfaces>),
    mut wrecks: Query<(Entity, &mut Wreck, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    let mut there: Vec<Id> = vec![];
    for (e, mut w, mut tf, mut seen) in &mut wrecks {
        w.wait -= dt;
        seen.set_if_neq(if w.wait > 0.0 { Visibility::Hidden } else { Visibility::Inherited });
        match game.view.wrecks.iter().find(|v| v.id == w.id) {
            Some(v) => {
                there.push(w.id);
                w.gone = 0.0;
                let size = left(v.steel, v.whole) * w.size;
                if tf.scale != size {
                    tf.scale = size;
                }
                if tf.translation.y != w.ground {
                    tf.translation.y = w.ground;
                }
            }
            None => {
                w.gone += dt;
                tf.translation.y = w.ground - 0.5 * w.gone / SINK;
                if w.gone > SINK {
                    commands.entity(e).despawn();
                }
            }
        }
    }
    for v in game.view.wrecks.iter().filter(|v| !there.contains(&v.id)) {
        if !wrecks.iter().any(|w| w.1.id == v.id) {
            spawn(&mut commands, &game, &models, &surfaces, v);
        }
    }
}

fn spawn(commands: &mut Commands, game: &Game, models: &Models, surfaces: &Surfaces, v: &WreckView) {
    let at = Vec2::from(v.at);
    let rust = surfaces.get("rust");
    let mut put = |at: Vec2, sunk: f32, turn: Quat, size: f32, wait: f32, parts: Vec<(Handle<Mesh>, Handle<StandardMaterial>, Transform)>| {
        let ground = game.map.height_at(at).max(WATER_Y - 0.1) - sunk;
        let tf = Transform::from_xyz(at.x, ground, at.y).with_rotation(turn).with_scale(left(v.steel, v.whole) * size);
        let seen = if wait > 0.0 { Visibility::Hidden } else { Visibility::Inherited };
        commands.spawn((Wreck { id: v.id, size, ground, wait, gone: 0.0 }, tf, seen, MapEntity)).with_children(|c| {
            for (mesh, material, tf) in parts {
                c.spawn((Mesh3d(mesh), MeshMaterial3d(material), tf));
            }
        });
    };
    // The same every time, but no two alike.
    let odd = |n: u32| ((v.id.wrapping_mul(2654435761).rotate_left(n * 7)) % 1000) as f32 / 500.0 - 1.0;
    if v.building {
        let radius = game.tech.building(&v.def).map_or(0, |d| d.footprint.radius());
        for (i, h) in v.hex.spiral(radius).into_iter().enumerate() {
            let parts = models.get("scrap").parts.iter().map(|p| (p.mesh.clone(), p.material.clone(), Transform::IDENTITY)).collect();
            let size = if radius > 0 { 1.15 } else { 0.8 } + 0.15 * odd(i as u32 % 4);
            put(h.to_plane() + Vec2::new(odd(1 + i as u32 % 3), odd(2)) * 0.15, 0.03, Quat::from_rotation_y(i as f32 * 2.1 + odd(3) * 3.0), size, 0.35, parts);
        }
        return;
    }
    let Some(def) = game.tech.unit(&v.def) else { return };
    let Some(faction) = game.view.players.get(v.owner as usize).map(|p| p.faction).filter(|f| models.has(*f, &def.model)) else { return };
    let flew = def.kind == Kind::Flying;
    let (nose, side) = if flew { (-0.32 + 0.1 * odd(0), 0.4 * odd(1)) } else { (0.05 * odd(0), 0.13 * odd(1)) };
    let turn = Quat::from_rotation_y(v.heading + 0.25 * odd(2)) * Quat::from_rotation_x(nose) * Quat::from_rotation_z(side);
    let parts = with_attachments(models, faction, &def.model).into_iter().enumerate().map(|(i, (part, tf))| {
        let material = if i % 3 == 1 { rust.clone() } else { models.charred.clone() };
        // Turrets have come off their rings.
        let off = if tf.translation == Vec3::ZERO { tf } else { Transform::from_translation(tf.translation * Vec3::new(1.0, 0.82, 1.0)).with_rotation(Quat::from_euler(EulerRot::YXZ, 0.9 * odd(3), 0.16, 0.22 * odd(1))) };
        (part.mesh.clone(), material, off)
    });
    put(at, if flew { 0.02 } else { 0.07 }, turn, def.kind.scale(), if flew { FALL } else { 0.12 }, parts.collect());
}
