//! Hexfront: a real-time hex-grid strategy prototype.
//!
//! cargo run [-- --seed N] [--biome alpine|desert|tundra|alien]
//! cargo run -- --map-preview map.png      (CPU only, no window)
//! cargo run -- --screenshot shot.png      (offscreen render)
//! cargo run -- --playtest DIR             (scripted end-to-end run)

mod assets;
mod camera;
mod faction;
mod game;
mod combat;
mod drone;
mod economy;
mod ground;
mod hex;
mod input;
mod lighting;
mod map;
mod pathfind;
mod playtest;
mod relay;
mod research;
mod tech;
mod terrain;
mod textures;
mod ui;
mod units;

use assets::{GroundTextures, Models, Surfaces};
use bevy::anti_alias::taa::TemporalAntiAliasing;
use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::{Exposure, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{AtmosphereEnvironmentMapLight, DirectionalLightShadowMap};
use bevy::pbr::{AtmosphereSettings, MaterialPlugin, ScreenSpaceAmbientOcclusion};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{PipelineCache, TextureFormat};
use bevy::render::{Render, RenderApp};
use bevy::render::view::{ColorGrading, ColorGradingGlobal};
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::ui::IsDefaultUiCamera;
use bevy::window::WindowResolution;
use bevy::winit::WinitPlugin;
use camera::{CameraRig, MainCamera};
use economy::Economy;
use game::*;
use lighting::Clock;
use map::{Biome, GameMap, MapSettings};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tech::TechTree;
use terrain::{TerrainMaterial, WaterMaterial};

const WELCOME: &str = "Your MCV is ready. Press Space (or Deploy) to set up a Command Hub.";

/// How many shaders are still compiling, shared by the main and render worlds.
#[derive(Resource, Clone, Default)]
struct Compiling(Arc<AtomicUsize>);

fn count_compiling(cache: Res<PipelineCache>, compiling: Res<Compiling>) {
    compiling.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}

/// Lift the loading screen once the world is there and can be drawn.
fn lift_curtain(
    mut commands: Commands,
    compiling: Res<Compiling>,
    world: Query<(), With<MapEntity>>,
    curtain: Query<Entity, With<ui::Curtain>>,
    mut clock: ResMut<Clock>,
    args: Res<Args>,
    mut toast: ResMut<Toast>,
    mut ready: Local<u32>,
) {
    *ready = if world.is_empty() || compiling.0.load(Ordering::Relaxed) > 0 { 0 } else { *ready + 1 };
    // New pipelines can be asked for a frame or two after the last ones finish.
    if *ready > 15 {
        for e in &curtain {
            commands.entity(e).despawn();
            toast.show(WELCOME);
            // The day starts when the player can see it.
            clock.day = args.time.unwrap_or(Clock::default().day);
        }
    }
}

/// Everything that belongs to one map; despawned on a new game.
#[derive(Component)]
pub struct MapEntity;

#[derive(Resource)]
pub struct GameMapRes(pub GameMap);

#[derive(Message)]
pub struct NewGame {
    pub seed: u64,
}

#[derive(Resource, Clone, Default)]
struct Args {
    seed: Option<u64>,
    biome: Option<Biome>,
    screenshot: Option<String>,
    playtest: Option<String>,
    /// Play through the military units instead of the economy.
    playtest_units: bool,
    /// Or research at the academy.
    playtest_research: bool,
    map_preview: Option<String>,
    /// Skips the choice at the start.
    faction: Option<faction::Faction>,
    /// Time of day and camera distance for screenshots.
    time: Option<f32>,
    zoom: Option<f32>,
    /// Print frame and GPU pass timings.
    timings: bool,
}

const SHOT_SIZE: (u32, u32) = (1600, 900);

fn parse_args() -> Args {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--seed" => args.seed = it.next().and_then(|s| s.parse().ok()),
            "--biome" => {
                args.biome = it.next().and_then(|s| {
                    Biome::ALL.into_iter().find(|b| b.name().eq_ignore_ascii_case(&s))
                })
            }
            "--faction" => args.faction = it.next().and_then(|s| faction::Faction::parse(&s)),
            "--screenshot" => args.screenshot = it.next(),
            "--playtest" => args.playtest = it.next(),
            "--units" => args.playtest_units = true,
            "--research" => args.playtest_research = true,
            "--timings" => args.timings = true,
            "--time" => args.time = it.next().and_then(|s| s.parse().ok()),
            "--zoom" => args.zoom = it.next().and_then(|s| s.parse().ok()),
            "--map-preview" => args.map_preview = it.next(),
            "-h" | "--help" => {
                println!(
                    "hexfront [--seed N] [--biome alpine|desert|tundra|alien] [--faction alliance|federation]\n\
                     \x20        [--map-preview out.png] [--playtest dir [--units | --research]]\n\
                     \x20        [--screenshot out.png [--time 0..1] [--zoom 7..70]] [--timings]"
                );
                std::process::exit(0);
            }
            other => eprintln!("ignoring unknown argument {other}"),
        }
    }
    args
}

fn main() -> AppExit {
    let args = parse_args();
    let seed = args.seed.unwrap_or_else(|| rand::random::<u32>() as u64);

    if let Some(path) = &args.map_preview {
        let map = GameMap::generate(MapSettings { biome: args.biome, ..MapSettings::new(seed) });
        let (w, h) = (900, 900);
        let img = image::RgbaImage::from_raw(w, h, map.to_rgba(w, h)).unwrap();
        img.save(path).expect("write preview");
        println!(
            "seed {seed}: {} map, start at {:?}, {} drivable tiles from start -> {path}",
            map.biome.name(),
            map.start,
            map.reachable(map.start).len()
        );
        return AppExit::Success;
    }

    let headless = args.screenshot.is_some() || args.playtest.is_some();
    let mut app = App::new();
    let asset_plugin = AssetPlugin { file_path: assets::assets_dir().to_string_lossy().into_owned(), ..default() };
    if headless {
        app.add_plugins(
            DefaultPlugins
                .set(asset_plugin)
                .set(WindowPlugin { primary_window: None, exit_condition: bevy::window::ExitCondition::DontExit, ..default() })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_secs_f64(1.0 / 60.0)));
    } else {
        app.add_plugins(DefaultPlugins.set(asset_plugin).set(WindowPlugin {
            primary_window: Some(Window {
                title: "Hexfront".into(),
                resolution: WindowResolution::new(1600, 900),
                ..default()
            }),
            ..default()
        }));
    }

    let map = GameMap::generate(MapSettings { biome: args.biome, ..MapSettings::new(seed) });
    let tech = TechTree::load();
    app.add_plugins((MaterialPlugin::<TerrainMaterial>::default(), MaterialPlugin::<WaterMaterial>::default()))
        .insert_resource(ClearColor(Color::BLACK))
        // The sky lights the scene; no flat ambient term.
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(DirectionalLightShadowMap { size: 4096 })
        .insert_resource(GameMapRes(map))
        .insert_resource(research::BaseTech(tech.clone()))
        .insert_resource(tech)
        .insert_resource(args.clone())
        .insert_resource(faction::Player { faction: args.faction.unwrap_or_default() })
        .init_resource::<CameraRig>()
        .init_resource::<Clock>()
        .init_resource::<Occupancy>()
        .init_resource::<Economy>()
        .init_resource::<Mode>()
        .init_resource::<Toast>()
        .init_resource::<PlacementHint>()
        .init_resource::<UiActions>()
        .init_resource::<terrain::Props>()
        .init_resource::<terrain::Levelled>()
        .init_resource::<input::PointerOverUi>()
        .init_resource::<input::HoverHex>()
        .init_resource::<input::DragBox>()
        .add_message::<NewGame>()
        .add_systems(Startup, (assets::start_loading, setup_camera, lighting::spawn_sky, ui::spawn_curtain).chain())
        .add_systems(Update, ui::build_hud.run_if(resource_changed::<faction::Player>).before(start_new_game))
        .add_systems(
            Update,
            (
                assets::finish_loading.run_if(resource_exists::<assets::Loading>),
                kick_off.run_if(resource_added::<Models>),
            )
                .chain()
                .before(start_new_game),
        )
        .add_systems(
            Update,
            (
                start_new_game,
                (input::update_pointer_over_ui, camera::camera_controls, camera::apply_camera).chain(),
                input::update_hover_hex,
                input::keyboard_input.run_if(not(faction::choosing)),
                input::picker_keys,
                input::mouse_input,
                handle_ui_actions,
                (
                    move_units,
                    combat::fight,
                    drone::assign_drones,
                    drone::fly,
                    lighting::advance_clock,
                    relay::update_network,
                    update_economy,
                    units::recharge,
                    units::resupply,
                    advance_construction,
                    advance_production,
                    research::advance_research,
                    relay::animate_beams,
                    (units::animate_parts, drone::aim_beams, combat::fly_tracers, combat::fade_blasts).chain(),
                )
                    .chain(),
                (sync_selection_rings, update_ghost, draw_overlays, combat::mark_targets, terrain::fade_grid, terrain::redraw_levelled, lighting::light_the_scene),
                (ui::update_hud, (ui::update_side_panel, ui::update_tooltip, ui::update_amounts, ui::light_cards).chain(), ui::update_drag_box, ui::update_minimap_marker, tick_toast, relay::label_offline, units::show_bars),
            )
                .chain()
                .run_if(resource_exists::<Models>),
        );

    if args.timings {
        app.add_plugins((
            bevy::diagnostic::FrameTimeDiagnosticsPlugin::default(),
            bevy::render::diagnostic::RenderDiagnosticsPlugin,
            bevy::diagnostic::LogDiagnosticsPlugin::default(),
        ));
    }
    let compiling = Compiling::default();
    app.insert_resource(compiling.clone())
        .add_systems(Update, lift_curtain.after(start_new_game).run_if(any_with_component::<ui::Curtain>));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(compiling).add_systems(Render, count_compiling);
    }
    if let Some(dir) = &args.playtest {
        std::fs::create_dir_all(dir).expect("create playtest directory");
        app.add_plugins(playtest::plugin);
    } else if headless {
        app.add_systems(Update, take_screenshot);
    }
    app.run()
}

fn setup_camera(mut commands: Commands, args: Res<Args>, mut images: ResMut<Assets<Image>>) {
    let mut cam = commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 34f32.to_radians(), near: 0.3, far: 2000.0, ..default() }),
        Transform::from_xyz(0.0, 20.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
        MainCamera,
        IsDefaultUiCamera,
    ));
    // Physically based light: real sky, real exposure, film-like response.
    cam.insert((
        AtmosphereSettings::default(),
        AtmosphereEnvironmentMapLight::default(),
        Exposure { ev100: 13.6 },
        Tonemapping::AgX,
        ColorGrading { global: ColorGradingGlobal { post_saturation: 1.1, ..default() }, ..default() },
        Bloom { intensity: 0.06, ..Bloom::NATURAL },
        Msaa::Off,
        TemporalAntiAliasing::default(),
        ScreenSpaceAmbientOcclusion::default(),
    ));
    if args.screenshot.is_some() || args.playtest.is_some() {
        let image = Image::new_target_texture(SHOT_SIZE.0, SHOT_SIZE.1, TextureFormat::Rgba8UnormSrgb, None);
        let handle = images.add(image);
        cam.insert(RenderTarget::Image(handle.clone().into()));
        commands.insert_resource(ShotTarget(handle));
    }
}

fn kick_off(mut commands: Commands, args: Res<Args>, icons: Res<assets::Icons>, map: Res<GameMapRes>, mut new_game: MessageWriter<NewGame>) {
    if args.playtest.is_some() || args.faction.is_none() && args.screenshot.is_none() {
        ui::open_picker(&mut commands, &icons);
    }
    new_game.write(NewGame { seed: map.0.seed });
}

#[allow(clippy::too_many_arguments)]
fn start_new_game(
    mut commands: Commands,
    mut events: MessageReader<NewGame>,
    args: Res<Args>,
    old: Query<Entity, With<MapEntity>>,
    (models, surfaces, textures): (Res<Models>, Res<Surfaces>, Res<GroundTextures>),
    (mut tech, base_tech, player): (ResMut<TechTree>, Res<research::BaseTech>, Res<faction::Player>),
    minimap: Res<ui::MinimapImage>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut grounds: ResMut<Assets<TerrainMaterial>>,
    mut waters: ResMut<Assets<WaterMaterial>>,
    mut rig: ResMut<CameraRig>,
    mut toast: ResMut<Toast>,
    mut mode: ResMut<Mode>,
) {
    let Some(ev) = events.read().last() else { return };
    *tech = base_tech.0.clone(); // research starts over
    for e in &old {
        commands.entity(e).despawn();
    }
    let map = GameMap::generate(MapSettings { biome: args.biome, ..MapSettings::new(ev.seed) });
    info!("new game: seed {}, {} biome, start {:?}", map.seed, map.biome.name(), map.start);

    terrain::tint_surfaces(map.biome, &surfaces, &mut materials);
    let props = terrain::spawn_terrain(
        &mut commands, &map, &mut meshes, &mut images, &mut grounds, &mut waters, &textures, &models, &surfaces,
    );
    commands.insert_resource(props);
    commands.insert_resource(Occupancy::default());
    commands.insert_resource(Economy { stock: tech.start, energy_cap: tech.start.energy, power: 1.0, ..default() });
    commands.insert_resource(args.time.map_or_else(Clock::default, |day| Clock { day, days: 1 }));
    *mode = Mode::Normal;

    let mcv = spawn_unit(&mut commands, &models, &map, &tech, player.faction, "mcv", map.start);
    commands.entity(mcv).insert(Selected);

    if let Some(mut img) = images.get_mut(&minimap.0) {
        *img = ui::minimap_image(&map);
    }
    *rig = CameraRig { focus: map.on_ground(map.start), yaw: 0.35, ..default() };
    if let Some(zoom) = args.zoom {
        rig.distance = zoom;
    }
    toast.show(WELCOME);
    commands.insert_resource(GameMapRes(map));
}

// --- offscreen screenshot ------------------------------------------------------------

#[derive(Resource)]
struct ShotTarget(Handle<Image>);

/// Frames to let the sky, exposure and anti-aliasing settle.
const SETTLE: u32 = 90;

fn take_screenshot(
    mut commands: Commands,
    args: Res<Args>,
    curtain: Query<(), With<ui::Curtain>>,
    target: Res<ShotTarget>,
    (mut frame, mut sent): (Local<u32>, Local<bool>),
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(path) = args.screenshot.clone() else { return };
    if !curtain.is_empty() {
        if time.elapsed_secs() > 60.0 {
            error!("assets never finished loading");
            exit.write(AppExit::error());
        }
        return;
    }
    *frame += 1;
    if *frame >= SETTLE && !std::mem::replace(&mut *sent, true) {
        commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(path)).observe(
            |_: On<bevy::render::view::screenshot::ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::Success);
            },
        );
    }
}
