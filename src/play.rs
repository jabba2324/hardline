//! Keeps the shared session going and the world on screen in step with it. The
//! session knows the rules, the state of the match and how to talk to a server;
//! here its latest view becomes entities. Nothing in this program changes the
//! match but `Action`s given to the session.

use crate::World3d;
use crate::MapEntity;
use crate::assets::Models;
use crate::camera::CameraRig;
use crate::combat::{self, Fired, Hue, Weapon};
use crate::doom::{self, Lid, Warhead};
use crate::fx::Fx;
use crate::faction::{Faction, PLAYERS};
use crate::construct::{Opened, Site};
use crate::game::{Building, Hologram, Part, Selected, SelectionRing, Toast, Track, Unit};
use crate::voices::Speech;
use crate::hex::Hex;
use crate::lighting::Clock;
use crate::map::WATER_Y;
use crate::tech::Footprint;
use crate::terrain::{Props, clear_props};
use crate::towns;
use crate::beasts::{self, Beast};
use crate::men::{self, Badge, Fate, Man, Moves};
use crate::weather::Sail;
use crate::units::{bulk, Gunner, Motion, Rotor, Turret, WallArm, Wheel, arm_turn, attachments, with_attachments};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use hardline_client::Session;
use hardline_sim::Id;
use hardline_sim::proto::Command;
use hardline_sim::tech::{Round, StrikeDef};
use hardline_sim::units::Kind;
use hardline_sim::view::{BuildingView, Event, Notice, Target, UnitView, WreckView};
use std::collections::{HashMap, HashSet};

/// How often a server sends us its state.
pub const HZ: f32 = 20.0;

/// The match being played, or its lobby. Not there while in the menu.
#[derive(Resource, Deref, DerefMut)]
pub struct Game(pub Session);

impl Game {
    /// The number of the colour a player has chosen.
    pub fn colour(&self, who: u8) -> usize {
        let chosen = match &self.lobby {
            Some(l) => l.players.get(who as usize).map(|p| p.colour),
            None => self.view.players.get(who as usize).map(|p| p.colour),
        };
        chosen.unwrap_or(who) as usize % PLAYERS.len()
    }

    pub fn color(&self, who: u8) -> Color {
        PLAYERS[self.colour(who)]
    }

    /// What this building does, if it is a super weapon.
    pub fn tech_strike(&self, def: &str) -> Option<StrikeDef> {
        self.tech.building(def)?.strike
    }

    /// The wreck that lies there.
    pub fn wreck_at(&self, h: Hex) -> Option<&WreckView> {
        let wide = |w: &WreckView| if w.building { self.tech.building(&w.def).map_or(0, |d| d.footprint.radius()) } else { 0 };
        self.view.wrecks.iter().filter(|w| w.hex.distance(h) <= wide(w)).min_by_key(|w| w.hex.distance(h))
    }
}

pub fn playing(game: Option<Res<Game>>) -> bool {
    game.is_some_and(|g| g.lobby.is_none() && !g.is_show())
}

/// The war behind the start screen is on.
pub fn showing(game: Option<Res<Game>>) -> bool {
    game.is_some_and(|g| g.is_show())
}

/// The entity for each unit and building.
#[derive(Resource, Default)]
pub struct Entities(pub HashMap<Id, Entity>);

/// Scripted runs play faster than any player could.
#[derive(Resource)]
pub struct Pace(pub f32);

/// When the last view came and how long they are apart, to glide from one to
/// the next.
#[derive(Resource, Default)]
pub struct Beat {
    update: u64,
    since: f32,
    span: f32,
}

impl Beat {
    /// How far between the last two views it is now, 0..1.
    pub fn part(&self) -> f32 {
        if self.span > 0.0 { (self.since / self.span).min(1.0) } else { 1.0 }
    }
}

/// Orders whose result matters here: what a deploying MCV turns into gets
/// selected.
#[derive(Resource, Default)]
pub struct Pending {
    deploys: HashSet<u32>,
    select: Option<Id>,
}

impl Pending {
    pub fn deploy(&mut self, game: &mut Game, unit: Id) {
        self.deploys.insert(game.order(Command::Deploy { unit }));
    }
}

pub fn run_session(
    real: Res<Time<Real>>,
    pace: Res<Pace>,
    mut time: ResMut<Time<Virtual>>,
    mut game: ResMut<Game>,
    mut clock: ResMut<Clock>,
    mut toast: ResMut<Toast>,
    mut pending: ResMut<Pending>,
    world: Res<World3d>,
) {
    // Practice waits until there is something to see. A server doesn't.
    if game.online() || game.lobby.is_some() || *world == World3d::There {
        game.update(real.delta_secs().min(0.25) * pace.0);
    }
    let speed = if game.lobby.is_some() { 0.0 } else { game.view.speed };
    if time.relative_speed() != speed * pace.0 {
        time.set_relative_speed(speed * pace.0);
    }
    for a in game.answers() {
        if pending.deploys.remove(&a.seq) {
            pending.select = a.id;
        }
        if !a.ok {
            toast.refuse(a.text);
        } else if !a.text.is_empty() {
            toast.show(a.text);
        }
    }
    if game.lobby.is_some() {
        return;
    }
    // The sun moves on between updates.
    clock.day += time.delta_secs() / game.tech.day_length;
    let off = game.view.day - clock.day;
    clock.day = if game.online() && off.abs() < 0.004 { clock.day + off * 0.1 } else { game.view.day };
    clock.days = game.view.days;
    clock.clouds = game.view.weather.clouds;
}

/// When there is a new world, look at what the player has there, with the MCV
/// selected.
pub fn look_at_start(
    game: Res<Game>,
    world: Res<World3d>,
    mut rig: ResMut<CameraRig>,
    mut pending: ResMut<Pending>,
    mut look: Local<bool>,
) {
    *look |= world.is_changed();
    if !*look {
        return;
    }
    let who = if game.watching() { 0 } else { game.you };
    let mine = game.view.units.iter().find(|u| u.owner == who);
    let hub = game.view.buildings.iter().find(|b| b.owner == who);
    if let Some(at) = hub.map(|b| b.at).or(mine.map(|u| u.hex)) {
        rig.focus = game.map.on_ground(at);
        pending.select = mine.filter(|_| hub.is_none() && !game.watching()).map(|u| u.id);
        *look = false;
    }
}

/// Shots, explosions and messages. Comes before `mirror`, while whatever was
/// destroyed is still there.
pub fn show_events(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut ids: ResMut<Entities>,
    (models, moves, mut fx, mut speech): (Res<Models>, Res<Moves>, ResMut<Fx>, ResMut<Speech>),
    mut toast: ResMut<Toast>,
    units: Query<(&Unit, &GlobalTransform)>,
    (mut men, mut beasts): (Query<(&mut Man, &GlobalTransform)>, Query<(&mut Beast, &GlobalTransform)>),
    buildings: Query<&Building>,
    guns: Query<&GlobalTransform, With<Building>>,
    turrets: Query<(&ChildOf, &GlobalTransform, Has<Gunner>), Or<(With<Turret>, With<Gunner>)>>,
    (tracks, badges): (Query<&Track>, Query<(Entity, &ChildOf), With<Badge>>),
    (mut volley, mut ruins): (Local<u32>, ResMut<towns::Ruins>),
) {
    let events = game.events();
    let on_map = |p: [f32; 2], above: f32| {
        let p = Vec2::from(p);
        p.extend(game.map.height_at(p).max(WATER_Y) + above).xzy()
    };
    let unit = |id: &Id| units.get(*ids.0.get(id)?).ok();
    // Who has died, and how long the shot takes to get there.
    let (mut dead, mut down, mut flight) = (vec![], vec![], HashMap::new());
    if !game.is_show() {
        speech.heard.extend(events.iter().cloned());
    }
    for e in events {
        match e {
            Event::Notice { kind, text } => {
                // Behind the menu nobody is told anything.
                if let Some(noise) = crate::sound::notice(kind, &text).filter(|_| !game.is_show()) {
                    fx.ui(noise);
                }
                let bad = matches!(kind, Notice::Attack | Notice::Lost | Notice::Spotted | Notice::Stuck | Notice::Refused);
                // Whatever is said next must not hide an alarm at once.
                if bad || !toast.urgent || toast.timer < 2.5 {
                    toast.show(text);
                    toast.urgent = bad;
                }
            }
            Event::Shot { by, from, to, target, damage, round, flight: time } => {
                let gun = by.and_then(|id| {
                    let e = *ids.0.get(&id)?;
                    let (tf, arms, main) = match unit(&id) {
                        Some((u, tf)) => {
                            let def = game.tech.unit(&u.v.def)?;
                            // A ship's own shots start from its middle, those of its
                            // passengers from the rails.
                            if def.ports && Vec2::from(from).distance(u.v.at.into()) > 0.17 {
                                let at = on_map(from, 0.42);
                                return Some((if u.kind == Kind::Flying { at.with_y(tf.translation().y) } else { at }, 0.0));
                            }
                            let arms = def.weapons().find(|w| w.round == round).or(def.weapon.as_ref())?;
                            (tf, arms, def.weapon.as_ref().is_some_and(|w| w.round == round))
                        }
                        None => (guns.get(e).ok()?, game.tech.building(&buildings.get(e).ok()?.v.def)?.weapon.as_ref()?, true),
                    };
                    if let Ok((mut man, tf)) = men.get_mut(e) {
                        return Some((man.muzzle(&moves, tf, round), man.fired(round)));
                    }
                    if let Ok((mut beast, tf)) = beasts.get_mut(e) {
                        let (noise, speed) = beast.voice();
                        fx.noise_like(noise, tf.translation(), 0.0, 1.0, speed);
                        let prey = match target {
                            Target::Unit(id) => unit(&id).map(|u| u.1.translation()),
                            _ => None,
                        };
                        return Some((beast.middle(tf), beast.strikes(prey.unwrap_or(on_map(to, 0.0)))));
                    }
                    let mut at = Vec3::from(arms.muzzle);
                    if round == Round::Rocket && unit(&id).is_some_and(|(u, _)| u.kind == Kind::Flying) && rand::random() {
                        // There is a pod under the other wing.
                        at.x = -at.x;
                    }
                    if at.x != 0.0 && unit(&id).is_some_and(|(u, _)| u.kind == Kind::Vehicle) {
                        // One barrel after the other, or one tube.
                        *volley += 1;
                        at.x *= if round == Round::Cruise { (*volley % 3) as f32 - 1.0 } else { (*volley % 2) as f32 * 2.0 - 1.0 };
                    }
                    let turret = turrets.iter().find(|t| main != t.2 && t.0.parent() == e);
                    Some((turret.map_or(tf, |t| t.1).transform_point(at), 0.0))
                });
                let man = |id: &Id| men.get(*ids.0.get(id)?).ok();
                let to = match target {
                    Target::Unit(id) if man(&id).is_some() => man(&id).map(|(m, tf)| m.middle(tf)).unwrap_or_default(),
                    Target::Unit(id) => unit(&id).map_or(on_map(to, 0.25), |(_, tf)| tf.translation() + Vec3::Y * 0.25),
                    Target::Building(id) => {
                        let b = ids.0.get(&id).and_then(|e| buildings.get(*e).ok());
                        on_map(to, b.map_or(0.3, |b| 0.3 * b.height.min(1.5)))
                    }
                    // A house is hit in the wall.
                    Target::Ground(h) if towns::is_house(&game.map, h) => towns::window(&game.map, h.to_plane(), Vec2::from(from), rand::random()),
                    Target::Ground(_) => on_map(to, 0.0),
                };
                let (mut muzzle, wait) = gun.unwrap_or((on_map(from, 0.5), 0.0));
                // Those in a house are behind its windows.
                let mut to = to;
                let on_foot = |id: &Id| unit(id).is_some_and(|(u, _)| u.kind.hides());
                let (inside, hits) = (by.is_some_and(|id| on_foot(&id)), matches!(target, Target::Unit(id) if on_foot(&id)));
                let (start, end) = (muzzle.xz(), to.xz());
                if inside && towns::indoors(&game.map, start) {
                    muzzle = towns::window(&game.map, start, end, rand::random());
                }
                if hits && towns::indoors(&game.map, end) {
                    to = towns::window(&game.map, end, start, rand::random());
                }
                let above = |id: &Id| unit(id).is_some_and(|(u, _)| u.kind == Kind::Flying);
                if round == Round::Charge && by.is_some_and(|id| above(&id)) {
                    // It has flown right into it.
                    muzzle = to;
                } else if round == Round::Charge {
                    // It lies where he stands, beside what it is meant for.
                    let near = by.and_then(|id| unit(&id)).map_or(muzzle, |(_, tf)| tf.translation());
                    let side = near.xz() + (to.xz() - near.xz()).clamp_length_max(0.42);
                    to = on_map(side.into(), if time > 0.0 { 0.0 } else { 0.3 });
                    muzzle = to;
                }
                if let Target::Unit(id) = target
                    && let Some((mut man, _)) = ids.0.get(&id).and_then(|e| men.get_mut(*e).ok())
                {
                    man.hit(to - muzzle, damage, round);
                    flight.insert(id, wait + time);
                }
                if let Target::Unit(id) = target
                    && let Some((mut beast, _)) = ids.0.get(&id).and_then(|e| beasts.get_mut(*e).ok())
                {
                    beast.hit(to - muzzle);
                    flight.insert(id, wait + time);
                }
                // If nobody can tell who fired, it was somebody else.
                let whose = by.and_then(|id| unit(&id).map(|u| u.0.v.owner).or_else(|| Some(buildings.get(*ids.0.get(&id)?).ok()?.v.owner)));
                let player = whose.map(usize::from).or_else(|| (0..game.view.players.len()).find(|p| *p != game.you as usize));
                let hue = Hue::of(player.and_then(|p| game.view.players.get(p)).map_or(game.faction(), |p| p.faction));
                let who = by.and_then(|id| unit(&id).map(|(u, _)| u.v.def.as_str()).or_else(|| Some(buildings.get(*ids.0.get(&id)?).ok()?.v.def.as_str())));
                let side = if hue == Hue::Blue { Faction::NeoAlliance } else { Faction::StarFederation };
                if let Some(noise) = crate::sound::report(who, round, side) {
                    fx.noise(noise, muzzle, wait);
                }
                let soft = |id: &Id| on_foot(id) || unit(id).is_some_and(|(u, _)| game.tech.unit(&u.v.def).is_some_and(|d| d.beast));
                let hard = matches!(target, Target::Unit(id) if !soft(&id));
                let hits = if hard { "hit_metal" } else if matches!(target, Target::Ground(h) if towns::is_house(&game.map, h)) { "hit_stone" } else if matches!(target, Target::Building(_)) { if rand::random() { "hit_metal" } else { "hit_stone" } } else { "hit_dirt" };
                let burns = if round == Round::Napalm { game.tech.units.iter().flat_map(|u| u.weapons()).filter_map(|w| w.burns).map(|b| b.seconds).fold(0.0, f32::max) } else { 0.0 };
                if by.is_some_and(|id| unit(&id).is_some_and(|(u, _)| u.kind == Kind::Mine)) {
                    // Out of the ground.
                    combat::explode(&mut fx, &game.map, muzzle.with_y(muzzle.y + 0.1), 0.9, combat::Boom::Of(hue), 0.0);
                    continue;
                }
                combat::shoot(&mut commands, &models, &mut fx, &game.map, Fired { from: muzzle, to, damage, flight: time, round, hue, wait, burns, hits });
            }
            Event::Captured { .. } => {}
            Event::Collapsed { at } => ruins.falling.push(at),
            Event::Strike { by, from, to, round, delay, wide, .. } => doom::strike(&mut commands, &models, &game.map, by, from, to, round, delay, wide),
            Event::Destroyed { id, tiles, at, building, round, from } => {
                // Grenades are seen to land a little after they have.
                let late = if round == Round::Grenade { men::WIND_UP_TIME } else { 0.0 };
                if building {
                    let tall = ids.0.get(&id).and_then(|e| buildings.get(*e).ok()).map_or(1.0, |b| b.height);
                    let tiles: Vec<Vec3> = tiles.iter().map(|h| on_map(h.to_plane().into(), 0.1)).collect();
                    combat::collapse(&mut fx, &game.map, &tiles, tall, late);
                } else if ids.0.get(&id).is_some_and(|e| beasts.contains(*e)) {
                    dead.push((id, late, round));
                } else if let Some((mut man, tf)) = ids.0.get(&id).and_then(|e| men.get_mut(*e).ok()) {
                    if !matches!(round, Round::Bullet | Round::Autocannon | Round::Slug | Round::Flame | Round::Flak) {
                        // Away from where it burst, which may not have been on him.
                        man.hit((tf.translation() - on_map(from, 0.0)).with_y(0.0), 45.0, round);
                    }
                    dead.push((id, late, round));
                } else if let Some((u, tf)) = unit(&id).filter(|(u, _)| u.kind == Kind::Flying) {
                    let def = game.tech.unit(&u.v.def);
                    if round == Round::Charge && def.and_then(|d| d.weapon.as_ref()).is_some_and(|w| w.suicide) {
                        // Nothing is left of what has blown itself up.
                        continue;
                    }
                    let bulk = def.map_or(1.0, bulk);
                    combat::explode(&mut fx, &game.map, tf.translation(), 0.45 + 0.22 * bulk, combat::Boom::Fire, late);
                    down.push((id, bulk));
                } else {
                    let def = unit(&id).and_then(|(u, _)| game.tech.unit(&u.v.def));
                    let mine = def.is_some_and(|d| d.kind == Kind::Mine);
                    if round == Round::Charge && (mine || def.and_then(|d| d.weapon.as_ref()).is_some_and(|w| w.suicide)) {
                        // It was the blast.
                        continue;
                    }
                    let at = unit(&id).map_or(on_map(at, 0.2), |(_, tf)| tf.translation());
                    if mine {
                        combat::explode(&mut fx, &game.map, at, 0.7, combat::Boom::Fire, late);
                        continue;
                    }
                    let size = def.map_or(0.85, |d| if d.kind.is_ship() { 1.2 } else if d.bulk > 0.0 { 0.85 * d.bulk } else { 0.85 });
                    combat::wreck(&mut fx, &game.map, at, size, late);
                }
            }
        }
    }
    // So does an aircraft, but from up there.
    for (id, bulk) in down {
        let Some(e) = ids.0.remove(&id) else { continue };
        let velocity = tracks.get(e).map_or(Vec2::ZERO, |t| t.velocity);
        commands.entity(e).remove::<(Unit, Track, Weapon, Selected)>().insert(combat::Falling::new(velocity, bulk));
        badges.iter().filter(|b| b.1.parent() == e).for_each(|b| commands.entity(b.0).despawn());
    }
    // They fall where they are; `mirror` has nothing to do with them any more.
    for (id, late, round) in dead {
        let Some(e) = ids.0.remove(&id) else { continue };
        if let Ok((beast, tf)) = beasts.get(e) {
            let wait = flight.get(&id).copied().unwrap_or(late);
            let (cry, speed) = beast.cry();
            fx.noise_like(cry, tf.translation(), wait, 1.0, speed);
            if towns::indoors(&game.map, tf.translation().xz()) {
                commands.entity(e).despawn();
            } else {
                beasts::fall(&mut commands, e, beast, tf, wait);
            }
        } else if let Ok((man, tf)) = men.get(e)
        {
            let Some((kind, def)) = units.get(e).ok().map(|u| (u.0.kind, game.tech.unit(&u.0.v.def))) else { continue };
            let blown = round == Round::Charge && def.and_then(|d| d.weapon.as_ref()).is_some_and(|w| w.suicide);
            // Of those there is nothing left.
            let fate = Fate::by(round, def.map_or(kind, |d| d.kind));
            if !blown && let Some(cry) = crate::sound::cry(fate) {
                let muffled = if towns::indoors(&game.map, tf.translation().xz()) { 0.6 } else { 1.0 };
                fx.noise_like(cry, tf.translation(), flight.get(&id).copied().unwrap_or(late) + 0.05, muffled, 1.0);
            }
            if blown || towns::indoors(&game.map, tf.translation().xz()) {
                commands.entity(e).despawn();
                continue;
            }
            if kind == Kind::Flying {
                combat::explode(&mut fx, &game.map, man.middle(tf), 0.32, combat::Boom::Of(Hue::Blue), 0.0);
            }
            men::fall(&mut commands, e, man, tf, flight.get(&id).copied().unwrap_or(late), fate);
        }
    }
}

/// Bring the entities up to date with the latest view.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn mirror(
    mut commands: Commands,
    real: Res<Time<Real>>,
    game: Res<Game>,
    mut ids: ResMut<Entities>,
    mut beat: ResMut<Beat>,
    mut pending: ResMut<Pending>,
    (models, moves, mut fx): (Res<Models>, Res<Moves>, ResMut<Fx>),
    mut props: ResMut<Props>,
    mut units: Query<(&mut Unit, &mut Track)>,
    mut buildings: Query<(&mut Building, &Children)>,
    mut parts: Query<&mut Part>,
    kids: Query<&Children>,
    holograms: Query<(Entity, &Hologram)>,
) {
    beat.since += real.delta_secs();
    if beat.update == game.updates || game.lobby.is_some() {
        return;
    }
    let part = beat.part();
    let gap = beat.since.clamp(0.02, 0.3);
    beat.span = if !game.online() { 0.0 } else if beat.span == 0.0 { 1.0 / HZ } else { beat.span * 0.9 + gap * 0.11 };
    (beat.update, beat.since) = (game.updates, 0.0);

    let view = &game.view;
    let still: HashSet<Id> = view.units.iter().map(|u| u.id).chain(view.buildings.iter().map(|b| b.id)).collect();
    // Those who became a hub.
    let opened: Vec<(Hex, Opened)> = ids
        .0
        .iter()
        .filter(|(id, _)| !still.contains(*id))
        .filter_map(|(_, e)| {
            let v = &units.get(*e).ok()?.0.v;
            let def = game.tech.unit(&v.def).filter(|d| d.deploys_into.is_some())?;
            Some((v.hex, Opened { model: def.model.clone(), heading: v.heading, scale: def.kind.scale() }))
        })
        .collect();
    ids.0.retain(|id, e| {
        if still.contains(id) {
            return true;
        }
        commands.entity(*e).despawn();
        if let Ok((b, _)) = buildings.get(*e) {
            leave_rubble(&mut commands, &game, &models, &mut props, &b.v.tiles);
            for (h, _) in holograms.iter().filter(|h| h.1.0 == *e) {
                commands.entity(h).despawn();
            }
        }
        false
    });

    for u in &view.units {
        match ids.0.get(&u.id).and_then(|e| units.get_mut(*e).ok()) {
            Some((mut unit, mut track)) => {
                track.next(part, u);
                // Some take off, and land again.
                unit.kind = u.kind;
                unit.v = u.clone();
            }
            None => {
                if u.kind == Kind::Mine && view.time > 1.0 {
                    fx.noise("mine_lay", game.map.on_ground(u.hex), 0.0);
                }
                if let Some(e) = spawn_unit(&mut commands, &game, &models, &moves, u) {
                    ids.0.insert(u.id, e);
                }
            }
        }
    }
    for b in &view.buildings {
        let Some(e) = ids.0.get(&b.id).copied() else {
            clear_props(&mut commands, &mut props, &b.tiles);
            if let Some(e) = spawn_building(&mut commands, &game, &models, b, opened.iter().find(|o| o.0 == b.at).map(|o| o.1.clone())) {
                ids.0.insert(b.id, e);
                if b.seen && game.tech.building(&b.def).is_some_and(|d| d.hub) && view.time > 1.0 {
                    fx.noise("deploy", game.map.on_ground(b.at), 0.0);
                }
            }
            continue;
        };
        let Ok((mut building, children)) = buildings.get_mut(e) else { continue };
        if building.v == *b {
            continue;
        }
        for c in std::iter::once(e).chain(children.iter()).filter_map(|c| kids.get(c).ok()).flatten().copied() {
            if let Ok(mut part) = parts.get_mut(c) {
                let (dark, dim) = (!b.online || b.off, !b.seen);
                if (part.dark, part.dim) != (dark, dim) {
                    (part.dark, part.dim) = (dark, dim);
                }
            }
        }
        let ran = |v: &BuildingView| v.site.is_none() && v.online && !v.off;
        if b.seen && building.v.site.is_none() && ran(b) != ran(&building.v) {
            fx.noise(if ran(b) { "power_up" } else { "power_down" }, building.middle(0.5), 0.0);
        }
        building.v = b.clone();
    }
    if let Some(e) = pending.select.and_then(|id| ids.0.get(&id)) {
        commands.entity(*e).insert(Selected);
        pending.select = None;
    }
}

/// How far up a building is, 0..1.
pub fn built(b: &BuildingView) -> f32 {
    b.site.map_or(1.0, |s| (s.progress / s.total).clamp(0.0, 1.0))
}

/// Rubble counts as scenery: it can be driven over and built on.
fn leave_rubble(commands: &mut Commands, game: &Game, models: &Models, props: &mut Props, tiles: &[Hex]) {
    for (i, h) in tiles.iter().enumerate() {
        if game.map.get(*h).is_none_or(|t| t.terrain.is_water()) {
            continue;
        }
        let at = Transform::from_translation(game.map.on_ground(*h)).with_rotation(Quat::from_rotation_y(i as f32 * 2.4));
        for part in &models.get("rubble").parts {
            let e = commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), at, MapEntity)).id();
            props.0.entry(*h).or_default().push(e);
        }
    }
}

/// Which of the rings to use, so that they look about as thin round a man as round a factory.
fn fine(size: f32) -> usize {
    if size < 0.5 { 0 } else if size < 2.0 { 1 } else { 2 }
}

/// A thin band in the owner's colour on the ground, so that both sides can have the
/// same faction.
fn owner_band(models: &Models, game: &Game, who: u8, size: f32, y: f32) -> Option<impl Bundle + use<>> {
    let flat = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    // Behind the menu it should look like a film.
    (game.view.players.len() > 1 && !game.is_show()).then(|| {
        (
            Mesh3d(models.band[fine(size)].clone()),
            MeshMaterial3d(models.owners[game.colour(who)].clone()),
            Transform::from_xyz(0.0, y, 0.0).with_rotation(flat).with_scale(Vec3::splat(size)),
            NotShadowCaster,
        )
    })
}

fn spawn_unit(commands: &mut Commands, game: &Game, models: &Models, moves: &Moves, u: &UnitView) -> Option<Entity> {
    let def = game.tech.unit(&u.def)?;
    let faction = game.view.players.get(u.owner as usize)?.faction;
    let (size, low) = match def.kind {
        Kind::Submarine if def.beast => (0.95, 0.16),
        Kind::Heavy if def.beast => (0.56, 0.05),
        Kind::Flying if def.builds => (0.68, -0.22),
        Kind::Flying => (bulk(def), -0.3 * bulk(def).max(1.0)),
        Kind::Boat | Kind::Submarine if def.launches.is_some() => (1.9, 0.07),
        Kind::Boat => (1.45, 0.07),
        Kind::Submarine => (1.5, 0.3),
        Kind::Infantry | Kind::Swimmer | Kind::Diver => (0.36, 0.05),
        Kind::Heavy => (0.4, 0.05),
        Kind::Vehicle => (if def.bulk > 0.0 { def.bulk } else { 1.0 }, 0.07),
        Kind::Mine => (0.24, 0.03),
    };
    let ring = Transform::from_xyz(0.0, low, 0.0)
        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
        .with_scale(Vec3::splat(size));
    let track = Track::new(u);
    let at = Vec2::from(u.at);
    // Those that a ship sends out start on its deck. What comes out of a factory starts
    // on the ground, and what comes out of the fog is up there already.
    let made = |b: &BuildingView| b.owner == u.owner && b.at.distance(u.hex) <= 3 && game.tech.building(&b.def).is_some_and(|d| d.produces.contains(&u.def));
    let deck = match def.kind {
        Kind::Flying if game.tech.is_launched(&u.def) => 0.5,
        Kind::Flying if !game.view.buildings.iter().any(made) => def.hover,
        _ => 0.0,
    };
    let y = game.map.height_at(at).max(WATER_Y) + deck;
    let mut e = commands.spawn((
        Unit { kind: u.kind, v: u.clone() },
        track,
        Transform::from_xyz(at.x, y, at.y).with_rotation(Quat::from_rotation_y(u.heading)).with_scale(Vec3::splat(def.kind.scale())),
        Visibility::default(),
        MapEntity,
    ));
    e.with_children(|p| {
        if !men::is_man(&def.model) && !beasts::is_beast(&def.model) {
            for part in &models.of(faction, &def.model).parts {
                p.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone())));
            }
        }
        p.spawn((
            SelectionRing,
            Badge,
            Mesh3d(models.ring[fine(size)].clone()),
            MeshMaterial3d(models.ring_material.clone()),
            ring,
            NotShadowCaster,
            Visibility::Hidden,
        ));
        if let Some(band) = owner_band(models, game, u.owner, size * 0.93, low) {
            p.spawn((band, Badge));
        }
        for a in attachments(faction, &def.model) {
            let mut piece = p.spawn((Transform::from_translation(a.at), Visibility::default()));
            match a.motion {
                Motion::Spin(rate) => piece.insert(Rotor(rate)),
                Motion::Turret => piece.insert(Turret),
                Motion::Gunner => piece.insert(Gunner),
                Motion::Wind => piece.insert(Sail::default()),
                Motion::Wheel { left, radius, ahead } => piece.insert((Wheel::new(left, radius, ahead), Transform::from_translation(a.at).with_rotation(a.turn()))),
                Motion::Arm(_) | Motion::Lid(_) | Motion::Warhead => &mut piece,
            };
            piece.with_children(|r| {
                for part in &models.of(faction, a.model).parts {
                    r.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone())));
                }
            });
        }
    });
    if men::is_man(&def.model) {
        men::embody(&mut e, models, moves, faction, &def.model, at);
    }
    if beasts::is_beast(&def.model) {
        beasts::embody(&mut e, models, faction, &def.model, at);
    }
    if def.weapon.is_some() {
        e.insert(Weapon);
    }
    let id = e.id();
    Some(id)
}

/// Lights stay off until the building is linked up.
fn dressed(part: &crate::assets::Part, b: &BuildingView, lens: &Handle<StandardMaterial>) -> Part {
    let lamp = crate::game::LAMPS.contains(&part.surface.as_str());
    Part { material: if part.surface == "relay" { lens.clone() } else { part.material.clone() }, lamp, dark: !b.online || b.off, dim: !b.seen }
}

fn spawn_building(commands: &mut Commands, game: &Game, models: &Models, b: &BuildingView, from: Option<Opened>) -> Option<Entity> {
    let def = game.tech.building(&b.def)?;
    let faction = game.view.players.get(b.owner as usize)?.faction;
    let model = models.of(faction, &def.model);
    let lens = &models.lens[game.colour(b.owner)];
    let at = Transform::from_translation(b.at.to_plane().extend(b.ground).xzy()).with_rotation(b.facing(&game.map, &game.tech));
    // Until it is finished, its pieces are there instead.
    let (mut whole, mut tops) = (vec![], vec![]);
    let shown = if b.site.is_some() { Visibility::Hidden } else { Visibility::Inherited };
    let mut e = commands.spawn((Building { v: b.clone(), height: model.height }, at, Visibility::default(), MapEntity));
    e.with_children(|c| {
        for part in &model.parts {
            whole.push(c.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), Transform::default(), shown, dressed(part, b, lens))).id());
        }
        // Whatever turns comes last.
        for a in attachments(faction, &def.model) {
            let mut piece = c.spawn((Transform::from_translation(a.at), Visibility::default()));
            match a.motion {
                Motion::Wind => piece.insert(Sail::default()),
                Motion::Turret => piece.insert(Turret),
                Motion::Gunner => piece.insert(Gunner),
                Motion::Spin(rate) => piece.insert(Rotor(rate)),
                Motion::Lid(side) => piece.insert((Lid(side, 0.0), Transform::from_translation(a.at).with_rotation(a.turn()))),
                Motion::Warhead => piece.insert(Warhead),
                Motion::Wheel { .. } => &mut piece,
                Motion::Arm(way) => piece.insert((WallArm(way), Transform::from_rotation(arm_turn(way)), Visibility::Hidden)),
            };
            piece.with_children(|t| {
                for part in &models.of(faction, a.model).parts {
                    tops.push(t.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), Transform::default(), shown, dressed(part, b, lens))).id());
                }
            });
        }
        let size = if def.footprint == Footprint::Large { 2.72 } else { 0.94 };
        if let Some(band) = owner_band(models, game, b.owner, size, 0.05) {
            c.spawn(band);
        }
    });
    if b.site.is_some() {
        e.insert(Site::new(faction, &def.model, built(b), b.site.is_some_and(|s| s.unaided), from, whole, tops));
    }
    let id = e.id();
    if b.site.is_some_and(|s| !s.unaided) {
        // A little smaller, so that what is there already hides it.
        let at = at.with_scale(Vec3::new(0.985, 0.99, 0.985));
        commands.spawn((Hologram(id), at, Visibility::default(), MapEntity)).with_children(|c| {
            for (part, tf) in with_attachments(models, faction, &def.model) {
                c.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(models.hologram.clone()), tf, NotShadowCaster));
            }
        });
    }
    Some(id)
}

/// The colours of the bands above, by number.
pub fn band_colors() -> impl Iterator<Item = Color> {
    PLAYERS.into_iter().map(|c| c.mix(&Color::WHITE, 0.22).with_alpha(0.5))
}
