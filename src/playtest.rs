//! Scripted playtest: `hardline --playtest DIR`.
//!
//! Plays the v1 loop offscreen through synthetic mouse and keyboard input, so
//! it exercises the same picking, HUD and rules code a player does: select the
//! MCV, drive it, deploy it, build a drone, have it build the whole steel chain,
//! build and box-select a second drone, fly over water, sit through a night and
//! start a new map. It begins on the start screen and goes through the lobby.
//! With `--units` it is given plenty of resources instead, and
//! builds each military factory, a unit from each, drives them about and fires
//! their weapons, reloads at a supply depot and razes the depot and the hub.
//! With `--research` it builds an academy and tries out what that unlocks. With
//! `--battle` it puts riflemen in a nest beside a turret, sets their stance and
//! has an enemy tank drive up. With `--town` riflemen take a house and hold it.
//! With `--sky` it watches nightfall, sunrise and a storm over a small base.
//! With `--elites` it looks at the better infantry in small scenes, one after the
//! other; with `--forces` at defences and ships, after it has built a wall, and in
//! the end takes a rifleman on board and puts him ashore. `--wings` does so with
//! aircraft and `--wheels` with vehicles.
//! With `--infantry` two squads meet in the open:
//! men run, fire standing, kneeling and lying down, fall and fade away. With
//! `--online` it opens a match on `--server`, where a second player joins it,
//! drives into its base and is shot. With `--lan` it hosts a match itself, is
//! found by a second player, starts alone and goes back to the title. Saves screenshots into DIR and exits
//! non-zero if any step fails or the whole run takes too long.

use crate::camera::{CameraRig, MainCamera, ray_to_ground};
use crate::faction::Faction;
use crate::game::*;
use crate::hex::Hex;
use crate::map::MapInfo;
use crate::input::{DeployHint, HoverHex};
use crate::lighting::Clock;
use crate::men::{Act, Corpse, Man};
use crate::menu::{Choice, Field, Front, Overlay, Screen, Servers};
use crate::options::Options;
use crate::play::{Entities, Game, Pace};
use crate::tech::{TechTree, UnitDef};
use crate::terrain::Props;
use crate::towns;
use crate::weather::{Bolt, Sparks};
use crate::ui::UiButton;
use crate::{Args, SHOT_SIZE, ShotTarget};
use bevy::camera::{NormalizedRenderTarget, RenderTarget};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::ui::UiGlobalTransform;
use bevy::window::{PrimaryWindow, WindowCloseRequested, WindowResolution};
use hardline_client::{Form, Seat, Session, find_match, open_in_background};
use hardline_sim::economy::Stock;
use hardline_sim::pathfind::find_path;
use hardline_sim::sites::{can_afford, check_site, ore_near};
use hardline_sim::proto::Command;
use hardline_sim::rules::Match;
use hardline_sim::units::{Kind, Stance};
use hardline_sim::view::{BuildingView, Orders, Outcome, Target, UnitView};
use std::collections::{HashSet, VecDeque};
use std::sync::LazyLock;
use std::sync::Mutex;
use std::sync::mpsc::Receiver;
use std::time::Duration;

const SPEED: f32 = 10.0;
/// Seconds a playtest may take. `PLAYTEST_LIMIT` is for slow machines.
static TIME_LIMIT: LazyLock<f32> = LazyLock::new(|| std::env::var("PLAYTEST_LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(90.0));
/// Each side has a power building of its own.
const BUILD_ORDER: [[&str; 7]; 2] = [
    ["windmill", "windmill", "relay", "windmill", "pump", "mine", "steelworks"],
    ["tesla", "tesla", "relay", "tesla", "pump", "mine", "steelworks"],
];
const UNIT_ORDER: &[&str] = &["pump", "mine", "steelworks", "barracks", "factory", "aircraft_factory", "shipyard", "depot"];
const RESEARCH_ORDER: &[&str] = &["pump", "mine", "steelworks", "barracks", "factory", "academy"];
const BATTLE_ORDER: &[&str] = &["barracks", "launcher", "nest"];
const STUDIES: [&str; 4] = ["armour", "tank_design", "rounds", "furnaces"];
/// Factories, what they make, and names for the pictures.
const TROOPS: [(&str, &str, &str, &str); 6] = [
    ("barracks", "marine", "u1-marine", "f1-marine"),
    ("factory", "atv", "u2-atv", "f2-atv"),
    ("shipyard", "frigate", "u3-frigate", "f3-frigate"),
    ("aircraft_factory", "helix", "u4-helix", "f4-helix"),
    // This one needs research.
    ("factory", "tank", "u5-tank", "f5-tank"),
    ("barracks", "rocketeer", "u6-rocketeer", "f6-rocketeer"),
];
/// This one is put out of relay range on purpose, and the relay post after it
/// has to bring it online.
const CUT_OFF: usize = 1;

enum Op {
    Cursor(Vec2),
    Mouse(MouseButton, ButtonState),
    Key(KeyCode, ButtonState),
    Wheel(f32),
    Type(char),
    Wait(u32),
    Shot(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Menu,
    List,
    NewMatch,
    Hosted,
    Revealed,
    Company,
    /// Three more come, one of them as an ally.
    Crew(usize),
    Asked,
    AloneAgain,
    Exploring,
    Panel,
    Options,
    Leaving,
    Left,
    Title,
    Lobby,
    OtherSide,
    Seeded,
    Random,
    Reseeded,
    Go,
    Load,
    /// What can be captured is, and then a bomber flies.
    Hold(usize),
    Host,
    Await,
    Joined,
    Opened,
    Muster(usize),
    Raised(usize),
    Lure,
    Sighted,
    Shooting,
    Won,
    LockedButton,
    SelectMcv,
    Drive,
    Deploy,
    Ready,
    HubReady,
    PickBuilding(usize),
    Aim(usize),
    PlaceBuilding(usize),
    Built(usize),
    FirstDrone,
    DroneOut,
    /// Shut the pump down: find it, select it, press the button, start it again.
    Switch(usize),
    /// A deposit runs out.
    Dig(usize),
    /// Orders or the menu.
    Sidebar(usize),
    GatherDrones,
    SecondDrone,
    Rollout,
    BoxSelect,
    FlyOut,
    OverWater,
    Night,
    Dark,
    Finish,
    FindFactory(usize),
    Train(usize),
    Trained(usize),
    MarchOut(usize),
    Marching(usize),
    Fire(usize),
    Firing(usize),
    Picture(usize),
    Ceased(usize),
    Hunt,
    Hunting,
    ToDepot,
    Reload,
    Raze(usize),
    Razing(usize),
    Ruin(usize),
    Open(usize),
    Locked,
    WithoutResearch,
    Study(usize),
    Studying(usize),
    Recruit,
    Gather,
    Garrison,
    Inside,
    Stance,
    Defend,
    Squads,
    March,
    Firefight(usize),
    Fallen,
    /// One small scene after the other, for the second and third tier of infantry.
    Scene(usize),
    Watching(usize, usize),
    /// A wall by hand: the tab, the button, three clicks.
    Palisade(usize),
    /// A super weapon by its button, and what it does.
    Launch(usize),
    /// A Scrap Collector is sent to a wreck.
    Scrapping(usize),
    /// A rifleman goes on board, and ashore again.
    Aboard(usize),
    /// The button that makes them land, and take off again.
    Landing(usize, bool),
    Laying(usize),
    Street(usize),
    Occupy,
    Windows,
    Siege(usize),
    Relieved,
    /// Tanks shoot the house next door down.
    Demolition(usize),
    /// Nightfall and sunrise, picture by picture, and then a storm.
    Camp,
    Sky(usize),
    Gathering,
    Storm(usize),
    Clearing,
    StartOver,
    Exit,
}

#[derive(Resource)]
pub struct Playtest {
    step: Step,
    ops: VecDeque<Op>,
    cursor: Vec2,
    target: Hex,
    site: Hex,
    /// The new building has had a moment to join the network.
    settled: bool,
    /// How far the site was while no drone was at it; negative if unknown.
    progress: f32,
    photographed: bool,
    /// The cursor said that a moving MCV can't deploy.
    refused: bool,
    /// The map the practice match began with, and one from a typed seed.
    maps: Vec<MapInfo>,
    /// Stored energy at sunset.
    saved: f32,
    /// Ore to be left around there.
    drain: Option<(Hex, f32)>,
    /// Lowest steel income since the hunt began: reloading eats into it.
    income: f32,
    /// The most there was in that time: it may be in reach of the depot from the start.
    calm: f32,
    /// Playing the units or research scenario, with free resources.
    units: bool,
    research: bool,
    battle: bool,
    infantry: bool,
    elites: bool,
    /// The same way, but with defences and ships.
    forces: bool,
    /// Aircraft; much as with `forces`.
    posts: bool,
    wings: bool,
    wheels: bool,
    doom: bool,
    /// What it looks at, one after the other.
    scenes: &'static [Scene],
    /// Who is to attack what as soon as they see it.
    attacks: Vec<(u8, u32, Target)>,
    town: bool,
    sky: bool,
    /// What the men have been seen doing.
    acts: Vec<Act>,
    /// How many of them are left on each side.
    left: [usize; 2],
    online: bool,
    lan: bool,
    order: &'static [&'static str],
    cut_off: usize,
}

/// The opponent in the online scenario: another session, told what to do in
/// words, like the headless client.
#[derive(Resource, Default)]
struct Rival {
    session: Option<Session>,
    /// More of them, for teams.
    crew: Vec<Session>,
    joining: Option<Mutex<Receiver<Result<Session, String>>>>,
}

impl Rival {
    fn say(&mut self, words: &str) {
        tell(self.session.as_mut().unwrap(), words);
    }
}

fn tell(s: &mut Session, words: &str) {
    let words: Vec<&str> = words.split_whitespace().collect();
    let action = s.interpret(&words).unwrap_or_else(|e| panic!("{words:?}: {e}"));
    s.act(action);
}

fn play_rival(mut rival: ResMut<Rival>) {
    let rival = &mut *rival;
    rival.session.iter_mut().chain(&mut rival.crew).for_each(|s| s.update(0.0));
    let joined = rival.joining.as_ref().and_then(|rx| rx.lock().unwrap().try_recv().ok());
    if let Some(s) = joined {
        rival.session = Some(s.expect("the rival should get in"));
        rival.joining = None;
    }
}

pub fn plugin(app: &mut App) {
    let online = app.world().resource::<Args>().playtest_online;
    let lan = app.world().resource::<Args>().playtest_lan;
    let research = app.world().resource::<Args>().playtest_research;
    let side = app.world().resource::<Args>().faction.unwrap_or_default();
    let battle = app.world().resource::<Args>().playtest_battle;
    let wings = app.world().resource::<Args>().playtest_wings;
    let wheels = app.world().resource::<Args>().playtest_wheels;
    let doom = app.world().resource::<Args>().playtest_doom;
    let forces = app.world().resource::<Args>().playtest_forces || wings || wheels || doom;
    let scenes = scenes(app.world().resource::<Args>().faction.unwrap_or_default(), forces, wings, wheels, doom);
    let units = app.world().resource::<Args>().playtest_units || research || battle;
    app.insert_resource(Playtest {
        step: Step::Menu,
        ops: VecDeque::new(),
        cursor: Vec2::splat(400.0),
        target: Hex::default(),
        site: Hex::default(),
        settled: false,
        progress: -1.0,
        photographed: false,
        refused: false,
        maps: vec![],
        saved: 0.0,
        drain: None,
        income: f32::MAX,
        calm: f32::MIN,
        units,
        research,
        battle,
        infantry: app.world().resource::<Args>().playtest_infantry,
        attacks: vec![],
        elites: app.world().resource::<Args>().playtest_elites || forces,
        forces,
        posts: app.world().resource::<Args>().playtest_posts,
        wings,
        wheels,
        doom,
        scenes,
        town: app.world().resource::<Args>().playtest_town,
        sky: app.world().resource::<Args>().playtest_sky,
        acts: vec![],
        left: [SQUAD; 2],
        online,
        lan,
        order: if battle { BATTLE_ORDER } else if research { RESEARCH_ORDER } else if units { UNIT_ORDER } else { &BUILD_ORDER[(side == Faction::StarFederation) as usize] },
        cut_off: if units { usize::MAX - 1 } else { CUT_OFF },
    })
    .insert_resource(Pace(if online || lan { 1.0 } else { SPEED }))
    .init_resource::<Rival>()
    // No screenshot shows the cursors.
    .add_systems(Startup, |args: Res<Args>| {
        for (blocked, name) in [(false, "cursor-deploy"), (true, "cursor-blocked")] {
            let path = std::path::Path::new(args.playtest.as_deref().unwrap_or(".")).join(format!("{name}.png"));
            let side = crate::input::CURSOR;
            image::save_buffer(path, &crate::input::deploy_picture(blocked), side, side, image::ColorType::Rgba8).expect("save the cursor");
        }
    })
    .add_systems(Startup, |mut commands: Commands, mut time: ResMut<Time<Virtual>>| {
        // A window entity with no real window behind it: holds the cursor.
        commands.spawn((
            Window { resolution: WindowResolution::new(SHOT_SIZE.0, SHOT_SIZE.1), focused: true, ..default() },
            PrimaryWindow,
        ));
        time.set_max_delta(Duration::from_millis(500));
    })
    .add_systems(First, (play_ops, play_rival))
    .add_systems(Last, direct.run_if(not(any_with_component::<crate::ui::Curtain>)));
}

/// Feed one queued input operation per frame into Bevy's input messages.
fn play_ops(
    mut commands: Commands,
    mut pt: ResMut<Playtest>,
    args: Res<Args>,
    target: Res<ShotTarget>,
    mut window: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut mouse: MessageWriter<MouseButtonInput>,
    mut keyboard: MessageWriter<KeyboardInput>,
    mut pointer: MessageWriter<PointerInput>,
    mut wheel: MessageWriter<MouseWheel>,
) {
    let Ok((win, mut window)) = window.single_mut() else { return };
    let Some(op) = pt.ops.pop_front() else { return };
    let render_target = RenderTarget::Image(target.0.clone().into());
    let NormalizedRenderTarget::Image(image) = render_target.normalize(None).unwrap() else { return };
    let mut point = |position: Vec2, action: PointerAction| {
        let location = Location { target: NormalizedRenderTarget::Image(image.clone()), position };
        pointer.write(PointerInput { pointer_id: PointerId::Mouse, location, action });
    };
    match op {
        Op::Cursor(p) => {
            window.set_cursor_position(Some(p));
            point(p, PointerAction::Move { delta: p - pt.cursor });
            pt.cursor = p;
        }
        Op::Mouse(button, state) => {
            mouse.write(MouseButtonInput { button, state, window: win });
            let b = if button == MouseButton::Left { PointerButton::Primary } else { PointerButton::Secondary };
            let action = if state == ButtonState::Pressed { PointerAction::Press(b) } else { PointerAction::Release(b) };
            point(pt.cursor, action);
        }
        Op::Key(key_code, state) => {
            let logical_key = Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified);
            keyboard.write(KeyboardInput { key_code, logical_key, state, text: None, repeat: false, window: win });
        }
        Op::Wheel(y) => {
            wheel.write(MouseWheel { unit: MouseScrollUnit::Line, x: 0.0, y, window: win, phase: TouchPhase::Moved });
        }
        Op::Type(c) => {
            keyboard.write(KeyboardInput {
                key_code: KeyCode::Unidentified(bevy::input::keyboard::NativeKeyCode::Unidentified),
                logical_key: Key::Character(c.to_string().into()),
                state: ButtonState::Pressed,
                text: Some(c.to_string().into()),
                repeat: false,
                window: win,
            });
        }
        Op::Wait(n) if n > 1 => pt.ops.push_front(Op::Wait(n - 1)),
        Op::Wait(_) => {}
        Op::Shot(name) => {
            let path = std::path::Path::new(args.playtest.as_deref().unwrap_or(".")).join(format!("{name}.png"));
            commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(path));
        }
    }
}

impl Playtest {
    fn click(&mut self, at: Vec2, button: MouseButton) {
        self.ops.extend([
            Op::Cursor(at),
            Op::Wait(3),
            Op::Mouse(button, ButtonState::Pressed),
            Op::Wait(2),
            Op::Mouse(button, ButtonState::Released),
            Op::Wait(4),
        ]);
    }

    fn enter_seed(&mut self, at: Vec2, seed: &str) {
        self.click(at, MouseButton::Left);
        self.ops.extend(seed.chars().flat_map(|c| [Op::Type(c), Op::Wait(1)]));
        self.key(KeyCode::Enter);
    }

    fn key(&mut self, key: KeyCode) {
        self.ops.extend([Op::Key(key, ButtonState::Pressed), Op::Wait(2), Op::Key(key, ButtonState::Released), Op::Wait(4)]);
    }
}

/// Give the practice match a second player, then riflemen, then an enemy tank.
fn stage_battle(pt: &mut Playtest, game: &mut Game, side: Faction, other: Faction) {
    let Some(m) = game.practice() else { return };
    let near = |m: &Match, from: i32, kind: Kind| {
        let blocked: HashSet<Hex> = m.occupied.keys().copied().collect();
        let reaches = |h: &Hex| !blocked.contains(h) && find_path(&m.map, kind, &blocked, *h, pt.site).is_some_and(|p| p.last().is_some_and(|e| e.distance(pt.site) <= 1) && p.len() as i32 <= from + 4);
        (from..from + 3).flat_map(|r| pt.site.ring(r)).filter(reaches).collect::<Vec<Hex>>()
    };
    match pt.step {
        Step::Load if m.players.len() == 1 => {
            let starts = m.map.starts.clone();
            *m = Match::new(m.map.clone(), m.players[0].tech.clone(), vec![("Ann".into(), side, starts[0]), ("Bob".into(), other, starts[1])]);
        }
        Step::Recruit if m.units.values().filter(|u| is_rifle(&u.def)).count() == 0 => {
            for h in near(m, 2, Kind::Infantry).into_iter().take(4) {
                m.spawn_unit(0, rifle(side), h);
            }
            // Something for an engineer to do in the meantime, and within reach.
            let hurt = m.buildings.values().find(|b| b.owner == 0 && b.def == "launcher").map_or(pt.site, |b| b.at);
            let free = |h: &Hex| !m.occupied.contains_key(h) && m.map.can_step(Kind::Infantry, *h, *h);
            let beside = hurt.spiral(3).into_iter().chain(near(m, 1, Kind::Infantry)).filter(free).min_by_key(|h| h.distance(hurt)).expect("room for an engineer");
            m.spawn_unit(0, "engineer", beside);
            for b in m.buildings.values_mut().filter(|b| b.owner == 0 && b.def == "launcher") {
                b.health *= 0.4;
            }
        }
        Step::Defend if !m.units.values().any(|u| u.def.ends_with("tank")) && !pt.photographed => {
            let from = near(m, 9, Kind::Vehicle);
            let tank = m.spawn_unit(1, if other == Faction::NeoAlliance { "tank" } else { "heavy_tank" }, *from.first().expect("a way to the nest"));
            m.order(1, &Command::Move { units: vec![tank], to: pt.site }).unwrap();
        }
        _ => {}
    }
}

/// How many men there are on each side of the infantry's fight, and what.
const SQUAD: usize = 8;

fn squad(side: Faction) -> [&'static str; SQUAD] {
    match side {
        Faction::NeoAlliance => ["marine", "marine", "rocketeer", "sergeant", "marine", "marine", "rocketeer", "marine"],
        Faction::StarFederation => ["conscript", "conscript", "grenadier", "flak", "grenadier", "conscript", "conscript", "grenadier"],
    }
}

/// The unit both sides know as their simplest.
fn rifle(side: Faction) -> &'static str {
    squad(side)[0]
}

fn is_rifle(def: &str) -> bool {
    Faction::ALL.into_iter().any(|f| rifle(f) == def)
}

/// Two players and nothing but open ground: a squad each, then have them meet.
fn stage_firefight(pt: &mut Playtest, game: &mut Game, side: Faction, other: Faction) {
    let Some(m) = game.practice() else { return };
    match pt.step {
        Step::Load if m.players.len() == 1 => {
            let starts = m.map.starts.clone();
            *m = Match::new(m.map.clone(), m.players[0].tech.clone(), vec![("Ann".into(), side, starts[0]), ("Bob".into(), other, starts[1])]);
        }
        Step::Squads if m.units.len() == 2 => {
            let open = |h: &Hex| (0..=5).flat_map(|r| h.ring(r)).filter(|h| m.map.get(*h).is_some_and(|t| t.terrain.buildable())).count();
            let all: Vec<Hex> = (6..22).flat_map(|r| m.map.starts[0].ring(r)).collect();
            pt.site = all.into_iter().max_by_key(open).unwrap();
            let middle = pt.site.to_plane();
            for (who, way) in [(0, -1.0), (1, 1.0)] {
                for (i, def) in squad([side, other][who as usize]).into_iter().enumerate() {
                    let at = middle + Vec2::new(way * (6.4 + (i % 2) as f32 * 1.4), i as f32 * 1.1 - 3.8);
                    let id = m.spawn_unit(who, def, Hex::from_plane(at));
                    m.order(who, &Command::Stance { units: vec![id], stance: Stance::CeaseFire }).unwrap();
                    // Some are veterans already, for the pictures.
                    let u = m.units.get_mut(&id).unwrap();
                    (u.level, u.kills) = (i as u8 % 4, i as u32 % 4 * 10 + 3);
                }
                // Something in the air for the flak.
                if [side, other][who as usize] == Faction::NeoAlliance {
                    let id = m.spawn_unit(who, "helix", Hex::from_plane(middle + Vec2::new(way * 11.0, 0.0)));
                    m.order(who, &Command::Stance { units: vec![id], stance: Stance::CeaseFire }).unwrap();
                }
            }
        }
        Step::Firefight(_) => {
            let men = |who: u8| m.units.values().filter(move |u| u.owner == who && u.kind == Kind::Infantry);
            pt.left = [men(0).count(), men(1).count()];
            // Those who have lost sight of each other are told where to look.
            let idle = |u: &&UnitView| Faction::ALL.into_iter().any(|f| squad(f).contains(&u.def.as_str())) && !u.moving && u.aim.is_none() && u.own.as_ref().is_some_and(|o| o.attack.is_none());
            let idlers = |who: u8| m.view(who).units.iter().filter(idle).map(|u| u.id).collect::<Vec<_>>();
            let orders: Vec<_> = (0..2).filter_map(|who| Some((who, men(1 - who).next()?.hex, idlers(who)))).collect();
            for (who, to, units) in orders {
                let _ = m.order(who, &Command::Move { units, to });
            }
        }
        Step::March => {
            for who in 0..2 {
                let men: Vec<_> = m.units.iter().filter(|u| u.1.owner == who && u.1.kind == Kind::Infantry).map(|u| *u.0).collect();
                let armed = men.iter().copied().filter(|u| m.units[u].def != "engineer").collect();
                m.order(who, &Command::Stance { units: armed, stance: Stance::Attack }).unwrap();
                m.order(who, &Command::Move { units: men, to: pt.site }).unwrap();
                let above: Vec<_> = m.units.iter().filter(|u| u.1.owner == who && u.1.kind == Kind::Flying).map(|u| *u.0).collect();
                if !above.is_empty() {
                    m.order(who, &Command::Stance { units: above.clone(), stance: Stance::Attack }).unwrap();
                    m.order(who, &Command::Move { units: above, to: pt.site }).unwrap();
                }
            }
        }
        _ => {}
    }
}

/// What the new infantry does, on open ground: who stands where, and what they do.
struct Scene {
    name: &'static str,
    /// Player, unit or building, right and down from the middle, share of its health.
    cast: &'static [(u8, &'static str, f32, f32, f32)],
    /// Which of the cast attacks which.
    attacks: &'static [(usize, usize)],
    /// Middle, distance, pitch and yaw of the camera.
    view: (f32, f32, f32, f32),
    /// Which of the cast goes where.
    moves: &'static [(usize, f32, f32)],
    ground: Stage,
    /// So many after the first of the cast climb into it.
    rides: usize,
    /// Frames until the first picture, and between pictures.
    first: u32,
    every: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Land,
    Water,
    Shore,
}

const SCENE: Scene = Scene { name: "", cast: &[], attacks: &[], view: (0.0, 9.0, 0.5, 0.2), moves: &[], ground: Stage::Land, rides: 0, first: 40, every: 10 };

fn scenes(side: Faction, forces: bool, wings: bool, wheels: bool, doom: bool) -> &'static [Scene] {
    let (alliance, federation) = if doom { DOOMS.split_at(1) } else if wheels { WHEELS.split_at(11) } else if wings { WINGS.split_at(8) } else if forces { FORCES.split_at(12) } else { SCENES.split_at(9) };
    if side == Faction::NeoAlliance { alliance } else { federation }
}

/// Those of the NeoAlliance first: they are player 0 here, and the StarFederation 1.
const SCENES: [Scene; 16] = [
    Scene { name: "sniper", cast: &[(0, "sniper", -2.6, 0.0, 1.0), (0, "sniper", -2.4, 1.4, 1.0), (1, "conscript", 2.6, 0.0, 1.0), (1, "conscript", 2.8, 1.2, 1.0)], attacks: &[(0, 2), (1, 3)], view: (0.0, 9.0, 0.5, 0.3), first: 40, every: 6, ..SCENE },
    Scene { name: "jet", cast: &[(0, "jet", -1.6, 0.0, 1.0), (0, "jet", -1.4, 1.4, 1.0), (1, "conscript", 1.8, 0.2, 1.0), (1, "flak", 2.2, 1.4, 1.0), (1, "conscript", 1.8, -1.2, 1.0), (0, "jet", -0.4, 1.9, 4.0)], attacks: &[(0, 2), (1, 2), (3, 0), (4, 1)], view: (0.0, 8.5, 0.4, 0.4), first: 60, every: 28, ..SCENE },
    Scene { name: "cruise", cast: &[(0, "cruise", -4.0, 0.0, 1.0), (0, "cruise", -3.8, 1.3, 1.0), (1, "barracks", 3.4, 0.0, 0.42), (0, "marine", 1.2, 1.5, 1.0)], attacks: &[(0, 2), (1, 2)], view: (0.0, 12.0, 0.5, 0.15), first: 40, every: 24, ..SCENE },
    Scene { name: "commando", cast: &[(0, "commando", -1.9, 0.6, 1.0), (1, "barracks", 1.0, 0.0, 1.0), (1, "conscript", 0.4, 2.4, 1.0)], attacks: &[(0, 1)], view: (0.0, 8.0, 0.55, 0.2), first: 90, every: 46, ..SCENE },
    Scene { name: "mech", cast: &[(0, "mech", -2.0, 0.0, 1.0), (0, "mech", -2.2, 1.8, 1.0), (1, "conscript", 2.0, 0.0, 1.0), (1, "conscript", 2.0, 0.8, 1.0), (1, "gatling_drone", 3.0, 2.0, 0.6)], attacks: &[(0, 2), (1, 4), (2, 0), (3, 0)], view: (0.0, 7.0, 0.42, 0.3), first: 36, every: 16, ..SCENE },
    Scene { name: "medic", cast: &[(0, "medic", -0.8, 0.0, 1.0), (0, "marine", 0.3, 0.2, 0.3), (0, "marine", -0.2, 1.3, 0.5)], attacks: &[], view: (-0.2, 4.5, 0.42, 0.5), first: 60, every: 12, ..SCENE },
    Scene { name: "dog", cast: &[(0, "dog", -3.0, 0.0, 1.0), (1, "conscript", 1.0, 0.0, 1.0), (0, "dog", -1.6, 1.5, 1.0), (0, "dog", -1.2, -1.6, 0.1), (1, "conscript", 2.0, -1.4, 1.0)], attacks: &[(0, 1), (4, 3)], view: (-0.4, 5.5, 0.45, 0.3), first: 24, every: 9, ..SCENE },
    Scene { name: "deaths", cast: &[(1, "heavy_tank", -3.0, 0.0, 1.0), (0, "mech", 2.0, 0.0, 0.08), (0, "helix", 1.6, 2.4, 0.1), (1, "flak", -1.8, 2.0, 1.0)], attacks: &[(0, 1), (3, 2)], view: (0.6, 7.5, 0.42, 0.3), first: 30, every: 16, ..SCENE },
    // This one by the water.
    Scene { name: "swim", cast: &[(0, "commando", 0.0, 0.0, 1.0)], attacks: &[], view: (0.0, 5.0, 0.55, 0.3), first: 60, every: 14, ..SCENE },
    Scene { name: "bear", cast: &[(1, "bear", -2.8, 0.0, 1.0), (0, "atv", 1.4, 0.0, 1.0), (1, "bear", -1.2, 2.0, 1.0), (1, "bear", -0.4, -2.0, 0.03), (0, "marine", 2.4, -1.6, 1.0)], attacks: &[(0, 1), (4, 3)], view: (-0.2, 6.5, 0.45, 0.3), first: 24, every: 14, ..SCENE },
    Scene { name: "mechanic", cast: &[(1, "mechanic", -1.2, 0.2, 1.0), (1, "heavy_tank", 0.4, 0.0, 0.3), (1, "commissar", 1.2, 1.4, 1.0)], attacks: &[], view: (0.0, 5.0, 0.42, 0.5), first: 60, every: 12, ..SCENE },
    Scene { name: "flamer", cast: &[(1, "flamer", -1.3, 0.0, 1.0), (1, "flamer", -1.2, 1.2, 1.0), (0, "marine", 0.9, 0.0, 0.9), (0, "marine", 1.0, 0.9, 0.9), (0, "marine", 0.9, 1.7, 0.9)], attacks: &[(0, 2), (1, 3)], view: (0.0, 6.0, 0.42, 0.3), first: 30, every: 26, ..SCENE },
    Scene { name: "mortar", cast: &[(1, "mortar", -3.2, 0.0, 1.0), (1, "mortar", -3.0, 1.3, 1.0), (0, "nest", 3.0, 0.0, 0.3), (0, "marine", 2.8, 1.4, 1.0), (1, "conscript", 0.6, 2.0, 1.0)], attacks: &[(0, 2), (1, 3)], view: (0.0, 9.5, 0.5, 0.2), first: 60, every: 24, ..SCENE },
    Scene { name: "cyborg", cast: &[(1, "cyborg", -2.0, 0.0, 1.0), (1, "cyborg", -2.2, 1.8, 1.0), (0, "tank", 2.2, 0.0, 0.25), (0, "marine", 1.9, 1.8, 1.0), (0, "marine", 2.1, 1.0, 1.0)], attacks: &[(0, 2), (1, 3)], view: (0.0, 7.0, 0.42, 0.3), first: 36, every: 16, ..SCENE },
    Scene { name: "fanatic", cast: &[(1, "fanatic", -2.6, 0.3, 1.0), (0, "marine", 1.2, 0.2, 1.0), (0, "marine", 1.3, 0.4, 1.0), (0, "tank", 2.0, 3.0, 1.0), (1, "fanatic", -3.6, 1.6, 1.0)], attacks: &[(0, 1), (4, 3)], view: (0.0, 7.0, 0.45, 0.3), first: 40, every: 13, ..SCENE },
    Scene { name: "commissar", cast: &[(1, "commissar", -1.6, 0.0, 1.0), (1, "commissar", -1.5, 1.0, 1.0), (0, "marine", 1.2, 0.3, 0.6)], attacks: &[(0, 2), (1, 2)], view: (0.0, 5.0, 0.4, 0.3), first: 36, every: 10, ..SCENE },
];

/// Defences and ships, those of the NeoAlliance first. Everybody has a hub further up.
const FORCES: [Scene; 23] = [
    // How buildings go up, and how an MCV becomes a hub.
    Scene { name: "sites", cast: &[(0, "steelworks", -3.0, 0.0, 1.0), (0, "barracks", 2.6, 0.0, 1.0), (0, "windmill", 2.6, -3.0, 1.0), (0, "drone", -3.0, 0.4, 1.0), (0, "drone", 2.6, 0.4, 1.0), (0, "drone", 2.6, -2.6, 1.0)], view: (0.0, 11.5, 0.6, 0.25), first: 30, every: 75, ..SCENE },
    Scene { name: "unfold", cast: &[(0, "mcv", 0.0, 0.0, 1.0)], view: (0.0, 8.5, 0.6, 0.25), first: 90, every: 48, ..SCENE },
    Scene { name: "defences", cast: &[(0, "launcher", -3.46, 0.0, 1.0), (0, "wall", -1.73, 0.0, 1.0), (0, "wall", 0.0, 0.0, 1.0), (0, "wall", 1.73, 0.0, 1.0), (0, "plasma", 3.46, 0.0, 1.0), (0, "nest", 0.0, 3.0, 1.0), (0, "wall", 2.6, 1.5, 1.0), (0, "wall", 1.73, 3.0, 1.0), (0, "marine", 0.0, 3.0, 0.3), (0, "marine", 0.0, 3.0, 0.5)], view: (0.0, 11.0, 0.55, 0.25), first: 60, every: 5, ..SCENE },
    Scene { name: "launcher", cast: &[(0, "launcher", -3.46, 0.0, 1.0), (1, "heavy_tank", 3.2, 0.0, 1.0), (0, "plasma", -2.6, 3.0, 1.0), (1, "heavy_tank", 4.0, 3.0, 1.0)], attacks: &[(0, 1), (2, 3)], view: (0.0, 11.0, 0.5, 0.2), first: 20, every: 9, ..SCENE },
    Scene { name: "gate", cast: &[(0, "wall", -0.87, -4.5, 1.0), (0, "wall", 0.0, -3.0, 1.0), (0, "wall", 0.87, -1.5, 1.0), (0, "wall", 0.0, 0.0, 1.0), (0, "wall", 0.87, 1.5, 1.0), (0, "wall", 0.0, 3.0, 1.0), (0, "marine", -2.6, -0.2, 1.0), (0, "tank", -3.4, 1.5, 1.0)], moves: &[(6, 3.4, 0.0), (7, 2.6, 1.5)], view: (0.0, 9.0, 0.6, 0.25), first: 10, every: 16, ..SCENE },
    Scene { name: "fleet", cast: &[(0, "frigate", -4.0, -3.0, 1.0), (0, "destroyer", -4.0, 0.0, 1.0), (0, "carrier", -4.0, 3.0, 1.0)], moves: &[(0, 3.4, -3.0), (1, 3.4, 0.0), (2, 3.4, 3.0)], ground: Stage::Water, view: (0.0, 12.0, 0.5, 0.5), first: 60, every: 16, ..SCENE },
    Scene { name: "torpedo", cast: &[(0, "frigate", -3.0, 0.0, 1.0), (1, "submarine", 3.4, 0.0, 1.0)], attacks: &[(0, 1), (1, 0)], ground: Stage::Water, view: (0.0, 9.5, 0.5, 0.2), first: 26, every: 12, ..SCENE },
    Scene { name: "destroyer", cast: &[(0, "destroyer", -3.0, 0.0, 1.0), (1, "flak_boat", 3.4, 0.0, 0.7)], attacks: &[(0, 1)], ground: Stage::Water, view: (0.0, 9.5, 0.5, 0.2), first: 20, every: 12, ..SCENE },
    Scene { name: "drones", cast: &[(0, "carrier", -4.3, 0.0, 1.0), (1, "submarine", 5.2, 1.5, 1.0), (1, "flak_boat", 5.2, 0.0, 1.0)], attacks: &[(0, 2)], ground: Stage::Water, view: (0.0, 12.0, 0.5, 0.2), first: 50, every: 26, ..SCENE },
    Scene { name: "seal", cast: &[(0, "seal", -2.6, 0.0, 1.0), (1, "submarine", 2.0, 0.0, 1.0)], attacks: &[(0, 1)], ground: Stage::Water, view: (0.0, 6.5, 0.5, 0.2), first: 20, every: 36, ..SCENE },
    Scene { name: "stingray", cast: &[(0, "stingray", -2.6, 0.0, 1.0), (1, "scuba", 1.4, 0.0, 1.0), (0, "stingray", -1.0, 2.0, 1.0)], attacks: &[(0, 1)], ground: Stage::Water, view: (-0.2, 6.5, 0.6, 0.2), first: 24, every: 13, ..SCENE },
    // The last one: the player's own part comes after it.
    Scene { name: "boarding", cast: &[(0, "frigate", 0.0, 0.0, 1.0), (0, "marine", 4.0, 0.0, 1.0)], ground: Stage::Shore, view: (0.0, 13.0, 0.6, 0.2), first: 30, every: 2, ..SCENE },
    // How buildings go up, and how an MCV becomes a hub.
    Scene { name: "sites", cast: &[(1, "steelworks", -3.0, 0.0, 1.0), (1, "barracks", 2.6, 0.0, 1.0), (1, "tesla", 2.6, -3.0, 1.0), (1, "drone", -3.0, 0.4, 1.0), (1, "drone", 2.6, 0.4, 1.0), (1, "drone", 2.6, -2.6, 1.0)], view: (0.0, 11.5, 0.6, 0.25), first: 30, every: 75, ..SCENE },
    Scene { name: "unfold", cast: &[(1, "mcv", 0.0, 0.0, 1.0)], view: (0.0, 8.5, 0.6, 0.25), first: 90, every: 48, ..SCENE },
    Scene { name: "defences", cast: &[(1, "flame", -3.46, 0.0, 1.0), (1, "wall", -1.73, 0.0, 1.0), (1, "wall", 0.0, 0.0, 1.0), (1, "wall", 1.73, 0.0, 1.0), (1, "flakgun", 3.46, 0.0, 1.0), (1, "artillery", -0.87, 3.0, 1.0), (1, "gatling", 1.73, 3.0, 1.0)], view: (0.0, 11.0, 0.55, 0.25), first: 60, every: 5, ..SCENE },
    Scene { name: "flame", cast: &[(1, "flame", -1.73, 0.0, 1.0), (0, "marine", 1.73, 0.0, 1.0), (0, "marine", 1.73, 0.3, 1.0), (0, "marine", 0.9, 1.5, 1.0)], attacks: &[(0, 1)], view: (0.0, 7.0, 0.45, 0.2), first: 6, every: 9, ..SCENE },
    Scene { name: "flakgun", cast: &[(1, "flakgun", -3.4, 0.0, 1.0), (0, "helix", 2.6, 0.0, 1.0), (0, "rocket_drone", 3.4, 1.5, 1.0)], attacks: &[(0, 1)], view: (0.0, 10.0, 0.4, 0.2), first: 10, every: 7, ..SCENE },
    Scene { name: "artillery", cast: &[(1, "artillery", -5.2, 0.0, 1.0), (0, "barracks", 5.2, 0.0, 0.6), (1, "conscript", 1.0, 1.5, 1.0)], attacks: &[(0, 1)], view: (0.0, 14.0, 0.5, 0.2), first: 10, every: 16, ..SCENE },
    Scene { name: "fleet", cast: &[(1, "flak_boat", -4.0, -3.0, 1.0), (1, "submarine", -4.0, 0.0, 1.0), (1, "missile_sub", -4.0, 3.0, 1.0)], moves: &[(0, 3.4, -3.0), (1, 3.4, 0.0), (2, 3.4, 3.0)], ground: Stage::Water, view: (0.0, 12.0, 0.5, 0.5), first: 60, every: 16, ..SCENE },
    Scene { name: "torpedo", cast: &[(1, "submarine", -3.0, 0.0, 1.0), (0, "destroyer", 3.4, 0.0, 0.6)], attacks: &[(0, 1)], ground: Stage::Water, view: (0.0, 9.5, 0.5, 0.2), first: 26, every: 12, ..SCENE },
    Scene { name: "missiles", cast: &[(1, "missile_sub", -3.0, 0.0, 1.0), (0, "barracks", 4.0, 0.0, 0.5), (1, "conscript", 2.0, 3.0, 1.0)], attacks: &[(0, 1)], ground: Stage::Shore, view: (0.0, 13.0, 0.5, 0.2), first: 30, every: 14, ..SCENE },
    Scene { name: "kraken", cast: &[(1, "kraken", -1.6, 0.0, 1.0), (0, "frigate", 1.6, 0.0, 1.0), (1, "kraken", -1.2, 2.8, 1.0)], attacks: &[(0, 1)], ground: Stage::Water, view: (0.4, 7.5, 0.5, 0.2), first: 110, every: 14, ..SCENE },
    Scene { name: "scuba", cast: &[(1, "scuba", -3.4, 0.0, 1.0), (0, "destroyer", 2.0, 0.0, 1.0)], attacks: &[(0, 1)], ground: Stage::Water, view: (0.0, 7.5, 0.5, 0.2), first: 30, every: 14, ..SCENE },
];

/// Aircraft, those of the NeoAlliance first.
const WINGS: [Scene; 16] = [
    Scene { name: "wings", cast: &[(0, "helix", -3.2, -1.5, 1.0), (0, "rocket_drone", 0.0, -1.8, 1.0), (0, "recon_drone", 3.0, 0.0, 1.0), (0, "plasma_drone", 0.0, 1.4, 1.0), (0, "bomber", -3.0, 2.6, 1.0)], view: (0.0, 13.0, 0.5, 0.35), first: 90, every: 14, ..SCENE },
    Scene { name: "rockets", cast: &[(0, "rocket_drone", -3.6, 0.0, 1.0), (0, "rocket_drone", -3.2, 1.8, 1.0), (1, "heavy_tank", 3.0, 0.0, 1.0), (1, "gatling_drone", 3.4, 2.4, 1.0)], attacks: &[(0, 2), (1, 3), (3, 1)], view: (0.0, 11.0, 0.42, 0.25), first: 30, every: 10, ..SCENE },
    Scene { name: "plasma", cast: &[(0, "plasma_drone", -3.0, 0.0, 1.0), (1, "heavy_tank", 3.0, 0.0, 1.0), (1, "conscript", 3.2, 1.2, 1.0)], attacks: &[(0, 1)], view: (0.0, 10.0, 0.42, 0.25), first: 40, every: 14, ..SCENE },
    Scene { name: "bombs", cast: &[(0, "bomber", -26.0, 0.0, 1.0), (1, "heavy_tank", -1.7, 0.2, 1.0), (1, "heavy_tank", 0.0, 0.0, 1.0), (1, "barracks", 2.6, 0.0, 1.0), (1, "conscript", 0.8, 1.2, 1.0)], attacks: &[(0, 2)], view: (0.0, 15.0, 0.5, 0.35), first: 150, every: 10, ..SCENE },
    // They climb in, and fire from the doors.
    Scene { name: "doors", cast: &[(0, "helix", -2.4, 0.0, 1.0), (0, "marine", -3.4, 0.0, 1.0), (0, "marine", -3.2, 0.8, 1.0), (0, "rocketeer", -2.4, 1.2, 1.0), (0, "marine", -3.0, -0.8, 1.0), (1, "conscript", 3.8, 0.0, 1.0), (1, "gatling_tank", 4.4, 1.5, 1.0)], attacks: &[], view: (0.0, 11.0, 0.45, 0.3), first: 40, every: 34, rides: 4, ..SCENE },
    // What the other side sees of it.
    Scene { name: "jammed", cast: &[(1, "jammer", 3.4, 0.0, 1.0), (1, "heavy_tank", 4.2, 1.5, 1.0), (0, "tank", -4.0, 0.0, 1.0), (0, "marine", -3.4, 1.5, 1.0)], view: (0.0, 16.0, 0.7, 0.2), first: 60, every: 5, ..SCENE },
    Scene { name: "falling", cast: &[(1, "flak", -4.0, 0.0, 1.0), (1, "flak", -3.8, 1.5, 1.0), (0, "helix", 1.4, 0.0, 0.05), (0, "plasma_drone", 2.2, 2.0, 0.05)], attacks: &[(0, 2), (1, 3)], view: (0.0, 10.0, 0.35, 0.25), first: 24, every: 11, ..SCENE },
    Scene { name: "boarding", cast: &[(0, "helix", 1.5, 0.0, 1.0), (0, "marine", -2.5, 0.0, 1.0)], view: (0.0, 11.0, 0.6, 0.2), first: 30, every: 2, ..SCENE },
    Scene { name: "wings", cast: &[(1, "gatling_drone", -3.4, -2.0, 1.0), (1, "chinnuk", 0.0, -2.2, 1.0), (1, "suicide_drone", 3.2, -1.6, 1.0), (1, "zeppelin", -2.0, 1.8, 1.0), (1, "jammer", 3.0, 1.6, 1.0)], view: (0.0, 14.0, 0.5, 0.35), first: 90, every: 14, ..SCENE },
    Scene { name: "gatling", cast: &[(1, "gatling_drone", -3.0, 0.0, 1.0), (1, "gatling_drone", -3.0, 1.8, 1.0), (0, "marine", 2.0, 0.0, 1.0), (0, "marine", 2.3, 0.8, 1.0), (0, "rocket_drone", 3.0, 2.0, 1.0)], attacks: &[(0, 2), (1, 4)], view: (0.0, 9.0, 0.42, 0.25), first: 30, every: 10, ..SCENE },
    Scene { name: "suicide", cast: &[(1, "suicide_drone", -5.0, 0.0, 1.0), (1, "suicide_drone", -6.4, 2.0, 1.0), (0, "tank", 2.0, 0.0, 1.0), (0, "helix", 2.6, 2.4, 1.0)], attacks: &[(0, 2), (1, 3)], view: (0.0, 11.0, 0.42, 0.25), first: 26, every: 6, ..SCENE },
    Scene { name: "napalm", cast: &[(1, "zeppelin", -3.6, 0.0, 1.0), (0, "tank", 0.4, 0.0, 1.0), (0, "marine", 0.9, 0.9, 1.0), (0, "marine", 0.0, 1.0, 1.0), (0, "nest", 2.6, 0.0, 0.6)], attacks: &[(0, 1)], view: (0.0, 13.0, 0.42, 0.35), first: 90, every: 26, ..SCENE },
    Scene { name: "jammer", cast: &[(1, "jammer", 1.0, 0.0, 1.0), (1, "heavy_tank", 2.4, 1.5, 1.0), (0, "tank", -4.0, 0.0, 1.0)], view: (0.0, 9.0, 0.45, 0.2), first: 60, every: 5, ..SCENE },
    Scene { name: "crowd", cast: &[(1, "chinnuk", 0.0, 0.0, 1.0), (1, "conscript", -2.4, 0.0, 1.0), (1, "conscript", -2.2, 0.8, 1.0), (1, "grenadier", -1.8, 1.4, 1.0), (1, "flamer", -2.0, -0.8, 1.0)], view: (-0.6, 9.0, 0.5, 0.35), first: 14, every: 22, rides: 4, ..SCENE },
    Scene { name: "falling", cast: &[(0, "rocket_drone", -4.0, 0.0, 1.0), (0, "rocketeer", -3.6, 1.6, 1.0), (1, "zeppelin", 1.6, 0.0, 0.03)], attacks: &[(0, 2), (1, 2)], view: (1.0, 13.0, 0.35, 0.25), first: 30, every: 26, ..SCENE },
    Scene { name: "boarding", cast: &[(1, "chinnuk", 1.5, 0.0, 1.0), (1, "conscript", -2.5, 0.0, 1.0)], view: (0.0, 11.0, 0.6, 0.2), first: 30, every: 2, ..SCENE },
];

/// Vehicles, those of the NeoAlliance first.
const WHEELS: [Scene; 24] = [
    Scene { name: "wheels", cast: &[(0, "apc", -3.6, -1.7, 1.0), (0, "atv", -1.2, -1.7, 1.0), (0, "supply_drone", 1.0, -1.7, 1.0), (0, "tank", 3.4, -1.7, 1.0), (0, "suppressor", -2.8, 1.6, 1.0), (0, "plasma_tank", 0.0, 1.6, 1.0), (0, "missile_platform", 3.0, 1.6, 1.0)], view: (0.0, 12.0, 0.55, 0.35), first: 50, every: 4, ..SCENE },
    Scene { name: "rockets", cast: &[(0, "atv", -3.4, 0.0, 1.0), (0, "atv", -3.2, 1.8, 1.0), (1, "heavy_tank", 2.4, 0.0, 1.0), (1, "gatling_drone", 3.0, 2.2, 1.0)], attacks: &[(0, 2), (1, 3)], view: (0.0, 10.5, 0.42, 0.25), first: 34, every: 7, ..SCENE },
    Scene { name: "waves", cast: &[(0, "suppressor", -3.2, 0.0, 1.0), (1, "conscript", 2.6, 0.0, 1.0), (1, "conscript", 2.6, 0.9, 1.0), (1, "flamer", 2.8, -0.9, 1.0), (1, "gatling_tank", 4.0, 1.8, 1.0), (0, "marine", -3.0, 1.6, 1.0)], moves: &[(1, -0.8, 0.0), (2, -0.8, 0.9), (3, -0.8, -0.9), (4, 0.2, 1.8)], attacks: &[(5, 1)], view: (0.0, 9.0, 0.5, 0.25), first: 60, every: 30, ..SCENE },
    Scene { name: "plasma", cast: &[(0, "plasma_tank", -3.4, 0.0, 1.0), (1, "heavy_tank", 3.0, 0.0, 1.0), (1, "conscript", 3.2, 1.2, 1.0)], attacks: &[(0, 1)], view: (0.0, 10.0, 0.42, 0.25), first: 34, every: 9, ..SCENE },
    Scene { name: "volley", cast: &[(0, "missile_platform", -6.6, 0.4, 1.0), (1, "barracks", 4.4, 0.0, 1.0), (1, "conscript", 3.0, 1.4, 1.0), (0, "marine", 0.6, 1.4, 1.0)], attacks: &[(0, 1)], view: (-1.0, 16.0, 0.5, 0.25), first: 40, every: 22, ..SCENE },
    Scene { name: "defuse", cast: &[(0, "supply_drone", -2.4, 0.0, 1.0), (1, "landmine", 0.6, 0.0, 1.0), (1, "landmine", 1.2, 2.2, 1.0), (0, "marine", -1.8, 2.0, 1.0), (0, "tank", -3.0, -1.6, 0.6)], attacks: &[(0, 1), (3, 2)], view: (-0.4, 7.5, 0.5, 0.3), first: 50, every: 18, ..SCENE },
    Scene { name: "post", cast: &[(0, "suppressor_turret", -2.4, 0.0, 1.0), (1, "conscript", 2.6, 0.0, 1.0), (1, "grenadier", 2.8, 1.2, 1.0), (1, "heavy_tank", 3.6, -1.6, 1.0)], moves: &[(1, -0.4, 0.0), (2, -0.4, 1.0), (3, 0.6, -1.6)], view: (0.0, 9.5, 0.5, 0.25), first: 60, every: 20, ..SCENE },
    Scene { name: "autocannon", cast: &[(0, "autocannon_turret", -1.6, 0.0, 1.0), (1, "heavy_tank", 2.4, 0.0, 1.0), (1, "gatling_tank", 2.0, 1.9, 1.0)], attacks: &[(0, 1)], view: (0.0, 7.0, 0.38, 0.2), first: 60, every: 7, ..SCENE },
    // Past each other, and round one that is in the way.
    Scene { name: "driving", cast: &[(0, "apc", -5.2, 0.0, 1.0), (0, "tank", 5.2, 0.0, 1.0), (0, "supply_drone", 0.0, 0.0, 1.0), (0, "atv", -5.2, 3.0, 1.0), (0, "plasma_tank", 5.2, -3.0, 1.0), (0, "marine", 0.8, 0.9, 1.0)], moves: &[(0, 5.2, 0.0), (1, -5.2, 0.0), (3, 5.2, -3.0), (4, -5.2, 3.0)], view: (0.0, 13.0, 0.75, 0.0), first: 14, every: 13, ..SCENE },
    // Through a wood: what has tracks leaves a lane, what has wheels squeezes past.
    Scene { name: "woods", cast: &[(0, "tank", -4.6, 0.0, 1.0), (0, "atv", -4.6, 3.0, 1.0)], view: (0.0, 12.0, 1.1, 0.1), moves: &[(0, 5.2, 0.0), (1, 5.2, 3.0)], first: 60, every: 50, ..SCENE },
    Scene { name: "boarding", cast: &[(0, "apc", 1.5, 0.0, 1.0), (0, "marine", -2.0, 0.0, 1.0)], view: (0.0, 9.0, 0.6, 0.2), first: 30, every: 2, ..SCENE },
    Scene { name: "wheels", cast: &[(1, "gatling_tank", -3.6, -1.7, 1.0), (1, "flak_truck", -1.2, -1.7, 1.0), (1, "mine_drone", 1.2, -1.7, 1.0), (1, "buggy", 3.2, -1.7, 1.0), (1, "biker", 5.0, -1.7, 1.0), (1, "heavy_tank", -3.0, 1.6, 1.0), (1, "flame_tank", 0.0, 1.6, 1.0), (1, "artillery_tank", 3.0, 1.6, 1.0), (1, "tank_hunter", 0.0, -4.4, 1.0)], view: (0.0, 14.5, 0.55, 0.35), first: 50, every: 4, ..SCENE },
    Scene { name: "gatling", cast: &[(1, "gatling_tank", -3.0, 0.0, 1.0), (1, "gatling_tank", -3.0, 2.0, 1.0), (0, "marine", 1.8, 0.0, 1.0), (0, "marine", 2.1, 0.8, 1.0), (0, "rocket_drone", 2.6, 2.0, 1.0)], attacks: &[(0, 2), (1, 4)], view: (0.0, 9.0, 0.42, 0.25), first: 34, every: 10, ..SCENE },
    // They ride along.
    Scene { name: "flak", cast: &[(1, "flak_truck", -2.6, 0.0, 1.0), (1, "conscript", -3.8, 0.0, 1.0), (1, "grenadier", -3.6, 1.0, 1.0), (0, "helix", 2.8, 0.6, 1.0)], attacks: &[(0, 3)], rides: 2, view: (0.0, 11.0, 0.42, 0.25), first: 60, every: 14, ..SCENE },
    Scene { name: "flames", cast: &[(1, "flame_tank", -1.8, 0.0, 1.0), (0, "marine", 1.0, 0.0, 1.0), (0, "marine", 1.2, 0.6, 1.0), (0, "marine", 0.8, -0.8, 1.0), (0, "apc", 1.4, 1.8, 1.0)], attacks: &[(0, 1)], view: (0.0, 7.5, 0.42, 0.3), first: 30, every: 12, ..SCENE },
    Scene { name: "barrels", cast: &[(1, "heavy_tank", -3.0, 0.0, 1.0), (0, "tank", 2.8, 0.0, 0.42), (0, "atv", 2.6, 2.0, 0.3)], attacks: &[(0, 1), (1, 0)], view: (0.0, 9.0, 0.42, 0.25), first: 24, every: 9, ..SCENE },
    Scene { name: "howitzer", cast: &[(1, "artillery_tank", -5.4, 0.0, 1.0), (0, "barracks", 4.2, 0.0, 1.0), (0, "marine", 3.0, 1.4, 1.0), (1, "conscript", 0.4, 1.4, 1.0)], attacks: &[(0, 1)], view: (-0.8, 14.0, 0.45, 0.25), first: 24, every: 16, ..SCENE },
    // From further than the tank can answer, and only straight ahead.
    Scene { name: "hunter", cast: &[(1, "tank_hunter", -6.0, 0.0, 1.0), (0, "plasma_tank", 5.2, 0.0, 1.0), (0, "tank", 4.4, 3.0, 1.0)], attacks: &[(0, 1)], view: (0.0, 14.0, 0.5, 0.2), first: 24, every: 12, ..SCENE },
    Scene { name: "buggies", cast: &[(1, "buggy", -3.4, 0.0, 1.0), (1, "buggy", -4.2, 1.8, 1.0), (0, "tank", 2.0, 0.0, 1.0), (0, "apc", 2.4, 2.2, 0.5)], attacks: &[(0, 2), (1, 3)], view: (0.0, 9.5, 0.42, 0.25), first: 20, every: 8, ..SCENE },
    Scene { name: "bikers", cast: &[(1, "biker", -4.4, 0.0, 1.0), (0, "tank", 2.4, 0.0, 1.0), (0, "marine", 3.4, 0.9, 1.0), (0, "atv", 2.4, 2.2, 1.0)], attacks: &[(0, 1)], view: (0.0, 9.5, 0.42, 0.25), first: 20, every: 8, ..SCENE },
    Scene { name: "mines", cast: &[(1, "landmine", 0.0, 0.0, 1.0), (1, "landmine", 0.0, 1.5, 1.0), (1, "mine_drone", -2.6, -0.8, 1.0), (0, "tank", 3.6, 0.0, 1.0), (0, "marine", 2.6, 1.5, 1.0)], moves: &[(3, -1.0, 0.0), (4, -1.4, 1.5)], view: (0.0, 8.0, 0.5, 0.3), first: 40, every: 12, ..SCENE },
    // Past each other, and round one that is in the way.
    Scene { name: "driving", cast: &[(1, "flak_truck", -5.2, 0.0, 1.0), (1, "heavy_tank", 5.2, 0.0, 1.0), (1, "flame_tank", 0.0, 0.0, 1.0), (1, "buggy", -5.2, 3.0, 1.0), (1, "gatling_tank", 5.2, -3.0, 1.0), (1, "conscript", 0.8, 0.9, 1.0)], moves: &[(0, 5.2, 0.0), (1, -5.2, 0.0), (3, 5.2, -3.0), (4, -5.2, 3.0)], view: (0.0, 13.0, 0.75, 0.0), first: 14, every: 13, ..SCENE },
    Scene { name: "woods", cast: &[(1, "heavy_tank", -4.6, 0.0, 1.0), (1, "buggy", -4.6, 3.0, 1.0)], view: (0.0, 12.0, 1.1, 0.1), moves: &[(0, 5.2, 0.0), (1, 5.2, 3.0)], first: 60, every: 50, ..SCENE },
    Scene { name: "boarding", cast: &[(1, "flak_truck", 1.5, 0.0, 1.0), (1, "conscript", -2.0, 0.0, 1.0)], view: (0.0, 9.0, 0.6, 0.2), first: 30, every: 2, ..SCENE },
];

/// Super weapons, and what can be had from wrecks.
const DOOMS: [Scene; 3] = [
    Scene { name: "strike", cast: &[(0, "uplink", -7.0, 0.0, 1.0), (0, "hq", -11.0, 4.0, 1.0), (1, "barracks", 6.0, 0.0, 1.0), (1, "steelworks", 8.2, 2.6, 1.0), (1, "heavy_tank", 5.0, 2.6, 1.0), (1, "gatling_tank", 7.5, -2.4, 1.0), (1, "conscript", 4.4, 1.2, 1.0), (1, "conscript", 4.2, -1.0, 1.0), (1, "grenadier", 4.2, 0.4, 1.0)], view: (-7.0, 9.0, 0.5, 0.3), first: 60, every: 20, ..SCENE },
    Scene { name: "scrap", cast: &[(1, "scrapper", -2.6, 0.4, 1.0), (0, "tank", 1.4, 0.0, 0.02), (0, "barracks", 2.6, 3.0, 0.02), (0, "helix", 0.4, -2.4, 0.02), (1, "heavy_tank", -3.4, 2.0, 1.0), (1, "heavy_tank", -1.0, 3.6, 1.0), (1, "flak", -2.6, -1.8, 1.0)], attacks: &[(4, 1), (5, 2), (6, 3)], view: (0.0, 11.0, 0.5, 0.3), first: 20, every: 26, ..SCENE },
    Scene { name: "strike", cast: &[(1, "silo", -7.0, 0.0, 1.0), (1, "hq", -11.0, 4.0, 1.0), (0, "barracks", 6.0, 0.0, 1.0), (0, "steelworks", 8.2, 2.6, 1.0), (0, "tank", 5.0, 2.6, 1.0), (0, "apc", 7.5, -2.4, 1.0), (0, "marine", 4.4, 1.2, 1.0), (0, "marine", 4.2, -1.0, 1.0), (0, "rocketeer", 4.2, 0.4, 1.0)], view: (-7.0, 9.0, 0.6, 0.3), first: 60, every: 20, ..SCENE },
];

/// A building that is finished at once.
fn put_up_now(m: &mut Match, who: u8, def: &str, at: Hex) -> Option<u32> {
    let id = m.put_up(who, def, at)?;
    let health = m.players[0].tech.building(def)?.health;
    let b = m.buildings.get_mut(&id)?;
    b.health = health;
    if let Some(site) = &mut b.site {
        site.progress = site.total;
    }
    Some(id)
}

/// Clear the stage and put on the next scene.
fn stage_scene(pt: &mut Playtest, game: &mut Game, side: Faction, other: Faction) {
    let Some(m) = game.practice() else { return };
    // The player is always the first of the two.
    let player = |who: u8| who ^ (side == Faction::StarFederation) as u8;
    match pt.step {
        Step::Load if m.players.len() == 1 => {
            let starts = m.map.starts.clone();
            *m = Match::new(m.map.clone(), m.players[0].tech.clone(), vec![("Ann".into(), side, starts[0]), ("Bob".into(), other, starts[1])]);
        }
        // A hub to begin with, for the wall.
        Step::Palisade(0) if m.buildings.is_empty() => {
            for who in 0..2 {
                ["defences", "heavy_defences", "naval", "fleet", "aviation"].iter().for_each(|r| m.players[who].tech.complete(r));
            }
            let hub = m.map.starts[0];
            pt.site = hub;
            hub.spiral(3).into_iter().find_map(|h| put_up_now(m, 0, "hq", h)).expect("room for a hub");
            for _ in 0..3 {
                m.spawn_unit(0, "drone", hub);
            }
        }
        // Everybody is in by now: fire at will.
        Step::Watching(i, 3) if pt.scenes[i].name == "doors" => {
            let units = m.units.values().filter(|u| u.def == "helix").map(|u| u.id).collect();
            m.order(player(0), &Command::Stance { units, stance: Stance::Attack }).unwrap();
        }
        Step::Scene(i) if i < pt.scenes.len() => {
            let scenes = pt.scenes;
            let scene = &scenes[i];
            pt.attacks.clear();
            // The MCVs stay, or somebody has lost.
            m.units.retain(|_, u| u.def == "mcv");
            let old: Vec<_> = m.buildings.keys().copied().collect();
            for id in old {
                for h in m.buildings.remove(&id).unwrap().tiles {
                    m.occupied.remove(&h);
                }
            }
            if scene.name == "woods" {
                let wood = |h: Hex| m.map.get(h).is_some_and(|t| t.terrain == crate::map::Terrain::Forest);
                let dry = |h: Hex| m.map.get(h).is_some_and(|t| t.terrain.ground_cost().is_some());
                let trees = |h: &Hex| (-5..=5).map(|i| *h + Hex::new(i, 0)).map(|h| if wood(h) { 3 } else if dry(h) { 0 } else { -20 }).sum::<i32>() + h.spiral(4).into_iter().filter(|h| wood(*h)).count() as i32;
                pt.site = m.map.iter().map(|t| t.0).max_by_key(trees).unwrap();
            } else if scene.name == "swim" {
                let deep = |h: &Hex| (0..=2).flat_map(|r| h.ring(r)).all(|h| m.map.get(h).is_some_and(|t| t.terrain.is_water()));
                pt.site = m.map.iter().map(|t| t.0).filter(deep).min_by_key(|h| h.distance(m.map.starts[0])).expect("deep water");
            } else if pt.forces {
                let wet = |h: Hex| m.map.get(h).is_some_and(|t| t.terrain.is_water());
                let dry = |h: Hex| m.map.get(h).is_some_and(|t| t.terrain.buildable());
                let count = |h: Hex, r: i32, want: &dyn Fn(Hex) -> bool| h.spiral(r).into_iter().filter(|h| want(*h)).count();
                // The sea may be far away, and has to reach a little further to the sides.
                let all = m.map.iter().map(|t| t.0).filter(|h| (-4..=4).all(|d| m.map.contains(*h + Hex::new(d, 0))))
                    .filter(|h| m.map.starts.iter().all(|s| s.distance(*h) > 5)).collect::<Vec<_>>();
                pt.site = match scene.ground {
                    Stage::Land => all.into_iter().max_by_key(|h| (count(*h, 5, &dry), -h.distance(m.map.starts[0]))),
                    Stage::Water => all.into_iter().max_by_key(|h| (count(*h, 4, &wet), -h.distance(m.map.starts[0]))),
                    // To the left the water, and land to the right.
                    Stage::Shore => all.into_iter().max_by_key(|h| count(*h + Hex::new(-3, 0), 2, &wet).min(12) + count(*h + Hex::new(3, 0), 2, &dry).min(14)),
                }.expect("a place for the scene");
                let far = |who: u8, m: &mut Match, site: Hex| (8..40).flat_map(|r| site.ring(r)).find_map(|h| put_up_now(m, who, "hq", h));
                for who in 0..2 {
                    far(who, m, pt.site).expect("room for a hub");
                }
            } else if i == 0 {
                let open = |h: &Hex| (0..=5).flat_map(|r| h.ring(r)).filter(|h| m.map.get(*h).is_some_and(|t| t.terrain.buildable())).count();
                let all: Vec<Hex> = (7..24).flat_map(|r| m.map.starts[0].ring(r)).collect();
                pt.site = all.into_iter().max_by_key(open).unwrap();
            }
            let middle = pt.site.to_plane();
            let cast: Vec<Target> = scene.cast.iter().enumerate().map(|(n, (who, def, x, y, health))| {
                let mut at = Hex::from_plane(middle + Vec2::new(*x, *y));
                if pt.forces && let Some(kind) = m.players[0].tech.unit(def).or(m.players[1].tech.unit(def)).map(|d| d.kind) {
                    let fits = |h: &Hex| m.map.get(*h).is_some_and(|t| kind.cost(t.terrain).is_some()) && !(m.occupied.contains_key(h) && kind != Kind::Infantry);
                    at = at.spiral(6).into_iter().find(fits).unwrap_or(at);
                }
                if m.players[0].tech.building(def).is_some() {
                    let put = |h: Hex| if pt.forces && scene.name != "sites" { put_up_now(m, player(*who), def, h) } else { m.put_up(player(*who), def, h) };
                    let id = at.spiral(6).into_iter().find_map(put).expect("room for a building");
                    let b = m.buildings.get_mut(&id).unwrap();
                    b.health *= health;
                    if scene.name == "sites" && let Some(site) = &mut b.site {
                        site.unaided = false;
                    }
                    if b.at.distance(at) > 0 && pt.forces {
                        warn!("{def} of {} had to go {} aside", scene.name, b.at.distance(at));
                    }
                    return Target::Building(id);
                }
                // Both an ore mine and one that goes off are a "mine".
                let id = m.spawn_unit(player(*who), if *def == "landmine" { "mine" } else { *def }, at);
                // Those who are to attack nobody hold their fire. Some have nothing to fire.
                let stance = if scene.attacks.iter().any(|a| a.0 == n) || scene.rides > 0 && n <= scene.rides { Stance::ReturnFire } else { Stance::CeaseFire };
                m.order(player(*who), &Command::Stance { units: vec![id], stance }).ok();
                m.units.get_mut(&id).unwrap().vitals.health *= health;
                if *def == "jet" {
                    m.order(player(*who), &Command::Fly { units: vec![id], on: true }).unwrap();
                }
                Target::Unit(id)
            }).collect();
            for (a, b) in scene.attacks {
                let (Target::Unit(id) | Target::Building(id)) = cast[*a] else { continue };
                pt.attacks.push((player(scene.cast[*a].0), id, cast[*b]));
            }
            if scene.rides > 0 && let Target::Unit(ship) = cast[0] {
                let units = cast[1..=scene.rides].iter().map(|t| if let Target::Unit(id) = t { *id } else { 0 }).collect();
                m.order(player(scene.cast[0].0), &Command::Board { units, ship }).unwrap();
            }
            for (a, x, y) in scene.moves {
                let Target::Unit(id) = cast[*a] else { continue };
                m.order(player(scene.cast[*a].0), &Command::Move { units: vec![id], to: Hex::from_plane(middle + Vec2::new(*x, *y)) }).unwrap();
            }
            if scene.name == "woods" {
                m.reveal();
            }
            if let (Target::Building(id), "strike") = (cast[0], scene.name) {
                m.buildings.get_mut(&id).unwrap().charge = 1e4;
                m.reveal();
            }
            if scene.name == "swim" && let Target::Unit(id) = cast[0] {
                m.order(0, &Command::Move { units: vec![id], to: pt.site.ring(3)[0] }).unwrap();
            }
        }
        Step::Watching(i, 0) if pt.scenes[i].name == "unfold" => {
            let who = player(pt.scenes[i].cast[0].0);
            if let Some(unit) = m.units.values().find(|u| u.def == "mcv" && u.hex.distance(pt.site) < 3).map(|u| u.id) {
                // Where it is flat, which may be a step away.
                let there = pt.site.spiral(5).into_iter().any(|h| {
                    let u = m.units.get_mut(&unit).unwrap();
                    (u.hex, u.at) = (h, h.to_plane());
                    m.order(who, &Command::Deploy { unit }).is_ok()
                });
                assert!(there, "nowhere to deploy");
            }
        }
        _ => {}
    }
}

/// Two players in a match for territory: some infantry for everything that can be
/// captured, and a target for the bomber.
fn stage_posts(pt: &mut Playtest, game: &mut Game, side: Faction, other: Faction) {
    let (posts, points) = (game.view.posts.clone(), game.view.points.clone());
    let Some(m) = game.practice() else { return };
    match pt.step {
        Step::Load if m.players.len() == 1 => {
            let starts = m.map.starts.clone();
            *m = Match::new(m.map.clone(), m.players[0].tech.clone(), vec![("Ann".into(), side, starts[0]), ("Bob".into(), other, starts[1])]);
            m.play_for(hardline_sim::landmark::Mode::Territory);
        }
        Step::Hold(0) if m.units.len() == 2 => {
            for p in &posts {
                let near = if p.what.objective() { 0 } else { 2 };
                let spots = (near..4).flat_map(|r| p.at.ring(r)).filter(|h| m.map.get(*h).is_some_and(|t| Kind::Infantry.cost(t.terrain).is_some())).take(3).collect::<Vec<_>>();
                spots.into_iter().for_each(|h| _ = m.spawn_unit(0, rifle(side), h));
            }
            pt.site = m.map.starts[1];
            let free = pt.site.spiral(8);
            for (def, near) in [("hq", 0), (if other == Faction::NeoAlliance { "windmill" } else { "tesla" }, 2), (if other == Faction::NeoAlliance { "nest" } else { "gatling" }, 2)] {
                free.iter().filter(|h| h.distance(pt.site) >= near).find_map(|h| put_up_now(m, 1, def, *h)).expect("room for a base");
            }
            for (i, def) in [if other == Faction::NeoAlliance { "tank" } else { "heavy_tank" }, if other == Faction::NeoAlliance { "helix" } else { "chinnuk" }, rifle(other)].into_iter().enumerate() {
                let at = free.iter().filter(|h| h.distance(pt.site) >= 3).find(|h| !m.occupied.contains_key(h) && m.units.values().all(|u| u.hex != **h) && m.map.get(**h).is_some_and(|t| Kind::Vehicle.cost(t.terrain).is_some())).copied();
                m.spawn_unit(1, def, at.unwrap_or_else(|| panic!("no room for the {i}th")));
            }
        }
        Step::Hold(n) if n == posts.len() * 2 => m.hurry([180.0, 90.0]),
        Step::Hold(FINISH) if points.first().is_some_and(|p| p.1 < 499.0) => m.hurry([499.5, 90.0]),
        _ => {}
    }
}

/// When it only takes a moment more to win.
const FINISH: usize = 60;

/// Two players and a town: riflemen in the street, then enemies who come for them.
fn stage_town(pt: &mut Playtest, game: &mut Game, side: Faction, other: Faction) {
    let Some(m) = game.practice() else { return };
    let street = |m: &Match, site: Hex, r: i32| {
        let blocked = HashSet::new();
        let way = |h: &Hex| m.map.get(*h).is_some_and(|t| t.terrain.buildable()) && find_path(&m.map, Kind::Infantry, &blocked, *h, site).is_some_and(|p| p.last() == Some(&site) && p.len() as i32 <= r + 3);
        site.ring(r).into_iter().filter(way).collect::<Vec<Hex>>()
    };
    match pt.step {
        Step::Load if m.players.len() == 1 => {
            let starts = m.map.starts.clone();
            *m = Match::new(m.map.clone(), m.players[0].tech.clone(), vec![("Ann".into(), side, starts[0]), ("Bob".into(), other, starts[1])]);
        }
        Step::Street(0) if m.units.len() == 2 => {
            // The house with the most others round it that has a street beside it.
            let houses: Vec<Hex> = m.map.iter().map(|t| t.0).filter(|h| towns::is_house(&m.map, *h)).collect();
            let others = |h: &Hex| houses.iter().filter(|o| o.distance(*h) <= 3).count();
            let open = |h: &Hex| h.neighbors().any(|n| m.map.get(n).is_some_and(|t| t.terrain.buildable()));
            pt.site = houses.iter().copied().filter(open).filter(|h| street(m, *h, 2).len() > 3).max_by_key(others).expect("a map with a town");
            for h in street(m, pt.site, 2).into_iter().take(4) {
                m.spawn_unit(0, rifle(side), h);
            }
        }
        Step::Siege(0) if m.units.values().filter(|u| u.owner == 1).count() == 1 => {
            let from: Vec<Hex> = (5..8).flat_map(|r| street(m, pt.site, r)).take(3).collect();
            let men: Vec<_> = from.into_iter().map(|h| m.spawn_unit(1, rifle(other), h)).collect();
            m.order(1, &Command::Stance { units: men.clone(), stance: Stance::Attack }).unwrap();
            m.order(1, &Command::Move { units: men, to: pt.site }).unwrap();
        }
        Step::Demolition(0) if !m.units.values().any(|u| u.def.ends_with("tank")) => {
            // Another one, which can be seen from the street.
            let near: Vec<Hex> = pt.site.spiral(7).into_iter().filter(|h| *h != pt.site && m.map.is_house(*h)).collect();
            let found = near.into_iter().find_map(|h| {
                let spots: Vec<Hex> = (3..5).flat_map(|r| h.ring(r)).filter(|s| m.map.get(*s).is_some_and(|t| t.terrain.buildable()) && m.map.can_step(Kind::Vehicle, *s, *s) && !m.units.values().any(|u| u.hex.distance(*s) < 2)).collect();
                let first = *spots.first()?;
                Some((h, first, *spots.iter().find(|s| s.distance(first) > 1)?))
            });
            let (house, a, b) = found.expect("a second house");
            pt.site = house;
            for h in [a, b] {
                m.spawn_unit(0, if side == Faction::NeoAlliance { "tank" } else { "heavy_tank" }, h);
            }
        }
        Step::Demolition(_) => {
            m.units.values_mut().filter(|u| u.def.ends_with("tank")).for_each(|u| (u.vitals.energy, u.vitals.ammo) = (200.0, Some(20)));
        }
        // The town at night.
        Step::Relieved if m.day < 0.7 => m.day = 0.72,
        _ => {}
    }
}

/// Times of day to look at: through sunset, and through sunrise.
fn hours() -> Vec<f32> {
    (0..=24).map(|i| 0.5 + i as f32 * 0.01).chain((0..=24).map(|i| (0.9 + i as f32 * 0.01) % 1.0)).collect()
}

/// A small base to watch the sky over.
fn stage_sky(pt: &mut Playtest, game: &mut Game, side: Faction) {
    let Some(m) = game.practice() else { return };
    let quiet = 1e6;
    match pt.step {
        Step::Camp if m.buildings.is_empty() => {
            m.sky.turn_in(quiet);
            let hub = m.map.starts[0];
            let power = if side == Faction::NeoAlliance { "windmill" } else { "tesla" };
            for def in ["hq", power, power, "pump", power, "barracks", if side == Faction::NeoAlliance { "nest" } else { "gatling" }] {
                let up = hub.spiral(9).into_iter().find_map(|h| m.put_up(0, def, h));
                assert!(up.is_some() || def == "pump", "nowhere for {def}");
            }
            pt.site = hub;
        }
        Step::Sky(i) if i < hours().len() => m.day = hours()[i],
        Step::Sky(_) => {
            m.day = 0.3;
            m.sky.turn_in(0.0);
        }
        // By day at first, and then in the dark.
        Step::Storm(i) => {
            m.sky.turn_in(quiet);
            m.day = if i < 4 { 0.3 } else { 0.8 };
        }
        Step::Clearing if m.sky.now.storm => m.sky.turn_in(0.0),
        _ => {}
    }
}

/// Once queued input has played out, check the current step and set up the next.
#[allow(clippy::too_many_arguments)]
fn direct(
    mut pt: ResMut<Playtest>,
    real: Res<Time<Real>>,
    (clock, sparks): (Res<Clock>, Res<Sparks>),
    (mode, screen_now, overlay, front, options): (Res<Mode>, Res<Screen>, Res<Overlay>, Res<Front>, Res<Options>),
    (hover, hint): (Res<HoverHex>, Res<DeployHint>),
    mut rig: ResMut<CameraRig>,
    game: Option<ResMut<Game>>,
    (toast, ids, props, servers, mut actions, models): (Res<Toast>, Res<Entities>, Res<Props>, Res<Servers>, ResMut<UiActions>, Option<Res<crate::assets::Models>>),
    cams: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    drawn: Query<(&GlobalTransform, Has<Selected>)>,
    args: Res<Args>,
    (buttons, fields): (Query<(&UiButton, &ComputedNode, &UiGlobalTransform)>, Query<(&Field, &ComputedNode, &UiGlobalTransform)>),
    mut pace: ResMut<Pace>,
    mut rival: ResMut<Rival>,
    (mut exit, mut close): (MessageWriter<AppExit>, MessageWriter<WindowCloseRequested>),
    (men, corpses, bolts, window, overlays): (Query<&Man>, Query<&Corpse>, Query<(), With<Bolt>>, Query<Entity, With<PrimaryWindow>>, Query<(), Or<(With<crate::units::Bars>, With<crate::relay::OfflineLabel>)>>),
) {
    if real.elapsed_secs() > *TIME_LIMIT {
        error!("playtest: timed out in {:?}; last message: {}", pt.step, toast.text);
        exit.write(AppExit::error());
        pt.step = Step::Exit;
        return;
    }
    macro_rules! check {
        ($cond:expr, $($msg:tt)+) => {
            if !$cond {
                error!("playtest: FAILED at {:?}: {} (last message: {})", pt.step, format!($($msg)+), toast.text);
                exit.write(AppExit::error());
                pt.step = Step::Exit;
                return;
            }
        };
    }
    let button = |action: UiAction| {
        buttons.iter().find(|(b, node, _)| b.action == action && node.size().x > 0.0).map(|(_, node, tf)| tf.translation * node.inverse_scale_factor)
    };
    let menu = |c: Choice| button(UiAction::Menu(c));
    let field = |f: Field| fields.iter().find(|x| *x.0 == f).map(|(_, node, tf)| tf.translation * node.inverse_scale_factor);
    let wanted = args.faction.unwrap_or_default();
    let other = Faction::ALL.into_iter().find(|f| *f != wanted).unwrap();
    // Before there is a match.
    let Some(mut game) = game else {
        if !pt.ops.is_empty() {
            return;
        }
        // Look at a page, press a button on it, go on.
        let (choice, picture, next) = match (pt.step, pt.lan) {
            (Step::Menu, _) => {
                if pt.online {
                    // Naming a server leads straight to the list.
                    check!(*front == Front::Online, "there should be a list of servers, not {front:?}");
                    pt.step = Step::List;
                    return;
                }
                check!(*screen_now == Screen::Menu && *front == Front::Title, "there should be a title, not {screen_now:?}, {front:?}");
                if !pt.lan {
                    actions.0.push(UiAction::Menu(Choice::Practice));
                    pt.step = Step::Lobby;
                    return;
                }
                (Choice::Page(Front::Lan), "0-title", Step::List)
            }
            (Step::List, true) => (Choice::Page(Front::New(None)), "0-lan", Step::NewMatch),
            (Step::List, false) => {
                let Some(s) = servers.list.first() else { return };
                (Choice::Page(Front::New(Some(s.url.clone()))), "0-menu", Step::NewMatch)
            }
            (Step::NewMatch, true) => (Choice::Host, "0-new", Step::Hosted),
            (Step::NewMatch, false) => {
                let Front::New(Some(at)) = &*front else { return };
                (Choice::Create(at.clone()), "0-new", Step::Host)
            }
            (Step::Left, _) => {
                check!(overlays.is_empty(), "{} bars or labels of the match are still there", overlays.iter().count());
                check!(*front == Front::Lan, "leaving should lead back to the games on the network, not {front:?}");
                pt.ops.push_back(Op::Wait(10));
                pt.key(KeyCode::Escape);
                pt.step = Step::Title;
                return;
            }
            (Step::Title, _) => {
                check!(*front == Front::Title, "Escape should lead back to the title, not {front:?}");
                info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
                (Choice::Exit, "5-title", Step::Exit)
            }
            _ => return,
        };
        let Some(at) = menu(choice) else { return };
        pt.ops.extend([Op::Cursor(at), Op::Wait(30), Op::Shot(picture), Op::Wait(10)]);
        pt.click(at, MouseButton::Left);
        pt.step = next;
        return;
    };
    // Not while it counts what reloading costs.
    let spoiled = !matches!(pt.step, Step::ToDepot | Step::Reload);
    // What the factories and turrets here take research for.
    if pt.units && !pt.research && let Some(m) = game.practice() {
        ["defences", "naval", "aviation"].iter().for_each(|r| m.players[0].tech.complete(r));
    }
    if let Some((at, part)) = pt.drain.take()
        && let Some(m) = game.practice()
    {
        at.spiral(1).into_iter().for_each(|h| m.deplete(h, part));
    }
    if pt.forces && let Some(m) = game.practice() {
        for p in &mut m.players {
            let e = &mut p.economy;
            // What comes out of wrecks needs room.
            let steel = if pt.doom { 1000.0 } else { 5000.0 };
            e.stock = Stock { water: 900.0, energy: e.room.energy.max(400.0), ore: 500.0, steel };
        }
    }
    if pt.units && spoiled && let Some(m) = game.practice().filter(|m| m.buildings.values().any(|b| b.site.is_none())) {
        let e = &mut m.players[0].economy;
        e.stock = Stock { water: 900.0, energy: e.room.energy, ore: 500.0, steel: 5000.0 };
    }
    if pt.infantry && pt.ops.is_empty() {
        stage_firefight(&mut pt, &mut game, wanted, other);
    }
    if pt.elites && let Some(m) = game.practice() {
        if matches!(pt.step, Step::Landing(..)) {
            m.units.retain(|_, u| u.owner == 0 || u.def == "mcv");
        }
        pt.attacks.retain(|(who, id, target)| m.order(*who, &Command::Attack { units: vec![*id], target: *target }).is_err());
    }
    if pt.elites && pt.ops.is_empty() {
        stage_scene(&mut pt, &mut game, wanted, other);
    }
    if pt.posts && pt.ops.is_empty() {
        stage_posts(&mut pt, &mut game, wanted, other);
    }
    if pt.town && pt.ops.is_empty() {
        stage_town(&mut pt, &mut game, wanted, other);
    }
    for man in &men {
        if !pt.acts.contains(&man.act()) {
            pt.acts.push(man.act());
        }
    }
    if !pt.sky && let Some(m) = game.practice() {
        // No weather here but what the test asks for.
        m.sky.turn_in(if pt.step == Step::Dark && !m.sky.now.storm { 0.0 } else { 1e6 });
    }
    if pt.sky && pt.ops.is_empty() {
        stage_sky(&mut pt, &mut game, wanted);
    }
    if pt.battle && pt.ops.is_empty() {
        stage_battle(&mut pt, &mut game, wanted, other);
    }
    // One aircraft has no ammunition for a whole hub: it does the first and the last of it.
    if pt.step == Step::Razing(1) && let Some(m) = game.practice() {
        for b in m.buildings.values_mut().filter(|b| b.def == "hq" && b.health < 19_999.0) {
            b.health = b.health.min(600.0);
        }
    }
    if matches!(pt.step, Step::Hunting | Step::ToDepot | Step::Reload) {
        pt.income = pt.income.min(game.view.economy.net.steel);
        pt.calm = pt.calm.max(game.view.economy.net.steel);
    }
    if !pt.ops.is_empty() {
        return;
    }
    let game = &*game;
    let Ok((cam, cam_tf)) = cams.single() else { return };
    struct Seen<'a> {
        v: &'a UnitView,
        own: &'a Orders,
        def: &'a UnitDef,
        at: Vec3,
        selected: bool,
    }
    let look = |id: &u32| ids.0.get(id).and_then(|e| drawn.get(*e).ok());
    let units: Vec<Seen> = game
        .view
        .units
        .iter()
        .filter_map(|v| {
            let (tf, selected) = look(&v.id)?;
            Some(Seen { v, own: v.own.as_ref()?, def: game.tech.unit(&v.def)?, at: tf.translation(), selected })
        })
        .collect();
    // The player's own buildings, and whether they are selected.
    let buildings: Vec<(&BuildingView, bool)> =
        game.view.buildings.iter().filter(|b| b.owner == game.you).map(|b| (b, look(&b.id).is_some_and(|l| l.1))).collect();
    let hubs = || buildings.iter().filter_map(|(b, s)| Some((*b, *s, b.work.as_ref()?)));
    let find = |id: &str| units.iter().find(|u| u.v.def == id);
    let attacking = units.iter().any(|u| u.own.attack.is_some());
    let map = &game.map;
    let blocked: HashSet<Hex> = game.occupied.keys().copied().collect();
    let economy = &game.view.economy;
    let screen = |p: Vec3| cam.world_to_viewport(cam_tf, p).ok();
    // Screen position of a hex, if visible clear of the HUD and not hidden.
    let hex_on_screen = |h: Hex| {
        let at = map.contains(h).then(|| map.on_ground(h))?;
        let p = screen(at.with_y(at.y.max(crate::map::WATER_Y)))?;
        let clear = (60.0..1270.0).contains(&p.x) && (90.0..820.0).contains(&p.y);
        let ray = cam.viewport_to_world(cam_tf, p).ok()?;
        let hit = ray_to_ground(map, ray)?;
        // A click there may be on a house in front of it.
        let house = models.as_ref().and_then(|m| crate::towns::pointed_at(map, m, ray, hit)).is_some_and(|o| o != h);
        (clear && !house && Hex::from_plane(Vec2::new(hit.x, hit.z)) == h).then_some(p)
    };
    // Where to click to hit the house of a hex, and no other in front of it.
    let wall_on_screen = |h: Hex| {
        (1..24).map(|i| map.on_ground(h) + Vec3::Y * 0.2 * i as f32).filter_map(screen).find(|p| {
            let hit = cam.viewport_to_world(cam_tf, *p).ok().and_then(|ray| Some((ray, ray_to_ground(map, ray)?)));
            hit.zip(models.as_ref()).and_then(|((ray, hit), m)| crate::towns::pointed_at(map, m, ray, hit)) == Some(h)
        })
    };
    // Units this close to a post charge faster than they can use energy up.
    let charging = |h: Hex| {
        let reach = (game.tech.recharge.range + 2) as f32 * crate::hex::HEX_WIDTH;
        buildings.iter().any(|(b, _)| b.online && Vec3::from(b.lens).xz().distance(h.to_plane()) < reach)
    };
    let owns = |id: &str| economy.owned.contains_key(id);

    let next = match pt.step {
        Step::Menu | Step::List | Step::NewMatch | Step::Left | Step::Title => return,
        Step::Lobby => {
            check!(*screen_now == Screen::Lobby, "practice should begin in the lobby, not at {screen_now:?}");
            let (Some(side), Some(start)) = (menu(Choice::Side(other)), menu(Choice::Start(1))) else { return };
            pt.click(side, MouseButton::Left);
            pt.click(start, MouseButton::Left);
            check!(menu(Choice::Colour(5)).is_some(), "no colours to choose from");
            pt.click(menu(Choice::Colour(5)).unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Cursor(Vec2::new(8.0, 8.0)), Op::Wait(60), Op::Shot("0-lobby"), Op::Wait(10)]);
            Step::OtherSide
        }
        Step::OtherSide => {
            let me = &game.lobby.as_ref().unwrap().players[0];
            check!(me.faction == other && me.start == 1 && me.colour == 5, "clicking should choose side, start and colour, not {me:?}");
            pt.click(menu(Choice::Side(wanted)).unwrap(), MouseButton::Left);
            pt.click(menu(Choice::Start(0)).unwrap(), MouseButton::Left);
            // The other playtests are about something else.
            if pt.units || args.biome.is_some() {
                Step::Go
            } else {
                pt.maps = vec![game.info.clone()];
                pt.enter_seed(field(Field::Seed).unwrap(), "Rusty Canyon");
                pt.ops.extend([Op::Cursor(Vec2::new(8.0, 8.0)), Op::Wait(40), Op::Shot("0-seed"), Op::Wait(10)]);
                Step::Seeded
            }
        }
        // The host makes maps from seeds: a typed one, any one, and the first again.
        Step::Seeded => {
            check!(game.info.seed == "Rusty Canyon", "typing a seed should make its map, not {:?}", game.info);
            check!(game.info.checksum != pt.maps[0].checksum && map.checksum() == game.info.checksum, "it should be another map");
            pt.maps.push(game.info.clone());
            pt.click(menu(Choice::RandomMap).unwrap(), MouseButton::Left);
            pt.ops.push_back(Op::Wait(20));
            Step::Random
        }
        Step::Random => {
            check!(pt.maps.iter().all(|m| m.checksum != game.info.checksum), "a random map should be a new one");
            let first = pt.maps[0].seed.clone();
            pt.enter_seed(field(Field::Seed).unwrap(), &first);
            pt.ops.push_back(Op::Wait(20));
            Step::Reseeded
        }
        Step::Reseeded => {
            check!(game.info == pt.maps[0] && map.checksum() == pt.maps[0].checksum, "the first seed should give the first map again");
            check!(game.lobby.as_ref().unwrap().players[0].start == 0, "the start should still be the chosen one");
            Step::Go
        }
        Step::Go if pt.posts && game.lobby.as_ref().is_some_and(|l| l.map.size != crate::map::Size::with_room(4)) => {
            // Large enough for all four buildings.
            pt.click(menu(Choice::Seats(4)).unwrap(), MouseButton::Left);
            pt.ops.push_back(Op::Wait(30));
            pt.click(menu(Choice::Mode(hardline_sim::landmark::Mode::Territory)).unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Wait(30), Op::Shot("1-territory"), Op::Wait(4)]);
            Step::Go
        }
        Step::Go => {
            pt.click(menu(Choice::Ready(true)).unwrap(), MouseButton::Left);
            pt.ops.push_back(Op::Wait(10));
            Step::Load
        }
        // Online: open a match and wait for the other player.
        Step::Hosted => {
            let l = game.lobby.as_ref().unwrap();
            check!(*screen_now == Screen::Lobby && l.alone() && !l.reveal && game.online(), "should be alone in a lobby of its own: {l:?}");
            let copy = |b: &&UiButton| matches!(&b.action, UiAction::Menu(Choice::Copy(t)) if t.contains(&format!("join {}", game.code)));
            check!(buttons.iter().filter(|b| copy(&b.0)).count() == 2 && buttons.iter().any(|b| matches!(&b.0.action, UiAction::Menu(Choice::Copy(t)) if t.contains("bot.py"))), "there should be something to copy for an AI");
            if args.playtest_teams {
                pt.step = Step::Crew(0);
                return;
            }
            let code = game.code.clone();
            let (tx, rx) = std::sync::mpsc::channel();
            pt.click(menu(Choice::Reveal(true)).unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Cursor(Vec2::new(8.0, 8.0)), Op::Wait(40), Op::Shot("1-alone"), Op::Wait(10)]);
            // Finds it by itself: there is no index at that address.
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                let found = find_match("http://127.0.0.1:1", &code);
                let _ = tx.send(found.and_then(|address| Session::open(Seat::Join { address, code }, "Rival", 10.0, Form::Json)));
            });
            rival.joining = Some(Mutex::new(rx));
            Step::Revealed
        }
        Step::Crew(0) => {
            let (Some(l), Some(at)) = (game.lobby.as_ref(), menu(Choice::Seats(4))) else { return };
            if l.seats != 4 {
                pt.click(at, MouseButton::Left);
                pt.ops.push_back(Op::Wait(60));
                return;
            }
            check!(l.starts.len() == 4 && game.map.width == 100, "four players need a larger map");
            if let Some(s) = rival.session.take() {
                rival.crew.push(s);
            }
            if rival.crew.len() < 3 {
                if rival.joining.is_none() {
                    let seat = Seat::Join { address: game.address().unwrap().into(), code: game.code.clone() };
                    let name = ["Ally", "Foe", "Another foe"][rival.crew.len()];
                    rival.joining = Some(Mutex::new(open_in_background(seat, name.into(), 10.0, Form::Json)));
                }
                return;
            }
            for (s, words) in rival.crew.iter_mut().zip(["choose alliance team 1", "choose federation team 2", "choose federation team 2"]) {
                tell(s, words);
            }
            pt.ops.extend([Op::Cursor(Vec2::new(8.0, 8.0)), Op::Wait(50), Op::Shot("1-teams"), Op::Wait(5)]);
            Step::Crew(1)
        }
        Step::Crew(1) => {
            let l = game.lobby.as_ref().unwrap();
            check!(l.players.iter().map(|p| p.team).eq([0, 0, 1, 1]) && menu(Choice::Team(1)).is_some(), "there should be two teams: {l:?}");
            rival.crew.iter_mut().for_each(|s| tell(s, "ready"));
            pt.click(menu(Choice::Ready(true)).unwrap(), MouseButton::Left);
            pt.ops.push_back(Op::Wait(40));
            Step::Crew(2)
        }
        Step::Crew(2) => {
            if game.lobby.is_some() {
                return;
            }
            check!(game.view.units.len() == 2, "the own MCV and the ally's should be in sight");
            pt.key(KeyCode::Space);
            tell(&mut rival.crew[0], "deploy");
            Step::Crew(3)
        }
        Step::Crew(3) => {
            let Some(theirs) = game.view.buildings.iter().find(|b| b.owner == 1 && b.site.is_none()).filter(|_| owns("hq")) else { return };
            rig.focus = map.on_ground(theirs.at);
            pt.ops.extend([Op::Wait(40), Op::Shot("2-ally"), Op::Wait(5)]);
            pt.key(KeyCode::KeyH);
            pt.ops.push_back(Op::Wait(20));
            pt.key(KeyCode::F10);
            pt.ops.extend([Op::Wait(20), Op::Shot("3-panel"), Op::Wait(5)]);
            Step::Crew(4)
        }
        Step::Crew(4) => {
            pt.click(menu(Choice::GiveUp).unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Wait(12), Op::Shot("4-out"), Op::Wait(200)]);
            Step::Crew(5)
        }
        Step::Crew(5) => {
            check!(*overlay == Overlay::Out && game.view.outcome.is_none(), "should be out while the ally plays on, not {overlay:?}");
            check!(game.view.buildings.iter().all(|b| b.owner == 1) && !game.view.buildings.is_empty(), "everything of the loser's has blown up, and the ally is still in sight");
            pt.click(menu(Choice::Close).unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Wait(20), Op::Shot("5-watching"), Op::Wait(5)]);
            Step::Crew(6)
        }
        Step::Crew(6) => {
            check!(*overlay == Overlay::None, "the panel should be gone");
            rival.crew.iter_mut().skip(1).for_each(|s| tell(s, "surrender"));
            Step::Crew(7)
        }
        Step::Crew(_) => {
            if game.view.outcome.is_none() || *overlay != Overlay::End || rival.crew[0].view.outcome.is_none() {
                return;
            }
            check!(game.view.outcome == Some(Outcome::Won) && rival.crew[0].view.outcome == Some(Outcome::Won), "the whole team should have won");
            pt.ops.extend([Op::Wait(20), Op::Shot("6-won"), Op::Wait(5)]);
            Step::Leaving
        }
        Step::Revealed => {
            check!(game.lobby.as_ref().unwrap().reveal, "the map should be revealed");
            Step::Company
        }
        Step::Company => {
            let l = game.lobby.as_ref().unwrap();
            if rival.session.is_none() || l.players.len() < 2 {
                return;
            }
            check!(!l.reveal && !l.alone(), "with company there should be fog of war: {l:?}");
            close.write(WindowCloseRequested { window: window.single().unwrap() });
            pt.ops.extend([Op::Wait(20), Op::Shot("2-quit"), Op::Wait(10)]);
            Step::Asked
        }
        Step::Asked => {
            check!(*overlay == Overlay::Quit, "it should ask before ending the match for others");
            pt.click(menu(Choice::Close).unwrap(), MouseButton::Left);
            rival.say("leave");
            pt.ops.push_back(Op::Wait(40));
            Step::AloneAgain
        }
        Step::AloneAgain => {
            let l = game.lobby.as_ref().unwrap();
            check!(l.alone() && *overlay == Overlay::None, "should be alone again: {l:?}, {overlay:?}");
            pt.click(menu(Choice::Reveal(true)).unwrap(), MouseButton::Left);
            pt.ops.push_back(Op::Wait(20));
            pt.click(menu(Choice::Ready(true)).unwrap(), MouseButton::Left);
            pt.ops.push_back(Op::Wait(40));
            Step::Exploring
        }
        Step::Exploring => {
            if game.lobby.is_some() {
                return;
            }
            check!(game.view.revealed && game.sight.tiles().iter().all(|t| *t), "everything should be in sight");
            check!(game.view.outcome.is_none() && game.view.players.len() == 1 && units.len() == 1, "the match should go on alone");
            pt.ops.extend([Op::Wait(60), Op::Shot("3-revealed"), Op::Wait(5)]);
            pt.key(KeyCode::F10);
            pt.ops.extend([Op::Wait(20), Op::Shot("4-panel"), Op::Wait(5)]);
            Step::Panel
        }
        Step::Panel => {
            let Some(at) = menu(Choice::Panel(Overlay::Options)) else { return };
            pt.click(at, MouseButton::Left);
            pt.ops.extend([Op::Wait(20), Op::Shot("5-options"), Op::Wait(5)]);
            Step::Options
        }
        // Buttons have to work as well when the world is drawn smaller.
        Step::Options => {
            let half = Options { scale: 50, ..default() };
            let Some(at) = menu(if *options == half { Choice::Panel(Overlay::Pause) } else { Choice::Options(half) }) else { return };
            pt.click(at, MouseButton::Left);
            pt.ops.push_back(Op::Wait(40));
            if *options != half {
                return;
            }
            pt.ops.extend([Op::Shot("6-half"), Op::Wait(5)]);
            Step::Leaving
        }
        Step::Leaving => {
            let Some(at) = menu(Choice::Leave) else { return };
            pt.click(at, MouseButton::Left);
            Step::Left
        }
        Step::Host => {
            check!(*screen_now == Screen::Lobby && game.lobby.as_ref().unwrap().players.len() == 1, "should wait in the lobby");
            check!(game.code.len() == 4 && game.online(), "the match should have a code");
            pt.click(menu(Choice::Speed(4.0)).unwrap(), MouseButton::Left);
            Step::Await
        }
        Step::Await => {
            if rival.session.is_none() {
                if rival.joining.is_none() {
                    let seat = Seat::Join { address: args.server.clone().unwrap(), code: game.code.clone() };
                    rival.joining = Some(Mutex::new(open_in_background(seat, "Rival".into(), 10.0, Form::Json)));
                }
                return;
            }
            // The nearest start, so that it won't have far to drive.
            let starts = &map.starts;
            let near = (1..starts.len()).min_by_key(|i| starts[*i].distance(starts[0])).unwrap();
            if rival.session.as_ref().unwrap().lobby.as_ref().unwrap().players[1].start as usize != near {
                rival.say(&format!("choose {}", near + 1));
            }
            rival.say(&format!("choose {}", wanted.name()));
            rival.say("ready");
            pt.click(menu(Choice::Side(wanted)).unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Cursor(Vec2::new(8.0, 8.0)), Op::Wait(40), Op::Shot("1-lobby"), Op::Wait(5)]);
            Step::Joined
        }
        Step::Joined => {
            let l = game.lobby.as_ref().unwrap();
            check!(l.players.len() == 2 && l.players[1].ready && !l.players[0].ready && l.speed == 4.0, "both should be in the lobby: {l:?}");
            check!(l.players[0].faction == l.players[1].faction, "both may take the same side");
            pt.click(menu(Choice::Ready(true)).unwrap(), MouseButton::Left);
            pt.ops.push_back(Op::Wait(25));
            Step::Opened
        }
        Step::Opened => {
            check!(*screen_now == Screen::Playing, "the match should begin once both are ready");
            check!(game.view.units.len() == 1 && units[0].selected, "only the own MCV should be in sight, and selected");
            check!(rig.focus.distance(map.on_ground(map.starts[0])) < 1.0, "the camera should be at the chosen start");
            pt.target = map.starts[0];
            pt.key(KeyCode::Space);
            // Over it goes, straight for the other's base.
            let to = map.starts[0].ring(6).into_iter().find(|h| map.get(*h).is_some_and(|t| t.terrain.buildable())).unwrap();
            rival.say(&format!("move all {},{}", to.q, to.r));
            Step::Muster(0)
        }
        // A drone from the hub, barracks from the drone, a rifleman from those.
        Step::Muster(0) => {
            if !owns("hq") {
                return;
            }
            let at = button(UiAction::Produce("drone".into()));
            check!(at.is_some(), "the new hub should be selected and offer a drone");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Raised(0)
        }
        Step::Raised(0) => {
            if find("drone").is_none() {
                return;
            }
            check!(game.view.buildings.len() == 1, "the enemy's base should be hidden");
            pt.click(button(UiAction::Build("barracks".into())).unwrap(), MouseButton::Left);
            Step::Muster(1)
        }
        Step::Muster(1) => {
            check!(*mode == Mode::Placing("barracks".into()), "should be placing barracks");
            let site = pt.target.spiral(6).into_iter().find(|h| game.scene().placement_from_menu("barracks", *h).is_ok() && hex_on_screen(*h).is_some());
            check!(site.is_some(), "nowhere for barracks");
            pt.site = site.unwrap();
            let at = hex_on_screen(pt.site).unwrap();
            pt.click(at, MouseButton::Left);
            Step::Raised(1)
        }
        Step::Raised(1) => {
            if !owns("barracks") {
                return;
            }
            let at = hex_on_screen(pt.site).unwrap();
            pt.click(at, MouseButton::Left);
            Step::Muster(2)
        }
        Step::Muster(_) => {
            let at = button(UiAction::Produce(rifle(game.faction()).into()));
            check!(at.is_some(), "the barracks should offer a rifleman");
            pt.click(at.unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Wait(5), Op::Shot("2-base")]);
            Step::Raised(2)
        }
        Step::Raised(2) => {
            if find(rifle(game.faction())).is_none() {
                return;
            }
            pt.ops.push_back(Op::Wait(15));
            Step::Raised(3)
        }
        Step::Raised(_) => {
            // Once it has walked out of the barracks.
            let still = |r: &&Seen| r.own.path.is_empty() && r.at.xz().distance(r.v.at.into()) < 0.02;
            let Some(r) = find(rifle(game.faction())).filter(still) else { return };
            let Some(at) = screen(r.at + Vec3::Y * 0.3) else { return };
            pt.click(at, MouseButton::Left);
            Step::Lure
        }
        Step::Lure => {
            check!(find(rifle(game.faction())).unwrap().selected, "clicking the rifleman should select it");
            let Some(enemy) = game.view.units.iter().find(|u| u.owner != game.you).filter(|u| !u.moving) else { return };
            check!(enemy.own.is_none(), "an enemy's orders are its own business");
            rig.focus = map.on_ground(enemy.hex);
            pt.ops.extend([Op::Wait(25), Op::Shot("3-enemy"), Op::Wait(3)]);
            Step::Sighted
        }
        Step::Sighted => {
            let enemy = game.view.units.iter().find(|u| u.owner != game.you).unwrap();
            let at = look(&enemy.id).and_then(|l| screen(l.0.translation() + Vec3::Y * 0.3));
            pt.click(at.unwrap(), MouseButton::Right);
            Step::Shooting
        }
        Step::Shooting => {
            if game.view.outcome.is_none() {
                let mcv = game.view.units.iter().find(|u| u.owner != game.you);
                check!(attacking || mcv.is_none(), "a right click on the enemy should attack it");
                if mcv.is_some_and(|u| u.health < 330.0) && !pt.photographed {
                    pt.photographed = true;
                    pt.ops.push_back(Op::Shot("4-attack"));
                }
                return;
            }
            pt.ops.extend([Op::Wait(20), Op::Shot("5-victory"), Op::Wait(5)]);
            Step::Won
        }
        Step::Won => {
            check!(game.view.outcome == Some(Outcome::Won) && *overlay == Overlay::End, "without its only MCV the enemy has lost");
            check!(rival.session.as_ref().unwrap().view.outcome == Some(Outcome::Lost), "the rival should know, too");
            check!(menu(Choice::Leave).is_some(), "there should be a way back");
            info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
            exit.write(AppExit::Success);
            Step::Exit
        }
        Step::Load => {
            if units.is_empty() {
                return;
            }
            check!(*screen_now == Screen::Playing && game.faction() == wanted, "should have changed sides and gone on");
            check!(units[0].v.hex == map.starts[0] && units[0].selected, "the MCV should be at the chosen start, and selected");
            if pt.sky {
                pt.step = Step::Camp;
                return;
            }
            if pt.elites {
                pace.0 = 1.0;
                pt.step = if pt.forces && !pt.wings && !pt.wheels && !pt.doom { Step::Palisade(0) } else { Step::Scene(0) };
                return;
            }
            if pt.posts {
                pace.0 = 1.0;
                pt.step = Step::Hold(0);
                return;
            }
            if pt.infantry || pt.town {
                pace.0 = 1.0;
                pt.step = if pt.town { Step::Street(0) } else { Step::Squads };
                return;
            }
            rig.distance = 24.0;
            pt.ops.extend([Op::Wait(60), Op::Shot("1-start")]);
            pt.key(KeyCode::Escape);
            Step::LockedButton
        }
        Step::LockedButton => {
            check!(units.iter().all(|u| !u.selected), "Esc should deselect");
            let at = button(UiAction::Build("steelworks".into()));
            check!(at.is_some(), "no steel works button");
            pt.click(at.unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Wait(10), Op::Shot("1-tooltip"), Op::Wait(4)]);
            Step::SelectMcv
        }
        Step::SelectMcv => {
            check!(*mode == Mode::Normal, "a locked building must not enter placement");
            check!(toast.text.starts_with("Requires"), "locked building should say what it needs");
            let at = units.first().and_then(|u| screen(u.at));
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Drive
        }
        Step::Drive => {
            let mcv = &units[0];
            check!(mcv.selected, "clicking the MCV should select it");
            let hq = game.tech.building("hq").unwrap();
            let goal = (1..6).rev().flat_map(|r| mcv.v.hex.ring(r)).find(|h| {
                check_site(map, &game.occupied, hq, *h).is_ok()
                    && map.near(*h, |m, n| m.is_shore(n))
                    && map.near(*h, |m, n| m.is_ore_site(n))
                    && hex_on_screen(*h).is_some()
                    && find_path(map, Kind::Vehicle, &blocked, mcv.v.hex, *h).is_some_and(|p| p.last() == Some(h))
            });
            check!(goal.is_some(), "nowhere to drive to");
            pt.target = goal.unwrap();
            pt.click(hex_on_screen(goal.unwrap()).unwrap(), MouseButton::Right);
            // Slowly, as the cursor has to catch it on its way.
            pace.0 = 1.0;
            Step::Deploy
        }
        Step::Deploy => {
            if units.iter().any(|u| !u.own.path.is_empty()) {
                if !pt.photographed {
                    pt.photographed = true;
                    pt.ops.push_back(Op::Shot("1-goal"));
                    // It will drive through under the cursor.
                    let path = &units[0].own.path;
                    pt.ops.extend(path.get(path.len() / 2).and_then(|h| hex_on_screen(*h)).map(Op::Cursor));
                }
                pt.refused |= hint.0 == Some((units[0].v.id, false));
                return;
            }
            pt.photographed = false;
            let mcv = &units[0];
            check!(mcv.v.hex == pt.target, "MCV should reach the ordered hex");
            check!(mcv.own.energy < mcv.def.energy, "driving should use energy");
            pace.0 = SPEED;
            check!(pt.refused, "the cursor should show that a moving MCV can't deploy");
            pt.ops.extend([Op::Cursor(screen(mcv.at).unwrap()), Op::Wait(5)]);
            Step::Ready
        }
        Step::Ready => {
            check!(hint.0 == Some((units[0].v.id, true)), "the cursor should show that the MCV can deploy, not {:?}", hint.0);
            pt.click(screen(units[0].at).unwrap(), MouseButton::Right);
            Step::HubReady
        }
        Step::HubReady => {
            check!(units.is_empty(), "the MCV should become a building");
            check!(hint.0.is_none(), "the cursor should be the usual one again");
            if !owns("hq") {
                return;
            }
            rig.focus = map.on_ground(pt.target);
            // Not without a drone.
            let power = button(UiAction::Build(pt.order[0].into())).unwrap();
            pt.click(power, MouseButton::Left);
            Step::FirstDrone
        }
        Step::FirstDrone => {
            check!(*mode == Mode::Normal, "building should need a drone");
            check!(toast.told("Builder Drone"), "the player should be told to build a drone");
            check!(hubs().next().is_some_and(|h| h.1), "the new hub should be selected");
            let at = button(UiAction::Produce("drone".into()));
            check!(at.is_some(), "no drone button with the hub selected");
            pt.click(at.unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Wait(10), Op::Shot("2-hub")]);
            Step::DroneOut
        }
        Step::DroneOut => {
            if units.is_empty() {
                return;
            }
            check!(units.iter().all(|u| u.def.builds), "the hub should build a drone");
            Step::PickBuilding(0)
        }
        Step::PickBuilding(i) => {
            let id = pt.order[i];
            if game.scene().can_start(game.tech.building(id).unwrap()).is_err() {
                return; // saving up
            }
            let at = button(UiAction::Build(id.into()));
            if at.is_none() && !pt.refused {
                // In the other menu.
                pt.refused = true;
                let tab = if game.tech.building(id).unwrap().defence { DEFENCES } else { "" };
                pt.click(button(UiAction::Tab(tab.into())).unwrap(), MouseButton::Left);
                pt.ops.push_back(Op::Wait(6));
                return;
            }
            pt.refused = false;
            check!(at.is_some(), "no {id} button");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Aim(i)
        }
        Step::Aim(i) => {
            let id = pt.order[i];
            check!(*mode == Mode::Placing(id.into()), "clicking the {id} button should start placement");
            let around = || pt.target.spiral(game.tech.build_radius + 1).into_iter();
            let def = game.tech.building(id).unwrap();
            let scene = game.scene();
            let bridges = |h: &Hex| {
                i != pt.cut_off + 1 || h.distance(pt.site) <= game.tech.relay_range
            };
            let site = around()
                .filter(|h| scene.placement_from_menu(id, *h).is_ok() && bridges(h))
                .filter(|h| scene.link_at(def, *h).is_some() == (i != pt.cut_off))
                .min_by_key(|h| {
                    // Leave ore tiles for the mine.
                    let ore = ore_near(map, *h) as i32;
                    (if id == "mine" { -ore } else { ore.min(1) }, h.distance(pt.target))
                });
            check!(site.is_some(), "no site in range for {id}");
            pt.site = site.unwrap();
            rig.yaw = 0.0;
            rig.focus = map.on_ground(pt.site);
            pt.ops.push_back(Op::Wait(6));
            Step::PlaceBuilding(i)
        }
        Step::PlaceBuilding(i) => {
            let at = hex_on_screen(pt.site);
            if at.is_none() && rig.yaw < 4.0 {
                // Behind a house or a hill: from another side.
                rig.yaw += std::f32::consts::FRAC_PI_2;
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            check!(at.is_some(), "the {} site should be on screen", pt.order[i]);
            let shot = if i == pt.cut_off {
                Some("3-out-of-range")
            } else {
                (i == 6).then_some(if pt.units { "4-shipyard" } else { "4-placing" })
            };
            if let Some(name) = shot.or((pt.order[i] == "mine").then_some("4-ore")) {
                pt.ops.extend([Op::Cursor(at.unwrap()), Op::Wait(25), Op::Shot(name), Op::Wait(3)]);
            }
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Built(i)
        }
        Step::Built(i) => {
            let id = pt.order[i];
            let want = pt.order[..=i].iter().filter(|b| **b == id).count();
            check!(buildings.iter().filter(|(b, _)| b.def == id).count() == want, "{id} was not placed (hover {:?})", hover.0);
            check!(*mode == Mode::Normal, "placement should end after building");
            let built = buildings.iter().find(|(b, _)| b.at == pt.site).unwrap().0;
            let unfinished = built.site.is_some();
            let builders = units.iter().filter(|u| u.v.building.is_some()).count();
            if let Some(progress) = built.site.map(|c| c.progress) {
                check!(progress == 0.0 || builders > 0 || pt.progress != progress, "{id} should be built by the drone");
                check!(builders > 0 || pt.progress == progress || pt.progress < 0.0, "{id} should wait for the drone");
                if builders == 1 && !pt.photographed && pt.order[i] == "steelworks" && progress > 6.5 {
                    pt.photographed = true;
                    pt.ops.push_back(Op::Shot("4-building"));
                }
                pt.progress = if builders > 0 { -1.0 } else { progress };
            }
            if unfinished || !pt.settled {
                pt.settled = !unfinished;
                pt.ops.push_back(Op::Wait(4));
                return;
            }
            pt.settled = false;
            pt.progress = -1.0;
            if id == "academy" {
                pt.ops.push_back(Op::Shot("4-academy"));
            }
            check!(built.online == (i != pt.cut_off), "{id} should be {}", if i == pt.cut_off { "offline" } else { "linked" });
            if i == pt.cut_off {
                check!(economy.owned[id] as usize == want - 1, "an offline building must not count");
                check!(toast.told("out of relay range"), "the player should be told it is offline");
                pt.ops.extend([Op::Wait(20), Op::Shot("3-offline")]);
            }
            if i == pt.cut_off + 1 {
                check!(buildings.iter().all(|(b, _)| b.online), "the relay post should bring the outpost online");
                pt.ops.extend([Op::Wait(20), Op::Shot("3-relayed")]);
            }
            info!("playtest: {id} finished on day {} at {:.2}, {:?}", clock.days, clock.day, economy.stock);
            if i + 1 < pt.order.len() {
                Step::PickBuilding(i + 1)
            } else if pt.battle {
                rig.focus = map.on_ground(built.at);
                Step::Recruit
            } else if pt.research {
                Step::Open(0)
            } else if pt.units {
                Step::FindFactory(0)
            } else {
                rig.focus = map.on_ground(buildings.iter().find(|(b, _)| b.def == "pump").unwrap().0.at);
                pt.ops.push_back(Op::Wait(8));
                Step::Switch(0)
            }
        }
        Step::Switch(i) => {
            let (pump, selected) = *buildings.iter().find(|(b, _)| b.def == "pump").unwrap();
            match i {
                0 => {
                    check!(button(UiAction::Power(false)).is_none(), "nothing to shut down is selected");
                    let at = pump.tiles.iter().filter_map(|h| hex_on_screen(*h)).find(|p| units.iter().all(|u| screen(u.at).is_none_or(|q| q.distance(*p) > 50.0)));
                    check!(at.is_some(), "the pump is off screen");
                    pt.click(at.unwrap(), MouseButton::Left);
                }
                1 => {
                    check!(selected && !pump.off, "clicking the pump should select it");
                    check!(button(UiAction::Power(true)).is_none(), "it is running already");
                    let at = button(UiAction::Power(false));
                    check!(at.is_some(), "no button to shut the pump down");
                    pt.click(at.unwrap(), MouseButton::Left);
                    pt.ops.extend([Op::Wait(20), Op::Shot("4-shut-down"), Op::Wait(4)]);
                }
                2 => {
                    check!(pump.off && pump.online, "the button should shut the pump down");
                    check!(button(UiAction::Power(true)).is_some() && button(UiAction::Power(false)).is_none(), "there should be a button to start it up");
                    pt.key(KeyCode::KeyO);
                    pt.ops.push_back(Op::Wait(15));
                }
                _ => check!(!pump.off, "O should start it up again"),
            }
            if i < 3 { Step::Switch(i + 1) } else { Step::Dig(0) }
        }
        Step::Dig(i) => {
            let mine = buildings.iter().find(|(b, _)| b.def == "mine").map(|(b, s)| (b.id, b.at, *s));
            match i {
                0 => {
                    let (_, at, _) = mine.unwrap();
                    pt.saved = rig.distance;
                    (rig.focus, rig.distance) = (map.on_ground(at), 13.0);
                    pt.target = at;
                    pt.ops.extend([Op::Wait(30), Op::Shot("4-ore-full"), Op::Wait(4)]);
                    pt.drain = Some((at, 0.3));
                    pace.0 = 1.0;
                }
                1 => {
                    let at = pt.target;
                    pt.click(hex_on_screen(at).unwrap(), MouseButton::Left);
                    pt.ops.extend([Op::Wait(130), Op::Shot("4-ore-low"), Op::Wait(4)]);
                }
                2 => {
                    check!(mine.is_some_and(|m| m.2), "clicking the mine should select it");
                    let at = pt.target;
                    let (left, all) = game.ore_around(at);
                    check!(left > 0.0 && left < all * 0.35, "{left} of {all} ore left");
                    pt.drain = Some((at, 0.002));
                    pt.ops.push_back(Op::Wait(200));
                }
                3 => {
                    check!(toast.told("has no ore left"), "the player should be told that the mine is empty");
                    check!(game.ore_around(pt.target).0 == 0.0 && !map.is_ore_site(pt.target), "the ore should be gone");
                    pt.ops.extend([Op::Wait(110), Op::Shot("4-ore-empty"), Op::Wait(4)]);
                }
                4 => {
                    let at = button(UiAction::CancelSite);
                    check!(at.is_some(), "no button to remove the empty mine");
                    pt.click(at.unwrap(), MouseButton::Left);
                    pt.ops.push_back(Op::Wait(20));
                }
                _ => {
                    check!(mine.is_none(), "the empty mine should be gone");
                    pace.0 = SPEED;
                    (rig.focus, rig.distance) = (map.on_ground(pt.site), pt.saved);
                }
            }
            if i < 5 { Step::Dig(i + 1) } else { Step::GatherDrones }
        }
        // With units selected the panel shows their orders, or else the menu.
        Step::Sidebar(i) => {
            let menu = button(UiAction::Build("pump".into())).is_some() || button(UiAction::Build("wall".into())).is_some();
            let orders = button(UiAction::Stop).is_some();
            check!(units.iter().any(|u| u.selected), "the units should stay selected");
            check!(menu != orders, "either orders or the menu, not both or neither");
            check!(orders == (i % 2 == 0), "{}", if orders { "the menu should show" } else { "the orders should be back" });
            check!((button(UiAction::Orders).is_some()) == menu, "the way back belongs to the menu");
            match i {
                0 => {
                    pt.ops.push_back(Op::Shot("a0-orders"));
                    pt.key(KeyCode::Tab);
                }
                1 => {
                    pt.ops.push_back(Op::Shot("a1-menu"));
                    pt.key(KeyCode::Escape);
                }
                2 | 3 => pt.click(button(UiAction::Tab(DEFENCES.into())).unwrap(), MouseButton::Left),
                4 => pt.key(KeyCode::Tab),
                5 => pt.click(button(UiAction::Orders).unwrap(), MouseButton::Left),
                _ => {}
            }
            pt.ops.push_back(Op::Wait(8));
            if i < 6 { Step::Sidebar(i + 1) } else { Step::Inside }
        }
        // The battle: four riflemen into the nest, told to attack, against a tank.
        Step::Recruit => {
            if units.iter().filter(|u| is_rifle(&u.v.def)).count() < 4 {
                return;
            }
            let Some(u) = find("engineer").filter(|u| u.v.mending.is_some()) else { return };
            if !pt.photographed {
                pt.photographed = true;
                pt.saved = rig.distance;
                (rig.focus, rig.distance, pace.0) = (u.at, 7.0, 1.0);
                pt.ops.extend([Op::Wait(90), Op::Shot("b0-engineer"), Op::Wait(4)]);
                return;
            }
            pt.photographed = false;
            (rig.focus, rig.distance, pace.0) = (map.on_ground(pt.site), pt.saved, SPEED);
            pt.ops.push_back(Op::Wait(10));
            Step::Gather
        }
        Step::Gather => {
            let spots: Vec<Vec2> = units.iter().filter(|u| is_rifle(&u.v.def)).filter_map(|u| screen(u.at)).collect();
            check!(spots.len() == 4, "the riflemen should be on screen");
            pt.ops.extend([
                Op::Cursor(spots.iter().copied().reduce(Vec2::min).unwrap() - 12.0),
                Op::Wait(3),
                Op::Mouse(MouseButton::Left, ButtonState::Pressed),
                Op::Wait(2),
                Op::Cursor(spots.iter().copied().reduce(Vec2::max).unwrap() + 12.0),
                Op::Wait(2),
                Op::Mouse(MouseButton::Left, ButtonState::Released),
                Op::Wait(4),
            ]);
            Step::Garrison
        }
        Step::Garrison => {
            check!(units.iter().filter(|u| is_rifle(&u.v.def)).all(|u| u.selected), "the box should select the riflemen");
            let at = hex_on_screen(pt.site).unwrap();
            pt.click(at, MouseButton::Right);
            pt.ops.push_back(Op::Wait(8));
            Step::Sidebar(0)
        }
        Step::Inside => {
            let men = || units.iter().filter(|u| is_rifle(&u.v.def));
            if men().any(|u| !u.own.path.is_empty()) {
                if !pt.photographed {
                    pt.photographed = true;
                    pt.ops.push_back(Op::Shot("b0-goal"));
                }
                return;
            }
            pt.photographed = false;
            check!(men().all(|u| u.v.hex == pt.site && u.v.cover), "all four should be in the nest, in cover");
            check!(men().all(|u| u.own.stance == Stance::Pursue), "new units should return fire and pursue");
            let at = button(UiAction::Stance(Stance::ReturnFire));
            check!(at.is_some(), "no stance buttons for selected riflemen");
            pt.click(at.unwrap(), MouseButton::Left);
            pace.0 = 1.0;
            rig.distance = 13.0;
            pt.ops.extend([Op::Wait(40), Op::Shot("b1-nest"), Op::Wait(4)]);
            Step::Stance
        }
        Step::Stance => {
            check!(units.iter().filter(|u| is_rifle(&u.v.def)).all(|u| u.own.stance == Stance::ReturnFire), "the button should set their stance");
            pt.key(KeyCode::F4);
            Step::Defend
        }
        Step::Defend => {
            let men = || units.iter().filter(|u| is_rifle(&u.v.def));
            check!(men().all(|u| u.own.stance == Stance::Attack), "F4 should set it as well");
            let foe = game.view.units.iter().find(|u| u.owner != game.you);
            let firing = buildings.iter().any(|(b, _)| b.aim.is_some()) && men().any(|u| u.v.aim.is_some());
            if foe.is_some() && firing && !pt.photographed {
                pt.photographed = true;
                pt.ops.extend([Op::Wait(12), Op::Shot("b2-battle"), Op::Wait(3), Op::Shot("b3-battle"), Op::Wait(2), Op::Shot("b4-battle"), Op::Wait(2), Op::Shot("b5-battle"), Op::Wait(1), Op::Shot("b6-battle"), Op::Wait(1), Op::Shot("b7-battle"), Op::Wait(4)]);
                return;
            }
            if foe.is_some() || !pt.photographed {
                return;
            }
            check!(men().count() > 0, "four riflemen in cover and a turret should beat one tank");
            info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
            exit.write(AppExit::Success);
            Step::Exit
        }
        Step::Squads => {
            if men.iter().count() < SQUAD {
                return;
            }
            let mine = units.iter().find(|u| is_rifle(&u.v.def)).unwrap().at;
            (rig.focus, rig.distance, rig.pitch, rig.yaw) = (mine, 6.0, 0.5, 2.6);
            pt.ops.extend([Op::Wait(70), Op::Shot("i0-rest"), Op::Wait(4)]);
            Step::March
        }
        Step::March => {
            rig.focus = units.iter().find(|u| is_rifle(&u.v.def)).unwrap().at.lerp(map.on_ground(pt.site), 0.4);
            pt.ops.extend([Op::Wait(30), Op::Shot("i1-run"), Op::Wait(20), Op::Shot("i1-run2"), Op::Wait(4)]);
            Step::Firefight(0)
        }
        // Around the town first, by day and by night.
        Step::Street(i) => {
            let men = || units.iter().filter(|u| is_rifle(&u.v.def));
            if men().count() < 4 {
                return;
            }
            const VIEWS: [(&str, f32, f32, f32); 4] = [("t0-town", 15.0, 0.75, 0.3), ("t0-above", 24.0, 1.0, 0.3), ("t0-street", 7.0, 0.42, 2.2), ("t0-near", 9.0, 0.6, 5.2)];
            if let Some((name, distance, pitch, yaw)) = VIEWS.get(i).copied() {
                (rig.focus, rig.distance, rig.pitch, rig.yaw) = (map.on_ground(pt.site), distance, pitch, yaw);
                pt.ops.extend([Op::Wait(50), Op::Shot(name), Op::Wait(4)]);
                pt.step = Step::Street(i + 1);
                return;
            }
            if i == VIEWS.len() {
                (rig.distance, rig.pitch, rig.yaw) = (12.0, 0.95, 0.0);
                pt.ops.push_back(Op::Wait(50));
                pt.step = Step::Street(i + 1);
                return;
            }
            let spots: Vec<Vec2> = men().filter_map(|u| screen(u.at)).collect();
            pt.ops.extend([
                Op::Cursor(spots.iter().copied().reduce(Vec2::min).unwrap() - 12.0),
                Op::Wait(3),
                Op::Mouse(MouseButton::Left, ButtonState::Pressed),
                Op::Wait(2),
                Op::Cursor(spots.iter().copied().reduce(Vec2::max).unwrap() + 12.0),
                Op::Wait(2),
                Op::Mouse(MouseButton::Left, ButtonState::Released),
                Op::Wait(4),
            ]);
            Step::Occupy
        }
        Step::Occupy => {
            check!(units.iter().filter(|u| is_rifle(&u.v.def)).all(|u| u.selected), "the box should select the riflemen");
            // On the front of the house, not the ground it stands on.
            let Some(at) = wall_on_screen(pt.site) else { return };
            pt.click(at, MouseButton::Right);
            pt.ops.extend([Op::Wait(30), Op::Shot("t1-going"), Op::Wait(4)]);
            Step::Windows
        }
        Step::Windows => {
            let men = || units.iter().filter(|u| is_rifle(&u.v.def));
            if men().any(|u| !u.own.path.is_empty()) {
                return;
            }
            check!(men().all(|u| u.v.hex == pt.site && u.v.cover), "all four should be in the house, in cover");
            if !pt.photographed {
                pt.photographed = true;
                // Nobody selected, then a click on the house.
                pt.key(KeyCode::Escape);
                pt.ops.extend([Op::Wait(20), Op::Shot("t2-inside"), Op::Wait(4)]);
                let at = wall_on_screen(pt.site).expect("the house is hidden");
                pt.click(at, MouseButton::Left);
                return;
            }
            pt.photographed = false;
            check!(men().all(|u| u.selected), "a click on the house should select everybody in it");
            pt.key(KeyCode::F4);
            pt.ops.extend([Op::Shot("t2-selected"), Op::Wait(4)]);
            Step::Siege(0)
        }
        Step::Siege(i) => {
            const NAMES: [&str; 5] = ["t3-a", "t3-b", "t3-c", "t3-d", "t3-e"];
            let foes = game.view.units.iter().filter(|u| u.owner != game.you).count();
            let firing = units.iter().any(|u| is_rifle(&u.v.def) && u.v.aim.is_some());
            if i < NAMES.len() {
                if firing {
                    rig.distance = 9.0;
                    pt.ops.extend([Op::Wait(9), Op::Shot(NAMES[i]), Op::Wait(4)]);
                    pt.step = Step::Siege(i + 1);
                }
                return;
            }
            if foes > 0 {
                return;
            }
            let left = units.iter().filter(|u| is_rifle(&u.v.def)).count();
            check!(left >= 3, "four in a house should beat three in the open, but {left} are left");
            Step::Demolition(0)
        }
        Step::Demolition(i) => {
            const NAMES: [&str; 7] = ["t5-a", "t5-b", "t5-c", "t5-d", "t5-e", "t5-f", "t5-g"];
            let tanks: Vec<&Seen> = units.iter().filter(|u| u.v.def.ends_with("tank")).collect();
            if tanks.len() < 2 {
                return;
            }
            let gone = game.view.ruined.contains(&pt.site);
            match i {
                0 => {
                    (rig.focus, rig.distance, rig.pitch, rig.yaw) = (map.on_ground(pt.site), 14.0, 1.0, 0.3);
                    pt.ops.push_back(Op::Wait(60));
                    Step::Demolition(1)
                }
                1 => {
                    check!(game.view.battered.is_empty(), "nobody should have hit a house yet");
                    let seen = tanks.iter().filter_map(|t| screen(t.at + Vec3::Y * 0.3)).find(|p| {
                        let clear = (60.0..1270.0).contains(&p.x) && (90.0..800.0).contains(&p.y);
                        let ray = cam.viewport_to_world(cam_tf, *p).ok();
                        let hit = ray.and_then(|ray| Some((ray, ray_to_ground(map, ray)?)));
                        clear && hit.zip(models.as_ref()).is_some_and(|((ray, hit), m)| crate::towns::pointed_at(map, m, ray, hit).is_none())
                    });
                    let Some(at) = seen else {
                        // Behind a house, from here.
                        rig.yaw += 0.5;
                        rig.pitch = 1.2;
                        pt.ops.push_back(Op::Wait(40));
                        return;
                    };
                    pt.click(at, MouseButton::Left);
                    pt.ops.push_back(Op::Wait(6));
                    Step::Demolition(2)
                }
                2 => {
                    check!(tanks.iter().any(|t| t.selected), "a tank should be selected");
                    let Some(at) = wall_on_screen(pt.site) else {
                        // Behind a taller one, from here. Should no side do, the time runs out.
                        rig.yaw += 0.5;
                        rig.pitch = 1.2;
                        pt.ops.push_back(Op::Wait(40));
                        return;
                    };
                    pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Pressed));
                    pt.click(at, MouseButton::Right);
                    pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Released));
                    pt.ops.extend([Op::Wait(400), Op::Shot("t5-hit"), Op::Wait(4)]);
                    Step::Demolition(3)
                }
                3 => {
                    check!(gone || game.view.battered.iter().any(|b| b.0 == pt.site), "the tank should be shooting at the house {:?}, not {:?}; {:?}", pt.site, tanks.iter().map(|t| t.own.attack).collect::<Vec<_>>(), game.view.battered);
                    pace.0 = if gone { 1.0 } else { 3.0 };
                    if !gone {
                        return;
                    }
                    Step::Demolition(4)
                }
                _ if i - 4 < NAMES.len() => {
                    pt.ops.extend([Op::Shot(NAMES[i - 4]), Op::Wait(22)]);
                    Step::Demolition(i + 1)
                }
                _ => {
                    check!(map.get(pt.site).is_some_and(|t| t.terrain == crate::map::Terrain::Ruin), "there should be a ruin");
                    check!(tanks.iter().all(|t| t.own.attack.is_none()), "the tank should stop");
                    Step::Relieved
                }
            }
        }
        Step::Relieved => {
            if !pt.photographed {
                pt.photographed = true;
                (rig.focus, rig.distance, rig.pitch, rig.yaw) = (map.on_ground(pt.site), 15.0, 0.75, 0.3);
                pt.ops.extend([Op::Wait(90), Op::Shot("t4-night"), Op::Wait(4)]);
                return;
            }
            info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
            exit.write(AppExit::Success);
            Step::Exit
        }
        // Follow somebody who is firing, until a few have fallen.
        Step::Firefight(i) => {
            const NAMES: [&str; 12] = ["i2-a", "i2-b", "i2-c", "i2-d", "i2-e", "i2-f", "i2-g", "i2-h", "i2-i", "i2-j", "i2-k", "i2-l"];
            if pt.left.contains(&0) || i > 16 {
                pt.ops.extend([Op::Wait(150), Op::Shot("i3-fallen"), Op::Wait(4)]);
                Step::Fallen
            } else {
                let middle = units.iter().filter(|u| u.v.aim.is_some()).map(|u| u.at).collect::<Vec<_>>();
                if middle.is_empty() {
                    pt.ops.push_back(Op::Wait(40));
                    pt.step = Step::Firefight(i + 1);
                    return;
                }
                (rig.focus, rig.distance) = (middle.iter().sum::<Vec3>() / middle.len() as f32, 7.5);
                pt.ops.extend([Op::Wait(24), Op::Shot(NAMES[i.min(11)]), Op::Wait(60)]);
                Step::Firefight(i + 1)
            }
        }
        Step::Scene(i) => {
            let Some(scene) = pt.scenes.get(i) else {
                let seen: &[Act] = if pt.doom { &[] } else if pt.wheels && wanted == Faction::NeoAlliance { &[Act::Prone] } else if pt.wings || pt.wheels { &[] } else if pt.forces { &[Act::Swim] } else if wanted == Faction::NeoAlliance { &[Act::Fly, Act::Swim, Act::Plant, Act::Kneel] } else { &[Act::Kneel, Act::Stand, Act::Run] };
                for act in seen {
                    check!(pt.acts.contains(act), "nobody was seen to {act:?}, only {:?}", pt.acts);
                }
                info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
                exit.write(AppExit::Success);
                pt.step = Step::Exit;
                return;
            };
            let at = Vec2::from(map.on_ground(pt.site).xz()) + Vec2::new(scene.view.0 + 0.6, 0.3);
            // What is in the air seems to be further away.
            let at = if pt.wings { at - Vec2::from_angle(-scene.view.3).rotate(Vec2::Y) * 2.4 } else { at };
            (rig.focus, rig.distance, rig.pitch, rig.yaw) = (Vec3::new(at.x, map.height_at(at).max(crate::map::WATER_Y) + 0.2, at.y), scene.view.1, scene.view.2, scene.view.3);
            pt.ops.push_back(Op::Wait(scene.first));
            Step::Watching(i, 0)
        }
        Step::Watching(i, n) => {
            let scenes = pt.scenes;
            let scene = &scenes[i];
            if scene.name == "swim" && let Some(u) = units.iter().find(|u| u.v.kind == Kind::Swimmer) {
                rig.focus = u.at;
            }
            const LETTERS: [&str; 8] = ["a", "b", "c", "d", "e", "f", "g", "h"];
            if n < LETTERS.len() {
                let name: &'static str = format!("e{i}-{}-{}", scene.name, LETTERS[n]).leak();
                pt.ops.extend([Op::Shot(name), Op::Wait(scene.every)]);
                Step::Watching(i, n + 1)
            } else if scene.name == "boarding" {
                Step::Aboard(0)
            } else if scene.name == "strike" {
                pace.0 = 1.0;
                Step::Launch(0)
            } else if scene.name == "scrap" {
                pace.0 = 1.0;
                Step::Scrapping(0)
            } else if scene.name == "mines" {
                Step::Laying(0)
            } else if scene.name == "jet" {
                // The last of them; whoever could shoot at him is gone from here on.
                let u = units.iter().filter(|u| u.v.def == "jet").max_by_key(|u| u.v.id);
                check!(u.is_some_and(|u| u.v.kind == Kind::Flying), "the jet trooper should be in the air");
                let at = screen(u.unwrap().at + Vec3::Y * 0.3);
                check!(at.is_some(), "the jet trooper is out of sight");
                pt.click(at.unwrap(), MouseButton::Left);
                Step::Landing(i, false)
            } else {
                Step::Scene(i + 1)
            }
        }
        Step::Hold(n) => {
            let posts = &game.view.posts;
            let all = posts.len();
            if all == 0 || n == 0 && units.len() < 5 {
                return;
            }
            check!(all == 7 || all == 5, "three objectives and two or four buildings, not {all}");
            let look_at = |rig: &mut CameraRig, p: &hardline_sim::landmark::PostView| {
                (rig.focus, rig.distance, rig.pitch, rig.yaw) = (map.on_ground(p.at) + Vec3::Y * 0.8, if p.what.objective() { 10.0 } else { 13.0 }, 0.6, 0.25);
            };
            const AFTER: [f32; 12] = [3.6, 4.6, 5.3, 5.7, 6.05, 6.2, 6.5, 7.0, 7.6, 9.0, 11.0, 15.0];
            if n < all * 2 {
                // Once while they are at it, and once when it is theirs.
                let p = &posts[n % all];
                if n >= all && p.owner.is_none() {
                    check!(game.view.time < 60.0, "nobody has captured the {}", p.what.name());
                    return;
                }
                look_at(&mut rig, p);
                pt.ops.extend([Op::Wait(if n < all { 12 } else { 24 }), Op::Shot(format!("c{n:02}-{}", p.what.id()).leak()), Op::Wait(3)]);
                Step::Hold(n + 1)
            } else if n == all * 2 {
                check!(posts.iter().all(|p| p.owner == Some(game.you)), "everything should be the player's");
                check!(game.tech.unit("apc").is_none_or(|u| u.cost.steel < TechTree::embedded().unit("apc").unwrap().cost.steel), "the scrap yard should make vehicles cheaper");
                let Some(ask) = button(UiAction::Aim(Aim::Bomb)) else { return };
                if posts.iter().any(|p| p.reload.is_some_and(|r| r > 0.0)) {
                    return;
                }
                if let Some(p) = posts.iter().find(|p| p.reload.is_some()) {
                    look_at(&mut rig, p);
                }
                pt.ops.extend([Op::Cursor(ask), Op::Wait(30), Op::Shot("d0-ready"), Op::Wait(4)]);
                pt.click(ask, MouseButton::Left);
                pt.ops.push_back(Op::Wait(10));
                Step::Hold(30)
            } else if n == 30 {
                check!(*mode == Mode::Aiming(Aim::Bomb), "the button should ask for a target");
                (rig.focus, rig.distance, rig.pitch) = (map.on_ground(pt.site), 21.0, 0.72);
                pt.ops.push_back(Op::Wait(20));
                Step::Hold(31)
            } else if n == 31 {
                let at = hex_on_screen(pt.site);
                check!(at.is_some(), "the target is out of sight");
                pt.ops.extend([Op::Cursor(at.unwrap()), Op::Wait(8), Op::Shot("d1-aim"), Op::Wait(4)]);
                pt.click(at.unwrap(), MouseButton::Left);
                Step::Hold(32)
            } else if n == 32 {
                if posts.iter().any(|p| p.reload == Some(0.0)) {
                    return;
                }
                pt.saved = real.elapsed_secs();
                (rig.distance, rig.pitch) = (19.0, 0.55);
                Step::Hold(33)
            } else if let Some(when) = AFTER.get(n - 33) {
                if real.elapsed_secs() - pt.saved < *when {
                    return;
                }
                pt.ops.push_back(Op::Shot(format!("d{}-{when}", n - 30).leak()));
                Step::Hold(n + 1)
            } else if n < FINISH {
                let theirs = || game.view.units.iter().filter(|u| u.owner != game.you && game.sight.sees(u.hex));
                check!(theirs().filter(|u| u.kind == Kind::Vehicle).all(|u| u.stunned), "tanks should stand still");
                check!(theirs().all(|u| u.kind != Kind::Flying), "aircraft should have crashed");
                check!(theirs().filter(|u| u.kind == Kind::Infantry).all(|u| !u.stunned), "soldiers need no electricity");
                check!(game.view.buildings.iter().filter(|b| b.owner != game.you && b.seen && b.at.distance(pt.site) <= 4 && b.def != "nest").all(|b| b.stunned), "their base should stand still: {:?}", game.view.buildings.iter().filter(|b| b.owner != game.you).map(|b| (&b.def, b.at.distance(pt.site), b.stunned, b.seen, b.online, b.site)).collect::<Vec<_>>());
                Step::Hold(FINISH)
            } else {
                if game.view.outcome.is_none() {
                    return;
                }
                check!(game.view.outcome == Some(Outcome::Won), "500 points should win");
                pt.ops.extend([Op::Wait(20), Op::Shot("f0-won"), Op::Wait(4)]);
                info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
                pt.step = Step::Exit;
                exit.write(AppExit::Success);
                return;
            }
        }
        Step::Launch(n) => {
            let weapon = buildings.iter().find(|(b, _)| game.tech_strike(&b.def).is_some()).map(|(b, _)| *b);
            check!(weapon.is_some(), "the super weapon is gone");
            let weapon = weapon.unwrap();
            let target = Hex::from_plane(pt.site.to_plane() + Vec2::new(6.0, 0.8));
            let ask = button(UiAction::Aim(Aim::Strike));
            check!(ask.is_some(), "no button for the super weapon");
            match n {
                0 => {
                    check!(weapon.charge.is_some_and(|c| c >= game.tech_strike(&weapon.def).unwrap().charge), "it should be charged");
                    pt.ops.extend([Op::Cursor(ask.unwrap()), Op::Wait(20), Op::Shot("l0-button"), Op::Wait(4)]);
                    pt.click(ask.unwrap(), MouseButton::Left);
                    (rig.focus, rig.distance) = (map.on_ground(target), 17.0);
                    pt.ops.push_back(Op::Wait(30));
                    Step::Launch(1)
                }
                1 => {
                    check!(*mode == Mode::Aiming(Aim::Strike), "the button should ask for a target");
                    let at = hex_on_screen(target);
                    check!(at.is_some(), "the target is out of sight");
                    pt.ops.extend([Op::Cursor(at.unwrap()), Op::Wait(8), Op::Shot("l1-aim"), Op::Wait(4)]);
                    pt.click(at.unwrap(), MouseButton::Left);
                    Step::Launch(2)
                }
                2 => {
                    if weapon.charge.is_some_and(|c| c > 100.0) {
                        return;
                    }
                    check!(*mode == Mode::Normal, "it should not ask for another target");
                    pt.saved = real.elapsed_secs();
                    (rig.focus, rig.distance) = (map.on_ground(weapon.at) + Vec3::Y * 1.5, 13.0);
                    Step::Launch(3)
                }
                _ => {
                    // Seconds since the order: first at the weapon, then where it hits.
                    let how = game.tech_strike(&weapon.def).unwrap();
                    const AT: [f32; 5] = [0.35, 0.9, 1.5, 2.1, 2.7];
                    const HIT: [f32; 13] = [-0.7, -0.25, 0.1, 0.3, 0.7, 1.2, 1.8, 2.6, 3.4, 4.6, 6.5, 10.0, 16.0];
                    let i = n - 3;
                    let Some(when) = AT.get(i).copied().or_else(|| HIT.get(i - AT.len()).map(|h| how.delay + h)) else {
                        check!(units.iter().any(|u| u.v.owner != game.you) || !game.view.wrecks.is_empty(), "nothing is left there, not even wrecks");
                        check!((how.fallout.is_some()) == !game.view.fallout.is_empty(), "only a bomb leaves radiation");
                        let i = pt.scenes.iter().position(|s| s.name == "strike").unwrap();
                        pt.step = Step::Scene(i + 1);
                        return;
                    };
                    if i == AT.len() {
                        (rig.focus, rig.distance, rig.pitch) = (map.on_ground(target) + Vec3::Y * 2.0, 24.0, 0.42);
                    }
                    if real.elapsed_secs() - pt.saved < when {
                        return;
                    }
                    pt.ops.push_back(Op::Shot(format!("l{:02}-{when:.1}", n).leak()));
                    Step::Launch(n + 1)
                }
            }
        }
        Step::Scrapping(n) => {
            let who = find("scrapper");
            check!(who.is_some(), "the collector is gone");
            let who = who.unwrap();
            match n {
                0 => {
                    if game.view.wrecks.len() < 3 {
                        return;
                    }
                    let at = screen(who.at + Vec3::Y * 0.3);
                    pt.click(at.unwrap(), MouseButton::Left);
                    pt.ops.push_back(Op::Wait(20));
                    Step::Scrapping(1)
                }
                1 => {
                    check!(who.selected, "a click should select the collector");
                    check!(button(UiAction::Aim(Aim::Salvage)).is_some(), "no button to salvage");
                    // Another one than it has found by itself.
                    let other = game.view.wrecks.iter().find(|w| who.own.scrap != Some(w.id) && !w.building).unwrap();
                    let at = hex_on_screen(other.hex);
                    check!(at.is_some(), "the wreck is out of sight");
                    pt.target = other.hex;
                    pt.ops.extend([Op::Shot("k0-wrecks"), Op::Wait(4)]);
                    pt.click(at.unwrap(), MouseButton::Right);
                    pt.ops.push_back(Op::Wait(20));
                    pt.saved = real.elapsed_secs();
                    Step::Scrapping(2)
                }
                2 => {
                    let wreck = game.view.wrecks.iter().find(|w| w.hex == pt.target);
                    check!(wreck.is_some() && who.own.scrap == wreck.map(|w| w.id), "a right click should send it to the wreck, not {:?}", who.own.scrap);
                    if wreck.unwrap().steel > wreck.unwrap().whole * 0.93 {
                        return;
                    }
                    Step::Scrapping(3)
                }
                3..9 => {
                    if n == 3 {
                        (rig.focus, rig.distance) = (who.at, 5.0);
                    }
                    pt.ops.extend([Op::Wait(24), Op::Shot(format!("k{}-cutting", n - 2).leak())]);
                    Step::Scrapping(n + 1)
                }
                _ => {
                    pt.key(KeyCode::Escape);
                    let i = pt.scenes.iter().position(|s| s.name == "scrap").unwrap();
                    Step::Scene(i + 1)
                }
            }
        }
        Step::Palisade(i) => match i {
            0 => {
                if buildings.is_empty() {
                    return;
                }
                rig.focus = map.on_ground(pt.site);
                if units.iter().any(|u| u.selected) {
                    // Without it the panel is another.
                    pt.key(KeyCode::Escape);
                    return;
                }
                let at = button(UiAction::Tab(DEFENCES.into()));
                check!(at.is_some(), "no tab for defences");
                check!(button(UiAction::Build("wall".into())).is_none(), "walls are not in the ordinary menu");
                pt.click(at.unwrap(), MouseButton::Left);
                pt.ops.push_back(Op::Wait(10));
                Step::Palisade(1)
            }
            1 => {
                check!(button(UiAction::Build("pump".into())).is_none(), "no pumps among the defences");
                let at = button(UiAction::Build("wall".into()));
                check!(at.is_some(), "no button for walls");
                pt.ops.extend([Op::Cursor(at.unwrap()), Op::Wait(20), Op::Shot("d0-tab"), Op::Wait(4)]);
                pt.click(at.unwrap(), MouseButton::Left);
                Step::Palisade(2)
            }
            2 => {
                check!(*mode == Mode::Placing("wall".into()), "the button should start placing walls");
                let scene = game.scene();
                let free = |h: Hex| scene.placement_from_menu("wall", h).is_ok() && hex_on_screen(h).is_some();
                let row = pt.site.spiral(6).into_iter().find(|h| (0..3).all(|d| free(*h + Hex::new(d, 0))));
                check!(row.is_some(), "no room for a wall beside the hub");
                // Before the drones have finished any.
                (pt.saved, pace.0) = (pace.0, 0.0);
                for d in 0..3 {
                    let at = hex_on_screen(row.unwrap() + Hex::new(d, 0)).unwrap();
                    pt.click(at, MouseButton::Left);
                }
                pt.ops.push_back(Op::Wait(30));
                Step::Palisade(3)
            }
            3 => {
                // What a turret can do is in its tooltip.
                let id = if wanted == Faction::NeoAlliance { "launcher" } else { "artillery" };
                pt.ops.extend([Op::Cursor(button(UiAction::Build(id.into())).unwrap()), Op::Wait(20), Op::Shot("d2-tooltip"), Op::Wait(4)]);
                Step::Palisade(4)
            }
            5 => {
                let site = buildings.iter().map(|b| b.0).find(|b| b.def == "wall" && b.site.is_some()).and_then(|b| hex_on_screen(b.at));
                check!(site.is_some(), "all walls are finished, or out of sight");
                pt.click(site.unwrap(), MouseButton::Left);
                Step::Palisade(6)
            }
            6 => {
                let at = button(UiAction::CancelSite);
                check!(at.is_some(), "no button to cancel a building");
                pt.ops.extend([Op::Cursor(at.unwrap()), Op::Wait(20), Op::Shot("d3-cancel"), Op::Wait(4)]);
                pt.click(at.unwrap(), MouseButton::Left);
                Step::Palisade(7)
            }
            7 => {
                let n = buildings.iter().filter(|(b, _)| b.def == "wall").count();
                check!(n == 2, "one of the three walls should be gone, not {n} be there");
                pace.0 = pt.saved;
                Step::Scene(0)
            }
            _ => {
                check!(*mode == Mode::Placing("wall".into()), "it should go on placing walls");
                let n = buildings.iter().filter(|(b, _)| b.def == "wall").count();
                if n < 3 {
                    return;
                }
                check!(n == 3, "three clicks should make three pieces of wall, not {n}");
                pt.ops.extend([Op::Shot("d1-wall"), Op::Wait(4)]);
                let at = hex_on_screen(pt.site).unwrap_or(Vec2::new(600.0, 400.0));
                pt.click(at, MouseButton::Right);
                pt.key(KeyCode::Tab);
                Step::Palisade(5)
            }
        },
        Step::Aboard(i) => {
            let free = |from: Hex, r: i32| from.ring(r).into_iter().find(|h| hex_on_screen(*h).is_some() && map.get(*h).is_some_and(|t| t.terrain == crate::map::Terrain::Plains || t.terrain == crate::map::Terrain::Beach) && !units.iter().any(|u| u.v.hex == *h));
            let man = find(rifle(game.faction()));
            let Some(ship) = ["frigate", "helix", "chinnuk", "apc", "flak_truck"].iter().find_map(|id| find(id)) else {
                check!(false, "what was to carry him is gone");
                return;
            };
            let (at, aboard) = (screen(ship.at + Vec3::Y * 0.3), ship.own.cargo.len());
            check!(at.is_some(), "it is out of sight");
            match i {
                0 => {
                    check!(man.is_some(), "no rifleman to go on board");
                    pace.0 = 1.0;
                    pt.click(screen(man.unwrap().at + Vec3::Y * 0.3).unwrap(), MouseButton::Left);
                }
                1 => {
                    check!(man.is_some_and(|u| u.selected), "a click should select the rifleman");
                    if args.playtest_wheels {
                        // By the button, the others with a right click.
                        let ask = button(UiAction::Aim(Aim::Board));
                        check!(ask.is_some(), "no button to get in");
                        pt.click(ask.unwrap(), MouseButton::Left);
                        pt.click(at.unwrap(), MouseButton::Left);
                    } else {
                        pt.click(at.unwrap(), MouseButton::Right);
                    }
                    pt.ops.push_back(Op::Shot("s0-boarding"));
                }
                2 => {
                    if aboard == 0 {
                        return;
                    }
                    check!(man.is_none(), "he can't be in both places");
                    if !ship.own.path.is_empty() {
                        return;
                    }
                    if pt.wings && !pt.photographed {
                        // It goes up again first.
                        pt.photographed = true;
                        pt.ops.push_back(Op::Wait(110));
                        return;
                    }
                    // Where it has gone may be behind the side panel.
                    if rig.focus.distance(ship.at) > 1.0 {
                        rig.focus = ship.at;
                        pt.ops.push_back(Op::Wait(30));
                        return;
                    }
                    pt.click(at.unwrap(), MouseButton::Left);
                    pt.ops.extend([Op::Wait(10), Op::Shot("s1-aboard"), Op::Wait(4)]);
                }
                3 => {
                    let at = button(if args.playtest_wheels { UiAction::Aim(Aim::Unload) } else { UiAction::Unload });
                    check!(at.is_some(), "no button to unload");
                    pt.click(at.unwrap(), MouseButton::Left);
                    if args.playtest_wheels {
                        pt.site = free(ship.v.hex, 3).unwrap_or(ship.v.hex);
                        let there = hex_on_screen(pt.site).unwrap();
                        pt.click(there, MouseButton::Left);
                    }
                }
                4 => {
                    if aboard > 0 || man.is_none() {
                        return;
                    }
                    check!(!args.playtest_wheels || ship.v.hex.distance(pt.site) <= 1, "it should have gone where the click was");
                    pt.ops.extend([Op::Wait(10), Op::Shot("s2-ashore"), Op::Wait(10)]);
                }
                _ => {
                    info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
                    exit.write(AppExit::Success);
                    pt.step = Step::Exit;
                    return;
                }
            }
            Step::Aboard(i + 1)
        }
        Step::Laying(n) => {
            let mines = units.iter().filter(|u| u.v.kind == Kind::Mine).count();
            match n {
                0 => {
                    let at = find("mine_drone").and_then(|u| screen(u.at + Vec3::Y * 0.3));
                    check!(at.is_some(), "no mine drone in sight");
                    pt.click(at.unwrap(), MouseButton::Left);
                    Step::Laying(1)
                }
                1 => {
                    let at = button(UiAction::Lay);
                    check!(at.is_some(), "no button to lay a mine");
                    pt.click(at.unwrap(), MouseButton::Left);
                    Step::Laying(2 + mines)
                }
                // Two more, where the clicks are.
                n if n < 100 => {
                    if mines < n - 1 {
                        return;
                    }
                    pt.ops.extend([Op::Wait(20), Op::Shot("m1-laid"), Op::Wait(4)]);
                    let (ask, drone) = (button(UiAction::Aim(Aim::Lay)), find("mine_drone").unwrap());
                    check!(ask.is_some(), "no button to lay mines somewhere");
                    pt.click(ask.unwrap(), MouseButton::Left);
                    let clear = |h: &Hex| hex_on_screen(*h).is_some() && !units.iter().any(|u| u.v.hex == *h) && !game.occupied.contains_key(h);
                    let spots: Vec<Hex> = (1..3).flat_map(|r| drone.v.hex.ring(r)).filter(clear).step_by(3).take(2).collect();
                    for h in &spots {
                        pt.click(hex_on_screen(*h).unwrap(), MouseButton::Left);
                    }
                    pt.ops.push_back(Op::Shot("m2-more"));
                    Step::Laying(100)
                }
                100 => {
                    check!(*mode == Mode::Aiming(Aim::Lay), "it should go on asking for places");
                    let left = find("mine_drone").unwrap().own.laying.len();
                    check!(left > 0, "the drone should have places to go to");
                    // Any spot will do to end it, and the drone keeps its orders.
                    pt.click(Vec2::new(600.0, 450.0), MouseButton::Right);
                    Step::Laying(101)
                }
                101 => {
                    check!(*mode == Mode::Normal, "a right click should end it");
                    let drone = find("mine_drone").unwrap();
                    check!(drone.selected, "the drone should still be selected");
                    if !drone.own.laying.is_empty() {
                        return;
                    }
                    let ask = button(UiAction::Aim(Aim::Move));
                    check!(ask.is_some() && button(UiAction::Aim(Aim::Attack)).is_none(), "it can move, but not attack");
                    pt.click(ask.unwrap(), MouseButton::Left);
                    let far = (2..8).rev().flat_map(|r| drone.v.hex.ring(r)).find(|h| hex_on_screen(*h).is_some() && map.get(*h).is_some_and(|t| !t.terrain.is_water()));
                    check!(far.is_some(), "nowhere to send it");
                    pt.click(hex_on_screen(far.unwrap()).unwrap(), MouseButton::Left);
                    Step::Laying(102)
                }
                102 => {
                    check!(!find("mine_drone").unwrap().own.path.is_empty(), "the drone should be on its way");
                    pt.click(button(UiAction::Stop).unwrap(), MouseButton::Left);
                    pt.ops.push_back(Op::Wait(30));
                    Step::Laying(103)
                }
                _ => {
                    check!(find("mine_drone").unwrap().own.path.is_empty(), "the drone should have stopped");
                    pt.key(KeyCode::Escape);
                    let i = pt.scenes.iter().position(|s| s.name == "mines").unwrap();
                    Step::Scene(i + 1)
                }
            }
        }
        Step::Landing(i, up) => {
            let u = units.iter().find(|u| u.selected);
            check!(u.is_some_and(|u| u.v.def == "jet"), "a click should select the jet trooper");
            let kind = u.unwrap().v.kind;
            if kind == if up { Kind::Infantry } else { Kind::Flying } {
                let at = button(UiAction::Fly(up));
                check!(at.is_some(), "no button to {}", if up { "take off" } else { "land" });
                pt.click(at.unwrap(), MouseButton::Left);
                pt.ops.extend([Op::Wait(100), Op::Shot(if up { "e1-jet-up" } else { "e1-jet-down" }), Op::Wait(4)]);
                return;
            }
            if up {
                pt.key(KeyCode::Escape);
                Step::Scene(i + 1)
            } else {
                Step::Landing(i, true)
            }
        }
        Step::Fallen => {
            if pace.0 == 1.0 {
                for act in [Act::Rest, Act::Run, Act::Stand, Act::Kneel, Act::Prone, Act::Throw] {
                    check!(pt.acts.contains(&act), "nobody was seen to {act:?}, only {:?}", pt.acts);
                }
                let (lost, bodies) = (SQUAD - pt.left[0], corpses.iter().count());
                check!(bodies > 0 && bodies >= lost && bodies <= 2 * SQUAD, "{lost} of the player's men died, but there are {bodies} bodies");
                pace.0 = SPEED;
            }
            if !corpses.is_empty() {
                if let Some(c) = corpses.iter().find(|c| c.fades()) && !pt.photographed {
                    pt.photographed = true;
                    (rig.focus, rig.distance) = (c.middle(), 5.0);
                    pace.0 = 1.0 + 1e-3;
                    pt.ops.extend([Op::Wait(50), Op::Shot("i4-fading"), Op::Wait(100)]);
                } else if pt.photographed {
                    pace.0 = SPEED;
                }
                return;
            }
            info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
            exit.write(AppExit::Success);
            Step::Exit
        }
        // Select the hub again for a second drone.
        Step::GatherDrones => {
            let (b, ..) = hubs().next().unwrap();
            if hex_on_screen(b.at).is_none() || rig.focus.distance(map.on_ground(b.at)) > 0.5 {
                rig.focus = map.on_ground(b.at);
                pt.ops.push_back(Op::Wait(6));
                return;
            }
            let at = b.tiles.iter().filter_map(|h| hex_on_screen(*h)).find(|p| {
                units.iter().all(|u| screen(u.at).is_none_or(|q| q.distance(*p) > 50.0))
            });
            check!(at.is_some(), "the hub is off screen");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::SecondDrone
        }
        Step::SecondDrone => {
            check!(hubs().next().unwrap().1, "clicking the hub should select it");
            if can_afford(economy.stock, game.tech.unit("drone").unwrap().cost).is_err() {
                return;
            }
            pt.click(button(UiAction::Produce("drone".into())).unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Wait(12), Op::Shot("5-base")]);
            Step::Rollout
        }
        Step::Rollout => {
            check!(units.len() == 2 || hubs().next().unwrap().2.queue.len() == 1, "a drone should be queued");
            if units.len() < 2 || units.iter().any(|u| !u.own.path.is_empty()) {
                return;
            }
            // One of them may hover behind the sidebar.
            let middle = units.iter().map(|u| u.at).sum::<Vec3>() / units.len() as f32;
            if rig.focus.xz().distance(middle.xz()) > 1.0 {
                rig.focus = map.on_ground(Hex::from_plane(middle.xz())).with_x(middle.x).with_z(middle.z);
                pt.ops.push_back(Op::Wait(12));
                return;
            }
            let spots: Vec<Vec2> = units.iter().filter_map(|u| screen(u.at)).collect();
            let lo = spots.iter().copied().reduce(Vec2::min).unwrap() - 45.0;
            let hi = spots.iter().copied().reduce(Vec2::max).unwrap() + 45.0;
            pt.ops.extend([
                Op::Cursor(lo.max(Vec2::new(5.0, 45.0))),
                Op::Wait(3),
                Op::Mouse(MouseButton::Left, ButtonState::Pressed),
                Op::Wait(2),
                Op::Cursor(hi.min(Vec2::new(1320.0, 890.0))),
                Op::Wait(2),
                Op::Mouse(MouseButton::Left, ButtonState::Released),
                Op::Wait(4),
            ]);
            Step::BoxSelect
        }
        Step::BoxSelect => {
            check!(units.iter().all(|u| u.selected), "dragging a box should select both drones: {:?}", units.iter().map(|u| (u.v.def.clone(), u.selected, u.at, screen(u.at))).collect::<Vec<_>>());
            check!(!hubs().next().unwrap().1, "box select should replace the selection");
            let wet = |h: &Hex| map.get(*h).is_some_and(|t| t.terrain.is_water());
            // Far enough out that they have to cross the shore.
            let water = (2..20).flat_map(|r| pt.target.ring(r)).find(|h| h.spiral(1).iter().all(wet));
            check!(water.is_some(), "no water anywhere near");
            pt.site = water.unwrap();
            rig.focus = map.on_ground(pt.site);
            pt.ops.push_back(Op::Wait(6));
            Step::FlyOut
        }
        Step::FlyOut => {
            let at = hex_on_screen(pt.site);
            check!(at.is_some(), "the water should be on screen");
            pt.click(at.unwrap(), MouseButton::Right);
            Step::OverWater
        }
        Step::OverWater => {
            if units.iter().any(|u| !u.own.path.is_empty()) {
                return;
            }
            check!(units.iter().all(|u| u.v.hex.distance(pt.site) <= 2), "drones should fly out over the water");
            let above = |p: Vec3| p.y - map.height_at(p.xz()).max(crate::map::WATER_Y);
            check!(units.iter().all(|u| above(u.at) > 1.0), "drones should stay in the air");
            pt.ops.extend([Op::Wait(5), Op::Shot("6-over-water"), Op::Wait(5)]);
            Step::Night
        }
        Step::Night => {
            if clock.is_day() {
                return;
            }
            let full = economy.stock.energy >= economy.room.energy - 1.0;
            check!(economy.power > 0.99 && (full || economy.net.energy > 0.0), "there should be power by night: {:+.1}", economy.net.energy);
            check!(units.iter().all(|u| u.own.energy > 0.0), "drones should have energy left");
            pt.ops.extend([Op::Shot("7-night"), Op::Wait(8)]);
            pt.saved = game.sight.tiles().iter().filter(|t| **t).count() as f32;
            Step::Dark
        }
        Step::Dark => {
            if !game.view.weather.storm || game.view.weather.clouds < 1.0 {
                return;
            }
            check!(toast.told("storm"), "the player should be told of the storm");
            let seen = game.sight.tiles().iter().filter(|t| **t).count() as f32;
            check!(seen < pt.saved * 0.85, "the fog should close in: {} to {seen} tiles", pt.saved);
            pt.ops.extend([Op::Shot("8-storm"), Op::Wait(30)]);
            pt.key(KeyCode::F5);
            Step::Finish
        }
        Step::Finish => {
            if !buildings.is_empty() || units.is_empty() {
                return; // making the map takes a moment
            }
            check!(units.len() == 1, "F5 should start over with one MCV");
            check!(economy.stock == game.tech.start, "F5 should reset the stock: {:?}", economy.stock);
            check!(clock.is_day(), "F5 should start a new morning");
            check!(game.occupied.is_empty(), "F5 should clear occupied tiles");
            info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
            exit.write(AppExit::Success);
            Step::Exit
        }
        // From here on: the military units.
        Step::FindFactory(k) => {
            let factory = TROOPS[k].0;
            let (b, ..) = hubs().find(|h| h.0.def == factory).unwrap();
            if rig.focus.distance(map.on_ground(b.at)) > 0.5 {
                rig.focus = map.on_ground(b.at);
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            let at = b.tiles.iter().filter_map(|h| hex_on_screen(*h)).find(|p| {
                units.iter().all(|u| screen(u.at).is_none_or(|q| q.distance(*p) > 45.0))
            });
            check!(at.is_some(), "the {factory} is off screen");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Train(k)
        }
        Step::Train(k) => {
            let (factory, id, ..) = TROOPS[k];
            check!(hubs().any(|h| h.0.def == factory && h.1), "clicking the {factory} should select it");
            let maker = game.view.buildings.iter().find(|b| b.def == factory && b.owner == 0).unwrap();
            if k == 0 && maker.work.as_ref().is_some_and(|w| w.rally.is_none()) {
                // Those from here go somewhere else at once.
                let ask = button(UiAction::Aim(Aim::Rally));
                check!(ask.is_some(), "no button for a rally point");
                check!(*mode == Mode::Normal, "the click for the rally point did nothing");
                let def = game.tech.building(&maker.def).unwrap();
                let door = hardline_sim::sites::rollout_spot(map, Kind::Infantry, def, maker.at, |h| !game.occupied.contains_key(&h)).unwrap_or(maker.at);
                let clear = |h: &Hex| {
                    hex_on_screen(*h).is_some()
                        && map.get(*h).is_some_and(|t| t.terrain.buildable())
                        && !game.occupied.contains_key(h)
                        && !units.iter().any(|o| o.v.hex == *h)
                        && find_path(map, Kind::Infantry, &blocked, door, *h).is_some_and(|p| p.last() == Some(h) && p.len() < 14)
                };
                let to = (3..10).flat_map(|r| maker.at.ring(r)).find(clear);
                check!(to.is_some(), "nowhere for a rally point");
                pt.site = to.unwrap();
                pt.click(ask.unwrap(), MouseButton::Left);
                pt.click(hex_on_screen(to.unwrap()).unwrap(), MouseButton::Left);
                pt.ops.extend([Op::Wait(4), Op::Shot("r0-rally"), Op::Wait(4)]);
                return;
            }
            let at = button(UiAction::Produce(id.into()));
            check!(at.is_some(), "no {id} button with the {factory} selected");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Trained(k)
        }
        Step::Trained(k) => {
            let (_, id, shot, _) = TROOPS[k];
            let Some(u) = find(id).filter(|u| u.own.path.is_empty()) else { return };
            let (def, at) = (u.def, u.v.hex);
            check!(!def.builds, "{id} must not build");
            check!(k != 0 || at.distance(pt.site) <= 1, "{id} should be at the rally point {:?}, not at {at:?}", pt.site);
            check!(def.kind.cost(map.get(at).unwrap().terrain).is_some(), "{id} is somewhere it can't be");
            check!(def.kind == Kind::Flying || !game.occupied.contains_key(&at), "{id} is inside a building");
            check!(u.own.ammo == def.ammo && u.v.health == def.health, "{id} should start with everything full");
            pt.target = at;
            rig.focus = map.on_ground(at);
            rig.distance = 13.0;
            pt.ops.extend([Op::Wait(40), Op::Shot(shot), Op::Wait(4)]);
            Step::MarchOut(k)
        }
        Step::MarchOut(k) => {
            if rig.distance < 20.0 {
                // Back out, then pick the unit.
                rig.distance = 24.0;
                pt.ops.push_back(Op::Wait(40));
                return;
            }
            let (_, id, ..) = TROOPS[k];
            let u = find(id).unwrap();
            let (kind, from) = (u.def.kind, u.v.hex);
            let at = screen(u.at + Vec3::Y * 0.3);
            // Away from the relay posts if possible.
            let mut goals: Vec<Hex> = (3..7).rev().flat_map(|r| from.ring(r)).collect();
            goals.sort_by_key(|h| charging(*h));
            let goal = goals.into_iter().find(|h| {
                map.get(*h).is_some_and(|t| kind.cost(t.terrain).is_some())
                    && !game.occupied.contains_key(h)
                    && !units.iter().any(|o| o.v.hex == *h || o.own.path.last() == Some(h))
                    && hex_on_screen(*h).is_some()
                    && (kind == Kind::Flying
                        || find_path(map, kind, &blocked, from, *h).is_some_and(|p| p.last() == Some(h) && p.len() < 12))
            });
            check!(at.is_some() && goal.is_some(), "nowhere to send the {id}");
            pt.target = goal.unwrap();
            pt.saved = f32::MAX;
            pt.click(at.unwrap(), MouseButton::Left);
            pt.click(hex_on_screen(goal.unwrap()).unwrap(), MouseButton::Right);
            Step::Marching(k)
        }
        Step::Marching(k) => {
            let (_, id, ..) = TROOPS[k];
            let u = find(id).unwrap();
            check!(u.selected, "clicking the {id} should select it");
            pt.saved = pt.saved.min(u.own.energy);
            if !u.own.path.is_empty() {
                return;
            }
            check!(u.v.hex == pt.target, "{id} should reach {:?}, is at {:?}", pt.target, u.v.hex);
            let full = pt.saved >= u.def.energy;
            check!(!full || charging(u.v.hex), "{id} should use energy to move");
            info!("playtest: {id} energy fell to {:.1} on the way", pt.saved);
            Step::Fire(k)
        }
        Step::Fire(k) => {
            // A spot just out of range, so that it has to move up first.
            let (_, id, ..) = TROOPS[k];
            let range = game.tech.unit(id).unwrap().weapon.as_ref().unwrap().range as i32;
            let spot = (2..=range + 1).rev().flat_map(|r| pt.target.ring(r)).filter(|h| !game.occupied.contains_key(h)).find(|h| {
                hex_on_screen(*h).is_some_and(|p| units.iter().all(|u| screen(u.at).is_none_or(|q| q.distance(p) > 45.0)))
            });
            check!(spot.is_some(), "nothing for the {id} to shoot at");
            pt.site = spot.unwrap();
            pt.saved = f32::MAX;
            pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Pressed));
            pt.click(hex_on_screen(spot.unwrap()).unwrap(), MouseButton::Right);
            pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Released));
            Step::Firing(k)
        }
        Step::Firing(k) => {
            let (_, id, _, shot) = TROOPS[k];
            let u = find(id).unwrap();
            let (def, at) = (u.def, u.v.hex);
            check!(u.own.attack.is_some(), "Ctrl + right click should order the {id} to attack; selected {}, cursor {} over {:?}, target {:?}", u.selected, pt.cursor, hover.0, pt.site);
            pt.saved = pt.saved.min(u.own.energy);
            // Beside a depot it gets each round back at once.
            let refilled = u.own.loading && u.own.ammo < def.ammo;
            if u.own.ammo.unwrap() + 3 > def.ammo.unwrap() && !refilled {
                return;
            }
            check!(pt.saved < def.energy || charging(at), "{id} should use energy to fire");
            check!(at.distance(pt.site) <= def.weapon.as_ref().unwrap().range as i32 + 1, "{id} fired from too far away");
            // Close in at normal speed, or the shots are too quick to see.
            pace.0 = 1.0;
            rig.focus = map.on_ground(at).lerp(map.on_ground(pt.site), 0.4);
            rig.distance = 15.0;
            pt.target = at;
            pt.ops.extend([Op::Wait(70), Op::Shot(shot), Op::Wait(4)]);
            Step::Picture(k)
        }
        Step::Picture(k) => {
            let id = TROOPS[k].1;
            if rig.distance < 20.0 {
                pace.0 = SPEED;
                rig.distance = 24.0;
                pt.ops.push_back(Op::Wait(30));
                return;
            }
            let here = pt.target.spiral(3).into_iter().find_map(hex_on_screen);
            check!(here.is_some(), "{id} left the screen");
            // An order to move ends the attack.
            pt.click(here.unwrap(), MouseButton::Right);
            Step::Ceased(k)
        }
        Step::Ceased(k) => {
            let (_, id, ..) = TROOPS[k];
            check!(!attacking, "moving off should stop the {id} firing");
            info!("playtest: {id} moved and fired");
            match k {
                3 => Step::Hunt,
                5 => {
                    pt.key(KeyCode::F5);
                    pt.ops.push_back(Op::Wait(20));
                    Step::StartOver
                }
                _ => Step::FindFactory(k + 1),
            }
        }
        // The aircraft, still selected, goes after the rifleman.
        Step::Hunt => {
            let u = find(rifle(game.faction())).unwrap();
            if rig.focus.distance(map.on_ground(u.v.hex)) > 0.5 {
                rig.focus = map.on_ground(u.v.hex);
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            let at = screen(u.at + Vec3::Y * 0.3);
            pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Pressed));
            pt.click(at.unwrap(), MouseButton::Right);
            pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Released));
            pt.saved = -1.0;
            Step::Hunting
        }
        Step::Hunting => {
            if let Some(u) = find(rifle(game.faction())) {
                let health = u.v.health;
                check!(health < 80.0 || attacking, "the aircraft gave up");
                if health < 60.0 && pt.saved < 0.0 {
                    pt.saved = 0.0;
                    pt.ops.push_back(Op::Shot("h-hunt"));
                }
                return;
            }
            check!(toast.told("Marine destroyed"), "the player should be told");
            check!(units.len() == 4, "only the rifleman should be gone");
            pt.ops.push_back(Op::Wait(6));
            if attacking {
                return;
            }
            Step::ToDepot
        }
        // The aircraft is short of ammo by now: park it by the depot.
        Step::ToDepot => {
            let depot = buildings.iter().find(|(b, _)| b.def == "depot").unwrap().0.at;
            if rig.focus.distance(map.on_ground(depot)) > 0.5 {
                rig.focus = map.on_ground(depot);
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            let spot = depot.ring(2).into_iter().find(|h| !game.occupied.contains_key(h) && hex_on_screen(*h).is_some());
            check!(spot.is_some(), "no room by the depot");
            pt.click(hex_on_screen(spot.unwrap()).unwrap(), MouseButton::Right);
            pt.photographed = false;
            Step::Reload
        }
        Step::Reload => {
            let (v, all) = units.iter().find(|u| u.selected).map(|u| (u.own, u.def.ammo.unwrap())).unwrap();
            if v.ammo.unwrap() + 20 < all {
                if v.ammo.unwrap() + 60 > all && !pt.photographed {
                    pt.photographed = true;
                    pt.ops.push_back(Op::Shot("r1-reload"));
                }
                return;
            }
            check!(pt.income < pt.calm - 1.0, "reloading should cost steel, income only fell from {} to {}", pt.calm, pt.income);
            info!("playtest: reloaded, steel income fell to {:+.1}", pt.income);
            pt.photographed = false;
            Step::Raze(0)
        }
        // First the depot, then the hub that everything hangs on.
        Step::Raze(k) => {
            let id = ["depot", "hq"][k];
            let b = buildings.iter().find(|(b, _)| b.def == id).unwrap().0;
            if rig.focus.distance(map.on_ground(b.at)) > 0.5 {
                rig.focus = map.on_ground(b.at);
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            let at = b.tiles.iter().filter_map(|h| hex_on_screen(*h)).find(|p| {
                units.iter().all(|u| screen(u.at + Vec3::Y * 0.3).is_none_or(|q| u.selected || q.distance(*p) > 35.0))
            });
            check!(at.is_some(), "can't aim at the {id}");
            pt.target = b.at;
            pt.saved = buildings.len() as f32;
            pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Pressed));
            pt.click(at.unwrap(), MouseButton::Right);
            pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Released));
            Step::Razing(k)
        }
        Step::Razing(k) => {
            let id = ["depot", "hq"][k];
            if let Some((b, _)) = buildings.iter().find(|b| b.0.def == id) {
                let max = game.tech.building(id).unwrap().health;
                check!(b.health == max || attacking, "gave up on the {id} at {:.0}", b.health);
                if b.health < max * 0.5 && !pt.photographed {
                    pt.photographed = true;
                    pt.ops.push_back(Op::Shot(["r2-attack", "r4-attack"][k]));
                }
                return;
            }
            check!(toast.told("destroyed"), "the player should be told");
            pt.ops.extend([Op::Wait(12), Op::Shot(["r3-ruin", "r5-ruin"][k]), Op::Wait(12)]);
            Step::Ruin(k)
        }
        Step::Ruin(k) => {
            pt.photographed = false;
            check!(buildings.len() as f32 == pt.saved - 1.0, "only the target should be gone");
            check!(!game.occupied.contains_key(&pt.target), "its ground should be free again");
            check!(props.0.contains_key(&pt.target), "it should leave rubble");
            if k == 0 {
                check!(!owns("depot") && owns("hq"), "the depot should no longer count");
                Step::Raze(1)
            } else {
                check!(buildings.iter().all(|(b, _)| !b.online), "without a hub everything should go offline");
                info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
                exit.write(AppExit::Success);
                Step::Exit
            }
        }
        // The research scenario. First the factory, then the academy.
        Step::Open(k) => {
            let id = ["factory", "academy"][k];
            if k == 1 {
                // From the panel, without going there.
                let at = button(UiAction::Tab(id.into()));
                check!(at.is_some(), "there should be a tab for the {id}");
                pt.click(at.unwrap(), MouseButton::Left);
                pt.step = Step::Study(0);
                return;
            }
            let b = buildings.iter().find(|(b, _)| b.def == id).unwrap().0;
            if rig.focus.distance(map.on_ground(b.at)) > 0.5 {
                rig.focus = map.on_ground(b.at);
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            let at = b.tiles.iter().filter_map(|h| hex_on_screen(*h)).find(|p| {
                units.iter().all(|u| screen(u.at).is_none_or(|q| q.distance(*p) > 45.0))
            });
            check!(at.is_some(), "the {id} is off screen");
            pt.click(at.unwrap(), MouseButton::Left);
            if k == 0 { Step::Locked } else { Step::Study(0) }
        }
        Step::Locked => {
            check!(button(UiAction::Tab("academy".into())).is_some(), "the tabs should always be there");
            check!(button(UiAction::Build("windmill".into())).is_none(), "a factory should show only its own menu");
            let at = button(UiAction::Produce("tank".into()));
            check!(at.is_some(), "the factory should list the tank");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::WithoutResearch
        }
        Step::WithoutResearch => {
            if !units.iter().any(|u| u.own.ammo.is_some()) {
                if hubs().all(|h| h.2.queue.is_empty()) {
                    check!(toast.told("Academy"), "the player should be told to research it");
                    pt.click(button(UiAction::Produce("atv".into())).unwrap(), MouseButton::Left);
                }
                check!(!hubs().any(|h| h.2.queue.contains(&"tank".into())), "a tank must need research");
                return;
            }
            Step::Open(1)
        }
        Step::Study(k) => {
            let id = STUDIES[k];
            check!(button(UiAction::Produce("tank".into())).is_none(), "the academy's tab should show only its own menu");
            let at = button(UiAction::Research(id.into()));
            check!(at.is_some(), "the academy should offer {id}");
            if at.unwrap().y > 850.0 {
                // Further down in a long menu.
                pt.ops.extend([Op::Cursor(Vec2::new(1450.0, 650.0)), Op::Wheel(-20.0), Op::Wait(10)]);
                return;
            }
            if k == 0 {
                // Out of order: must be refused.
                pt.click(button(UiAction::Research(STUDIES[1].into())).unwrap(), MouseButton::Left);
            }
            pt.click(at.unwrap(), MouseButton::Left);
            if k == 0 {
                pt.ops.extend([Op::Wait(10), Op::Shot("a1-academy"), Op::Wheel(-20.0), Op::Wait(6), Op::Shot("a1-below"), Op::Wheel(20.0), Op::Wait(6)]);
            }
            Step::Studying(k)
        }
        Step::Studying(k) => {
            let id = STUDIES[k];
            let queue: Vec<_> = hubs().flat_map(|h| h.2.queue.clone()).collect();
            if !game.tech.done.contains(id) {
                check!(queue == [id], "only {id} should be going on, not {queue:?}");
                return;
            }
            check!(toast.told("researched"), "the player should be told");
            if id == "armour" {
                let (atv, base) = (game.tech.unit("atv").unwrap().health, TechTree::embedded().unit("atv").unwrap().health);
                let v = units.iter().find(|u| u.own.ammo.is_some()).unwrap().v;
                check!(atv > base && v.health == atv, "the ATV in the field should gain health, has {}", v.health);
            }
            if id == "furnaces" {
                let steel = |t: &TechTree| t.building("steelworks").unwrap().makes.steel;
                check!(steel(&game.tech) > steel(&TechTree::embedded()), "steelworks should make more");
            }
            info!("playtest: {id} researched");
            if k + 1 < STUDIES.len() {
                Step::Study(k + 1)
            } else {
                pt.ops.extend([Op::Wait(4), Op::Shot("a2-done")]);
                Step::FindFactory(4)
            }
        }
        Step::Camp => {
            if buildings.is_empty() || buildings.iter().any(|(b, _)| !b.online) {
                return;
            }
            (rig.focus, rig.distance, pace.0) = (map.on_ground(pt.site), 21.0, 0.05);
            pt.ops.push_back(Op::Wait(30));
            Step::Sky(0)
        }
        Step::Sky(i) => {
            if let Some(hour) = hours().get(i) {
                let name: &'static str = format!("sky-{i:02}-{hour:.2}").leak();
                pt.ops.extend([Op::Wait(12), Op::Shot(name), Op::Wait(3)]);
                Step::Sky(i + 1)
            } else {
                pt.saved = game.sight.tiles().iter().filter(|t| **t).count() as f32;
                pace.0 = 4.0;
                pt.ops.push_back(Op::Wait(4));
                Step::Gathering
            }
        }
        Step::Gathering => {
            check!(game.view.weather.storm, "there should be a storm");
            if clock.clouds < 1.0 {
                return;
            }
            pace.0 = 1.0;
            let seen = game.sight.tiles().iter().filter(|t| **t).count() as f32;
            check!(seen < pt.saved * 0.85, "the fog should close in: {} to {seen} tiles", pt.saved);
            pt.ops.extend([Op::Wait(20), Op::Shot("w0-rain"), Op::Wait(4)]);
            Step::Storm(0)
        }
        // Every picture has lightning in it.
        Step::Storm(i) => {
            const NAMES: [&str; 8] = ["w1-day", "w2-day", "w3-day", "w4-day", "w5-night", "w6-night", "w7-night", "w8-night"];
            if clock.flash < 0.8 || bolts.is_empty() {
                return;
            }
            if i < NAMES.len() {
                // From near by now and then.
                let power = buildings.iter().filter(|(b, _)| b.def == pt.order[0]).map(|(b, _)| b.at).last().unwrap();
                (rig.focus, rig.distance) = if i % 2 == 0 { (map.on_ground(power), 10.0) } else { (map.on_ground(pt.site), 21.0) };
                pt.ops.extend([Op::Shot(NAMES[i]), Op::Wait(20)]);
                pt.step = Step::Storm(i + 1);
                return;
            }
            let coil = wanted == Faction::StarFederation;
            if coil && sparks.hits == 0 && i < 40 {
                pt.step = Step::Storm(i + 1);
                return;
            }
            check!(!coil || sparks.hits > 0, "lightning should strike a Tesla coil now and then");
            pace.0 = 4.0;
            Step::Clearing
        }
        Step::Clearing => {
            if game.view.weather.storm || clock.clouds > 0.0 {
                return;
            }
            let seen = game.sight.tiles().iter().filter(|t| **t).count() as f32;
            check!(seen == pt.saved, "the sight should be back: {} and {seen} tiles", pt.saved);
            info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
            exit.write(AppExit::Success);
            Step::Exit
        }
        Step::StartOver => {
            if !buildings.is_empty() || units.is_empty() {
                return;
            }
            let apc = game.tech.unit("apc").unwrap().health;
            check!(game.tech.done.is_empty() && apc == TechTree::embedded().unit("apc").unwrap().health, "a new game should forget all research");
            info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
            exit.write(AppExit::Success);
            Step::Exit
        }
        Step::Exit => return,
    };
    pt.step = next;
}
