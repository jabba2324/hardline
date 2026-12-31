//! The match as entities: units and buildings, each with what the session last
//! said about it, and the player's own means to point at them and place new ones.

use crate::MapEntity;
use crate::assets::{Models, Surfaces};
use crate::camera::CameraRig;
use crate::fog::Dim;
use crate::hex::Hex;
use crate::map::{GameMap, WATER_Y};
use crate::play::{Game, Pending};
use crate::doom::{circle, countdown};
use crate::tech::{BuildingDef, Site};
use crate::units::with_attachments;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use hardline_sim::Id;
use hardline_sim::hex::HEX_WIDTH;
use hardline_sim::tech::StrikeDef;
use hardline_sim::proto::Command;
use hardline_sim::relay;
use hardline_sim::sites::{check_site, facing};
use hardline_sim::units::{Kind, Stance, reach};
use hardline_sim::view::{BuildingView, UnitView};

// --- components ---------------------------------------------------------------

#[derive(Component)]
pub struct Unit {
    pub kind: Kind,
    pub v: UnitView,
}

/// Where a unit was drawn when the last view came, and where that has it. In
/// between it glides from one to the other.
#[derive(Component)]
pub struct Track {
    from: (Vec2, f32),
    to: (Vec2, f32),
    /// Hexes and height are up to units.rs; this is for leaning into turns.
    pub velocity: Vec2,
}

impl Track {
    pub fn new(u: &UnitView) -> Self {
        let here = (Vec2::from(u.at), u.heading);
        Self { from: here, to: here, velocity: Vec2::ZERO }
    }

    /// Position and heading, `part` of the way to the latest view.
    pub fn at(&self, part: f32) -> (Vec2, f32) {
        (self.from.0.lerp(self.to.0, part), hardline_sim::rules::turn(self.from.1, self.to.1, part))
    }

    /// How far it turns between two views.
    pub fn turns(&self) -> f32 {
        hardline_sim::rules::turn(0.0, self.to.1 - self.from.1, 1.0)
    }

    pub fn next(&mut self, part: f32, u: &UnitView) {
        self.from = self.at(part);
        self.to = (Vec2::from(u.at), u.heading);
    }
}

#[derive(Component)]
pub struct Selected;

#[derive(Component)]
pub struct SelectionRing;

#[derive(Component)]
pub struct Building {
    pub v: BuildingView,
    /// How tall it stands above the ground.
    pub height: f32,
}

impl Building {
    pub fn lens(&self) -> Vec3 {
        self.v.lens.into()
    }

    /// The middle of it, `up` above the ground.
    pub fn middle(&self, up: f32) -> Vec3 {
        self.v.at.to_plane().extend(self.v.ground + up).xzy()
    }
}

/// A piece of a building and what it is made of.
#[derive(Component)]
pub struct Part {
    pub material: Handle<StandardMaterial>,
    /// It glows, unless `dark`: the building has no link.
    pub lamp: bool,
    pub dark: bool,
    /// Out of sight: drawn from memory.
    pub dim: bool,
}

pub const LAMPS: [&str; 12] = ["glass", "glass_na", "glass_sf", "glow_violet", "glow_green", "glow_blue", "glow_amber", "light", "beacon", "beacon_ok", "furnace", "relay"];

/// A part of a building going up: it rises out of the ground during its own
/// stretch of the construction, from `start` to `end` of it.
#[derive(Component)]
pub struct Rise {
    pub start: f32,
    pub end: f32,
    pub height: f32,
    /// Where it belongs in the end.
    pub y: f32,
}

impl Rise {
    /// Where it is when `k` (0..1) of the building is done.
    pub fn at(&self, k: f32) -> f32 {
        let up = ((k - self.start) / (self.end - self.start)).clamp(0.0, 1.0);
        self.y - (self.height + 0.1) * (1.0 - up * up * (3.0 - 2.0 * up))
    }
}

/// Foundations first, then the frame, the cladding and the fittings.
pub fn build_stage(surface: &str) -> (f32, f32) {
    match surface {
        "concrete" | "apron" | "cobble" => (0.0, 0.32),
        "facade" | "graphite" | "brick" | "ashlar" | "rockface" | "slate" | "iron" | "corrugated" => (0.05, 0.6),
        "metal" | "dark" | "rust" | "rubber" | "bark" | "timber" => (0.2, 0.7),
        "armour" | "azure" | "oxide" | "orange" | "worn" | "verdigris" | "hull" | "camo" | "navy" | "paint" | "solar" | "hazard" | "hazard_red" | "marking" => (0.45, 0.85),
        _ => (0.75, 1.0),
    }
}

/// See-through preview of the finished building, until it is finished.
#[derive(Component)]
pub struct Hologram(pub Entity);

/// Placement preview of the building with this id.
#[derive(Component)]
pub struct Ghost(pub String);

/// A caution about the site under the cursor.
#[derive(Resource, Default)]
pub struct PlacementHint(pub String);

// --- resources ----------------------------------------------------------------

#[derive(Resource, Default, Clone, PartialEq)]
pub enum Mode {
    #[default]
    Normal,
    Placing(String),
    /// A button asked where: the next left click says so.
    Aiming(Aim),
}

/// Orders from a button that need a place or a target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Aim {
    Move,
    /// Backwards, for those who can.
    Reverse,
    /// Anything at all, as with Ctrl and a right click.
    Attack,
    Board,
    Unload,
    /// One mine for each click.
    Lay,
    /// Where the selected buildings send what they make.
    Rally,
    /// Which wreck to take apart.
    Salvage,
    /// Where the player's super weapon hits.
    Strike,
}

impl Aim {
    pub fn ask(self) -> &'static str {
        match self {
            Aim::Move => "Move: left-click where to, right-click to cancel",
            Aim::Reverse => "Reverse: left-click where to back up to, right-click to cancel",
            Aim::Attack => "Attack: left-click a target, or a spot on the ground; right-click to cancel",
            Aim::Board => "Get in: left-click the vehicle, ship or aircraft, right-click to cancel",
            Aim::Unload => "Unload: left-click where to, right-click to cancel",
            Aim::Lay => "Lay mines: left-click for each one, right-click when done",
            Aim::Rally => "Rally point: left-click where new units go, right-click to cancel",
            Aim::Salvage => "Salvage: left-click a wreck, right-click to cancel",
            Aim::Strike => "SUPER WEAPON: left-click where it hits, anywhere on the map; right-click to cancel",
        }
    }

    pub fn color(self) -> Color {
        match self {
            Aim::Move | Aim::Reverse | Aim::Rally => Color::srgb(0.35, 1.0, 0.45),
            Aim::Attack => Color::srgb(1.0, 0.25, 0.2),
            Aim::Board | Aim::Unload => Color::srgb(0.4, 0.75, 1.0),
            Aim::Lay | Aim::Salvage => Color::srgb(1.0, 0.55, 0.15),
            Aim::Strike => Color::linear_rgb(8.0, 0.4, 0.1),
        }
    }
}

#[derive(Resource, Default)]
pub struct Toast {
    pub text: String,
    /// What it said before that.
    pub before: String,
    pub timer: f32,
    /// Bad news, shown in red.
    pub urgent: bool,
    /// Something that can't be was just asked for.
    pub refused: bool,
}

impl Toast {
    pub fn show(&mut self, text: impl Into<String>) {
        self.before = std::mem::replace(&mut self.text, text.into());
        self.timer = 4.0;
        self.urgent = false;
    }

    /// Whether the player was told of it just now.
    pub fn told(&self, what: &str) -> bool {
        self.text.contains(what) || self.before.contains(what)
    }

    /// Say why something can't be.
    pub fn refuse(&mut self, why: impl Into<String>) {
        self.refused = true;
        let why = why.into();
        if !why.is_empty() {
            self.show(why);
        }
    }
}

/// Which menu the side panel shows: what a type of building makes, or, for the
/// empty one, what drones build and the hub makes. `DEFENCES` has a menu of its own.
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub struct Tab(pub String);

/// The build menu shows although units are selected. Without any, it always does.
#[derive(Resource, Default, Clone, Debug, PartialEq)]
pub struct MenuOpen(pub bool);

/// The tab with turrets and walls, which no building's id is like.
pub const DEFENCES: &str = "+defences";

impl Tab {
    /// Does it offer this building?
    pub fn lists(&self, def: &BuildingDef) -> bool {
        def.placeable && if def.defence { self.0 == DEFENCES } else { self.0.is_empty() }
    }
}

/// Types of building that have a tab: all that make something, but the hub.
pub fn has_tab(def: &BuildingDef) -> bool {
    !def.hub && (!def.produces.is_empty() || def.researches)
}

/// The player's buildings of a type.
pub fn owned<'a>(game: &'a Game, def: &'a str) -> impl Iterator<Item = &'a BuildingView> {
    game.view.buildings.iter().filter(move |b| b.owner == game.you && b.def == def)
}

/// Where to make something: in the selected building if that can, else in the
/// one of its kind with the least to do.
pub fn maker(game: &Game, action: &UiAction, selected: Option<Id>) -> Option<Id> {
    let makes = |d: &&BuildingDef| match action {
        UiAction::Produce(id) => d.produces.contains(id),
        UiAction::Research(_) => d.researches,
        _ => false,
    };
    let working = |b: &&BuildingView| b.site.is_none() && b.online && b.work.is_some();
    let all: Vec<&BuildingView> = game.tech.buildings.iter().filter(makes).flat_map(|d| owned(game, &d.id)).filter(working).collect();
    let chosen = all.iter().find(|b| Some(b.id) == selected);
    let busy = |b: &&&BuildingView| b.work.as_ref().map_or(0, |w| w.queue.len());
    chosen.or(all.iter().min_by_key(|b| (b.off, busy(b)))).map(|b| b.id)
}

/// Whose last order to take back: the selected building's, else that of the
/// busiest of the tab's.
pub fn canceller(game: &Game, tab: &Tab, selected: Option<Id>) -> Option<Id> {
    let hub = game.tech.buildings.iter().find(|d| d.hub).map_or("", |d| &d.id);
    let queue = |b: &&BuildingView| b.work.as_ref().map_or(0, |w| w.queue.len());
    let all: Vec<&BuildingView> = owned(game, if tab.0.is_empty() { hub } else { &tab.0 }).filter(|b| queue(b) > 0).collect();
    all.iter().find(|b| Some(b.id) == selected).or(all.iter().max_by_key(|b| queue(b))).map(|b| b.id)
}

/// Can the player shut this down, or start it again?
pub fn can_switch(game: &Game, b: &Building) -> bool {
    b.v.owner == game.you && !game.watching() && b.v.site.is_none() && game.tech.building(&b.v.def).is_some_and(|d| d.can_shut_down())
}

/// Can the player tell it where to send what it makes?
pub fn can_rally(game: &Game, b: &Building) -> bool {
    b.v.owner == game.you && !game.watching() && game.tech.building(&b.v.def).is_some_and(|d| game.tech.sends_out(d))
}

/// Is it still going up, so that the player can give it up?
pub fn can_abandon(game: &Game, b: &Building) -> bool {
    b.v.owner == game.you && !game.watching() && b.v.site.is_some_and(|s| !s.unaided)
}

/// Is this one of the player's mines that has no ore left?
pub fn is_empty_mine(game: &Game, b: &Building) -> bool {
    b.v.owner == game.you && !game.watching() && b.v.site.is_none() && game.tech.building(&b.v.def).and_then(|d| game.lasts(d, b.v.at)).is_some_and(|s| s <= 0.0)
}

/// Is this one of the player's guns, that can be told what to fire at?
pub fn can_aim(game: &Game, b: &Building) -> bool {
    b.v.owner == game.you && !game.watching() && b.v.site.is_none() && game.tech.building(&b.v.def).is_some_and(|d| d.weapon.is_some())
}

/// One of the player's ships with somebody on board.
pub fn can_unload(game: &Game, u: &Unit) -> bool {
    u.v.owner == game.you && u.v.own.as_ref().is_some_and(|o| !o.cargo.is_empty())
}

/// One of the player's drones that lays mines.
pub fn can_lay(game: &Game, u: &Unit) -> bool {
    u.v.owner == game.you && !game.watching() && game.tech.unit(&u.v.def).is_some_and(|d| d.lays.is_some())
}

/// One of the player's that takes wrecks apart.
pub fn can_reverse(game: &Game, u: &Unit) -> bool {
    u.v.owner == game.you && !game.watching() && game.tech.unit(&u.v.def).and_then(|d| d.gear).is_some_and(|g| g.reverses())
}

pub fn can_salvage(game: &Game, u: &Unit) -> bool {
    u.v.owner == game.you && !game.watching() && game.tech.unit(&u.v.def).is_some_and(|d| d.salvages.is_some())
}

/// The player's super weapon, if it is finished, and how many seconds it still
/// has to charge.
pub fn super_weapon(game: &Game) -> Option<(&BuildingView, StrikeDef, f32)> {
    let mine = game.view.buildings.iter().filter(|b| b.owner == game.you && !game.watching());
    mine.filter_map(|b| Some((b, game.tech_strike(&b.def)?, b.charge?))).map(|(b, how, charge)| (b, how, (how.charge - charge).max(0.0))).min_by(|a, b| a.2.total_cmp(&b.2))
}

/// Why it can't fire right now.
pub fn holds_fire(b: &BuildingView, left: f32) -> Option<String> {
    match () {
        _ if !b.online => Some("Offline: it has no relay link".into()),
        _ if b.off => Some("Shut down".into()),
        _ if left > 0.0 => Some(format!("Charging: {} left", countdown(left))),
        _ => None,
    }
}

/// Infantry that fits into one of the carriers the player has.
pub fn can_board(game: &Game, u: &Unit) -> bool {
    u.v.owner == game.you && !game.watching() && u.kind.berths().is_some() && game.view.units.iter().any(|c| c.owner == game.you && game.tech.unit(&c.def).is_some_and(|d| d.carries > 0))
}

/// Has a weapon, or somebody on board who fires out of it.
pub fn fights(game: &Game, u: &Unit) -> bool {
    let riders = || u.v.own.as_ref().is_some_and(|o| o.cargo.iter().any(|c| game.tech.unit(&c.def).is_some_and(|d| d.weapon.is_some())));
    game.tech.unit(&u.v.def).is_some_and(|d| d.weapon.is_some() || d.by_riders() && riders())
}

/// One of the player's units that has a weapon, or drones that see to mines.
pub fn can_attack(game: &Game, u: &Unit) -> bool {
    u.v.owner == game.you && !game.watching() && (fights(game, u) || game.tech.unit(&u.v.def).is_some_and(|d| d.defuses.is_some()))
}

/// Infantry that can take off and land.
pub fn can_fly(game: &Game, u: &Unit) -> bool {
    game.tech.unit(&u.v.def).is_some_and(|d| d.flies.is_some())
}

/// Selecting a building that makes something opens its tab. When the last of a
/// type is gone, so is its menu.
pub fn open_tab(
    game: Res<Game>,
    mut tab: ResMut<Tab>,
    mut open: ResMut<MenuOpen>,
    picked: Query<&Building, Changed<Selected>>,
    units: Query<(), (With<Unit>, Changed<Selected>)>,
) {
    // Whoever selects units wants to give them orders.
    if !units.is_empty() {
        open.set_if_neq(MenuOpen(false));
    }
    for b in picked.iter().filter(|b| b.v.owner == game.you) {
        if let Some(def) = game.tech.building(&b.v.def).filter(|d| d.hub || has_tab(d)) {
            tab.set_if_neq(Tab(if def.hub { String::new() } else { def.id.clone() }));
        }
    }
    if !tab.0.is_empty() && tab.0 != DEFENCES && owned(&game, &tab.0).next().is_none() {
        tab.0.clear();
    }
}

/// Something a button does.
#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    Build(String),
    Produce(String),
    Research(String),
    /// Show what this type of building makes.
    Tab(String),
    /// Back from there to the orders for the selected units.
    Orders,
    /// What the selected units do about enemies.
    Stance(Stance),
    /// Ask where, or at what.
    Aim(Aim),
    /// Drop what they are doing.
    Stop,
    Deploy,
    /// Take off, or land.
    Fly(bool),
    /// Put ashore whoever is on board.
    Unload,
    /// Lay a mine right there.
    Lay,
    FocusHome,
    CancelProduction,
    /// Give up what is still going up.
    CancelSite,
    /// New units wait outside again.
    Unrally,
    /// Shut the selected buildings down, or start them up.
    Power(bool),
    Menu(crate::menu::Choice),
}

#[derive(Resource, Default)]
pub struct UiActions(pub Vec<UiAction>);

// --- systems -------------------------------------------------------------------------

/// Dress the parts of buildings: lights go out without a link, and what is out
/// of sight is darker.
pub fn dress_parts(
    surfaces: Res<Surfaces>,
    mut dim: ResMut<Dim>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut parts: Query<(&Part, &mut MeshMaterial3d<StandardMaterial>), Changed<Part>>,
) {
    for (p, mut m) in &mut parts {
        let look = if p.lamp && p.dark { surfaces.get("unlit") } else { p.material.clone() };
        m.0 = if p.dim { dim.of(&look, &mut materials) } else { look };
    }
}

pub fn sync_selection_rings(
    game: Res<Game>,
    units: Query<(Has<Selected>, &Children, &Unit, &Transform)>,
    mut rings: Query<&mut Visibility, With<SelectionRing>>,
) {
    for (sel, children, unit, tf) in &units {
        // Those in a house have its marks.
        let sel = sel && !(unit.kind.hides() && crate::towns::indoors(&game.map, tf.translation.xz()));
        for c in children.iter() {
            if let Ok(mut v) = rings.get_mut(c) {
                *v = if sel { Visibility::Visible } else { Visibility::Hidden };
            }
        }
    }
}

/// What the buttons and keys of the HUD do.
#[allow(clippy::too_many_arguments)]
pub fn handle_ui_actions(
    mut actions: ResMut<UiActions>,
    mut mode: ResMut<Mode>,
    mut rig: ResMut<CameraRig>,
    mut game: ResMut<Game>,
    mut toast: ResMut<Toast>,
    mut pending: ResMut<Pending>,
    (mut tab, mut open): (ResMut<Tab>, ResMut<MenuOpen>),
    units: Query<&Unit, With<Selected>>,
    buildings: Query<&Building, With<Selected>>,
) {
    let you = game.you;
    let at: Option<Id> = buildings.iter().find(|b| b.v.owner == you).map(|b| b.v.id);
    // What is meant for the menus stays; see menu.rs.
    let (menu, mine) = std::mem::take(&mut actions.0).into_iter().partition(|a| matches!(a, UiAction::Menu(_)));
    actions.0 = menu;
    let mine: Vec<UiAction> = mine;
    for action in mine {
        if game.watching() && action != UiAction::FocusHome {
            continue;
        }
        match action {
            UiAction::Build(id) => {
                let Some(def) = game.tech.building(&id) else { continue };
                match game.scene().can_start(def) {
                    Ok(()) => {
                        let more = if def.wall { "left-click for each piece" } else { "left-click to build" };
                        toast.show(format!("Place {}: {more}, right-click to cancel", def.name));
                        *mode = Mode::Placing(id);
                    }
                    Err(e) => toast.refuse(e),
                }
            }
            UiAction::Tab(id) => {
                let name = game.tech.building(&id).map_or("", |d| &d.name);
                if open.0 && id == tab.0 && !units.is_empty() {
                    // The same button again goes back.
                    open.0 = false;
                } else if id.is_empty() || id == DEFENCES || owned(&game, &id).next().is_some() {
                    tab.0 = id;
                    open.0 = true;
                } else {
                    toast.refuse(format!("You have no {name} yet"));
                }
            }
            UiAction::Orders => open.0 = false,
            UiAction::Produce(ref item) | UiAction::Research(ref item) => match maker(&game, &action, at) {
                Some(at) => {
                    game.order(Command::Make { at, item: item.clone() });
                }
                None => toast.refuse("Nothing that makes this is working"),
            },
            UiAction::CancelProduction => {
                if let Some(at) = canceller(&game, &tab, at) {
                    game.order(Command::Cancel { at });
                }
            }
            UiAction::CancelSite => {
                let which: Vec<Id> = buildings.iter().filter(|b| can_abandon(&game, b) || is_empty_mine(&game, b)).map(|b| b.v.id).collect();
                for at in which {
                    game.0.order(Command::Cancel { at });
                }
            }
            UiAction::Unrally => {
                let which: Vec<Id> = buildings.iter().filter(|b| can_rally(&game, b)).map(|b| b.v.id).collect();
                for at in which {
                    game.0.order(Command::Rally { at, to: None });
                }
            }
            UiAction::Power(on) => {
                let which: Vec<Id> = buildings.iter().filter(|b| can_switch(&game, b) && b.v.off == on).map(|b| b.v.id).collect();
                for at in which {
                    game.0.order(Command::Power { at, on });
                }
            }
            UiAction::Stance(stance) => {
                let units: Vec<Id> = units.iter().filter(|u| u.v.owner == you).map(|u| u.v.id).collect();
                if !units.is_empty() {
                    game.order(Command::Stance { units, stance });
                }
            }
            UiAction::Aim(aim) => {
                // The same button again takes it back.
                if *mode == Mode::Aiming(aim) {
                    *mode = Mode::Normal;
                } else if aim == Aim::Strike && let Some(why) = super_weapon(&game).map_or(Some("You have no super weapon".into()), |(b, _, left)| holds_fire(b, left)) {
                    toast.refuse(why);
                } else {
                    toast.show(aim.ask());
                    *mode = Mode::Aiming(aim);
                }
            }
            UiAction::Stop => {
                *mode = Mode::Normal;
                let mut which: Vec<Id> = units.iter().filter(|u| u.v.owner == you).map(|u| u.v.id).collect();
                which.extend(buildings.iter().filter(|b| can_aim(&game, b)).map(|b| b.v.id));
                if !which.is_empty() {
                    game.order(Command::Stop { units: which });
                }
            }
            UiAction::Fly(on) => {
                let able = |u: &&Unit| u.v.owner == you && can_fly(&game, u) && (u.v.kind == Kind::Flying) != on;
                let units: Vec<Id> = units.iter().filter(able).map(|u| u.v.id).collect();
                if !units.is_empty() {
                    game.order(Command::Fly { units, on });
                }
            }
            UiAction::Unload => {
                let units: Vec<Id> = units.iter().filter(|u| can_unload(&game, u)).map(|u| u.v.id).collect();
                if !units.is_empty() {
                    game.order(Command::Unload { units, to: None });
                }
            }
            UiAction::Lay => {
                let units: Vec<Id> = units.iter().filter(|u| can_lay(&game, u)).map(|u| u.v.id).collect();
                if !units.is_empty() {
                    game.order(Command::Lay { units, to: None });
                }
            }
            UiAction::Deploy => {
                let deploys = |u: &&Unit| u.v.owner == you && game.tech.unit(&u.v.def).is_some_and(|d| d.deploys_into.is_some());
                let found: Vec<Id> = units.iter().filter(deploys).map(|u| u.v.id).collect();
                if found.is_empty() {
                    toast.refuse("Select an MCV to deploy");
                }
                for id in found {
                    pending.deploy(&mut game, id);
                }
            }
            UiAction::FocusHome => {
                let game = &*game;
                // From one hub to the next; those who watch go round everybody's.
                let home = |who: u8| {
                    let hubs = game.view.buildings.iter().filter(move |b| b.owner == who && game.tech.building(&b.def).is_some_and(|d| d.hub));
                    let mut all: Vec<Hex> = hubs.map(|b| b.at).collect();
                    if all.is_empty() {
                        all.extend(game.view.units.iter().find(|u| u.owner == who).map(|u| u.hex));
                    }
                    all.into_iter().map(|h| game.map.on_ground(h))
                };
                let homes: Vec<Vec3> = if game.watching() { (0..game.view.players.len() as u8).flat_map(home).collect() } else { home(you).collect() };
                let here = (0..homes.len()).min_by(|a, b| homes[*a].distance(rig.focus).total_cmp(&homes[*b].distance(rig.focus)));
                if let Some(i) = here {
                    // Back to the nearest one first, if it is out of sight.
                    let there = homes[i].distance(rig.focus) < 1.0 || game.watching();
                    rig.focus = homes[if there { (i + 1) % homes.len() } else { i }];
                }
            }
            UiAction::Menu(_) => {} // see menu.rs
        }
    }
}

pub fn tick_toast(time: Res<Time<Real>>, mut toast: ResMut<Toast>) {
    toast.timer -= time.delta_secs();
}

/// Placement ghost follows the cursor while choosing a site.
pub fn update_ghost(
    mut commands: Commands,
    mode: Res<Mode>,
    hover: Res<crate::input::HoverHex>,
    game: Res<Game>,
    models: Res<Models>,
    mut ghosts: Query<(Entity, &Ghost, &Children, &mut Transform)>,
    mut parts: Query<&mut MeshMaterial3d<StandardMaterial>, With<ChildOf>>,
    mut hint: ResMut<PlacementHint>,
    mut gizmos: Gizmos,
) {
    hint.0.clear();
    let target = match (&*mode, hover.0) {
        (Mode::Placing(id), Some(h)) => game.tech.building(id).map(|d| (d, h)),
        _ => None,
    };
    // One ghost, for the current building only.
    let mut kept = false;
    for (e, ghost, ..) in &ghosts {
        if target.is_some_and(|(d, _)| d.id == ghost.0) {
            kept = true;
        } else {
            commands.entity(e).despawn();
        }
    }
    let Some((def, hex)) = target else { return };
    let scene = game.scene();
    let ok = scene.placement_from_menu(&def.id, hex).is_ok();
    // Legal, but too far from a connected post to work.
    let link = scene.link_at(def, hex).filter(|_| def.linked);
    let works = scene.works_at(def, hex);
    let material = match (ok, works) {
        (true, true) => &models.ghost_ok,
        (true, false) => &models.ghost_offline,
        _ => &models.ghost_bad,
    };
    let map = &game.map;
    let at = Transform::from_translation(map.on_ground(hex) + Vec3::Y * 0.02).with_rotation(facing(map, def, hex));
    if kept {
        for (_, _, children, mut tf) in ghosts.iter_mut().filter(|g| g.1.0 == def.id) {
            *tf = at;
            for c in children.iter() {
                if let Ok(mut m) = parts.get_mut(c)
                    && m.0 != *material
                {
                    m.0 = material.clone();
                }
            }
        }
    } else {
        commands.spawn((Ghost(def.id.clone()), at, Visibility::default(), MapEntity)).with_children(|c| {
            for (part, tf) in with_attachments(&models, game.faction(), &def.model) {
                c.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(material.clone()), tf, NotShadowCaster));
            }
        });
    }
    let color = match (ok, link) {
        (true, Some(to)) => {
            gizmos.line(relay::node(map, def, hex, facing(map, def, hex)).lens, to, game.color(game.you));
            Color::srgb(0.3, 1.0, 0.4)
        }
        (true, None) if works => Color::srgb(0.3, 1.0, 0.4),
        (true, None) => {
            hint.0 = "Out of relay range here: it would be offline until a Relay Post bridges the gap.".into();
            Color::srgb(1.0, 0.7, 0.2)
        }
        _ => Color::srgb(1.0, 0.3, 0.25),
    };
    let color = match scene.shuts_in(def, hex).filter(|_| ok) {
        Some(what) => {
            hint.0 = format!("{}Careful: {what}.", if hint.0.is_empty() { String::new() } else { format!("{} ", hint.0) });
            Color::srgb(1.0, 0.7, 0.2)
        }
        None => color,
    };
    if let Some(lasts) = game.lasts(def, hex).filter(|_| ok) {
        let (left, all) = game.ore_around(hex);
        hint.0 = format!("{left:.0} ore here{}, for {} of digging. {}", if left < all * 0.99 { format!(" of {all:.0}") } else { String::new() }, countdown(lasts), hint.0);
    }
    for h in hex.spiral(def.footprint.radius()) {
        draw_hex(&mut gizmos, map, h, 0.95, color);
    }
    draw_ranges(&mut gizmos, map, def, hex);
    // Show where the special sites are.
    if def.site != Site::Any {
        for h in hex.spiral(game.tech.build_radius) {
            if check_site(map, &game.occupied, def, h).is_ok() && scene.in_build_range(h) {
                draw_hex(&mut gizmos, map, h, 0.8, Color::srgba(1.0, 0.8, 0.3, 0.9));
            }
        }
    }
}

/// How far a depot or a gun reaches.
fn draw_ranges(gizmos: &mut Gizmos, map: &GameMap, def: &BuildingDef, at: Hex) {
    if let Some(s) = &def.supply {
        draw_reach(gizmos, map, at, s.range, Color::srgb(1.0, 0.72, 0.2));
    }
    if let Some(w) = &def.weapon {
        draw_reach(gizmos, map, at, w.range as i32, Color::srgb(1.0, 0.3, 0.2));
        if w.least > 0.0 {
            draw_reach(gizmos, map, at, w.least as i32, Color::srgb(0.75, 0.75, 0.8));
        }
    }
    for (range, color) in [(def.sonar, Color::srgb(0.3, 0.8, 0.9)), (def.suppresses, Color::srgb(0.35, 0.65, 1.0))].into_iter().filter(|r| r.0 > 0) {
        draw_reach(gizmos, map, at, range, color);
    }
}

/// A circle draped over the ground.
pub fn draw_reach(gizmos: &mut Gizmos, map: &GameMap, centre: Hex, range: i32, color: Color) {
    let pts = (0..=96).map(|i| {
        let p = centre.to_plane() + Vec2::from_angle(i as f32 / 96.0 * std::f32::consts::TAU) * reach(range);
        Vec3::new(p.x, map.height_at(p).max(WATER_Y) + 0.08, p.y)
    });
    gizmos.linestrip(pts, color);
}

/// Outline a hex, draped over the ground.
pub fn draw_hex(gizmos: &mut Gizmos, map: &GameMap, hex: Hex, size: f32, color: Color) {
    const STEPS: usize = 4;
    let c = hex.to_plane();
    let pts = (0..=6 * STEPS).map(|i| {
        let (side, k) = ((i / STEPS) % 6, (i % STEPS) as f32 / STEPS as f32);
        let p = c + Hex::corner_offset(side, size).lerp(Hex::corner_offset((side + 1) % 6, size), k);
        Vec3::new(p.x, map.height_at(p).max(WATER_Y) + 0.05, p.y)
    });
    gizmos.linestrip(pts, color);
}

/// Where a building sends its units: a flag that waves.
fn draw_flag(gizmos: &mut Gizmos, map: &GameMap, at: Hex) {
    let bright = Color::linear_rgb(0.8, 5.0, 1.2);
    for (size, strength) in [(0.94, 1.0), (0.88, 0.5), (0.82, 0.2)] {
        draw_hex(gizmos, map, at, size, bright.with_alpha(strength));
    }
    let c = at.to_plane();
    let foot = Vec3::new(c.x, map.height_at(c).max(WATER_Y), c.y);
    let (low, top) = (1.0, 1.5);
    gizmos.line(foot, foot + Vec3::Y * top, bright);
    for i in 0..=8 {
        // The cloth is lines too, close enough to look like one.
        let y = low + (top - low) * i as f32 / 8.0;
        let long = 0.75 * (1.0 - (i as f32 / 4.0 - 1.0).abs() * 0.12);
        let wave = (0..=6).map(|k| {
            let x = k as f32 / 6.0;
            foot + Vec3::new(x * long, y - x * x * 0.06, (x * 5.0 + i as f32 * 0.12).sin() * 0.06 * x)
        });
        gizmos.linestrip(wave, bright);
    }
}

/// Hover outline, deploy footprint preview, selected buildings, and the tiles
/// that selected units are on their way to.
pub fn draw_overlays(
    mut gizmos: Gizmos,
    mode: Res<Mode>,
    hover: Res<crate::input::HoverHex>,
    game: Res<Game>,
    units: Query<&Unit, With<Selected>>,
    buildings: Query<&Building, With<Selected>>,
) {
    let map = &game.map;
    if *mode == Mode::Normal
        && let Some(h) = hover.0
    {
        draw_hex(&mut gizmos, map, h, 0.92, Color::srgba(1.0, 1.0, 1.0, 0.45));
    }
    if let (Mode::Aiming(aim), Some(h)) = (&*mode, hover.0) {
        for size in [0.94, 0.86, 0.3] {
            draw_hex(&mut gizmos, map, h, size, aim.color());
        }
        if let (Aim::Strike, Some((_, how, _))) = (aim, super_weapon(&game)) {
            for wide in [1.0, 0.985, 0.5] {
                circle(&mut gizmos, map, h.to_plane(), how.wide * HEX_WIDTH * wide, aim.color());
            }
        }
    }
    // Those who take wrecks apart are shown where there are some.
    if units.iter().any(|u| can_salvage(&game, u)) {
        for w in &game.view.wrecks {
            let taken = units.iter().any(|u| u.v.own.as_ref().is_some_and(|o| o.scrap == Some(w.id)));
            for size in if taken { &[0.86, 0.8, 0.74][..] } else { &[0.8][..] } {
                draw_hex(&mut gizmos, map, w.hex, *size, Color::linear_rgba(5.0, 1.9, 0.15, if taken { 1.0 } else { 0.5 }));
            }
        }
    }
    let mut goals: Vec<Hex> = vec![];
    for unit in &units {
        let Some(own) = &unit.v.own else { continue };
        for h in &own.laying {
            draw_hex(&mut gizmos, map, *h, 0.5, Color::linear_rgb(6.0, 1.2, 0.1));
        }
        if let Some(goal) = own.path.last() {
            // What they attack has its own mark.
            if own.attack.is_none() && !goals.contains(goal) {
                goals.push(*goal);
            }
        } else if let Some(def) = game.tech.unit(&unit.v.def).and_then(|u| game.tech.building(u.deploys_into.as_ref()?)) {
            // Deploy preview.
            let ok = game.scene().placement(def, unit.v.hex, Some(unit.v.hex)).is_ok();
            let color = if ok { Color::srgba(0.3, 1.0, 0.4, 0.6) } else { Color::srgba(1.0, 0.3, 0.25, 0.6) };
            for h in unit.v.hex.spiral(def.footprint.radius()) {
                draw_hex(&mut gizmos, map, h, 0.9, color);
            }
        }
    }
    for h in goals {
        for (size, strength) in [(0.94, 1.0), (0.88, 0.6), (0.82, 0.3), (0.76, 0.12)] {
            draw_hex(&mut gizmos, map, h, size, Color::linear_rgba(5.0, 3.2, 0.3, strength));
        }
    }
    for b in &buildings {
        let mine = b.v.owner == game.you;
        if let Some(def) = game.tech.building(&b.v.def).filter(|_| mine) {
            draw_ranges(&mut gizmos, map, def, b.v.at);
        }
        let color = if mine { Color::srgb(0.35, 1.0, 0.45) } else { Color::srgb(1.0, 0.3, 0.25) };
        for h in &b.v.tiles {
            draw_hex(&mut gizmos, map, *h, 0.96, color);
        }
        if let Some(to) = b.v.work.as_ref().and_then(|w| w.rally) {
            draw_flag(&mut gizmos, map, to);
        }
    }
}
