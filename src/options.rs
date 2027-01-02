//! What the player can choose about sound and picture. Everything applies at once,
//! and is there again next time.

use hardline_sim::say;
use crate::fx::Fx;
use crate::{Args, MainCamera, ShotTarget, settings};
use bevy::anti_alias::{fxaa::Fxaa, taa::TemporalAntiAliasing};
use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::core_pipeline::prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass};
use bevy::light::DirectionalLightShadowMap;
use bevy::pbr::ScreenSpaceAmbientOcclusion;
use bevy::prelude::*;
use bevy::render::camera::{MipBias, TemporalJitter};
use bevy::render::render_resource::TextureFormat;
use bevy::ui::IsDefaultUiCamera;
use bevy::window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode};
use std::time::{Duration, Instant};

/// How much of something there is to be.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd)]
pub enum Much {
    Little,
    Some,
    All,
}

impl Much {
    pub const ALL: [Much; 3] = [Much::Little, Much::Some, Much::All];

    fn word(self) -> &'static str {
        ["low", "medium", "high"][self as usize]
    }

    fn from(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.word() == word)
    }
}

/// Least of them first.
pub const LIMITS: [u32; 5] = [30, 60, 120, 144, 0];
pub const SCALES: [u32; 4] = [50, 67, 80, 100];

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Options {
    /// Percent, of everything.
    pub volume: u8,
    pub mute: bool,
    /// Goes on being heard while another window is in front.
    pub behind: bool,
    pub full_screen: bool,
    pub vsync: bool,
    /// Most pictures a second; 0 is as many as there can be.
    pub limit: u32,
    /// Little of them is none at all.
    pub shadows: Much,
    pub smooth: Much,
    pub effects: Much,
    /// Of the width and the height of the window, in percent.
    pub scale: u32,
    pub rate: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            volume: 100,
            mute: false,
            behind: true,
            full_screen: false,
            vsync: true,
            limit: 0,
            shadows: Much::All,
            smooth: Much::All,
            effects: Much::All,
            scale: 100,
            rate: false,
        }
    }
}

impl Options {
    /// Each line of the settings file.
    fn lines(&self) -> [(&'static str, String); 11] {
        let yes = |on: bool| if on { "on" } else { "off" }.to_string();
        [
            ("volume", self.volume.to_string()),
            ("mute", yes(self.mute)),
            ("sound-in-background", yes(self.behind)),
            ("full-screen", yes(self.full_screen)),
            ("vsync", yes(self.vsync)),
            ("most-frames", self.limit.to_string()),
            ("shadows", self.shadows.word().into()),
            ("anti-aliasing", self.smooth.word().into()),
            ("effects", self.effects.word().into()),
            ("render-scale", self.scale.to_string()),
            ("show-frames", yes(self.rate)),
        ]
    }

    /// Whatever is missing, or makes no sense, is as usual.
    fn read(line: impl Fn(&str) -> Option<String>) -> Self {
        let usual = Options::default();
        let yes = |name: &str, or: bool| line(name).map_or(or, |v| if or { v != "off" } else { v == "on" });
        let much = |name: &str| line(name).and_then(|v| Much::from(&v)).unwrap_or(Much::All);
        let one_of = |name: &str, all: &[u32], or: u32| line(name).and_then(|v| v.parse().ok()).filter(|v| all.contains(v)).unwrap_or(or);
        Options {
            volume: line("volume").and_then(|v| v.parse().ok()).filter(|v| *v <= 100).unwrap_or(usual.volume),
            mute: yes("mute", usual.mute),
            behind: yes("sound-in-background", usual.behind),
            full_screen: yes("full-screen", usual.full_screen),
            vsync: yes("vsync", usual.vsync),
            limit: one_of("most-frames", &LIMITS, usual.limit),
            shadows: much("shadows"),
            smooth: much("anti-aliasing"),
            effects: much("effects"),
            scale: one_of("render-scale", &SCALES, usual.scale),
            rate: yes("show-frames", usual.rate),
        }
    }

    /// Tests and films always look the same.
    pub fn new(args: &Args) -> Self {
        if args.playtest.is_some() || args.film.is_some() || args.screenshot.is_some() { Options::default() } else { Options::read(settings::get) }
    }

    pub fn save(&self) {
        let now = Options::read(settings::get).lines();
        self.lines().iter().zip(&now).filter(|(a, b)| a != b).for_each(|((name, value), _)| settings::set(name, value));
    }

    pub fn of_quality(self, q: Much) -> Self {
        let scale = [67, 100, 100][q as usize];
        Options { shadows: q, smooth: q, effects: q, scale, ..self }
    }

    /// `None` if the player has put together something of their own.
    pub fn quality(&self) -> Option<Much> {
        Much::ALL.into_iter().find(|q| self.of_quality(*q) == *self)
    }

    pub fn louder(self, up: bool) -> Self {
        Options { volume: if up { (self.volume + 10).min(100) } else { self.volume.saturating_sub(10) }, ..self }
    }

    /// By how much everything is turned down.
    pub fn loud(&self, in_front: bool) -> f32 {
        if self.mute || !in_front && !self.behind { 0.0 } else { (self.volume as f32 / 100.0).powf(1.6) }
    }

    pub fn window(&self) -> (WindowMode, PresentMode) {
        let mode = if self.full_screen { WindowMode::BorderlessFullscreen(MonitorSelection::Current) } else { WindowMode::Windowed };
        (mode, if self.vsync { PresentMode::AutoVsync } else { PresentMode::AutoNoVsync })
    }
}

/// Shows the smaller picture that the world is drawn into, and the HUD at full size.
#[derive(Component)]
struct Enlarger;

#[derive(Component)]
struct RateLabel;

pub fn plugin(app: &mut App) {
    let options = Options::new(app.world().resource::<Args>());
    app.insert_resource(options)
        .add_systems(Update, (apply.run_if(resource_changed::<Options>), shrink, show_rate).chain().after(crate::Pages))
        .add_systems(Last, hold_back);
}

#[allow(clippy::type_complexity)]
fn apply(
    mut commands: Commands,
    options: Res<Options>,
    args: Res<Args>,
    mut fx: ResMut<Fx>,
    mut map: ResMut<DirectionalLightShadowMap>,
    camera: Query<Entity, With<MainCamera>>,
    mut window: Query<&mut Window, With<PrimaryWindow>>,
) {
    if args.playtest.is_none()
        && let Ok(mut w) = window.single_mut()
    {
        let (mode, present) = options.window();
        if w.mode != mode {
            w.mode = mode;
        }
        if w.present_mode != present {
            w.present_mode = present;
        }
    }
    fx.detail = [0.35, 0.65, 1.0][options.effects as usize];
    let size = if args.quick { 512 } else { [1024, 2048, 4096][options.shadows as usize] };
    if map.size != size {
        map.size = size;
    }
    let Ok(cam) = camera.single() else { return };
    let mut cam = commands.entity(cam);
    // All of it goes first, as what one needs is in the way of another.
    cam.remove::<(Fxaa, TemporalAntiAliasing, TemporalJitter, MipBias, ScreenSpaceAmbientOcclusion)>();
    cam.remove::<(DepthPrepass, NormalPrepass, MotionVectorPrepass)>();
    match options.smooth {
        Much::Little => {}
        Much::Some => drop(cam.insert(Fxaa::default())),
        Much::All => drop(cam.insert(TemporalAntiAliasing::default())),
    }
    // Without the other it is too grainy.
    if options.smooth == Much::All && options.shadows == Much::All {
        cam.insert(ScreenSpaceAmbientOcclusion::default());
    }
}

/// Draw the world into a smaller picture, which then fills the window. The HUD keeps
/// its size: to the rest of the game the camera looks as large as ever.
fn shrink(
    mut commands: Commands,
    options: Res<Options>,
    target: Option<Res<ShotTarget>>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut images: ResMut<Assets<Image>>,
    mut main: Query<(Entity, &mut RenderTarget), With<MainCamera>>,
    enlarger: Query<Entity, With<Enlarger>>,
    mut made: Local<Option<(UVec2, u32)>>,
) {
    let (Ok((cam, mut drawn)), Ok(window)) = (main.single_mut(), window.single()) else { return };
    let (full, dense) = match target.as_ref().and_then(|t| images.get(&t.0)) {
        Some(i) => (i.size(), 1.0),
        None => (window.physical_size(), window.scale_factor()),
    };
    let want = (options.scale < 100 && full.min_element() > 0).then_some((full, options.scale));
    if *made == want {
        return;
    }
    *made = want;
    for e in &enlarger {
        commands.entity(e).despawn();
    }
    let usual = target.map_or(RenderTarget::default(), |t| RenderTarget::Image(t.0.clone().into()));
    let Some((full, scale)) = want else {
        *drawn = usual;
        commands.entity(cam).insert(IsDefaultUiCamera);
        return;
    };
    let part = scale as f32 / 100.0;
    let size = (full.as_vec2() * part).round().as_uvec2().max(UVec2::ONE);
    let picture = images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None));
    *drawn = RenderTarget::Image(ImageRenderTarget { handle: picture.clone(), scale_factor: dense * part });
    commands.entity(cam).remove::<IsDefaultUiCamera>();
    let show = commands.spawn((Enlarger, Camera2d, Camera { order: 1, ..default() }, Msaa::Off, usual, IsDefaultUiCamera)).id();
    commands.spawn((
        Enlarger,
        UiTargetCamera(show),
        GlobalZIndex(i32::MIN),
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        ImageNode::new(picture).with_mode(NodeImageMode::Stretch),
        Pickable::IGNORE,
    ));
}

/// How many pictures there are a second, in a corner.
fn show_rate(mut commands: Commands, options: Res<Options>, time: Res<Time<Real>>, mut seen: Local<(u32, f32)>, mut label: Query<(Entity, &mut Text), With<RateLabel>>) {
    let Ok((e, mut text)) = label.single_mut() else {
        if options.rate {
            *seen = (0, 0.0);
            let place = Node { position_type: PositionType::Absolute, left: Val::Px(10.0), top: Val::Px(44.0), ..default() };
            commands.spawn((RateLabel, Text::new(""), TextFont::from_font_size(13.0), TextColor(Color::srgb(0.75, 0.95, 0.6)), place, GlobalZIndex(90), Pickable::IGNORE));
        }
        return;
    };
    if !options.rate {
        return commands.entity(e).despawn();
    }
    seen.0 += 1;
    seen.1 += time.delta_secs();
    if seen.1 >= 0.5 {
        text.0 = say!("options.fps", seen: ".0" = seen.0 as f32 / seen.1);
        *seen = (0, 0.0);
    }
}

/// Wait before the next picture, if they are not to come so fast.
fn hold_back(options: Res<Options>, args: Res<Args>, mut next: Local<Option<Instant>>) {
    if options.limit == 0 || args.playtest.is_some() || args.film.is_some() {
        *next = None;
        return;
    }
    let (now, each) = (Instant::now(), Duration::from_secs_f64(1.0 / options.limit as f64));
    let due = next.filter(|d| *d + each > now).unwrap_or(now);
    std::thread::sleep(due.saturating_duration_since(now));
    *next = Some(due + each);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_comes_back() {
        let mine = Options { volume: 30, mute: true, behind: false, full_screen: true, vsync: false, limit: 144, scale: 80, rate: true, ..Options::default().of_quality(Much::Some) };
        let lines = mine.lines();
        let read = Options::read(|name| lines.iter().find(|l| l.0 == name).map(|l| l.1.clone()));
        assert_eq!(read, mine);
        assert_eq!(Options::read(|_| None), Options::default());
        assert_eq!(Options::read(|_| Some("nonsense".into())), Options::default());
    }

    #[test]
    fn a_quality_is_known_by_its_parts() {
        let o = Options::default();
        assert_eq!(o.quality(), Some(Much::All));
        assert_eq!(o.of_quality(Much::Little).quality(), Some(Much::Little));
        assert_eq!(Options { scale: 50, ..o }.quality(), None);
    }

    #[test]
    fn silence() {
        let o = Options::default();
        assert_eq!((o.loud(true), o.loud(false)), (1.0, 1.0));
        assert_eq!(Options { behind: false, ..o }.loud(false), 0.0);
        assert_eq!(Options { mute: true, ..o }.loud(true), 0.0);
    }
}
