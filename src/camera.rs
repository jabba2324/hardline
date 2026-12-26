//! RTS camera: pan (WASD, arrows, screen edges), zoom (wheel), rotate (Q/E).

use crate::play::Game;
use crate::input::PointerOverUi;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

#[derive(Component)]
pub struct MainCamera;

#[derive(Resource)]
pub struct CameraRig {
    /// Point on the ground the camera looks at.
    pub focus: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self { focus: Vec3::ZERO, yaw: 0.0, pitch: 0.85, distance: 20.0 }
    }
}

impl CameraRig {
    pub fn transform(&self) -> Transform {
        let rot = Quat::from_euler(EulerRot::YXZ, self.yaw, -self.pitch, 0.0);
        let pos = self.focus + rot * Vec3::Z * self.distance;
        Transform::from_translation(pos).looking_at(self.focus, Vec3::Y)
    }
}

pub fn camera_controls(
    keys: Res<ButtonInput<KeyCode>>,
    scroll: Res<AccumulatedMouseScroll>,
    time: Res<Time<Real>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    over_ui: Res<PointerOverUi>,
    game: Res<Game>,
    mut rig: ResMut<CameraRig>,
) {
    let dt = time.delta_secs().min(0.1);
    let mut pan = Vec2::ZERO;
    if keys.any_pressed([KeyCode::KeyW, KeyCode::ArrowUp]) {
        pan.y -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyS, KeyCode::ArrowDown]) {
        pan.y += 1.0;
    }
    if keys.any_pressed([KeyCode::KeyA, KeyCode::ArrowLeft]) {
        pan.x -= 1.0;
    }
    if keys.any_pressed([KeyCode::KeyD, KeyCode::ArrowRight]) {
        pan.x += 1.0;
    }
    if let Ok(window) = windows.single()
        && window.focused
        && let Some(cursor) = window.cursor_position()
    {
        let edge = 6.0;
        let size = Vec2::new(window.width(), window.height());
        if cursor.x < edge {
            pan.x -= 1.0;
        }
        if cursor.x > size.x - edge {
            pan.x += 1.0;
        }
        if cursor.y < edge {
            pan.y -= 1.0;
        }
        if cursor.y > size.y - edge {
            pan.y += 1.0;
        }
    }
    if pan != Vec2::ZERO {
        let speed = rig.distance * 1.1;
        let rot = Quat::from_rotation_y(rig.yaw);
        let delta = rot * Vec3::new(pan.x, 0.0, pan.y).normalize() * speed * dt;
        rig.focus += delta;
    }

    if keys.pressed(KeyCode::KeyQ) {
        rig.yaw += 1.6 * dt;
    }
    if keys.pressed(KeyCode::KeyE) {
        rig.yaw -= 1.6 * dt;
    }

    if !over_ui.0 && scroll.delta.y != 0.0 {
        let lines = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
        };
        rig.distance = (rig.distance * (1.0 - lines * 0.1)).clamp(7.0, 70.0);
    }
    // Look more top-down when zoomed out.
    let t = ((rig.distance - 7.0) / 63.0).clamp(0.0, 1.0);
    rig.pitch = 0.62 + t * 0.55;

    // Stay over the map and follow the ground height smoothly.
    let size = game.map.world_size();
    rig.focus.x = rig.focus.x.clamp(-2.0, size.x + 2.0);
    rig.focus.z = rig.focus.z.clamp(-2.0, size.y + 2.0);
    let ground = game.map.height_at(Vec2::new(rig.focus.x, rig.focus.z)).max(crate::map::WATER_Y);
    rig.focus.y += (ground - rig.focus.y) * (dt * 4.0).min(1.0);
}

pub fn apply_camera(rig: Res<CameraRig>, mut cam: Query<&mut Transform, With<MainCamera>>) {
    if let Ok(mut tf) = cam.single_mut() {
        *tf = rig.transform();
    }
}

/// Intersect a camera ray with the ground or water by marching along it.
pub fn ray_to_ground(map: &crate::map::GameMap, ray: Ray3d) -> Option<Vec3> {
    let dir = *ray.direction;
    if dir.y >= 0.0 {
        return None;
    }
    let mut t = 0.0;
    let step = 0.08;
    for _ in 0..4000 {
        let p = ray.origin + dir * t;
        let ground = map.height_at(Vec2::new(p.x, p.z)).max(crate::map::WATER_Y);
        if p.y <= ground {
            return Some(Vec3::new(p.x, ground, p.z));
        }
        t += step;
    }
    None
}
