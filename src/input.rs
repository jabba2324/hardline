//! Mouse and keyboard: hover, selection (click and box), move orders,
//! building placement, deploy and hotkeys.

use crate::camera::{MainCamera, ray_to_ground};
use crate::game::*;
use crate::combat::{Attack, Target, Weapon};
use crate::hex::Hex;
use crate::map::WATER_Y;
use crate::tech::TechTree;
use crate::{GameMapRes, NewGame};
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::PointerId;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[derive(Resource, Default)]
pub struct PointerOverUi(pub bool);

/// The hex under the cursor, if any.
#[derive(Resource, Default)]
pub struct HoverHex(pub Option<Hex>);

/// Box selection in progress (screen coordinates).
#[derive(Resource, Default)]
pub struct DragBox {
    pub start: Option<Vec2>,
    pub current: Vec2,
}

impl DragBox {
    pub fn active(&self) -> bool {
        self.start.is_some_and(|s| s.distance(self.current) > 6.0)
    }
}

pub fn update_pointer_over_ui(
    hover: Option<Res<HoverMap>>,
    nodes: Query<(), With<Node>>,
    mut over: ResMut<PointerOverUi>,
) {
    over.0 = hover.is_some_and(|h| {
        h.get(&PointerId::Mouse)
            .is_some_and(|hits| hits.keys().any(|e| nodes.contains(*e)))
    });
}

pub fn update_hover_hex(
    windows: Query<&Window, With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    map: Res<GameMapRes>,
    mut hover: ResMut<HoverHex>,
) {
    hover.0 = None;
    let (Ok(window), Ok((cam, cam_tf))) = (windows.single(), cams.single()) else { return };
    let Some(cursor) = window.cursor_position() else { return };
    let Ok(ray) = cam.viewport_to_world(cam_tf, cursor) else { return };
    if let Some(p) = ray_to_ground(&map.0, ray) {
        let h = Hex::from_plane(Vec2::new(p.x, p.z));
        if map.0.contains(h) {
            hover.0 = Some(h);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mouse_input(
    mut commands: Commands,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    over_ui: Res<PointerOverUi>,
    hover: Res<HoverHex>,
    mut drag: ResMut<DragBox>,
    mut mode: ResMut<Mode>,
    mut world: WorldCtx,
    units: Query<(Entity, &GlobalTransform, Has<Weapon>), With<Unit>>,
    selected: Query<Entity, With<Selected>>,
) {
    let Ok(window) = windows.single() else { return };
    let Some(cursor) = window.cursor_position() else {
        drag.start = None;
        return;
    };
    let Ok((cam, cam_tf)) = cams.single() else { return };
    drag.current = cursor;
    let unit_at_cursor = |want: &dyn Fn(Entity) -> bool| {
        units
            .iter()
            .filter(|u| want(u.0))
            .filter_map(|(e, tf, _)| Some((e, cam.world_to_viewport(cam_tf, tf.translation() + Vec3::Y * 0.3).ok()?.distance(cursor))))
            .filter(|(_, d)| *d < 30.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(e, _)| e)
    };

    if buttons.just_pressed(MouseButton::Left) && !over_ui.0 {
        drag.start = Some(cursor);
    }

    if buttons.just_released(MouseButton::Left) {
        let Some(start) = drag.start.take() else { return };
        let additive = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);

        if let Mode::Placing(id) = mode.clone() {
            if let Some(hex) = hover.0 {
                if let Some(site) = world.try_place(&mut commands, &id, hex) {
                    // Idle drones the player has selected take the job.
                    for e in &selected {
                        if let Ok((_, _, path, Some(mut drone), _)) = world.units.get_mut(e)
                            && drone.job.is_none()
                            && path.steps.is_empty()
                        {
                            drone.job = Some(site);
                        }
                    }
                    if !additive {
                        *mode = Mode::Normal;
                    }
                }
            }
            return;
        }

        if start.distance(cursor) > 6.0 {
            // Box select units.
            let min = start.min(cursor);
            let max = start.max(cursor);
            if !additive {
                for e in &selected {
                    commands.entity(e).remove::<Selected>();
                }
            }
            for (e, tf, _) in &units {
                if let Ok(p) = cam.world_to_viewport(cam_tf, tf.translation())
                    && p.cmpge(min).all()
                    && p.cmple(max).all()
                {
                    commands.entity(e).insert(Selected);
                }
            }
            return;
        }

        // Click: nearest unit on screen, else a building, else clear.
        let target = unit_at_cursor(&|_| true)
            .or_else(|| hover.0.and_then(|h| world.occupancy.0.get(&h).copied()));
        if !additive {
            for e in &selected {
                if Some(e) != target {
                    commands.entity(e).remove::<Selected>();
                }
            }
        }
        if let Some(e) = target {
            if additive && selected.contains(e) {
                commands.entity(e).remove::<Selected>();
            } else {
                commands.entity(e).insert(Selected);
            }
        }
    }

    if buttons.just_pressed(MouseButton::Right) {
        if matches!(*mode, Mode::Placing(_)) {
            *mode = Mode::Normal;
            return;
        }
        if over_ui.0 {
            return;
        }
        if let Some(goal) = hover.0 {
            let picked: Vec<Entity> = selected.iter().filter(|e| units.contains(*e)).collect();
            if picked.is_empty() {
                return;
            }
            if keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight) {
                // Attack the unit or building under the cursor, else that spot.
                let target = unit_at_cursor(&|e| !picked.contains(&e)).map_or_else(
                    || {
                        if let Some(b) = world.occupancy.0.get(&goal) {
                            return Target::Building(*b);
                        }
                        let p = world.map.0.on_ground(goal);
                        Target::Ground(p.with_y(p.y.max(WATER_Y)))
                    },
                    Target::Unit,
                );
                let armed: Vec<Entity> = picked.into_iter().filter(|e| units.get(*e).is_ok_and(|u| u.2)).collect();
                if armed.is_empty() {
                    world.toast.show("Nothing selected that can fire");
                }
                for e in armed {
                    commands.entity(e).insert(Attack::new(target));
                }
            } else {
                for e in &picked {
                    commands.entity(*e).remove::<Attack>();
                }
                world.order_move(&picked, goal);
            }
        }
    }
}

/// F7 brings up the choice of factions, Esc puts it away.
pub fn picker_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    icons: Res<crate::assets::Icons>,
    open: Query<(), With<crate::faction::Picker>>,
) {
    if open.is_empty() && keys.just_pressed(KeyCode::F7) {
        crate::ui::open_picker(&mut commands, &icons);
    } else if !open.is_empty() && (keys.just_pressed(KeyCode::Escape) || keys.just_pressed(KeyCode::F7)) {
        crate::faction::close_picker(&mut commands);
    }
}

/// Keys that act on the game (camera keys live in camera.rs).
pub fn keyboard_input(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut mode: ResMut<Mode>,
    mut actions: ResMut<UiActions>,
    tech: Res<TechTree>,
    selected: Query<Entity, With<Selected>>,
    mut new_game: MessageWriter<NewGame>,
    map: Res<GameMapRes>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        if matches!(*mode, Mode::Placing(_)) {
            *mode = Mode::Normal;
        } else {
            for e in &selected {
                commands.entity(e).remove::<Selected>();
            }
        }
    }
    if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
        actions.0.push(UiAction::Deploy);
    }
    if keys.just_pressed(KeyCode::KeyH) {
        actions.0.push(UiAction::FocusHome);
    }
    if keys.just_pressed(KeyCode::F5) {
        new_game.write(NewGame { seed: rand::random::<u32>() as u64 });
    }
    if keys.just_pressed(KeyCode::F6) {
        // Same seed again: handy when tweaking tech.ron or the generator.
        new_game.write(NewGame { seed: map.0.seed });
    }
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
        KeyCode::Minus,
        KeyCode::Equal,
    ];
    let placeable: Vec<_> = tech.buildings.iter().filter(|b| b.placeable).collect();
    for (i, key) in digits.iter().enumerate() {
        if keys.just_pressed(*key)
            && let Some(def) = placeable.get(i)
        {
            actions.0.push(UiAction::Build(def.id.clone()));
        }
    }
}
