//! What there is to hear. Whoever makes a noise tells `Fx` of it, as `rifle` or
//! `boom_large`; which files that is, how loud and how often is in `sounds.ron`. Here
//! it is decided how much of it reaches whoever is looking, and `mixer.rs` plays it.

use hardline_sim::texts::{says, text};
use crate::assets::assets_dir;
use crate::camera::CameraRig;
use crate::faction::Faction;
use crate::fx::{Fx, Hum, Noise};
use crate::game::{Building, Selected, Toast, Track, Unit};
use crate::hex::Hex;
use crate::lighting::Clock;
use crate::map::{Biome, GameMap, Terrain, WATER_Y};
use crate::men::{Fate, Man};
use crate::mixer::{Clip, Desk, Mixer, RATE, Say, Tone, decode};
use crate::play::Game;
use crate::settings;
use crate::voices::{self, Slot, Speech};
use crate::{Args, World3d, WorldGone};
use bevy::audio::AddAudioSource;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use crate::options::Options;
use hardline_sim::proto::Command;
use hardline_sim::tech::{Round, UnitDef};
use hardline_sim::units::Kind;
use hardline_sim::view::{Notice, Outcome};
use rand::random_range;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};

/// What has a volume of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Group {
    /// All that happens on the map.
    #[default]
    Effects,
    /// Weather, water and the night.
    Surroundings,
    /// Buttons, orders and messages.
    Interface,
    /// What units and the announcer say.
    Voices,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Effects, Group::Surroundings, Group::Interface, Group::Voices];

    /// What its volume is saved as.
    fn word(self) -> &'static str {
        match self {
            Group::Effects => "effects",
            Group::Surroundings => "surroundings",
            Group::Interface => "interface",
            Group::Voices => "voices",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Group::Effects => text("options.effects"),
            Group::Surroundings => text("options.surroundings"),
            Group::Interface => text("options.interface"),
            Group::Voices => text("options.voices"),
        }
    }

    fn setting(self) -> String {
        format!("volume-{}", self.word())
    }
}

/// How loud each of these is, in percent.
#[derive(Resource, Clone, Copy, PartialEq, Debug)]
pub struct Volumes(pub [u8; 4]);

impl Volumes {
    fn saved() -> Self {
        Volumes(Group::ALL.map(|g| settings::get(&g.setting()).and_then(|v| v.parse().ok()).filter(|v| *v <= 100).unwrap_or(80)))
    }

    /// Ten percent more, or less.
    pub fn turn(&mut self, group: Group, up: bool, save: bool) {
        let v = &mut self.0[group as usize];
        *v = if up { (*v + 10).min(100) } else { v.saturating_sub(10) };
        if save {
            settings::set(&group.setting(), &v.to_string());
        }
    }

    /// To the ear, half of the way is a good deal less than half as loud.
    fn of(&self, group: Group) -> f32 {
        (self.0[group as usize] as f32 / 100.0).powf(1.6)
    }
}

/// A line of `sounds.ron`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Def {
    loud: f32,
    /// How far it is heard, in metres; a tile is about 1.7 across.
    #[serde(default = "reach")]
    reach: f32,
    /// How many of them at the same time.
    #[serde(default = "most")]
    most: usize,
    /// Seconds from one to the next, at least.
    #[serde(default = "gap")]
    gap: f32,
    /// How much higher or lower each may be than the last.
    #[serde(default = "pitch")]
    pitch: f32,
    #[serde(default)]
    group: Group,
}

fn reach() -> f32 {
    34.0
}
fn most() -> usize {
    4
}
fn gap() -> f32 {
    0.05
}
fn pitch() -> f32 {
    0.05
}

struct Sound {
    def: Def,
    clips: Vec<Clip>,
    /// Until when each is heard that was played.
    ends: Vec<f32>,
    last: f32,
    which: usize,
}

#[derive(Resource)]
pub struct Bank {
    desk: Desk,
    sounds: BTreeMap<String, Sound>,
    coming: Mutex<Receiver<(String, Clip)>>,
    /// The loops that are on now.
    on: Vec<usize>,
    now: f32,
    /// Everything that was played, for playtests.
    pub played: BTreeMap<String, usize>,
    tape: Option<Tape>,
    /// How loud the rest is while somebody speaks.
    behind: f32,
    /// Every line, for playtests.
    spoken: Vec<String>,
}

fn read() -> BTreeMap<String, Def> {
    let path = assets_dir().join("data/sounds.ron");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The files of a sound: `name-1.ogg` and so on.
fn files(name: &str) -> Vec<PathBuf> {
    let dir = assets_dir().join("sounds");
    (1..).map(|i| dir.join(format!("{name}-{i}.ogg"))).take_while(|p| p.exists()).collect()
}

impl Bank {
    /// The files are read while everything else loads.
    fn open(tape: Option<Tape>) -> Self {
        let defs = read();
        let (tx, rx) = channel();
        let work: Vec<(String, PathBuf)> = defs.keys().flat_map(|n| files(n).into_iter().map(|f| (n.clone(), f))).collect();
        let work = Arc::new(Mutex::new(work.into_iter()));
        for _ in 0..3 {
            let (work, tx) = (work.clone(), tx.clone());
            std::thread::spawn(move || {
                loop {
                    let Some((name, file)) = work.lock().unwrap().next() else { return };
                    match std::fs::read(&file).map_err(|e| e.to_string()).and_then(|b| decode(&b)) {
                        Ok(clip) => drop(tx.send((name, clip))),
                        Err(e) => warn!("{}: {e}", file.display()),
                    }
                }
            });
        }
        let sounds = defs.into_iter().map(|(n, def)| (n, Sound { def, clips: vec![], ends: vec![], last: -9.0, which: 0 })).collect();
        Bank { desk: Desk::default(), sounds, coming: Mutex::new(rx), on: vec![], now: 0.0, played: default(), tape, behind: 1.0, spoken: vec![] }
    }
}

/// Where the ears are.
pub struct Ears {
    at: Vec2,
    right: Vec2,
    zoom: f32,
}

impl Ears {
    pub fn new(rig: &CameraRig) -> Self {
        let right = Quat::from_rotation_y(rig.yaw) * Vec3::X;
        Ears { at: rig.focus.xz(), right: right.xz(), zoom: rig.distance }
    }

    /// How much of something is heard here, how far to the right (-1..1), and how
    /// muffled it is.
    pub fn hear(&self, at: Vec3, reach: f32) -> (f32, f32, f32) {
        let away = at.xz() - self.at;
        let far = (away.length_squared() + (self.zoom * 0.22).powi(2)).sqrt();
        let x = (far / reach).min(1.0);
        let loud = (1.0 - x * x).powi(2);
        let side = (away.dot(self.right) / (self.zoom * 0.8 + 3.0)).clamp(-1.0, 1.0);
        (loud, side * 0.8, 15_000.0 * (1.0 - x).powf(1.5) + 900.0)
    }
}

/// How loud on the left and on the right, with the same power wherever it is.
fn sides(loud: f32, side: f32) -> (f32, f32) {
    let a = (side + 1.0) * std::f32::consts::FRAC_PI_4;
    (loud * a.cos(), loud * a.sin())
}

pub fn plugin(app: &mut App) {
    let args = app.world().resource::<Args>();
    let tape = args.playtest.as_ref().or(args.film.as_ref()).map(|dir| Tape::new(Path::new(dir)));
    let film = args.film.is_some();
    voices::plugin(app);
    app.add_audio_source::<Desk>()
        .insert_resource(Roll(!film))
        .insert_resource(Bank::open(tape))
        .insert_resource(Volumes::saved())
        .add_systems(Startup, |mut commands: Commands, bank: Res<Bank>, mut desks: ResMut<Assets<Desk>>| {
            commands.spawn((AudioPlayer(desks.add(bank.desk.clone())), PlaybackSettings::ONCE));
        })
        .add_systems(
            Update,
            (
                (around_units, around_buildings, around_here).run_if(resource_exists::<Game>.and_then(|w: Res<World3d>| *w == World3d::There)),
                answer_player,
                voices::follow,
                play,
            )
                .chain()
                .after(crate::Pages)
                .after(crate::fx::draw),
        );
}

/// What a gun sounds like.
pub fn report(who: Option<&str>, round: Round, faction: Faction) -> Option<&'static str> {
    Some(match round {
        Round::Bullet => match who.unwrap_or_default() {
            "gatling" | "cyborg" | "hornet" | "helix" | "gatling_drone" | "gatling_tank" => "gatling",
            "commando" | "seal" => "smg",
            "commissar" => "pistol",
            _ if faction == Faction::NeoAlliance => "carbine",
            _ => "rifle",
        },
        Round::Autocannon => "autocannon",
        Round::Slug => "sniper",
        Round::Shell => "cannon",
        Round::Howitzer | Round::Uranium => "howitzer",
        Round::Mortar => "mortar",
        Round::Grenade if who == Some("buggy") => "mortar",
        Round::Grenade => "grenade",
        Round::Rocket => "rocket",
        Round::Cruise | Round::Warhead => "cruise",
        Round::Flak => "flak",
        Round::Plasma => "plasma",
        Round::Torpedo => "torpedo",
        Round::Bomb | Round::Napalm => "bomb_fall",
        // Animals have voices of their own, see `Beast::voice`.
        Round::Bite | Round::Crush => return None,
        // Flames go on and on, and the rest is heard where it goes off.
        Round::Flame | Round::Charge | Round::Drone | Round::Orbital | Round::Nuclear | Round::Radiation | Round::Emp => return None,
    })
}

/// A step on this ground.
pub fn step(map: &GameMap, at: Vec2) -> &'static str {
    let h = Hex::from_plane(at);
    if map.height_at(at) < WATER_Y - 0.02 {
        "swim"
    } else if map.has_road(h) || map.get(h).is_some_and(|t| matches!(t.terrain, Terrain::House | Terrain::Ruin | Terrain::Hills | Terrain::Mountain)) {
        "step_hard"
    } else if map.biome == Biome::Tundra {
        "step_snow"
    } else {
        "step_soft"
    }
}

/// The loops of a unit: which, how loud and how fast.
fn engines(def: &UnitDef, faction: Faction, speed: f32) -> Vec<(&'static str, f32, f32)> {
    let steam = faction == Faction::StarFederation;
    let model = def.model.as_str();
    let k = (speed / 2.2).min(1.3);
    // Standing still they only tick over.
    let runs = if speed > 0.12 { 0.55 + 0.45 * k } else { 0.16 };
    let fast = 0.82 + 0.3 * k;
    match def.kind {
        Kind::Vehicle => {
            let light = matches!(model, "biker" | "buggy" | "atv" | "flak_truck" | "supply_drone" | "mine_drone" | "scrapper");
            let mut all = vec![(if light { "engine_light" } else { "engine_heavy" }, runs, fast)];
            if steam && !matches!(model, "biker" | "buggy") {
                all.push(("engine_steam", runs * 0.8, fast));
            }
            if !light && speed > 0.12 {
                all.push(("tracks", k, 0.75 + 0.35 * k));
            }
            all
        }
        Kind::Flying => match model {
            "bomber" => vec![("jet", 0.7 + 0.4 * k, 0.9 + 0.2 * k)],
            "jet" => vec![("jet", 0.45, 1.25)],
            "zeppelin" => vec![("rotor_slow", 1.0, 0.85)],
            "helix" | "chinnuk" | "gatling_drone" => vec![("rotor_big", if model == "chinnuk" { 1.0 } else { 0.7 }, if model == "chinnuk" { 0.9 } else { 1.1 })],
            _ => vec![("rotor_small", 0.5 + 0.3 * k, 0.9 + 0.25 * k)],
        },
        Kind::Boat | Kind::Submarine if speed > 0.08 => vec![("engine_ship", 0.4 + 0.6 * k, 0.9 + 0.15 * k)],
        _ => vec![],
    }
}

fn around_units(game: Res<Game>, mut fx: ResMut<Fx>, units: Query<(&Unit, &Track, &Transform, Option<&Man>)>) {
    let side = |who: u8| game.view.players.get(who as usize).map_or(Faction::NeoAlliance, |p| p.faction);
    for (u, track, tf, man) in &units {
        let Some(def) = game.tech.unit(&u.v.def) else { continue };
        let at = tf.translation;
        if (man.is_none() || u.v.kind == Kind::Flying) && !def.beast {
            let quiet = if u.v.under { 0.25 } else { 1.0 };
            for (name, loud, speed) in engines(def, side(u.v.owner), track.velocity.length()) {
                fx.hum(name, at, loud * quiet, speed);
            }
        }
        if let Some(to) = u.v.mending {
            let to = Vec2::from(to).extend(at.y).xzy();
            let heals = def.mends.as_ref().is_some_and(|m| m.steel == 0.0);
            fx.hum(if heals { "heal" } else if def.model == "scrapper" { "cutter" } else { "weld" }, to, 1.0, 1.0);
        }
        if def.suppresses > 0 && u.v.aim.is_some() {
            fx.hum("sonic", at, 1.0, 1.0);
        }
        if def.jams > 0 {
            fx.hum("tesla", at, 0.5, 1.5);
        }
    }
}

fn around_buildings(game: Res<Game>, clock: Res<Clock>, mut fx: ResMut<Fx>, buildings: Query<&Building>) {
    for b in &buildings {
        let Some(def) = game.tech.building(&b.v.def).filter(|_| b.v.seen) else { continue };
        let at = b.middle(0.5);
        let steam = game.view.players.get(b.v.owner as usize).is_some_and(|p| p.faction == Faction::StarFederation);
        if let Some(site) = b.v.site {
            if site.builders > 0 {
                fx.hum(if steam { "hammering" } else { "scanner" }, at, 0.8 + 0.2 * site.builders as f32, 1.0);
            }
            continue;
        }
        if b.v.health < def.health * 0.33 {
            fx.hum("fire", at, 0.8, 1.0);
        }
        if b.v.off || !b.v.online {
            continue;
        }
        match b.v.def.as_str() {
            "windmill" => fx.hum("windmill", at, 0.7 + 0.8 * clock.clouds, 0.85 + 0.6 * clock.clouds),
            "tesla" => fx.hum("tesla", at, 0.6 + 0.8 * clock.clouds, 1.0),
            "pump" => fx.hum("pump", at, 1.0, 1.0),
            "mine" => fx.hum("mine", at, 1.0, 1.0),
            "steelworks" => fx.hum("steelworks", at, 1.0, 1.0),
            "uplink" | "silo" => {
                let k = def.strike.map_or(0.0, |s| (b.v.charge.unwrap_or(0.0) / s.charge).clamp(0.0, 1.0));
                fx.hum("charging", at, 0.5 + 0.6 * k, 0.8 + 0.4 * k);
            }
            _ if def.suppresses > 0 && b.v.aim.is_some() => fx.hum("sonic", at, 1.0, 0.9),
            _ if b.v.work.is_some() => fx.hum("factory", at, 1.0, 1.0),
            _ if def.wall || def.defence || def.id == "relay" => {}
            _ => fx.hum(if steam { "hum_steam" } else { "hum_cold" }, at, 0.8, 1.0),
        }
    }
}

/// Fires, radiation, the weather, the sea and the night.
fn around_here(game: Res<Game>, clock: Res<Clock>, rig: Res<CameraRig>, mut fx: ResMut<Fx>, mut wet: Local<(Vec2, f32)>) {
    let fires: Vec<(Vec3, f32)> = fx.fires().collect();
    for (at, size) in fires {
        fx.hum("fire", at, size, 1.0);
    }
    for f in &game.view.fallout {
        fx.hum("geiger", Vec2::from(f.at).extend(0.0).xzy(), (f.wide / 2.0).min(1.0) * (f.left / f.seconds).clamp(0.0, 1.0).sqrt(), 1.0);
    }
    // How much of what is around is water?
    let here = rig.focus.xz();
    if wet.0.distance(here) > 1.0 {
        const N: usize = 40;
        let spots = (0..N).map(|i| here + Vec2::from_angle(i as f32 * 2.4) * (i as f32 / N as f32).sqrt() * 13.0);
        let water = spots.filter(|p| p.cmpgt(Vec2::ZERO).all() && p.cmplt(game.map.world_size()).all() && game.map.height_at(*p) < WATER_Y).count();
        *wet = (here, (water as f32 / N as f32 * 1.6).min(1.0));
    }
    let near = (1.25 - rig.distance / 80.0).clamp(0.3, 1.0);
    let height = (clock.day * std::f32::consts::TAU).sin();
    let clouds = clock.clouds;
    let biome = game.map.biome;
    let wind = match biome {
        Biome::Alpine => 0.32,
        Biome::Desert => 0.45,
        Biome::Tundra => 0.6,
        Biome::Moon => 0.5,
        Biome::City => 0.42,
    };
    fx.hum_all("wind", (wind + 0.7 * clouds) * near, 0.9 + 0.25 * clouds);
    if matches!(biome, Biome::Alpine | Biome::Desert | Biome::City) {
        fx.hum_all("rain", ((clouds - 0.45) * 2.0).clamp(0.0, 1.0), 1.0);
    }
    fx.hum_all("sea", wet.1 * near, 1.0);
    if biome == Biome::Alpine {
        fx.hum_all("night", (-height * 1.6).clamp(0.0, 1.0) * (1.0 - clouds) * (1.0 - wet.1) * near, 1.0);
    }
}

/// What somebody gives off who dies like this.
pub fn cry(fate: Fate) -> Option<&'static str> {
    Some(match fate {
        Fate::Shot | Fate::Seared => "death",
        Fate::Burnt => "death_burning",
        Fate::Thrown => match random_range(0..12) {
            0 => "death_flying",
            1..9 => "death",
            _ => return None,
        },
        // That was a machine, more or less.
        Fate::Wrecked => return None,
    })
}

pub fn notice(kind: Notice, text: &str) -> Option<&'static str> {
    Some(match kind {
        Notice::Ready if says(text, "news.charged_ready_fire") || says(text, "news.stealth_bomber_ready_choose") => "weapon_ready",
        Notice::Captured => "captured",
        Notice::Info | Notice::Stuck => "message",
        Notice::Built => "built",
        Notice::Ready => "ready",
        Notice::Research => "research",
        Notice::Promoted => "promoted",
        Notice::Attack => "alert",
        Notice::Lost => "lost",
        Notice::Spotted => "spotted",
        Notice::Refused => "refuse",
        // Those are heard anyway.
        Notice::Kill | Notice::Match => return None,
    })
}

/// Orders are confirmed, what can't be is not; the match begins and ends.
fn answer_player(
    mut game: Option<ResMut<Game>>,
    mut toast: ResMut<Toast>,
    mut fx: ResMut<Fx>,
    mut speech: ResMut<Speech>,
    world: Res<World3d>,
    picked: Query<(Option<&Unit>, Option<&Building>), Added<Selected>>,
    mut over: Local<Option<bool>>,
) {
    if std::mem::take(&mut toast.bypass_change_detection().refused) {
        fx.ui("refuse");
        speech.refused = true;
    }
    let Some(game) = game.as_mut().filter(|g| !g.is_show()) else { return *over = None };
    let there = *world == World3d::There && game.lobby.is_none();
    if there && over.is_none() {
        fx.ui("start");
    }
    if there && game.view.outcome.is_some() && *over == Some(false) {
        fx.ui(if game.view.outcome == Some(Outcome::Lost) { "defeat" } else { "victory" });
    }
    *over = there.then(|| game.view.outcome.is_some());
    if !there {
        return;
    }
    if !picked.is_empty() {
        fx.ui("select");
    }
    let order = game.bypass_change_detection().asked();
    match order {
        Some(Command::Move { .. } | Command::Rally { .. } | Command::Board { .. } | Command::Unload { .. } | Command::Salvage { .. } | Command::Fly { .. } | Command::Stop { .. } | Command::Stance { .. } | Command::Deploy { .. }) => fx.ui("order_move"),
        Some(Command::Attack { .. } | Command::Strike { .. } | Command::Lay { .. }) => fx.ui("order_attack"),
        Some(Command::Build { .. }) => fx.ui("place"),
        _ => {}
    }
    speech.order = order;
}

/// Whether what is heard is being written down.
#[derive(Resource)]
pub struct Roll(pub bool);

/// A battle is many sounds at once, and there should be room for the large ones.
const ALL: f32 = 0.6;
/// Behind the menu the war is far away.
const FAR_WAR: f32 = 0.4;
/// While somebody speaks, the rest is turned down to this.
const BEHIND: f32 = 0.55;
/// A voice has to be heard above a battle.
const VOICE: f32 = 2.6;

fn play(
    real: Res<Time<Real>>,
    time: Res<Time<Virtual>>,
    rig: Res<CameraRig>,
    game: Option<Res<Game>>,
    (volumes, roll, args, options): (Res<Volumes>, Res<Roll>, Res<Args>, Res<Options>),
    window: Query<&Window, With<PrimaryWindow>>,
    (mut fx, mut speech): (ResMut<Fx>, ResMut<Speech>),
    mut bank: ResMut<Bank>,
    mut gone: MessageReader<WorldGone>,
) {
    let dt = real.delta_secs();
    let bank = &mut *bank;
    bank.now += dt;
    let now = bank.now;
    bank.desk.level(options.loud(window.single().is_ok_and(|w| w.focused)));
    for (name, clip) in bank.coming.lock().unwrap().try_iter() {
        if let Some(s) = bank.sounds.get_mut(&name) {
            s.clips.push(clip);
        }
    }
    let ears = Ears::new(&rig);
    let world = if args.film.is_none() && game.is_some_and(|g| g.is_show()) { FAR_WAR } else { 1.0 };
    let pace = time.relative_speed();
    let quiet = if speech.anybody() && volumes.0[Group::Voices as usize] > 0 { BEHIND } else { 1.0 };
    bank.behind += (quiet - bank.behind) * (dt * 7.0).min(1.0);
    let behind = bank.behind;
    let scale = |g: Group| ALL * volumes.of(g) * if g == Group::Interface { 1.0 } else { world * behind };
    let mut said = vec![];
    if gone.read().count() > 0 {
        said.push(Say::Hush);
        bank.on.clear();
    }

    for l in speech.lines() {
        let (heard, side, treble) = l.at.map_or((1.0, 0.0, 16_000.0), |at| ears.hear(at, voices::REACH));
        // They all have a radio, so nobody is ever quite lost.
        let loud = (0.35 + 0.65 * heard) * VOICE * ALL * volumes.of(Group::Voices);
        let (left, right) = sides(loud, side * 0.6);
        said.push(Say::Line(l.slot as usize, l.clip, Tone { left, right, speed: 1.0, treble: treble.max(5000.0) }));
        *bank.played.entry(if l.slot == Slot::Units { "(units speak)" } else { "(announcer speaks)" }.into()).or_default() += 1;
        bank.spoken.push(format!("{now:7.1} {}\n", l.name));
    }

    let (noises, hums) = fx.listen(if pace > 0.0 { dt * pace } else { 0.0 });
    for Noise { name, at, wait, loud, speed } in noises {
        let Some(s) = bank.sounds.get_mut(name) else {
            error_once!("there is no sound called {name}");
            continue;
        };
        let (heard, side, treble) = at.map_or((1.0, 0.0, 16_000.0), |at| ears.hear(at, s.def.reach));
        let loud = loud * heard * s.def.loud * scale(s.def.group);
        let begins = now + wait / pace.max(0.1);
        s.ends.retain(|e| *e > now);
        if loud < 0.004 || s.clips.is_empty() || (begins - s.last).abs() < s.def.gap || s.ends.len() >= s.def.most {
            continue;
        }
        // Not the same one twice.
        s.which = (s.which + if s.clips.len() > 2 { random_range(1..s.clips.len()) } else { 1 }) % s.clips.len();
        let clip = s.clips[s.which].clone();
        let speed = speed * (1.0 + random_range(-1.0..=1.0) * s.def.pitch);
        s.last = begins;
        s.ends.push(begins + clip.len() as f32 / RATE as f32 / speed);
        *bank.played.entry(name.into()).or_default() += 1;
        let (left, right) = sides(loud, side);
        said.push(Say::Once(clip, Tone { left, right, speed, treble }, begins - now));
    }

    // All that hum alike are one voice, from where most of it is.
    #[derive(Default)]
    struct Sum {
        power: f32,
        side: f32,
        speed: f32,
        treble: f32,
    }
    let mut sums: HashMap<&'static str, Sum> = HashMap::new();
    for Hum { name, at, loud, speed } in hums.into_iter().filter(|_| pace > 0.0) {
        let Some(s) = bank.sounds.get(name) else {
            error_once!("there is no sound called {name}");
            continue;
        };
        let (heard, side, treble) = at.map_or((1.0, 0.0, 16_000.0), |at| ears.hear(at, s.def.reach));
        let p = (heard * loud).powi(2);
        let sum = sums.entry(name).or_default();
        sum.power += p;
        sum.side += side * p;
        sum.speed += speed * p;
        sum.treble += treble * p;
    }
    let mut on = vec![];
    for (i, (name, s)) in bank.sounds.iter().enumerate() {
        let Some(clip) = s.clips.first() else { continue };
        let sum = sums.get(name.as_str()).filter(|s| s.power > 1e-5);
        if let Some(Sum { power, side, speed, treble }) = sum {
            // A crowd is louder than one, but not without end.
            let loud = power.sqrt();
            let loud = if loud > 1.0 { 1.0 + 0.25 * loud.ln() } else { loud };
            let (left, right) = sides(loud * s.def.loud * scale(s.def.group), side / power);
            if left + right > 0.001 {
                said.push(Say::Steady(i, clip.clone(), Tone { left, right, speed: speed / power, treble: treble / power }));
                on.push(i);
                *bank.played.entry(name.clone()).or_default() += 1;
                continue;
            }
        }
        if bank.on.contains(&i) {
            said.push(Say::Steady(i, clip.clone(), Tone { speed: 1.0, treble: 8000.0, ..default() }));
        }
    }
    bank.on = on;
    if let Some(tape) = &mut bank.tape {
        tape.desk.say(said.iter().cloned());
        if roll.0 {
            tape.roll(dt);
        }
        if (now - dt) as u32 != now as u32 {
            let text: String = bank.played.iter().map(|(name, n)| format!("{n:6} {name}\n")).collect();
            let _ = std::fs::write(tape.dir.join("sounds.txt"), text);
            let _ = std::fs::write(tape.dir.join("voices.txt"), bank.spoken.concat());
        }
    }
    bank.desk.say(said);
}

/// Writes down what would be heard, for playtests: `sound.wav` beside the pictures.
struct Tape {
    dir: PathBuf,
    desk: Desk,
    mixer: Mixer,
    file: std::io::BufWriter<std::fs::File>,
    owed: f32,
    frames: u32,
}

impl Tape {
    fn new(dir: &Path) -> Self {
        std::fs::create_dir_all(dir).expect("create playtest directory");
        let desk = Desk::default();
        let file = std::fs::File::create(dir.join("sound.wav")).expect("create sound.wav");
        let mut tape = Tape { dir: dir.into(), mixer: Mixer::new(&desk), desk, file: std::io::BufWriter::new(file), owed: 0.0, frames: 0 };
        tape.header();
        tape
    }

    fn header(&mut self) {
        use std::io::{Seek, SeekFrom, Write};
        let bytes = self.frames * 4;
        let mut h = Vec::with_capacity(44);
        h.extend(b"RIFF");
        h.extend((36 + bytes).to_le_bytes());
        h.extend(b"WAVEfmt ");
        h.extend(16u32.to_le_bytes());
        h.extend([1u16, 2].map(u16::to_le_bytes).concat());
        h.extend([RATE, RATE * 4].map(u32::to_le_bytes).concat());
        h.extend([4u16, 16].map(u16::to_le_bytes).concat());
        h.extend(b"data");
        h.extend(bytes.to_le_bytes());
        let done = self.file.seek(SeekFrom::Start(0)).and_then(|_| self.file.write_all(&h)).and_then(|_| self.file.seek(SeekFrom::End(0)));
        if let Err(e) = done {
            warn!("sound.wav: {e}");
        }
    }

    fn roll(&mut self, dt: f32) {
        use std::io::Write;
        // Whatever takes long is loading, and nothing to listen to.
        self.owed += dt.min(0.25) * RATE as f32;
        let n = self.owed as u32;
        self.owed -= n as f32;
        for x in self.mixer.by_ref().take(n as usize * 2) {
            let _ = self.file.write_all(&((x * 32_000.0) as i16).to_le_bytes());
        }
        // Now and then, as nobody says when it ends.
        if (self.frames + n) / RATE != self.frames / RATE {
            self.frames += n;
            self.header();
        } else {
            self.frames += n;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sounds that are asked for anywhere in the program.
    fn wanted() -> Vec<String> {
        let mut all = vec![];
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap() {
            let text = std::fs::read_to_string(f.unwrap().path()).unwrap();
            let text = text.split("#[cfg(test)]\nmod tests").next().unwrap();
            for call in [".noise(", ".noise_like(", ".ui(", ".hum(", ".hum_all(", ".hum_for("] {
                for (i, _) in text.match_indices(call) {
                    // All that is in its brackets, but what a name is compared with.
                    let mut open = 0;
                    let args = text[i..].split_inclusive(|c| {
                        open += (c == '(') as i32 - (c == ')') as i32;
                        c == ')' && open == 0
                    });
                    let args: Vec<&str> = args.take(1).flat_map(|a| a.split('"')).collect();
                    all.extend(args.chunks(2).filter(|p| p.len() == 2 && !p[0].ends_with("== ")).map(|p| p[1].to_owned()));
                }
            }
        }
        assert!(all.len() > 50, "found only {all:?}");
        all
    }

    #[test]
    fn every_sound_is_there_and_wanted() {
        let defs = read();
        for (name, def) in &defs {
            assert!(!files(name).is_empty(), "{name} has no files");
            assert!(def.loud > 0.0 && def.most > 0 && def.reach > 1.0, "{name}: {def:?}");
        }
        for name in wanted() {
            assert!(defs.contains_key(&name), "{name} is not in sounds.ron");
        }
        for f in std::fs::read_dir(assets_dir().join("sounds")).unwrap() {
            let f = f.unwrap().file_name().into_string().unwrap();
            if let Some((name, _)) = f.rsplit_once('-') {
                assert!(defs.contains_key(name), "nobody plays {f}");
            }
        }
        // By code that only has them as a value.
        let text = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().map(|f| std::fs::read_to_string(f.unwrap().path()).unwrap()).collect::<String>();
        for name in defs.keys() {
            assert!(text.contains(&format!("\"{name}\"")), "nobody asks for {name}");
        }
    }

    #[test]
    fn every_file_can_be_read() {
        for name in read().keys() {
            for f in files(name) {
                let clip = decode(&std::fs::read(&f).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
                let peak = clip.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0);
                assert!(clip.len() > 400 && peak > 1500, "{}: {} samples up to {peak}", f.display(), clip.len());
            }
        }
    }

    #[test]
    fn every_round_has_a_report() {
        let defs = read();
        for round in [Round::Bullet, Round::Autocannon, Round::Slug, Round::Shell, Round::Howitzer, Round::Mortar, Round::Grenade, Round::Rocket, Round::Cruise, Round::Warhead, Round::Uranium, Round::Flak, Round::Plasma, Round::Torpedo, Round::Bomb, Round::Napalm] {
            for who in ["gatling", "commando", "commissar", "marine"] {
                for side in Faction::ALL {
                    assert!(defs.contains_key(report(Some(who), round, side).unwrap()));
                }
            }
        }
    }

    #[test]
    fn nearer_is_louder_and_the_right_is_on_the_right() {
        let rig = CameraRig::default();
        let ears = Ears::new(&rig);
        let at = |x: f32| ears.hear(Vec3::new(x, 0.0, 0.0), 40.0);
        assert!(at(1.0).0 > at(12.0).0 && at(12.0).0 > at(30.0).0);
        assert_eq!(at(60.0).0, 0.0);
        assert!(at(12.0).1 > 0.4 && at(-12.0).1 < -0.4);
        let (left, right) = sides(1.0, at(12.0).1);
        assert!(right > left && (left * left + right * right - 1.0).abs() < 1e-3);
        // From high up the whole field is farther away.
        let high = Ears::new(&CameraRig { distance: 60.0, ..default() });
        assert!(high.hear(Vec3::X, 40.0).0 < at(1.0).0);
    }

    #[test]
    fn volumes_end_at_nothing_and_at_all() {
        let mut v = Volumes([10, 95, 50, 80]);
        for _ in 0..3 {
            v.turn(Group::Effects, false, false);
            v.turn(Group::Surroundings, true, false);
        }
        assert_eq!(v.0, [0, 100, 50, 80]);
        assert_eq!(v.of(Group::Effects), 0.0);
        assert_eq!(v.of(Group::Surroundings), 1.0);
    }
}
