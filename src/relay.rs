//! Relay links as they look: laser beams from post to post, in the colour of whoever
//! owns them. How they connect
//! is worked out in the rules (hardline_sim::relay).

use hardline_sim::texts::text;
use crate::MapEntity;
use crate::assets::Models;
use crate::camera::MainCamera;
use crate::game::Building;
use crate::play::Game;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::HashSet;

#[derive(Component)]
pub struct Beam;

/// A spot of light running along a beam towards the hub.
#[derive(Component)]
pub struct Pulse {
    from: Vec3,
    to: Vec3,
    phase: f32,
}

/// Draw the beams anew whenever a link has changed.
pub fn update_beams(
    mut commands: Commands,
    models: Res<Models>,
    game: Res<Game>,
    beams: Query<Entity, Or<(With<Beam>, With<Pulse>)>>,
    mut last: Local<Vec<([f32; 3], [f32; 3], usize)>>,
) {
    let links: Vec<_> = game.view.buildings.iter().filter_map(|b| Some((b.lens, b.link?, game.colour(b.owner)))).collect();
    // On a new map the old ones have gone with the old world.
    if links == *last && beams.is_empty() == links.is_empty() {
        return;
    }
    for e in &beams {
        commands.entity(e).despawn();
    }
    for (from, to, colour) in &links {
        spawn_beam(&mut commands, &models, (*from).into(), (*to).into(), *colour);
    }
    *last = links;
}

fn spawn_beam(commands: &mut Commands, models: &Models, from: Vec3, to: Vec3, colour: usize) {
    let length = from.distance(to);
    let along = Transform::from_translation((from + to) / 2.0)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)));
    for (radius, material) in [(0.016, &models.beam_core[colour]), (0.055, &models.beam_glow[colour])] {
        commands.spawn((
            Beam,
            Mesh3d(models.beam.clone()),
            MeshMaterial3d(material.clone()),
            along.with_scale(Vec3::new(radius, length, radius)),
            NotShadowCaster,
            MapEntity,
        ));
    }
    let pulses = (length / 3.0).ceil() as u32;
    for i in 0..pulses {
        commands.spawn((
            Pulse { from, to, phase: i as f32 / pulses as f32 },
            Mesh3d(models.pulse.clone()),
            MeshMaterial3d(models.beam_core[colour].clone()),
            along.with_scale(Vec3::new(0.034, 0.11, 0.034)),
            NotShadowCaster,
            MapEntity,
        ));
    }
}

pub fn animate_beams(time: Res<Time>, mut pulses: Query<(&Pulse, &mut Transform)>) {
    for (p, mut tf) in &mut pulses {
        let speed = 1.6 / p.from.distance(p.to).max(0.1);
        tf.translation = p.from.lerp(p.to, (time.elapsed_secs_wrapped() * speed + p.phase).fract());
    }
}

/// Floating note over a building that is cut off or shut down.
#[derive(Component)]
pub struct OfflineLabel(Entity, &'static str);

pub fn label_offline(
    mut commands: Commands,
    buildings: Query<(Entity, &Building)>,
    mut labels: Query<(Entity, &OfflineLabel, &mut Node)>,
    game: Res<Game>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    let Ok((cam, cam_tf)) = camera.single() else { return };
    let note = |b: &Building| match () {
        _ if b.v.owner != game.you && !game.watching() || b.v.site.is_some() => None,
        _ if b.v.stunned => Some(text("hud.stopped_by_an_emp_2")),
        _ if !b.v.online => Some(text("hud.no_relay_link")),
        _ => b.v.off.then_some(text("hud.shut_down_2")),
    };
    let mut labelled = HashSet::new();
    for (e, label, mut node) in &mut labels {
        let Some((_, b)) = buildings.get(label.0).ok().filter(|(_, b)| note(b) == Some(label.1)) else {
            commands.entity(e).despawn();
            continue;
        };
        labelled.insert(label.0);
        let at = cam.world_to_viewport(cam_tf, b.lens() + Vec3::Y * 0.35).ok();
        match at.filter(|p| p.x < 1e4 && p.y > 40.0) {
            Some(p) => {
                node.display = Display::Flex;
                node.left = Val::Px(p.x - 52.0);
                node.top = Val::Px(p.y - 24.0);
            }
            None => node.display = Display::None,
        }
    }
    for (e, text) in buildings.iter().filter(|(e, _)| !labelled.contains(e)).filter_map(|(e, b)| Some((e, note(b)?))) {
        commands
            .spawn((
                OfflineLabel(e, text),
                MapEntity,
                Node {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    padding: UiRect::axes(Val::Px(7.0), Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.35, 0.03, 0.02, 0.85)),
                GlobalZIndex(-1),
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                c.spawn((
                    Text::new(text),
                    TextFont { font_size: FontSize::Px(12.0), ..default() },
                    TextColor(Color::srgb(1.0, 0.82, 0.76)),
                    Pickable::IGNORE,
                ));
            });
    }
}
