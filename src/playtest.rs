//! Scripted playtest: `hexfront --playtest DIR`.
//!
//! Plays the v1 loop offscreen through synthetic mouse and keyboard input, so
//! it exercises the same picking, HUD and rules code a player does: select the
//! MCV, drive it, deploy it, build a drone, have it build the whole steel chain,
//! build and box-select a second drone, fly over water, sit through a night and
//! start a new map. With `--units` it is given plenty of resources instead, and
//! builds each military factory, a unit from each, drives them about and fires
//! their weapons, reloads at a supply depot and razes the depot and the hub.
//! With `--research` it builds an academy and tries out what that unlocks. Saves screenshots into DIR and exits non-zero
//! if any step fails or the whole run takes too long.

use crate::camera::{CameraRig, MainCamera, ray_to_ground};
use crate::game::*;
use crate::drone::Drone;
use crate::faction::{Faction, Picker};
use crate::hex::Hex;
use crate::tech::TechTree;
use crate::units::Vitals;
use crate::lighting::Clock;
use crate::input::HoverHex;
use crate::ui::UiButton;
use crate::{Args, SHOT_SIZE, ShotTarget};
use bevy::camera::{NormalizedRenderTarget, RenderTarget};
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use std::time::Duration;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::ui::UiGlobalTransform;
use bevy::window::{PrimaryWindow, WindowResolution};
use std::collections::VecDeque;

const SPEED: f32 = 10.0;
const TIME_LIMIT: f32 = 90.0;
const BUILD_ORDER: [&str; 7] = ["solar", "solar", "relay", "battery", "pump", "mine", "steelworks"];
const UNIT_ORDER: &[&str] = &["pump", "mine", "steelworks", "barracks", "factory", "aircraft_factory", "shipyard", "depot"];
const RESEARCH_ORDER: &[&str] = &["pump", "mine", "steelworks", "barracks", "factory", "academy"];
const STUDIES: [&str; 3] = ["armour", "tank_design", "rockets"];
/// Factories, what they make, and names for the pictures.
const TROOPS: [(&str, &str, &str, &str); 6] = [
    ("barracks", "rifleman", "u1-rifleman", "f1-rifleman"),
    ("factory", "apc", "u2-apc", "f2-apc"),
    ("shipyard", "gunboat", "u3-gunboat", "f3-gunboat"),
    ("aircraft_factory", "helicopter", "u4-helicopter", "f4-helicopter"),
    // These need research.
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
    Wait(u32),
    Shot(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Choose(usize),
    Load,
    LockedButton,
    SelectMcv,
    Drive,
    Deploy,
    HubReady,
    PickBuilding(usize),
    Aim(usize),
    PlaceBuilding(usize),
    Built(usize),
    FirstDrone,
    DroneOut,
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
    /// Stored energy at sunset.
    saved: f32,
    /// Lowest steel income since the hunt began: reloading eats into it.
    income: f32,
    /// Playing the units or research scenario, with free resources.
    units: bool,
    research: bool,
    order: &'static [&'static str],
    cut_off: usize,
}

pub fn plugin(app: &mut App) {
    let research = app.world().resource::<Args>().playtest_research;
    let units = app.world().resource::<Args>().playtest_units || research;
    app.insert_resource(Playtest {
        step: Step::Choose(0),
        ops: VecDeque::new(),
        cursor: Vec2::splat(400.0),
        target: Hex::default(),
        site: Hex::default(),
        settled: false,
        progress: -1.0,
        photographed: false,
        saved: 0.0,
        income: f32::MAX,
        units,
        research,
        order: if research { RESEARCH_ORDER } else if units { UNIT_ORDER } else { &BUILD_ORDER },
        cut_off: if units { usize::MAX - 1 } else { CUT_OFF },
    })
    .add_systems(Startup, |mut commands: Commands, mut time: ResMut<Time<Virtual>>| {
        // A window entity with no real window behind it: holds the cursor.
        commands.spawn((
            Window { resolution: WindowResolution::new(SHOT_SIZE.0, SHOT_SIZE.1), focused: true, ..default() },
            PrimaryWindow,
        ));
        time.set_relative_speed(SPEED);
        time.set_max_delta(Duration::from_millis(500));
    })
    .add_systems(First, play_ops)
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

    fn key(&mut self, key: KeyCode) {
        self.ops.extend([Op::Key(key, ButtonState::Pressed), Op::Wait(2), Op::Key(key, ButtonState::Released), Op::Wait(4)]);
    }
}

/// Once queued input has played out, check the current step and set up the next.
#[allow(clippy::too_many_arguments)]
fn direct(
    mut pt: ResMut<Playtest>,
    real: Res<Time<Real>>,
    clock: Res<Clock>,
    mode: Res<Mode>,
    hover: Res<HoverHex>,
    mut rig: ResMut<CameraRig>,
    mut world: WorldCtx,
    sites: Query<(&Building, &Construction)>,
    cams: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    extras: Query<(&GlobalTransform, Has<Selected>, &Vitals), With<Unit>>,
    attacks: Query<(&Unit, &crate::combat::Attack)>,
    (args, picker): (Res<Args>, Query<(), With<Picker>>),
    (hubs, hulls): (Query<(&Building, Has<Selected>, &Production)>, Query<(&Building, &Hull)>),
    buttons: Query<(&UiButton, &ComputedNode, &UiGlobalTransform)>,
    mut speed: ResMut<Time<Virtual>>,
    mut exit: MessageWriter<AppExit>,
) {
    // Not while it counts what reloading costs.
    let spoiled = !matches!(pt.step, Step::ToDepot | Step::Reload);
    if pt.units && spoiled && world.buildings.iter().any(|b| !b.1) {
        let cap = world.economy.energy_cap;
        world.economy.stock = crate::economy::Stock { water: 900.0, energy: cap, ore: 500.0, steel: 5000.0 };
    }
    if matches!(pt.step, Step::Hunting | Step::ToDepot | Step::Reload) {
        pt.income = pt.income.min(world.economy.net.steel);
    }
    if !pt.ops.is_empty() {
        return;
    }
    let Ok((cam, cam_tf)) = cams.single() else { return };
    if real.elapsed_secs() > TIME_LIMIT {
        error!("playtest: timed out in {:?}; last message: {}", pt.step, world.toast.text);
        exit.write(AppExit::error());
        pt.step = Step::Exit;
        return;
    }
    macro_rules! check {
        ($cond:expr, $($msg:tt)+) => {
            if !$cond {
                error!("playtest: FAILED at {:?}: {} (last message: {})", pt.step, format!($($msg)+), world.toast.text);
                exit.write(AppExit::error());
                pt.step = Step::Exit;
                return;
            }
        };
    }
    // Position, transform, selected, drone, path, vitals.
    type Seen<'a> = (&'a GridPos, &'a GlobalTransform, bool, Option<&'a Drone>, &'a crate::game::Path, &'a Vitals);
    let units: Vec<Seen> = world
        .units
        .iter()
        .filter_map(|(e, pos, path, drone, _)| extras.get(e).ok().map(|(tf, sel, v)| (pos, tf, sel, drone, path, v)))
        .collect();
    let map = &world.map.0;
    let screen = |p: Vec3| cam.world_to_viewport(cam_tf, p).ok();
    // Screen position of a hex, if visible clear of the HUD and not hidden.
    let hex_on_screen = |h: Hex| {
        let at = map.on_ground(h);
        let p = screen(at.with_y(at.y.max(crate::map::WATER_Y)))?;
        let clear = (60.0..1270.0).contains(&p.x) && (70.0..820.0).contains(&p.y);
        let hit = ray_to_ground(map, cam.viewport_to_world(cam_tf, p).ok()?)?;
        (clear && Hex::from_plane(Vec2::new(hit.x, hit.z)) == h).then_some(p)
    };
    let button = |action: UiAction| {
        buttons.iter().find(|(b, node, _)| b.action == action && node.size().x > 0.0).map(|(_, node, tf)| tf.translation * node.inverse_scale_factor)
    };
    // Units this close to a post charge faster than they can use energy up.
    let charging = |h: Hex| {
        let reach = (world.tech.recharge.range + 2) as f32 * crate::hex::HEX_WIDTH;
        world.buildings.iter().any(|(b, _)| b.online && b.node.lens.xz().distance(h.to_plane()) < reach)
    };
    let owns = |id: &str| world.economy.owned.contains_key(id);

    let next = match pt.step {
        // Try the other side first, then change over with F7.
        Step::Choose(n) => {
            let wanted = args.faction.unwrap_or_default();
            let other = Faction::ALL.into_iter().find(|f| *f != wanted).unwrap();
            if n == 2 {
                check!(world.player.faction == other && picker.is_empty(), "clicking a card should choose that side");
                pt.key(KeyCode::F7);
            }
            if n == 2 || n == 0 && units.is_empty() {
                pt.ops.push_back(Op::Wait(5));
                if n == 2 { Step::Choose(3) } else { return }
            } else {
                check!(!picker.is_empty() && speed.is_paused(), "the game should wait for a choice");
                let (side, next) = if n == 0 { (other, Step::Choose(2)) } else { (wanted, Step::Load) };
                let Some(at) = button(UiAction::Join(side)) else { return };
                if n == 0 {
                    pt.ops.extend([Op::Cursor(at), Op::Wait(40), Op::Shot("0-choose"), Op::Wait(10)]);
                }
                pt.click(at, MouseButton::Left);
                pt.ops.push_back(Op::Wait(10));
                next
            }
        }
        Step::Load => {
            if units.is_empty() {
                return;
            }
            check!(world.player.faction == args.faction.unwrap_or_default() && !speed.is_paused(), "should have changed sides and gone on");
            rig.distance = 24.0;
            pt.ops.extend([Op::Wait(60), Op::Shot("1-start")]);
            pt.key(KeyCode::Escape);
            Step::LockedButton
        }
        Step::LockedButton => {
            check!(units.iter().all(|u| !u.2), "Esc should deselect");
            let at = button(UiAction::Build("steelworks".into()));
            check!(at.is_some(), "no steel works button");
            pt.click(at.unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Wait(10), Op::Shot("1-tooltip"), Op::Wait(4)]);
            Step::SelectMcv
        }
        Step::SelectMcv => {
            check!(*mode == Mode::Normal, "a locked building must not enter placement");
            check!(world.toast.text.starts_with("Requires"), "locked building should say what it needs");
            let at = units.iter().next().and_then(|u| screen(u.1.translation()));
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Drive
        }
        Step::Drive => {
            let (pos, _, selected, ..) = units.iter().next().unwrap();
            check!(selected, "clicking the MCV should select it");
            let hq = world.tech.building("hq").unwrap();
            let goal = (1..6).rev().flat_map(|r| pos.0.ring(r)).find(|h| {
                check_site(map, &world.occupancy.0, hq, *h).is_ok()
                    && map.near(*h, |m, n| m.is_shore(n))
                    && map.near(*h, |m, n| m.is_ore_site(n))
                    && hex_on_screen(*h).is_some()
                    && crate::pathfind::find_path(map, crate::units::Kind::Vehicle, &world.blocked(), pos.0, *h).is_some_and(|p| p.last() == Some(h))
            });
            check!(goal.is_some(), "nowhere to drive to");
            pt.target = goal.unwrap();
            pt.click(hex_on_screen(goal.unwrap()).unwrap(), MouseButton::Right);
            Step::Deploy
        }
        Step::Deploy => {
            if world.units.iter().any(|(_, _, path, ..)| !path.steps.is_empty()) {
                return;
            }
            let mcv = units.iter().next().unwrap();
            check!(mcv.0.0 == pt.target, "MCV should reach the ordered hex");
            check!(mcv.5.energy < world.tech.unit("mcv").unwrap().energy, "driving should use energy");
            pt.key(KeyCode::Space);
            Step::HubReady
        }
        Step::HubReady => {
            check!(units.is_empty(), "the MCV should become a building");
            if !owns("hq") {
                return;
            }
            rig.focus = map.on_ground(pt.target);
            // Not without a drone.
            pt.click(button(UiAction::Build("solar".into())).unwrap(), MouseButton::Left);
            Step::FirstDrone
        }
        Step::FirstDrone => {
            check!(*mode == Mode::Normal, "building should need a drone");
            check!(world.toast.text.contains("Builder Drone"), "the player should be told to build a drone");
            check!(hubs.iter().next().is_some_and(|h| h.1), "the new hub should be selected");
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
            check!(units.iter().all(|u| u.3.is_some()), "the hub should build a drone");
            Step::PickBuilding(0)
        }
        Step::PickBuilding(i) => {
            let id = pt.order[i];
            if world.can_start(world.tech.building(id).unwrap()).is_err() {
                return; // saving up
            }
            let at = button(UiAction::Build(id.into()));
            check!(at.is_some(), "no {id} button");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Aim(i)
        }
        Step::Aim(i) => {
            let id = pt.order[i];
            check!(*mode == Mode::Placing(id.into()), "clicking the {id} button should start placement");
            let around = || pt.target.spiral(world.tech.build_radius + 1).into_iter();
            let def = world.tech.building(id).unwrap();
            let bridges = |h: &Hex| {
                i != pt.cut_off + 1 || h.distance(pt.site) <= world.tech.relay_range
            };
            let site = around()
                .filter(|h| world.placement_from_menu(id, *h).is_ok() && bridges(h))
                .filter(|h| world.link_at(def, *h).is_some() == (i != pt.cut_off))
                .min_by_key(|h| {
                    // Leave ore tiles for the mine.
                    let ore = ore_near(map, *h) as i32;
                    (if id == "mine" { -ore } else { ore.min(1) }, h.distance(pt.target))
                });
            check!(site.is_some(), "no site in range for {id}");
            pt.site = site.unwrap();
            rig.focus = map.on_ground(pt.site);
            pt.ops.push_back(Op::Wait(6));
            Step::PlaceBuilding(i)
        }
        Step::PlaceBuilding(i) => {
            let at = hex_on_screen(pt.site);
            check!(at.is_some(), "the {} site should be on screen", pt.order[i]);
            let shot = if i == pt.cut_off {
                Some("3-out-of-range")
            } else {
                (i == 6).then_some(if pt.units { "4-shipyard" } else { "4-placing" })
            };
            if let Some(name) = shot {
                pt.ops.extend([Op::Cursor(at.unwrap()), Op::Wait(25), Op::Shot(name)]);
            }
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Built(i)
        }
        Step::Built(i) => {
            let id = pt.order[i];
            let want = pt.order[..=i].iter().filter(|b| **b == id).count();
            check!(world.buildings.iter().filter(|(b, _)| b.def == id).count() == want, "{id} was not placed (hover {:?})", hover.0);
            check!(*mode == Mode::Normal, "placement should end after building");
            let (built, unfinished) = world.buildings.iter().find(|(b, _)| b.origin == pt.site).unwrap();
            let builders = units.iter().filter(|u| u.3.is_some_and(|d| d.working)).count();
            if let Some(progress) = sites.iter().find(|(b, _)| b.origin == pt.site).map(|(_, c)| c.progress) {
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
            check!(built.online == (i != pt.cut_off), "{id} should be {}", if i == pt.cut_off { "offline" } else { "linked" });
            if i == pt.cut_off {
                check!(world.economy.owned[id] as usize == want - 1, "an offline building must not count");
                check!(world.toast.text.contains("out of relay range"), "the player should be told it is offline");
                pt.ops.extend([Op::Wait(20), Op::Shot("3-offline")]);
            }
            if i == pt.cut_off + 1 {
                check!(world.buildings.iter().all(|(b, _)| b.online), "the relay post should bring the outpost online");
                pt.ops.extend([Op::Wait(20), Op::Shot("3-relayed")]);
            }
            info!("playtest: {id} finished on day {} at {:.2}, {:?}", clock.days, clock.day, world.economy.stock);
            if i + 1 < pt.order.len() {
                Step::PickBuilding(i + 1)
            } else if pt.research {
                Step::Open(0)
            } else if pt.units {
                Step::FindFactory(0)
            } else {
                Step::GatherDrones
            }
        }
        // Select the hub again for a second drone.
        Step::GatherDrones => {
            let (b, ..) = hubs.iter().next().unwrap();
            if hex_on_screen(b.origin).is_none() || rig.focus.distance(map.on_ground(b.origin)) > 0.5 {
                rig.focus = map.on_ground(b.origin);
                pt.ops.push_back(Op::Wait(6));
                return;
            }
            let at = b.tiles.iter().filter_map(|h| hex_on_screen(*h)).find(|p| {
                units.iter().all(|u| screen(u.1.translation()).is_none_or(|q| q.distance(*p) > 50.0))
            });
            check!(at.is_some(), "the hub is off screen");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::SecondDrone
        }
        Step::SecondDrone => {
            check!(hubs.iter().next().unwrap().1, "clicking the hub should select it");
            if world.can_afford(world.tech.unit("drone").unwrap().cost).is_err() {
                return;
            }
            pt.click(button(UiAction::Produce("drone".into())).unwrap(), MouseButton::Left);
            pt.ops.extend([Op::Wait(12), Op::Shot("5-base")]);
            Step::Rollout
        }
        Step::Rollout => {
            check!(units.iter().len() == 2 || hubs.iter().next().unwrap().2.queue.len() == 1, "a drone should be queued");
            if units.iter().len() < 2 || units.iter().any(|u| !u.4.steps.is_empty()) {
                return;
            }
            let spots: Vec<Vec2> = units.iter().filter_map(|u| screen(u.1.translation())).collect();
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
            check!(units.iter().all(|u| u.2), "dragging a box should select both drones");
            check!(!hubs.iter().next().unwrap().1, "box select should replace the selection");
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
            if units.iter().any(|u| !u.4.steps.is_empty()) {
                return;
            }
            check!(units.iter().all(|u| u.0.0.distance(pt.site) <= 2), "drones should fly out over the water");
            let above = |p: Vec3| p.y - map.height_at(p.xz()).max(crate::map::WATER_Y);
            check!(units.iter().all(|u| above(u.1.translation()) > 1.0), "drones should stay in the air");
            pt.ops.extend([Op::Wait(5), Op::Shot("6-over-water"), Op::Wait(5)]);
            Step::Night
        }
        Step::Night => {
            if clock.is_day() {
                pt.saved = world.economy.stock.energy;
                return;
            }
            check!(units.iter().all(|u| u.5.energy > 0.0), "drones should have energy left");
            check!(world.economy.energy_cap > 400.0, "the battery should add storage");
            pt.ops.push_back(Op::Wait(8));
            Step::Dark
        }
        Step::Dark => {
            check!(world.economy.sun == 0.0, "no sun at night");
            check!(world.economy.net.energy < 0.0 || world.economy.power < 1.0, "the base should run off its batteries at night");
            if clock.day < 0.76 {
                return;
            }
            check!(world.economy.stock.energy < pt.saved || world.economy.power < 1.0, "batteries should have drained");
            pt.ops.extend([Op::Shot("7-night"), Op::Wait(30)]);
            pt.key(KeyCode::F5);
            Step::Finish
        }
        Step::Finish => {
            check!(units.iter().len() == 1 && world.buildings.is_empty(), "F5 should start over with one MCV");
            check!(world.economy.stock == world.tech.start, "F5 should reset the stock: {:?}", world.economy.stock);
            check!(clock.is_day(), "F5 should start a new morning");
            check!(world.occupancy.0.is_empty(), "F5 should clear occupied tiles");
            info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
            exit.write(AppExit::Success);
            Step::Exit
        }
        // From here on: the military units.
        Step::FindFactory(k) => {
            let factory = TROOPS[k].0;
            let (b, ..) = hubs.iter().find(|h| h.0.def == factory).unwrap();
            if rig.focus.distance(map.on_ground(b.origin)) > 0.5 {
                rig.focus = map.on_ground(b.origin);
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            let at = b.tiles.iter().filter_map(|h| hex_on_screen(*h)).find(|p| {
                units.iter().all(|u| screen(u.1.translation()).is_none_or(|q| q.distance(*p) > 45.0))
            });
            check!(at.is_some(), "the {factory} is off screen");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Train(k)
        }
        Step::Train(k) => {
            let (factory, id, ..) = TROOPS[k];
            check!(hubs.iter().any(|h| h.0.def == factory && h.1), "clicking the {factory} should select it");
            let at = button(UiAction::Produce(id.into()));
            check!(at.is_some(), "no {id} button with the {factory} selected");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::Trained(k)
        }
        Step::Trained(k) => {
            let (_, id, shot, _) = TROOPS[k];
            let Some((_, pos, path, drone, unit)) = world.units.iter().find(|u| u.4.def == id) else { return };
            if !path.steps.is_empty() {
                return;
            }
            let def = world.tech.unit(id).unwrap();
            check!(drone.is_none(), "{id} must not build");
            check!(unit.kind.cost(map.get(pos.0).unwrap().terrain).is_some(), "{id} is somewhere it can't be");
            check!(unit.kind == crate::units::Kind::Flying || !world.occupancy.0.contains_key(&pos.0), "{id} is inside a building");
            let v = units.iter().find(|u| u.0.0 == pos.0 && u.5.ammo.is_some()).unwrap().5;
            check!(v.ammo == def.ammo && v.health == def.health, "{id} should start with everything full");
            pt.target = pos.0;
            rig.focus = map.on_ground(pos.0);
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
            let (e, pos, ..) = world.units.iter().find(|u| u.4.def == id).unwrap();
            let kind = world.tech.unit(id).unwrap().kind;
            let at = extras.get(e).ok().and_then(|x| screen(x.0.translation() + Vec3::Y * 0.3));
            // Away from the relay posts if possible.
            let mut goals: Vec<Hex> = (3..7).rev().flat_map(|r| pos.0.ring(r)).collect();
            goals.sort_by_key(|h| charging(*h));
            let goal = goals.into_iter().find(|h| {
                map.get(*h).is_some_and(|t| kind.cost(t.terrain).is_some())
                    && !world.occupancy.0.contains_key(h)
                    && hex_on_screen(*h).is_some()
                    && (kind == crate::units::Kind::Flying
                        || crate::pathfind::find_path(map, kind, &world.blocked(), pos.0, *h).is_some_and(|p| p.last() == Some(h) && p.len() < 12))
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
            let (e, pos, path, ..) = world.units.iter().find(|u| u.4.def == id).unwrap();
            let (_, selected, v) = extras.get(e).unwrap();
            check!(selected, "clicking the {id} should select it");
            pt.saved = pt.saved.min(v.energy);
            if !path.steps.is_empty() {
                return;
            }
            check!(pos.0 == pt.target, "{id} should reach {:?}, is at {:?}", pt.target, pos.0);
            let full = pt.saved >= world.tech.unit(id).unwrap().energy;
            check!(!full || charging(pos.0), "{id} should use energy to move");
            info!("playtest: {id} energy fell to {:.1} on the way", pt.saved);
            Step::Fire(k)
        }
        Step::Fire(k) => {
            // A spot just out of range, so that it has to move up first.
            let (_, id, ..) = TROOPS[k];
            let range = world.tech.unit(id).unwrap().weapon.as_ref().unwrap().range as i32;
            let spot = (2..=range + 1).rev().flat_map(|r| pt.target.ring(r)).find(|h| {
                hex_on_screen(*h).is_some_and(|p| units.iter().all(|u| screen(u.1.translation()).is_none_or(|q| q.distance(p) > 45.0)))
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
            let def = world.tech.unit(id).unwrap();
            check!(attacks.iter().any(|a| a.0.def == id), "Ctrl + right click should order the {id} to attack");
            let (e, pos, ..) = world.units.iter().find(|u| u.4.def == id).unwrap();
            let v = extras.get(e).unwrap().2;
            pt.saved = pt.saved.min(v.energy);
            if v.ammo.unwrap() + 3 > def.ammo.unwrap() {
                return;
            }
            check!(pt.saved < def.energy || charging(pos.0), "{id} should use energy to fire");
            check!(pos.0.distance(pt.site) <= def.weapon.as_ref().unwrap().range as i32 + 1, "{id} fired from too far away");
            // Close in at normal speed, or the shots are too quick to see.
            speed.set_relative_speed(1.0);
            rig.focus = map.on_ground(pos.0).lerp(map.on_ground(pt.site), 0.4);
            rig.distance = 15.0;
            pt.target = pos.0;
            pt.ops.extend([Op::Wait(70), Op::Shot(shot), Op::Wait(4)]);
            Step::Picture(k)
        }
        Step::Picture(k) => {
            let id = TROOPS[k].1;
            if rig.distance < 20.0 {
                speed.set_relative_speed(SPEED);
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
            check!(attacks.is_empty(), "moving off should stop the {id} firing");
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
        // The helicopter, still selected, goes after the rifleman.
        Step::Hunt => {
            let (e, pos, ..) = world.units.iter().find(|u| u.4.def == "rifleman").unwrap();
            if rig.focus.distance(map.on_ground(pos.0)) > 0.5 {
                rig.focus = map.on_ground(pos.0);
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            let at = extras.get(e).ok().and_then(|x| screen(x.0.translation() + Vec3::Y * 0.3));
            pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Pressed));
            pt.click(at.unwrap(), MouseButton::Right);
            pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Released));
            pt.saved = -1.0;
            Step::Hunting
        }
        Step::Hunting => {
            if let Some((e, ..)) = world.units.iter().find(|u| u.4.def == "rifleman") {
                let health = extras.get(e).unwrap().2.health;
                check!(health < 80.0 || !attacks.is_empty(), "the helicopter gave up");
                if health < 60.0 && pt.saved < 0.0 {
                    pt.saved = 0.0;
                    pt.ops.push_back(Op::Shot("h-hunt"));
                }
                return;
            }
            check!(world.toast.text.contains("Rifleman destroyed"), "the player should be told");
            check!(units.iter().len() == 4, "only the rifleman should be gone");
            pt.ops.push_back(Op::Wait(6));
            if !attacks.is_empty() {
                return;
            }
            Step::ToDepot
        }
        // The helicopter is short of ammo by now: park it by the depot.
        Step::ToDepot => {
            let depot = world.buildings.iter().find(|(b, _)| b.def == "depot").unwrap().0.origin;
            if rig.focus.distance(map.on_ground(depot)) > 0.5 {
                rig.focus = map.on_ground(depot);
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            let spot = depot.ring(2).into_iter().find(|h| !world.occupancy.0.contains_key(h) && hex_on_screen(*h).is_some());
            check!(spot.is_some(), "no room by the depot");
            pt.click(hex_on_screen(spot.unwrap()).unwrap(), MouseButton::Right);
            pt.photographed = false;
            Step::Reload
        }
        Step::Reload => {
            let v = units.iter().find(|u| u.2).unwrap().5;
            if v.ammo.unwrap() < 240 {
                if v.ammo.unwrap() > 200 && !pt.photographed {
                    pt.photographed = true;
                    pt.ops.push_back(Op::Shot("r1-reload"));
                }
                return;
            }
            check!(pt.income < 3.5 - 1.0, "reloading should cost steel, income only fell to {}", pt.income);
            info!("playtest: reloaded, steel income fell to {:+.1}", pt.income);
            pt.photographed = false;
            Step::Raze(0)
        }
        // First the depot, then the hub that everything hangs on.
        Step::Raze(k) => {
            let id = ["depot", "hq"][k];
            let b = world.buildings.iter().find(|(b, _)| b.def == id).unwrap().0;
            if rig.focus.distance(map.on_ground(b.origin)) > 0.5 {
                rig.focus = map.on_ground(b.origin);
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            let at = b.tiles.iter().filter_map(|h| hex_on_screen(*h)).find(|p| {
                units.iter().all(|u| screen(u.1.translation() + Vec3::Y * 0.3).is_none_or(|q| u.2 || q.distance(*p) > 35.0))
            });
            check!(at.is_some(), "can't aim at the {id}");
            pt.target = b.origin;
            pt.saved = world.buildings.iter().len() as f32;
            pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Pressed));
            pt.click(at.unwrap(), MouseButton::Right);
            pt.ops.push_back(Op::Key(KeyCode::ControlLeft, ButtonState::Released));
            Step::Razing(k)
        }
        Step::Razing(k) => {
            let id = ["depot", "hq"][k];
            if let Some(hull) = hulls.iter().find(|h| h.0.def == id).map(|h| h.1) {
                check!(hull.health == hull.max || !attacks.is_empty(), "gave up on the {id} at {:.0}", hull.health);
                if hull.health < hull.max * 0.5 && !pt.photographed {
                    pt.photographed = true;
                    pt.ops.push_back(Op::Shot(["r2-attack", "r4-attack"][k]));
                }
                return;
            }
            check!(world.toast.text.contains("destroyed"), "the player should be told");
            pt.ops.extend([Op::Wait(12), Op::Shot(["r3-ruin", "r5-ruin"][k]), Op::Wait(12)]);
            Step::Ruin(k)
        }
        Step::Ruin(k) => {
            pt.photographed = false;
            check!(world.buildings.iter().len() as f32 == pt.saved - 1.0, "only the target should be gone");
            check!(!world.occupancy.0.contains_key(&pt.target), "its ground should be free again");
            check!(world.props.0.contains_key(&pt.target), "it should leave rubble");
            if k == 0 {
                check!(!owns("depot") && owns("hq"), "the depot should no longer count");
                Step::Raze(1)
            } else {
                check!(world.buildings.iter().all(|(b, _)| !b.online), "without a hub everything should go offline");
                info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
                exit.write(AppExit::Success);
                Step::Exit
            }
        }
        // The research scenario. First the factory, then the academy.
        Step::Open(k) => {
            let id = ["factory", "academy"][k];
            let b = world.buildings.iter().find(|(b, _)| b.def == id).unwrap().0;
            if rig.focus.distance(map.on_ground(b.origin)) > 0.5 {
                rig.focus = map.on_ground(b.origin);
                pt.ops.push_back(Op::Wait(8));
                return;
            }
            let at = b.tiles.iter().filter_map(|h| hex_on_screen(*h)).find(|p| {
                units.iter().all(|u| screen(u.1.translation()).is_none_or(|q| q.distance(*p) > 45.0))
            });
            check!(at.is_some(), "the {id} is off screen");
            pt.click(at.unwrap(), MouseButton::Left);
            if k == 0 { Step::Locked } else { Step::Study(0) }
        }
        Step::Locked => {
            check!(button(UiAction::Build("solar".into())).is_none(), "a factory should show only its own menu");
            let at = button(UiAction::Produce("tank".into()));
            check!(at.is_some(), "the factory should list the tank");
            pt.click(at.unwrap(), MouseButton::Left);
            Step::WithoutResearch
        }
        Step::WithoutResearch => {
            if !units.iter().any(|u| u.5.ammo.is_some()) {
                if hubs.iter().all(|h| h.2.queue.is_empty()) {
                    check!(world.toast.text.contains("Academy"), "the player should be told to research it");
                    pt.click(button(UiAction::Produce("apc".into())).unwrap(), MouseButton::Left);
                }
                check!(!hubs.iter().any(|h| h.2.queue.contains(&"tank".into())), "a tank must need research");
                return;
            }
            Step::Open(1)
        }
        Step::Study(k) => {
            let id = STUDIES[k];
            check!(hubs.iter().any(|h| h.0.def == "academy" && h.1), "clicking the academy should select it");
            let at = button(UiAction::Research(id.into()));
            check!(at.is_some(), "the academy should offer {id}");
            if k == 0 {
                // Out of order: must be refused.
                pt.click(button(UiAction::Research(STUDIES[1].into())).unwrap(), MouseButton::Left);
            }
            pt.click(at.unwrap(), MouseButton::Left);
            if k == 0 {
                pt.ops.extend([Op::Wait(10), Op::Shot("a1-academy")]);
            }
            Step::Studying(k)
        }
        Step::Studying(k) => {
            let id = STUDIES[k];
            let queue: Vec<_> = hubs.iter().flat_map(|h| h.2.queue.clone()).collect();
            if !world.tech.done.contains(id) {
                check!(queue == [id], "only {id} should be going on, not {queue:?}");
                return;
            }
            check!(world.toast.text.contains("researched"), "the player should be told");
            if id == "armour" {
                let (apc, base) = (world.tech.unit("apc").unwrap().health, TechTree::embedded().unit("apc").unwrap().health);
                let v = units.iter().find(|u| u.5.ammo.is_some()).unwrap().5;
                check!(apc > base && v.health == apc, "the APC in the field should gain health, has {}", v.health);
            }
            info!("playtest: {id} researched");
            if k + 1 < STUDIES.len() {
                Step::Study(k + 1)
            } else {
                pt.ops.extend([Op::Wait(4), Op::Shot("a2-done")]);
                Step::FindFactory(4)
            }
        }
        Step::StartOver => {
            let apc = world.tech.unit("apc").unwrap().health;
            check!(world.tech.done.is_empty() && apc == TechTree::embedded().unit("apc").unwrap().health, "a new game should forget all research");
            info!("playtest: PASSED in {:.0}s", real.elapsed_secs());
            exit.write(AppExit::Success);
            Step::Exit
        }
        Step::Exit => return,
    };
    pt.step = next;
}
