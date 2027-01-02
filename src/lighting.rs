//! Day and night: the clock, sun, moon, sky, exposure and building lights.
//! The time itself comes from the match (play.rs).

use crate::assets::Surfaces;
use crate::camera::MainCamera;
use crate::economy::sun_height;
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
    /// 0..1: how far a storm has closed in.
    pub clouds: f32,
    /// 1 as lightning strikes, and soon 0 again.
    pub flash: f32,
}

/// New games start in the morning.
impl Default for Clock {
    fn default() -> Self {
        Self { day: 0.1, days: 1, clouds: 0.0, flash: 0.0 }
    }
}

impl Clock {
    pub fn is_day(&self) -> bool {
        sun_height(self.day) > 0.0
    }

    /// 0 by day, 1 at night.
    pub fn darkness(&self) -> f32 {
        1.0 - smooth(-0.08, 0.26, sun_height(self.day))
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

/// Direction towards a body `height` (-1..1) up, `along` (0..1) its arc.
fn arc(height: f32, along: f32, top: f32) -> Vec3 {
    let elevation = (height * top).to_radians();
    let azimuth = (150.0 - 230.0 * along).to_radians();
    // It crosses the sky mostly on the +z side, where the camera starts, a
    // little off to the right, so shapes facing the player are lit and cast
    // shadows to the side.
    Vec3::new(azimuth.sin() * elevation.cos(), elevation.sin(), azimuth.cos() * elevation.cos())
}

/// 0 up to `from`, 1 from `to` on, and gently in between.
fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let k = ((x - from) / (to - from)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

/// Part of the sunlight that reaches the ground by way of the sky.
const SKYLIGHT: f32 = 0.018;
const TOP: f32 = 56.0;
const MOON_TOP: f32 = 58.0;

fn moon_height(height: f32) -> f32 {
    0.5 + 0.5 * (-height).max(0.0)
}

/// How bright flat ground is in the picture. It is the sun's doing by day, and
/// never less than on a moonlit night, so there is nothing darker in between.
fn brightness(height: f32) -> f32 {
    let day = lux::RAW_SUNLIGHT * ((height.max(0.0) * TOP).to_radians().sin() + SKYLIGHT) / 13.4f32.exp2();
    let night = 2.3 + 0.43 * (-height).max(0.0);
    let day = if height > 0.0 { day } else { 0.0 };
    (day.powi(4) + night.powi(4)).powf(0.25)
}

/// What to set to get that: the sun and moon in lux, and the exposure. One takes
/// over from the other while the sun is low.
fn light_levels(height: f32, clouds: f32, flash: f32) -> (f32, f32, f32) {
    // Eyes adjust to the dark, but night still reads as night.
    let ev = 10.6 + 2.8 * smooth(-0.1, 0.26, height);
    let whole = brightness(height) * (1.0 - clouds * (0.2 + 0.36 * smooth(0.0, 0.5, height)));
    // Clouds spread the light: less from the sun, more from all over.
    let share = smooth(0.0, 0.24, height) * (1.0 - 0.45 * clouds);
    let sun = whole * share * ev.exp2() / ((height.max(0.0) * TOP).to_radians().sin() + SKYLIGHT);
    let moon = whole * (1.0 - share + 0.9 * flash) * ev.exp2() / (moon_height(height) * MOON_TOP).to_radians().sin();
    (sun, moon, ev)
}

#[allow(clippy::type_complexity)]
pub fn light_the_scene(
    clock: Res<Clock>,
    surfaces: Option<Res<Surfaces>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), (With<Sun>, Without<Moon>)>,
    mut moon: Query<(&mut DirectionalLight, &mut Transform), (With<Moon>, Without<Sun>)>,
    mut exposure: Query<&mut Exposure, With<MainCamera>>,
    options: Res<crate::options::Options>,
    mut last: Local<Option<f32>>,
) {
    let shade = options.shadows != crate::options::Much::Little;
    let height = sun_height(clock.day);
    let dark = clock.darkness();
    let (sunlight, moonlight, ev) = light_levels(height, clock.clouds, clock.flash);
    if let Ok((mut light, mut tf)) = sun.single_mut() {
        *tf = Transform::default().looking_to(-arc(height, clock.day / 0.6, TOP), Vec3::Y);
        light.illuminance = sunlight;
        light.shadow_maps_enabled = sunlight > 0.0 && shade;
    }
    if let Ok((mut light, mut tf)) = moon.single_mut() {
        // It stays well above the horizon. Its night runs from 0.6 to 1, and by
        // day it goes back unseen.
        let along = if clock.day < 0.6 { 1.0 - clock.day / 0.6 } else { (clock.day - 0.6) / 0.4 };
        *tf = Transform::default().looking_to(-arc(moon_height(height), along, MOON_TOP), Vec3::Y);
        light.illuminance = moonlight;
        light.shadow_maps_enabled = moonlight > 0.0 && shade;
    }
    if let Ok(mut e) = exposure.single_mut() {
        e.ev100 = ev;
    }

    // Windows, floodlights and beacons come on at dusk.
    if let Some(surfaces) = surfaces
        && last.is_none_or(|l| (l - dark).abs() > 0.01)
    {
        *last = Some(dark);
        for (name, day, night) in [
            ("glass", LinearRgba::BLACK, LinearRgba::rgb(1.5, 0.95, 0.42)),
            ("glass_na", LinearRgba::BLACK, LinearRgba::rgb(0.28, 0.72, 1.15)),
            ("glass_sf", LinearRgba::BLACK, LinearRgba::rgb(2.2, 0.95, 0.2)),
            ("glow_blue", LinearRgba::rgb(0.03, 1.0, 2.6), LinearRgba::rgb(0.08, 2.2, 6.5)),
            ("glow_violet", LinearRgba::rgb(2.6, 0.2, 4.2), LinearRgba::rgb(5.0, 0.5, 8.0)),
            ("glow_green", LinearRgba::rgb(0.05, 1.7, 0.4), LinearRgba::rgb(0.2, 4.6, 1.1)),
            ("glow_amber", LinearRgba::rgb(1.1, 0.45, 0.08), LinearRgba::rgb(6.0, 2.5, 0.5)),
            ("light", LinearRgba::rgb(0.4, 0.38, 0.34), LinearRgba::rgb(9.0, 7.6, 5.4)),
            ("beacon", LinearRgba::rgb(0.5, 0.02, 0.01), LinearRgba::rgb(7.0, 0.3, 0.12)),
            ("beacon_ok", LinearRgba::rgb(0.03, 0.5, 0.12), LinearRgba::rgb(0.3, 5.0, 1.2)),
            ("furnace", LinearRgba::rgb(3.0, 0.8, 0.12), LinearRgba::rgb(9.0, 2.3, 0.35)),
        ] {
            if let Some(mut m) = materials.get_mut(&surfaces.get(name)) {
                m.emissive = day * (1.0 - dark) + night * dark;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Brightness of the ground as the lights and the exposure make it.
    fn seen(day: f32, clouds: f32) -> f32 {
        let height = sun_height(day);
        let (sun, moon, ev) = light_levels(height, clouds, 0.0);
        let up = |h: f32, top: f32| (h.max(0.0) * top).to_radians().sin();
        (sun * (up(height, TOP) + SKYLIGHT) + moon * up(moon_height(height), MOON_TOP)) / ev.exp2()
    }

    #[test]
    fn dusk_and_dawn_are_smooth() {
        for clouds in [0.0, 1.0] {
            let night = seen(0.601, clouds);
            assert!(seen(0.3, clouds) > night * 2.0);
            let mut last = seen(0.3, clouds);
            for i in 0..=1000 {
                let day = 0.3 + i as f32 / 1000.0;
                let now = seen(day.rem_euclid(1.0), clouds);
                assert!(now >= night * 0.98, "{now} at {day} is darker than the night, {night}");
                assert!((now / last - 1.0).abs() < 0.015, "from {last} to {now} at {day}");
                last = now;
            }
        }
        assert_eq!(light_levels(1.0, 0.0, 0.0).1, 0.0, "no moon at noon");
        assert_eq!(light_levels(0.0, 0.0, 0.0).0, 0.0, "no sun from below");
    }

    #[test]
    fn sun_rises_and_sets() {
        assert!(arc(sun_height(0.3), 0.5, 56.0).y > 0.8);
        assert!(arc(sun_height(0.8), 1.3, 56.0).y < 0.0);
        let night = Clock { day: 0.8, ..default() };
        assert!(!night.is_day() && night.darkness() == 1.0);
        assert!(Clock::default().is_day());
    }
}
