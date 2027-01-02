//! The war behind the start screen. The session leads both sides of it (see
//! `hardline_client::Seat::Show`); here it gets a camera of its own, fades in
//! once it can be drawn, and makes way before a match loads.

use crate::camera::CameraRig;
use crate::map::WATER_Y;
use crate::menu::{Opening, Screen, tech_file};
use crate::options::{Much, Options};
use crate::play::Game;
use crate::{Args, Compiling, World3d, WorldGone};
use crate::settings;
use bevy::prelude::*;
use hardline_client::{Form, Seat, Session};
use hardline_sim::units::Kind;
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, channel};

/// Seconds for it to appear.
const FADE: f32 = 2.5;
/// Seconds the camera looks at the same part of the front.
const LOOK: f32 = 14.0;

#[derive(Resource, Default)]
pub struct Stage {
    /// The player wants to see it.
    pub on: bool,
    coming: Option<Mutex<Receiver<Result<Session, String>>>>,
    /// Frames for which everything could be drawn.
    ready: u32,
    /// Seconds since it began to appear.
    seen: f32,
    /// What the camera is going to look at, and for how long still.
    goal: Vec2,
    left: f32,
}

/// Between the war and the menu.
#[derive(Component)]
pub struct Veil;

/// A match or anything else that the war would be in the way of.
fn wanted(args: &Args) -> bool {
    let straight_in = args.faction.is_some() || args.join.is_some() || args.watch.is_some() || args.screenshot.is_some();
    args.playtest_title || !straight_in && args.playtest.is_none()
}

impl Stage {
    pub fn switch(&mut self, on: bool) {
        self.on = on;
        settings::set("title-battle", if on { "on" } else { "off" });
    }

    fn call(&mut self, args: &Args) {
        let (tx, rx) = channel();
        let seat = Seat::Show { seed: args.seed.clone(), biome: args.biome, tech: tech_file() };
        std::thread::spawn(move || drop(tx.send(Session::open(seat, "", crate::play::HZ, Form::Compact))));
        self.coming = Some(Mutex::new(rx));
    }
}

/// Its map is made while everything else loads.
pub fn begin(mut commands: Commands, mut stage: ResMut<Stage>, args: Res<Args>) {
    let off = settings::get("title-battle").is_some_and(|v| v == "off");
    stage.on = wanted(&args) && (args.playtest_title || !off);
    if stage.on {
        stage.call(&args);
    }
    commands.spawn((
        Veil,
        GlobalZIndex(40),
        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
        BackgroundColor(Color::srgb(0.012, 0.016, 0.022)),
        Pickable::IGNORE,
    ));
}

/// Have it on while the start screen is up, and nothing left of it otherwise.
#[allow(clippy::too_many_arguments)]
pub fn come_and_go(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    opening: Res<Opening>,
    args: Res<Args>,
    game: Option<Res<Game>>,
    mut world: ResMut<World3d>,
    mut gone: MessageWriter<WorldGone>,
) {
    let room = stage.on && !opening.busy();
    match game {
        Some(g) if g.is_show() && !room => {
            commands.remove_resource::<Game>();
            gone.write(WorldGone);
            (stage.ready, stage.seen) = (0, 0.0);
        }
        Some(_) => stage.coming = None,
        None if !room => stage.coming = None,
        None => {
            let Some(rx) = &stage.coming else { return stage.call(&args) };
            let Ok(came) = rx.lock().unwrap().try_recv() else { return };
            match came {
                Ok(session) => {
                    commands.insert_resource(Game(session));
                    *world = World3d::None;
                    *stage = Stage { on: true, ..default() };
                }
                Err(e) => {
                    warn!("no war behind the menu: {e}");
                    stage.on = false;
                }
            }
        }
    }
}

/// Fade it in, and give up where it is too much.
#[allow(clippy::too_many_arguments)]
pub fn unveil(
    time: Res<Time<Real>>,
    mut stage: ResMut<Stage>,
    screen: Res<Screen>,
    world: Res<World3d>,
    compiling: Res<Compiling>,
    game: Option<Res<Game>>,
    mut veil: Query<(&mut BackgroundColor, &mut Node), With<Veil>>,
) {
    let Ok((mut color, mut node)) = veil.single_mut() else { return };
    let display = if *screen == Screen::Menu { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
    let there = *world == World3d::There && game.is_some_and(|g| g.is_show()) && compiling.0.load(Ordering::Relaxed) == 0;
    let dt = time.delta_secs();
    if there {
        stage.ready += 1;
    }
    // The first pictures still settle, and are slow.
    if stage.ready > 20 {
        stage.seen += dt.min(0.1);
    }
    let t = (stage.seen / FADE).clamp(0.0, 1.0);
    let alpha = 1.0 - t * t * (3.0 - 2.0 * t);
    if color.0.alpha() != alpha {
        color.0.set_alpha(alpha);
    }
}

/// Glide along the front, from one fight to the next.
pub fn fly(time: Res<Time<Real>>, game: Res<Game>, mut stage: ResMut<Stage>, mut rig: ResMut<CameraRig>) {
    let Some(front) = game.front().map(|h| h.to_plane()) else { return };
    let (dt, t) = (time.delta_secs().min(0.1), time.elapsed_secs());
    let new = stage.goal == Vec2::ZERO;
    stage.left -= dt;
    if stage.left <= 0.0 {
        stage.left = LOOK;
        // Where somebody fights, but not far from the middle.
        let busy: Vec<Vec2> = game.view.units.iter().filter(|u| u.aim.is_some() && u.kind != Kind::Flying).map(|u| Vec2::from(u.at)).filter(|p| p.distance(front) < 9.0).collect();
        stage.goal = if busy.is_empty() { front } else { busy[rand::random_range(0..busy.len())].lerp(front, 0.35) };
    }
    rig.yaw = 0.12 + 0.3 * (t * 0.043).sin();
    rig.distance = 19.0 + 3.5 * (t * 0.071).cos();
    rig.pitch = 0.6 + 0.05 * (t * 0.057).sin();
    // The menu covers the left, so what matters is a little to the right.
    let right = Quat::from_rotation_y(rig.yaw) * Vec3::X;
    let goal = stage.goal - Vec2::new(right.x, right.z) * rig.distance * 0.12;
    let ground = game.map.height_at(stage.goal).max(WATER_Y);
    let to = Vec3::new(goal.x, ground, goal.y);
    let step = if new { 1.0 } else { 1.0 - (-dt * 0.35).exp() };
    rig.focus = rig.focus.lerp(to, step);
}

/// For `--film DIR`: a picture for each 24th of a second, however long it takes to
/// draw, and beside them `sound.wav`, which fits.
#[allow(clippy::too_many_arguments)]
pub fn film(
    mut commands: Commands,
    (args, target, stage): (Res<Args>, Res<crate::ShotTarget>, Res<Stage>),
    time: Res<Time<Real>>,
    mut roll: ResMut<crate::sound::Roll>,
    mut pages: Query<&mut Visibility, Or<(With<crate::menu::Page>, With<Veil>)>>,
    mut exit: MessageWriter<AppExit>,
    (mut n, mut done): (Local<u32>, Local<u32>),
) {
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    const RATE: u32 = 24;
    let (Some(dir), most) = (&args.film, (if args.seconds > 0.0 { args.seconds } else { 20.0 } * RATE as f32) as u32) else { return };
    for mut v in &mut pages {
        v.set_if_neq(Visibility::Hidden);
    }
    if stage.seen < FADE + 1.0 {
        if time.elapsed_secs() > 120.0 {
            error!("there is nothing to film");
            exit.write(AppExit::error());
        }
        return;
    }
    if !roll.0 {
        // It begins with the next one.
        roll.0 = true;
        commands.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs(1) / RATE));
        return;
    }
    if *n < most {
        commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(format!("{dir}/{:05}.png", *n)));
        *n += 1;
        return;
    }
    roll.0 = false;
    // The last ones are still being written.
    *done += 1;
    if *done > 90 {
        exit.write(AppExit::Success);
    }
}

/// For `--playtest DIR --title`: look at the war for a while, turn the pages,
/// get into a match and out again.
#[allow(clippy::too_many_arguments)]
pub fn rehearse(
    mut commands: Commands,
    (time, args, target): (Res<Time<Real>>, Res<Args>, Res<crate::ShotTarget>),
    (stage, screen, game, world): (Res<Stage>, Res<Screen>, Option<Res<Game>>, Res<World3d>),
    things: Query<(), With<crate::MapEntity>>,
    mut actions: ResMut<crate::game::UiActions>,
    mut exit: MessageWriter<AppExit>,
    (mut step, mut wait, mut slowest, mut pictures): (Local<usize>, Local<f32>, Local<f32>, Local<u32>),
) {
    use crate::game::UiAction::Menu;
    use crate::menu::{Choice, Front};
    use bevy::render::view::screenshot::{Screenshot, save_to_disk};
    let dir = args.playtest.clone().unwrap_or_default();
    let mut shoot = |name: &str| {
        commands.spawn(Screenshot::image(target.0.clone())).observe(save_to_disk(format!("{dir}/{name}.png")));
    };
    let show = game.as_ref().is_some_and(|g| g.is_show());
    if time.elapsed_secs() > 90.0 {
        error!("playtest: FAILED at {}: it takes too long", *step);
        exit.write(AppExit::error());
        return;
    }
    if stage.seen > 1.0 && show {
        *slowest = slowest.max(time.delta_secs());
        *pictures += 1;
    }
    *wait -= time.delta_secs();
    if *wait > 0.0 || *screen == Screen::Loading {
        return;
    }
    let mut fail = |why: &str| {
        error!("playtest: FAILED at {}: {why}", *step);
        exit.write(AppExit::error());
    };
    // Each picture, or what to do next, and how long to wait after it.
    *wait = match *step {
        0 => {
            shoot("0-first");
            1.0
        }
        1 if stage.seen < FADE => return,
        1..=5 => {
            if !show || game.as_ref().is_none_or(|g| g.view.units.len() < 10) {
                return fail("nobody fights behind the menu");
            }
            shoot(&format!("{}-war", *step));
            5.0
        }
        6 => {
            info!("{} pictures, the slowest in {:.0} ms", *pictures, *slowest * 1000.0);
            actions.0.push(Menu(Choice::Page(Front::Online)));
            1.0
        }
        7 => {
            shoot("6-online");
            actions.0.push(Menu(Choice::Page(Front::New(None))));
            1.0
        }
        8 => {
            shoot("7-new");
            actions.0.push(Menu(Choice::Page(Front::Options)));
            1.0
        }
        // With as little as there can be, then something in between, and all of it again.
        9..=14 => {
            let usual = Options::default();
            let all = [Options { scale: 50, rate: true, ..usual.of_quality(Much::Little) }, usual.of_quality(Much::Some), usual];
            let n = (*step as usize - 9) / 2;
            if *step % 2 == 1 {
                shoot(&format!("8-options-{n}"));
                actions.0.push(Menu(Choice::Options(all[n])));
                actions.0.push(Menu(Choice::Page(Front::Title)));
            } else {
                shoot(&format!("8-quality-{n}"));
                actions.0.push(Menu(Choice::Page(Front::Options)));
            }
            1.5
        }
        15 => {
            actions.0.push(Menu(Choice::Page(Front::Title)));
            actions.0.push(Menu(Choice::Practice));
            2.0
        }
        16 => {
            if *screen != Screen::Lobby || show || !things.is_empty() || *world != World3d::None {
                return fail("the war should be gone in a lobby");
            }
            actions.0.push(Menu(Choice::Leave));
            1.0
        }
        17 if !show || stage.seen < FADE => return,
        17 => {
            shoot("9-back");
            3.0
        }
        18 => {
            actions.0.push(Menu(Choice::Exit));
            info!("playtest: PASSED in {:.0}s", time.elapsed_secs());
            1.0
        }
        _ => 1.0,
    };
    *step += 1;
}
