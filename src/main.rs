//! Hardline: a real-time hex-grid strategy prototype.
//!
//! cargo run                               (start screen)
//! cargo run -- --faction alliance         (straight into a match alone)
//! cargo run -- --map-preview map.png      (CPU only, no window)
//! cargo run -- --screenshot shot.png      (offscreen render)
//! cargo run -- --playtest DIR             (scripted end-to-end run)

// No console beside the game on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod beasts;
mod camera;
mod combat;
mod construct;
mod doom;
mod drone;
mod faction;
mod fog;
mod fx;
mod game;
mod input;
mod lighting;
mod men;
mod menu;
mod options;
mod mixer;
mod play;
mod playtest;
mod posts;
mod ragdoll;
mod relay;
mod settings;
mod show;
mod skin;
mod sound;
mod terrain;
mod textures;
mod towns;
mod trees;
mod ui;
mod units;
mod voices;
mod weather;
mod wrecks;

// The rules, shared with the server and the headless client.
use hardline_sim::texts::text;
use hardline_sim::{economy, ground, hex, map, tech};

use assets::{GroundTextures, Models, Surfaces};
use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::{Exposure, RenderTarget};
#[cfg(not(target_os = "macos"))]
use bevy::ecs::system::NonSendMarker;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{AtmosphereEnvironmentMapLight, DirectionalLightShadowMap};
use bevy::pbr::{AtmosphereSettings, MaterialPlugin};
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
use game::*;
use lighting::Clock;
use fog::Fog;
use map::{Biome, MapInfo};
use menu::Screen;
use play::{Game, playing, showing};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use terrain::{TerrainMaterial, WaterMaterial};

/// How many shaders are still compiling, shared by the main and render worlds.
#[derive(Resource, Clone, Default)]
pub struct Compiling(Arc<AtomicUsize>);

fn count_compiling(cache: Res<PipelineCache>, compiling: Res<Compiling>) {
    compiling.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
}

/// Lift the loading screen once there is something to see: the start screen, or
/// a world that can be drawn.
fn lift_curtain(
    mut commands: Commands,
    compiling: Res<Compiling>,
    screen: Res<Screen>,
    world: Res<World3d>,
    curtain: Query<Entity, With<ui::Curtain>>,
    game: Option<Res<Game>>,
    mut toast: ResMut<Toast>,
    mut ready: Local<u32>,
) {
    let there = *world == World3d::There && compiling.0.load(Ordering::Relaxed) == 0;
    *ready = if *screen == Screen::Menu || there { *ready + 1 } else { 0 };
    // New pipelines can be asked for a frame or two after the last ones finish.
    if *ready > 15 {
        *ready = 0;
        for e in &curtain {
            commands.entity(e).despawn();
            if game.as_ref().is_none_or(|g| !g.watching()) {
                toast.show(text("hud.welcome"));
            }
        }
    }
}

/// Everything that belongs to one map; despawned with it.
#[derive(Component)]
pub struct MapEntity;

/// Build the world of the session there is.
#[derive(Message)]
pub struct NewWorld;

/// How far the world of the session is. The menu and the lobby do without.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum World3d {
    #[default]
    None,
    /// Frames left for the loading screen to appear, as nothing moves after that.
    Soon(u8),
    There,
}

fn world_there(world: Res<World3d>) -> bool {
    *world == World3d::There
}

/// Build the world once the match begins.
fn begin_world(
    mut commands: Commands,
    game: Option<Res<Game>>,
    mut world: ResMut<World3d>,
    mut new: MessageWriter<NewWorld>,
    curtain: Query<(), With<ui::Curtain>>,
) {
    let Some(game) = game.filter(|g| g.lobby.is_none()) else { return };
    let show = game.is_show();
    match *world {
        World3d::None => {
            // Behind the menu it comes in quietly.
            if curtain.is_empty() && !show {
                ui::curtain(&mut commands, text("hud.loading"));
            }
            *world = World3d::Soon(3);
        }
        World3d::Soon(0) => drop(new.write(NewWorld)),
        World3d::Soon(n) => *world = World3d::Soon(n - 1),
        World3d::There => {}
    }
}

/// The match was left: clear everything away.
#[derive(Message)]
pub struct WorldGone;

#[derive(Resource, Clone, Default)]
struct Args {
    seed: Option<String>,
    biome: Option<Biome>,
    /// How many are to play on the map.
    players: u8,
    /// What it takes to win.
    mode: hardline_sim::landmark::Mode,
    screenshot: Option<String>,
    playtest: Option<String>,
    /// Play through the military units instead of the economy.
    playtest_units: bool,
    /// Or research at the academy.
    playtest_research: bool,
    /// Or defend a turret and a nest.
    playtest_battle: bool,
    playtest_infantry: bool,
    /// Scenes with the second and third tier of infantry.
    playtest_elites: bool,
    /// The same with defences and ships.
    playtest_forces: bool,
    /// And with aircraft.
    playtest_wings: bool,
    /// And with vehicles.
    playtest_wheels: bool,
    /// And with super weapons and what is left of things.
    playtest_doom: bool,
    /// Or capture everything there is, and drop an EMP bomb.
    playtest_posts: bool,
    /// Or take a house and hold it.
    playtest_town: bool,
    /// Or look at the start screen and the war behind it.
    playtest_title: bool,
    /// Or watch the sky: nightfall, sunrise and a storm.
    playtest_sky: bool,
    map_preview: Option<String>,
    /// Goes straight into practice.
    faction: Option<faction::Faction>,
    /// For playing online.
    server: Option<String>,
    index: Option<String>,
    join: Option<String>,
    watch: Option<String>,
    name: Option<String>,
    /// Playtest against another player on `server`.
    playtest_online: bool,
    /// Playtest hosting a match.
    playtest_lan: bool,
    /// The same, with an ally and two enemies.
    playtest_teams: bool,
    /// Time of day and camera distance for screenshots.
    time: Option<f32>,
    zoom: Option<f32>,
    /// Where to look at: a place like 12,30, or some `ramp`, `coast` or `house`. Shows it without fog.
    at: Option<String>,
    /// A small, rough screenshot, for machines without a graphics card.
    quick: bool,
    /// Every picture of the battle behind the start screen goes into this directory,
    /// with what is to be heard: so many seconds of it.
    film: Option<String>,
    seconds: f32,
    /// Print frame and GPU pass timings.
    timings: bool,
}

const SHOT_SIZE: (u32, u32) = (1600, 900);

fn parse_args() -> Args {
    let mut args = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--seed" => args.seed = it.next(),
            "--biome" => {
                args.biome = it.next().and_then(|s| {
                    Biome::ALL.into_iter().find(|b| b.name().eq_ignore_ascii_case(&s))
                })
            }
            "--players" => args.players = it.next().and_then(|s| s.parse().ok()).unwrap_or(2),
            "--mode" => args.mode = it.next().and_then(|s| hardline_sim::landmark::Mode::parse(&s)).unwrap_or_default(),
            "--faction" => args.faction = it.next().and_then(|s| faction::Faction::parse(&s)),
            "--screenshot" => args.screenshot = it.next(),
            "--playtest" => args.playtest = it.next(),
            "--units" => args.playtest_units = true,
            "--research" => args.playtest_research = true,
            "--battle" => args.playtest_battle = true,
            "--infantry" => args.playtest_infantry = true,
            "--elites" => args.playtest_elites = true,
            "--forces" => args.playtest_forces = true,
            "--wings" => args.playtest_wings = true,
            "--wheels" => args.playtest_wheels = true,
            "--territory" => args.playtest_posts = true,
            "--doom" => args.playtest_doom = true,
            "--town" => args.playtest_town = true,
            "--sky" => args.playtest_sky = true,
            "--online" => args.playtest_online = true,
            "--lan" => args.playtest_lan = true,
            "--teams" => (args.playtest_lan, args.playtest_teams) = (true, true),
            "--title" => args.playtest_title = true,
            "--server" => args.server = it.next(),
            "--index" => args.index = it.next(),
            "--join" => args.join = it.next(),
            "--watch" => args.watch = it.next(),
            "--name" => args.name = it.next(),
            "--timings" => args.timings = true,
            "--film" => args.film = it.next(),
            "--seconds" => args.seconds = it.next().and_then(|s| s.parse().ok()).unwrap_or(0.0),
            "--time" => args.time = it.next().and_then(|s| s.parse().ok()),
            "--at" => args.at = it.next(),
            "--zoom" => args.zoom = it.next().and_then(|s| s.parse().ok()),
            "--quick" => args.quick = true,
            "--map-preview" => args.map_preview = it.next(),
            "-h" | "--help" => {
                println!(
                    "hardline [--seed TEXT] [--biome alpine|desert|tundra|moon|city] [--players N] [--mode conquest|territory] [--faction alliance|federation]\n\
                     \x20        [--name NAME] [--server ADDRESS [--join CODE | --watch CODE]] [--index URL]\n\
                     \x20        [--map-preview out.png] [--playtest dir [--units | --research | --battle | --infantry | --elites | --forces | --wings | --wheels | --doom | --town | --sky | --title | --lan | --teams | --online --server ADDRESS]]\n\
                     \x20        [--screenshot out.png [--time 0..1] [--zoom 7..70] [--at Q,R|ramp|coast|house] [--quick]] [--film dir --seconds 20] [--timings]"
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
    if let Ok(file) = std::fs::read_to_string(assets::assets_dir().join("data/texts.ron")) {
        hardline_sim::texts::load(&file).iter().for_each(|wrong| eprintln!("{wrong}"));
    }

    if let Some(path) = &args.map_preview {
        let (info, map) = MapInfo::generate(args.seed.as_deref(), args.biome, map::Size::with_room(args.players));
        let (w, h) = (900, 900);
        let img = image::RgbaImage::from_raw(w, h, map.to_rgba(w, h)).unwrap();
        img.save(path).expect("write preview");
        println!(
            "seed {}: {} map, starts at {:?}, {} drivable tiles from start -> {path}",
            info.seed,
            map.biome.name(),
            map.starts,
            map.reachable(map.start()).len()
        );
        return AppExit::Success;
    }

    let headless = args.screenshot.is_some() || args.playtest.is_some() || args.film.is_some();
    let mut app = App::new();
    let asset_plugin = AssetPlugin { file_path: assets::assets_dir().to_string_lossy().into_owned(), ..default() };
    if headless {
        app.add_plugins(
            DefaultPlugins
                .set(asset_plugin)
                .set(WindowPlugin { primary_window: None, exit_condition: bevy::window::ExitCondition::DontExit, close_when_requested: false, ..default() })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_secs_f64(1.0 / 60.0)));
    } else {
        let (mode, present_mode) = options::Options::new(&args).window();
        app.add_plugins(DefaultPlugins.set(asset_plugin).set(WindowPlugin {
            primary_window: Some(Window {
                title: "Hardline".into(),
                mode,
                present_mode,
                resolution: WindowResolution::new(1600, 900),
                ..default()
            }),
            // See `menu::close_window`.
            close_when_requested: false,
            ..default()
        }));
    }

    app.add_plugins((MaterialPlugin::<TerrainMaterial>::default(), MaterialPlugin::<WaterMaterial>::default()))
        .insert_resource(ClearColor(Color::BLACK))
        // The sky lights the scene; no flat ambient term.
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(DirectionalLightShadowMap { size: if args.quick { 512 } else { 4096 } })
        .insert_resource(menu::Setup::new(&args))
        .insert_resource(args.clone())
        .insert_resource(play::Pace(1.0))
        .init_resource::<Screen>()
        .init_resource::<World3d>()
        .init_resource::<menu::Front>()
        .init_resource::<menu::Hosting>()
        .init_resource::<menu::Overlay>()
        .init_resource::<menu::Servers>()
        .init_resource::<menu::Opening>()
        .init_resource::<show::Stage>()
        .init_resource::<play::Entities>()
        .init_resource::<play::Beat>()
        .init_resource::<play::Pending>()
        .init_resource::<fog::Dim>()
        .init_resource::<CameraRig>()
        .init_resource::<Clock>()
        .init_resource::<Mode>()
        .init_resource::<Toast>()
        .init_resource::<PlacementHint>()
        .init_resource::<UiActions>()
        .init_resource::<Tab>()
        .init_resource::<MenuOpen>()
        .init_resource::<terrain::Dug>()
        .init_resource::<terrain::Props>()
        .init_resource::<trees::Cleared>()
        .init_resource::<towns::Ruins>()
        .init_resource::<input::PointerOverUi>()
        .init_resource::<input::HoverHex>()
        .init_resource::<input::DeployHint>()
        .init_resource::<input::DragBox>()
        .add_message::<NewWorld>()
        .add_message::<WorldGone>()
        .add_systems(Startup, (assets::start_loading, skin::load, setup_camera, lighting::spawn_sky, ui::spawn_curtain, show::begin, input::make_cursors, fx::prepare, weather::make_sparks).chain())
        .add_systems(Update, (assets::finish_loading.run_if(resource_exists::<assets::Loading>), menu::kick_off.run_if(resource_added::<Models>)).chain().before(Pages))
        // Outside of a match, and into one.
        .add_systems(
            Update,
            (
                (menu::go_back, menu::type_text, menu::close_window).chain(),
                menu::choose,
                menu::receive_session,
                show::come_and_go,
                input::drop_hint.run_if(not(playing)),
                begin_world,
                clear_world,
                new_world,
                fx::settle,
                (menu::set_screen, show::unveil).chain(),
                menu::look_for_servers,
                (menu::build_pages, ui::build_hud.run_if(resource_changed::<Screen>), (menu::light_buttons, skin::dress).chain()),
            )
                .chain()
                .in_set(Pages)
                .run_if(resource_exists::<Models>),
        )
        // The match itself, or its lobby.
        .add_systems(
            Update,
            (
                input::update_pointer_over_ui,
                (camera::camera_controls.run_if(playing), show::fly.run_if(showing), camera::apply_camera).chain().run_if(world_there),
                (input::update_hover_hex, input::hint_deploy, input::keyboard_input, input::mouse_input, open_tab, handle_ui_actions).chain().run_if(playing.and_then(world_there)),
                play::run_session,
                (play::look_at_start, play::show_events, play::mirror, construct::raise, dress_parts, men::rehearse).chain().run_if(world_there),
                ((units::move_units, units::join_walls, units::open_walls, units::leave_traces, trees::push_trees, towns::fall_in, towns::smoulder).chain(), units::turn_turrets, units::turn_gunners, (units::animate_parts, units::roll_wheels), (weather::turn_sails, weather::strike, weather::fade_bolts, weather::let_it_rain).chain(), (men::animate_men, towns::go_indoors).chain(), (men::move_corpses, beasts::move_carcasses, beasts::animate_beasts).chain(), relay::update_beams, relay::animate_beams, drone::aim_beams, (doom::ready_weapons, doom::fly, doom::drop_bombs, doom::glow_on, wrecks::show_wrecks, (posts::show_posts, posts::mark_posts, posts::spark_stunned).chain()).chain(), (combat::fly_tracers, combat::fall_down, combat::smoulder, fx::advance, fx::draw).chain()).chain().run_if(world_there),
                (sync_selection_rings, update_ghost, (draw_overlays, towns::mark_houses, towns::show_damage), units::draw_supply, combat::mark_targets, doom::mark_strikes).run_if(playing.and_then(world_there)),
                (terrain::fade_grid, terrain::redraw_levelled, terrain::fade_ore, fog::update_fog, lighting::light_the_scene).run_if(world_there),
                (fog::draw_lobby_map, fog::draw_minimap).chain().run_if(not(showing)),
                (
                    ui::update_hud,
                    ui::update_roster,
                    (ui::update_side_panel, ui::update_tooltip, ui::update_amounts).chain(),
                    ui::update_pointer_note,
                    (ui::update_drag_box, ui::scroll_menu),
                    ui::update_minimap_marker,
                    tick_toast,
                    (relay::label_offline, doom::label_charge, posts::label_posts.run_if(playing), (posts::show_score, posts::update_score).chain()),
                    units::show_bars,
                )
                    .run_if(playing.and_then(world_there)),
            )
                .chain()
                .after(Pages)
                .run_if(resource_exists::<Models>.and_then(resource_exists::<Game>)),
        );

    app.add_plugins((sound::plugin, options::plugin));
    #[cfg(not(target_os = "macos"))]
    app.add_systems(Update, set_window_icon);
    if args.timings {
        app.add_plugins((
            bevy::diagnostic::FrameTimeDiagnosticsPlugin::default(),
            bevy::render::diagnostic::RenderDiagnosticsPlugin,
            bevy::diagnostic::LogDiagnosticsPlugin::default(),
        ));
    }
    let compiling = Compiling::default();
    app.insert_resource(compiling.clone())
        .add_systems(Update, lift_curtain.after(Pages).run_if(any_with_component::<ui::Curtain>));
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(compiling).add_systems(Render, count_compiling);
    }
    if let Some(dir) = &args.film {
        std::fs::create_dir_all(dir).expect("create the directory for the film");
        app.add_systems(Update, show::film.after(Pages).run_if(resource_exists::<Models>));
    } else if let Some(dir) = &args.playtest {
        std::fs::create_dir_all(dir).expect("create playtest directory");
        if args.playtest_title {
            app.add_systems(Update, show::rehearse.after(Pages).run_if(resource_exists::<Models>));
        } else {
            app.add_plugins(playtest::plugin);
        }
    } else if headless {
        app.add_systems(Update, take_screenshot.after(play::mirror).before(fog::update_fog));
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
    ));
    if args.screenshot.is_some() || args.playtest.is_some() || args.film.is_some() {
        let shrink = if args.quick { 2 } else { 1 };
        let image = Image::new_target_texture(SHOT_SIZE.0 / shrink, SHOT_SIZE.1 / shrink, TextureFormat::Rgba8UnormSrgb, None);
        let handle = images.add(image);
        cam.insert(RenderTarget::Image(handle.clone().into()));
        commands.insert_resource(ShotTarget(handle));
    }
}

/// Give the window its icon, once it is there.
#[cfg(not(target_os = "macos"))]
fn set_window_icon(windows: Query<Entity, With<bevy::window::PrimaryWindow>>, _main_thread: NonSendMarker, mut done: Local<bool>) {
    let Ok(window) = windows.single() else { return };
    if *done {
        return;
    }
    bevy::winit::WINIT_WINDOWS.with_borrow(|all| {
        let Some(window) = all.get_window(window) else { return };
        *done = true;
        let picture = image::load_from_memory(include_bytes!("../packaging/icon-64.png")).expect("the icon is a picture").into_rgba8();
        let (w, h) = picture.dimensions();
        window.set_window_icon(winit::window::Icon::from_rgba(picture.into_raw(), w, h).ok());
    });
}

/// The systems that get the player into a match and out of it.
#[derive(SystemSet, Clone, Debug, Hash, PartialEq, Eq)]
struct Pages;

/// Put away the old world, when the match was left or there is another.
fn clear_world(
    mut commands: Commands,
    mut gone: MessageReader<WorldGone>,
    mut new: MessageReader<NewWorld>,
    old: Query<Entity, With<MapEntity>>,
) {
    if gone.read().count() + new.read().count() == 0 {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    commands.insert_resource(play::Entities::default());
    commands.insert_resource(play::Beat::default());
    commands.insert_resource(play::Pending::default());
    commands.insert_resource(fog::Dim::default());
    commands.insert_resource(Mode::default());
    commands.insert_resource(terrain::Props::default());
    commands.insert_resource(trees::Cleared::default());
    commands.insert_resource(towns::Ruins::default());
    commands.insert_resource(Clock::default());
    commands.insert_resource(World3d::None);
}

#[allow(clippy::too_many_arguments)]
fn new_world(
    mut commands: Commands,
    mut events: MessageReader<NewWorld>,
    args: Res<Args>,
    game: Option<Res<Game>>,
    (models, surfaces, textures): (Res<Models>, Res<Surfaces>, Res<GroundTextures>),
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut grounds: ResMut<Assets<TerrainMaterial>>,
    mut waters: ResMut<Assets<WaterMaterial>>,
    mut toast: ResMut<Toast>,
) {
    if events.read().count() == 0 {
        return;
    }
    let Some(game) = game else { return };
    let map = &game.map;
    terrain::tint_surfaces(map.biome, &surfaces, &mut materials);
    let fog = Fog::new(map, &mut images);
    let props = terrain::spawn_terrain(
        &mut commands, map, &mut meshes, &mut images, &mut grounds, &mut waters, &textures, &models, &surfaces, &fog.image,
    );
    commands.insert_resource(props);
    commands.insert_resource(fog);
    commands.insert_resource(World3d::There);
    let mut rig = CameraRig { yaw: 0.35, ..default() };
    if let Some(zoom) = args.zoom {
        rig.distance = zoom;
    }
    commands.insert_resource(rig);
    toast.show(if game.watching() { text("hud.welcome_watching") } else { text("hud.welcome") });
}

// --- offscreen screenshot ------------------------------------------------------------

#[derive(Resource)]
struct ShotTarget(Handle<Image>);

/// Frames to let the sky, exposure and anti-aliasing settle.
const SETTLE: u32 = 90;

/// The first place of that kind, counted from the middle of the map.
fn spot(map: &map::GameMap, at: &str) -> Option<hex::Hex> {
    if let Some((q, r)) = at.split_once(',') {
        return Some(hex::Hex::new(q.trim().parse().ok()?, r.trim().parse().ok()?));
    }
    let fits = |h: hex::Hex, t: &map::Tile| match at {
        "ramp" => t.ramp,
        "coast" => t.high && h.neighbors().any(|n| map.get(n).is_some_and(|t| t.terrain.is_water())),
        "ruin" => t.terrain == map::Terrain::Ruin,
        _ => t.terrain == map::Terrain::House,
    };
    map.iter().filter(|(h, t)| fits(*h, t)).min_by_key(|(h, _)| h.distance(hex::Hex::from_plane(map.center()))).map(|t| t.0)
}

fn take_screenshot(
    mut commands: Commands,
    args: Res<Args>,
    curtain: Query<(), With<ui::Curtain>>,
    target: Res<ShotTarget>,
    (mut frame, mut sent): (Local<u32>, Local<bool>),
    time: Res<Time<Real>>,
    mut exit: MessageWriter<AppExit>,
    game: Option<ResMut<play::Game>>,
    mut rig: ResMut<CameraRig>,
) {
    let Some(path) = args.screenshot.clone() else { return };
    if let Some(mut game) = game
        && let Some(at) = args.at.as_deref().and_then(|at| spot(&game.map, at))
    {
        game.sight = hardline_sim::view::Sight::all(&game.map);
        rig.focus = game.map.on_ground(at);
    }
    if !curtain.is_empty() {
        if time.elapsed_secs() > if args.quick { 600.0 } else { 60.0 } {
            error!("assets never finished loading");
            exit.write(AppExit::error());
        }
        return;
    }
    *frame += 1;
    if *frame >= if args.quick { 5 } else { SETTLE } && !std::mem::replace(&mut *sent, true) {
        commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(path)).observe(
            |_: On<bevy::render::view::screenshot::ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
                exit.write(AppExit::Success);
            },
        );
    }
}
