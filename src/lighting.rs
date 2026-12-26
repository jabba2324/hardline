//! Day and night: the clock, sun, moon, sky, exposure and building lights.
//! The same clock drives the solar panels.

use crate::assets::Surfaces;
use crate::camera::MainCamera;
use crate::economy::{sun_height, sunlight};
use crate::tech::TechTree;
use bevy::camera::Exposure;
use bevy::light::light_consts::lux;
use bevy::light::atmosphere::ScatteringMedium;
use bevy::light::{Atmosphere, CascadeShadowConfigBuilder};
use bevy::prelude::*;

/// Time of day in 0..1. The sun is up from 0 to 0.6.
#[derive(Resource)]
pub struct Clock {
    pub day: f32,
    pub days: u32,
}

/// New games start in the morning.
impl Default for Clock {
    fn default() -> Self {
        Self { day: 0.1, days: 1 }
    }
}

impl Clock {
    pub fn is_day(&self) -> bool {
        sun_height(self.day) > 0.0
    }

    /// Seconds until sunrise or sunset, whichever is next.
    pub fn until_change(&self, day_length: f32) -> f32 {
        (if self.day < 0.6 { 0.6 - self.day } else { 1.0 - self.day }) * day_length
    }

    /// 0 by day, 1 at night.
    pub fn darkness(&self) -> f32 {
        1.0 - ((sun_height(self.day) + 0.05) / 0.3).clamp(0.0, 1.0)
    }
}

#[derive(Component)]
pub struct Sun;

#[derive(Component)]
pub struct Moon;

pub fn spawn_sky(mut commands: Commands, mut media: ResMut<Assets<ScatteringMedium>>) {
    commands.spawn(Atmosphere::earth(media.add(ScatteringMedium::default())));
    let cascades = || {
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            minimum_distance: 1.0,
            maximum_distance: 110.0,
            first_cascade_far_bound: 18.0,
            overlap_proportion: 0.2,
        }
        .build()
    };
    let light = |color| DirectionalLight {
        color,
        shadow_depth_bias: 0.03,
        shadow_normal_bias: 1.4,
        ..default()
    };
    commands.spawn((Sun, light(Color::WHITE), Transform::default(), cascades()));
    commands.spawn((Moon, light(Color::srgb(0.62, 0.75, 1.0)), Transform::default(), cascades()));
}

pub fn advance_clock(time: Res<Time>, tech: Res<TechTree>, mut clock: ResMut<Clock>) {
    clock.day += time.delta_secs() / tech.day_length;
    if clock.day >= 1.0 {
        clock.day -= 1.0;
        clock.days += 1;
    }
}

/// Direction towards a body `height` (-1..1) up, `along` (0..1) its arc.
fn arc(height: f32, along: f32, top: f32) -> Vec3 {
    let elevation = (height * top).to_radians();
    let azimuth = (150.0 - 230.0 * along).to_radians();
    // It crosses the sky mostly on the +z side, where the camera starts, a
    // little off to the right, so shapes facing the player are lit and cast
    // shadows to the side.
    Vec3::new(azimuth.sin() * elevation.cos(), elevation.sin(), azimuth.cos() * elevation.cos())
}

/// Brightness of the sun and moon in lux. The moon comes up before the sun has
/// gone, so that it never gets pitch dark in between.
fn light_levels(height: f32) -> (f32, f32) {
    let sun = lux::RAW_SUNLIGHT * (height * 14.0).clamp(0.0, 1.0);
    let moon = 5_000.0 * (0.5 - height * 2.5).clamp(0.0, 1.0) * ((0.12 - height) / 0.12).clamp(0.0, 1.0);
    (sun, moon)
}

#[allow(clippy::type_complexity)]
pub fn light_the_scene(
    clock: Res<Clock>,
    surfaces: Option<Res<Surfaces>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), (With<Sun>, Without<Moon>)>,
    mut moon: Query<(&mut DirectionalLight, &mut Transform), (With<Moon>, Without<Sun>)>,
    mut exposure: Query<&mut Exposure, With<MainCamera>>,
    mut last: Local<Option<f32>>,
) {
    let height = sun_height(clock.day);
    let dark = clock.darkness();
    let (sunlight, moonlight) = light_levels(height);
    if let Ok((mut light, mut tf)) = sun.single_mut() {
        *tf = Transform::default().looking_to(-arc(height, clock.day / 0.6, 56.0), Vec3::Y);
        light.illuminance = sunlight;
        light.shadow_maps_enabled = sunlight > 0.0;
    }
    if let Ok((mut light, mut tf)) = moon.single_mut() {
        // It stays well above the horizon; its night runs from 0.6 to 1.
        let along = if clock.day < 0.3 { clock.day + 0.4 } else { clock.day - 0.6 } / 0.4;
        *tf = Transform::default().looking_to(-arc(0.3 + 0.7 * (-height).max(0.0), along, 58.0), Vec3::Y);
        light.illuminance = moonlight;
        light.shadow_maps_enabled = moonlight > 0.0;
    }
    if let Ok(mut e) = exposure.single_mut() {
        // Eyes adjust to the dark, but night still reads as night.
        e.ev100 = 13.4 - 2.8 * dark;
    }

    // Windows, floodlights and beacons come on at dusk.
    if let Some(surfaces) = surfaces
        && last.is_none_or(|l| (l - dark).abs() > 0.01)
    {
        *last = Some(dark);
        for (name, day, night) in [
            ("glass", LinearRgba::BLACK, LinearRgba::rgb(1.5, 0.95, 0.42)),
            ("glass_na", LinearRgba::BLACK, LinearRgba::rgb(0.04, 0.38, 0.95)),
            ("glass_sf", LinearRgba::BLACK, LinearRgba::rgb(2.2, 0.95, 0.2)),
            ("glow_blue", LinearRgba::rgb(0.03, 1.0, 2.6), LinearRgba::rgb(0.08, 2.2, 6.5)),
            ("glow_amber", LinearRgba::rgb(1.1, 0.45, 0.08), LinearRgba::rgb(6.0, 2.5, 0.5)),
            ("light", LinearRgba::rgb(0.4, 0.38, 0.34), LinearRgba::rgb(9.0, 7.6, 5.4)),
            ("beacon", LinearRgba::rgb(0.5, 0.02, 0.01), LinearRgba::rgb(7.0, 0.3, 0.12)),
            ("beacon_ok", LinearRgba::rgb(0.03, 0.5, 0.12), LinearRgba::rgb(0.3, 5.0, 1.2)),
            ("relay", LinearRgba::rgb(6.0, 0.03, 0.02), LinearRgba::rgb(6.0, 0.03, 0.02)),
            ("furnace", LinearRgba::rgb(3.0, 0.8, 0.12), LinearRgba::rgb(9.0, 2.3, 0.35)),
        ] {
            if let Some(mut m) = materials.get_mut(&surfaces.get(name)) {
                m.emissive = day * (1.0 - dark) + night * dark;
            }
        }
    }
}

/// Sunlight on the panels right now, 0..1.
pub fn current_sunlight(clock: &Clock) -> f32 {
    sunlight(clock.day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_never_gets_pitch_dark() {
        for i in 0..1000 {
            let day = i as f32 / 1000.0;
            let (sun, moon) = light_levels(sun_height(day));
            assert!(sun + moon >= 2_000.0, "{sun} + {moon} lux at {day}");
        }
        assert_eq!(light_levels(1.0).1, 0.0, "no moon at noon");
    }

    #[test]
    fn sun_rises_and_sets() {
        assert!(arc(sun_height(0.3), 0.5, 56.0).y > 0.8);
        assert!(arc(sun_height(0.8), 1.3, 56.0).y < 0.0);
        let night = Clock { day: 0.8, days: 1 };
        assert!(!night.is_day() && night.darkness() == 1.0);
        assert!(Clock::default().is_day());
        assert!((night.until_change(240.0) - 48.0).abs() < 0.1);
    }
}
