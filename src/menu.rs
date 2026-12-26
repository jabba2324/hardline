//! What there is outside of a match: the start screen with its list of servers,
//! the lobby, and the panels for pausing and for the end. Pages are built anew
//! whenever something on them changes.

use crate::Args;
use crate::assets::{Icons, assets_dir};
use crate::faction::{Faction, Theme, Themed, player_color};
use crate::game::{UiAction, UiActions};
use crate::map::{Biome, LONGEST_SEED};
use crate::play::{Game, HZ};
use crate::ui::{Hovered, MinimapImage, clickable, font, picture};
use crate::{NewWorld, WorldGone};
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use hexfront_client::{Action, Form, Seat, Session, State, browse, index, look_up, open_in_background};
use hexfront_sim::proto::ServerInfo;
use hexfront_sim::tech::EMBEDDED;
use hexfront_sim::view::Outcome;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum Screen {
    #[default]
    Loading,
    Menu,
    Lobby,
    Playing,
}

/// A panel over a match.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum Overlay {
    #[default]
    None,
    Pause,
    End,
}

/// What the buttons on these pages do.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Practice,
    /// Open a lobby on the server at this address.
    Create(String),
    /// Address and code.
    Join(String, String),
    Watch(String, String),
    /// Look at the server whose address was typed in.
    Connect,
    NewSpeed(f32),
    NewBiome(Option<Biome>),
    /// Whether others may watch.
    NewWatchable(bool),
    /// A map from the seed typed in, or a random one if there is none.
    Generate,
    RandomMap,
    Landscape(Biome),
    Side(Faction),
    Start(u8),
    Ready(bool),
    Speed(f32),
    /// Practise once more, on another map or the same.
    Again { same_map: bool },
    Leave,
    Close,
}

#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Field {
    Name,
    Address,
    Seed,
}

/// What the player has filled in.
#[derive(Resource)]
pub struct Setup {
    pub name: String,
    pub address: String,
    pub index: String,
    /// For the next map to generate.
    seed: String,
    speed: f32,
    biome: Option<Biome>,
    watchable: bool,
    typing: Option<Field>,
    /// Why the last attempt failed, or what is going on.
    pub note: String,
}

impl Setup {
    pub fn new(args: &Args) -> Setup {
        Setup {
            name: args.name.clone().unwrap_or_else(|| "Commander".into()),
            address: args.server.clone().unwrap_or_default(),
            index: args.index.clone().unwrap_or_else(index::default),
            seed: String::new(),
            speed: 1.0,
            biome: args.biome,
            watchable: true,
            typing: None,
            note: String::new(),
        }
    }

    fn field(&mut self, f: Field) -> &mut String {
        match f {
            Field::Name => &mut self.name,
            Field::Address => &mut self.address,
            Field::Seed => &mut self.seed,
        }
    }
}

type Found = (Result<Vec<ServerInfo>, String>, Option<Result<ServerInfo, String>>);

/// Servers on the index, and the one at the address typed in.
#[derive(Resource, Default)]
pub struct Servers {
    pub list: Vec<ServerInfo>,
    note: String,
    /// The address to look at besides the index.
    own: Option<String>,
    asking: Option<Mutex<Receiver<Found>>>,
    next: f32,
}

/// A match being got into.
#[derive(Resource, Default)]
pub struct Opening {
    session: Option<Mutex<Receiver<Result<Session, String>>>>,
    /// Go straight through the lobby with this side and start.
    quick: Option<(Faction, u8)>,
}

impl Opening {
    fn open(&mut self, seat: Seat, setup: &mut Setup, quick: Option<(Faction, u8)>) {
        self.session = Some(Mutex::new(open_in_background(seat, setup.name.clone(), HZ, Form::Compact)));
        self.quick = quick;
        setup.note = "Getting ready...".into();
    }

    pub fn practice(&mut self, setup: &mut Setup, seed: Option<String>, quick: Option<(Faction, u8)>) {
        // Read every time, so that changes to it show up in the next match.
        let tech = std::fs::read_to_string(assets_dir().join("data/tech.ron")).unwrap_or_else(|_| EMBEDDED.into());
        self.open(Seat::Practice { seed, biome: setup.biome, tech }, setup, quick);
    }
}

/// Start what the command line asks for, once everything is loaded.
pub fn kick_off(args: Res<Args>, mut setup: ResMut<Setup>, mut servers: ResMut<Servers>, mut opening: ResMut<Opening>) {
    if !setup.address.is_empty() {
        servers.own = Some(setup.address.clone());
    }
    if let (Some(code), Some(address)) = (&args.watch, &args.server) {
        opening.open(Seat::Watch { address: address.clone(), code: code.clone() }, &mut setup, None);
    } else if let (Some(code), Some(address)) = (&args.join, &args.server) {
        opening.open(Seat::Join { address: address.clone(), code: code.clone() }, &mut setup, None);
    } else if args.playtest.is_none() && (args.faction.is_some() || args.screenshot.is_some()) {
        opening.practice(&mut setup, args.seed.clone(), Some((args.faction.unwrap_or_default(), 0)));
    }
}

/// The match is ready to enter, or is not going to be.
pub fn receive_session(
    mut commands: Commands,
    mut opening: ResMut<Opening>,
    mut setup: ResMut<Setup>,
    args: Res<Args>,
    mut new_world: MessageWriter<NewWorld>,
) {
    let Some(rx) = &opening.session else { return };
    let result = match rx.lock().unwrap().try_recv() {
        Err(TryRecvError::Empty) => return,
        Err(TryRecvError::Disconnected) => Err("That didn't work".into()),
        Ok(r) => r,
    };
    opening.session = None;
    match result {
        Ok(mut session) => {
            setup.note.clear();
            if let Some((side, start)) = opening.quick.take() {
                session.act(Action::Choose { faction: Some(side), start: Some(start) });
                session.act(Action::Ready(true));
                if let (Some(day), Some(game)) = (args.time, session.practice()) {
                    game.day = day;
                }
            }
            info!("entered match {:?}: seed {}, {} biome", session.code, session.info.seed, session.map.biome.name());
            commands.insert_resource(Game(session));
            new_world.write(NewWorld);
        }
        Err(e) => setup.note = e,
    }
}

/// Which screen it should be, from what is going on.
pub fn set_screen(
    game: Option<Res<Game>>,
    opening: Res<Opening>,
    mut screen: ResMut<Screen>,
    mut overlay: ResMut<Overlay>,
    mut ended: Local<bool>,
) {
    let now = match &game {
        Some(g) if g.lobby.is_some() && opening.quick.is_none() => Screen::Lobby,
        Some(_) => Screen::Playing,
        None if opening.quick.is_some() => return,
        None => Screen::Menu,
    };
    if screen.set_if_neq(now) {
        *overlay = Overlay::None;
        *ended = false;
    }
    let over = game.is_some_and(|g| g.view.outcome.is_some() || matches!(g.state, State::Closed(_)));
    if over && !std::mem::replace(&mut *ended, over) {
        *overlay = Overlay::End;
    }
}

/// Keep the list of servers fresh while it is being looked at.
pub fn look_for_servers(time: Res<Time<Real>>, screen: Res<Screen>, setup: Res<Setup>, mut servers: ResMut<Servers>) {
    if *screen != Screen::Menu {
        return;
    }
    if let Some(rx) = &servers.asking {
        let Ok((listed, own)) = rx.lock().unwrap().try_recv() else { return };
        let s = servers.bypass_change_detection();
        s.asking = None;
        s.next = time.elapsed_secs() + 4.0;
        let mut note = String::new();
        let mut list = listed.unwrap_or_else(|_| {
            note = "The server list can't be reached.".into();
            vec![]
        });
        match own {
            Some(Ok(own)) => {
                // It may be on the list under another address.
                list.retain(|s| s.url != own.url && (s.name != own.name || s.matches != own.matches));
                list.insert(0, own);
            }
            Some(Err(e)) => note = e,
            None => {}
        }
        if list != servers.list || note != servers.note {
            (servers.list, servers.note) = (list, note);
        }
    } else if time.elapsed_secs() >= servers.next {
        let (tx, rx) = channel();
        let (index, own, name) = (setup.index.clone(), servers.own.clone(), setup.name.clone());
        std::thread::spawn(move || {
            let _ = tx.send((browse(&index), own.map(|url| look_up(&url, &name))));
        });
        servers.bypass_change_detection().asking = Some(Mutex::new(rx));
    }
}

/// Typing into the field that was clicked.
pub fn type_text(mut keys: MessageReader<KeyboardInput>, mut setup: ResMut<Setup>, mut actions: ResMut<UiActions>) {
    let Some(field) = setup.typing else { return keys.clear() };
    for k in keys.read().filter(|k| k.state == ButtonState::Pressed) {
        match k.key_code {
            KeyCode::Backspace => drop(setup.field(field).pop()),
            KeyCode::Escape | KeyCode::Tab => setup.typing = None,
            KeyCode::Enter | KeyCode::NumpadEnter => {
                setup.typing = None;
                match field {
                    Field::Address => actions.0.push(UiAction::Menu(Choice::Connect)),
                    Field::Seed => actions.0.push(UiAction::Menu(Choice::Generate)),
                    Field::Name => {}
                }
            }
            _ => {
                let most = match field {
                    Field::Name => 20,
                    Field::Address => 80,
                    Field::Seed => LONGEST_SEED,
                };
                let text = k.text.as_deref().unwrap_or_default();
                let to = setup.field(field);
                to.extend(text.chars().filter(|c| !c.is_control()).take(most - to.chars().count().min(most)));
            }
        }
    }
}

/// Carry out what was clicked on these pages.
#[allow(clippy::too_many_arguments)]
pub fn choose(
    mut commands: Commands,
    mut actions: ResMut<UiActions>,
    mut setup: ResMut<Setup>,
    mut servers: ResMut<Servers>,
    mut opening: ResMut<Opening>,
    mut overlay: ResMut<Overlay>,
    mut game: Option<ResMut<Game>>,
    args: Res<Args>,
    mut gone: MessageWriter<WorldGone>,
) {
    let mut chosen = vec![];
    actions.bypass_change_detection().0.retain(|a| {
        if let UiAction::Menu(c) = a {
            chosen.push(c.clone());
        }
        !matches!(a, UiAction::Menu(_))
    });
    for c in chosen {
        let busy = opening.session.is_some();
        match (c, &mut game) {
            (Choice::Close, _) => *overlay = Overlay::None,
            (Choice::NewSpeed(x), _) => setup.speed = x,
            (Choice::NewBiome(b), _) => setup.biome = b,
            (Choice::NewWatchable(w), _) => setup.watchable = w,
            (Choice::Connect, _) => {
                let to = setup.address.trim().to_string();
                servers.own = (!to.is_empty()).then_some(to);
                servers.next = 0.0;
            }
            (Choice::Practice, None) if !busy => opening.practice(&mut setup, args.seed.clone(), None),
            (Choice::Create(address), None) if !busy => {
                let (biome, speed, watchable) = (setup.biome, setup.speed, setup.watchable);
                opening.open(Seat::Create { address, seed: args.seed.clone(), biome, speed, watchable }, &mut setup, None);
            }
            (Choice::Join(address, code), None) if !busy => opening.open(Seat::Join { address, code }, &mut setup, None),
            (Choice::Watch(address, code), None) if !busy => opening.open(Seat::Watch { address, code }, &mut setup, None),
            (Choice::Generate, Some(g)) => {
                setup.typing = None;
                let seed = Some(setup.seed.trim().to_string()).filter(|s| !s.is_empty());
                g.act(Action::Map { seed, biome: None });
            }
            (Choice::RandomMap, Some(g)) => {
                setup.seed.clear();
                g.act(Action::Map { seed: None, biome: None });
            }
            (Choice::Landscape(b), Some(g)) => {
                let seed = Some(g.info.seed.clone());
                g.act(Action::Map { seed, biome: Some(b) });
            }
            (Choice::Side(f), Some(g)) => drop(g.act(Action::Choose { faction: Some(f), start: None })),
            (Choice::Start(s), Some(g)) => drop(g.act(Action::Choose { faction: None, start: Some(s) })),
            (Choice::Ready(r), Some(g)) => drop(g.act(Action::Ready(r))),
            (Choice::Speed(x), Some(g)) => drop(g.act(Action::Speed(x))),
            (Choice::Again { same_map }, Some(g)) if !busy && !g.online() => {
                let quick = (g.faction(), 0);
                let (seed, biome) = (g.info.seed.clone(), setup.biome);
                if same_map {
                    setup.biome = Some(g.info.biome);
                }
                opening.practice(&mut setup, same_map.then_some(seed), Some(quick));
                setup.biome = biome;
            }
            (Choice::Leave, Some(g)) => {
                g.act(Action::Leave);
                commands.remove_resource::<Game>();
                gone.write(WorldGone);
                servers.next = 0.0;
            }
            _ => {}
        }
    }
}

// --- pages ------------------------------------------------------------------

/// Whatever page is up.
#[derive(Component)]
pub struct Page;

/// Changes colour under the pointer.
#[derive(Component)]
pub struct MenuButton {
    base: Color,
    hover: Color,
}

const PALE: Color = Color::srgb(0.88, 0.90, 0.92);

struct Style {
    t: Theme,
}

impl Style {
    fn text(&self, p: &mut ChildSpawnerCommands, text: impl Into<String>, size: f32, color: Color) {
        p.spawn((Text::new(text), font(size), TextColor(color), Pickable::IGNORE));
    }

    fn button(&self, p: &mut ChildSpawnerCommands, label: impl Into<String>, on: bool, choice: Choice) {
        let base = if on { self.t.active } else { self.t.button };
        let mut b = p.spawn((
            MenuButton { base, hover: if on { self.t.active } else { self.t.hover } },
            Node {
                padding: UiRect::axes(px(14), px(8)),
                border: UiRect::all(px(1)),
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                border_radius: BorderRadius::all(px(self.t.corner)),
                ..default()
            },
            BackgroundColor(base),
            BorderColor::all(self.t.edge.with_alpha(if on { 1.0 } else { 0.4 })),
        ));
        b.with_children(|b| self.text(b, label, 14.0, self.t.text));
        clickable(&mut b, UiAction::Menu(choice));
    }

    fn field(&self, p: &mut ChildSpawnerCommands, field: Field, value: &str, hint: &str, typing: bool, width: f32) {
        let (text, color) = if typing {
            (format!("{value}|"), self.t.text)
        } else if value.is_empty() {
            (hint.to_string(), self.t.dim)
        } else {
            (value.to_string(), self.t.text)
        };
        p.spawn((
            Node {
                width: px(width),
                padding: UiRect::axes(px(10), px(8)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(self.t.corner)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
            BorderColor::all(if typing { self.t.accent } else { self.t.edge.with_alpha(0.4) }),
            field,
        ))
        .with_children(|b| self.text(b, text, 14.0, color))
        .observe(move |_: On<PointerClick>, mut setup: ResMut<Setup>| setup.typing = Some(field));
    }

    fn box_(&self, width: Val) -> impl Bundle + use<> {
        (
            Node {
                width,
                flex_direction: FlexDirection::Column,
                row_gap: px(11),
                padding: UiRect::all(px(20)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(self.t.corner)),
                ..default()
            },
            BackgroundColor(self.t.panel),
            BorderColor::all(self.t.edge.with_alpha(0.5)),
        )
    }
}

fn row() -> Node {
    Node { column_gap: px(8), row_gap: px(8), align_items: AlignItems::Center, flex_wrap: FlexWrap::Wrap, ..default() }
}

fn page(shade: f32) -> impl Bundle {
    (
        Page,
        GlobalZIndex(50),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: px(20),
            ..default()
        },
        BackgroundColor(Color::srgba(0.012, 0.016, 0.022, shade)),
    )
}

pub fn light_buttons(mut buttons: Query<(&MenuButton, &mut BackgroundColor, Has<Hovered>)>) {
    for (b, mut color, hovered) in &mut buttons {
        color.set_if_neq(BackgroundColor(if hovered { b.hover } else { b.base }));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_pages(
    mut commands: Commands,
    (screen, overlay): (Res<Screen>, Res<Overlay>),
    (setup, servers): (Res<Setup>, Res<Servers>),
    game: Option<Res<Game>>,
    icons: Res<Icons>,
    minimap: Res<MinimapImage>,
    old: Query<Entity, With<Page>>,
    mut lobby: Local<Option<(hexfront_sim::lobby::Lobby, State)>>,
) {
    let turned = screen.is_changed() || overlay.is_changed();
    let changed = match *screen {
        Screen::Loading => false,
        Screen::Menu => turned || setup.is_changed() || servers.is_changed(),
        Screen::Lobby => {
            let now = game.as_ref().and_then(|g| Some((g.lobby.clone()?, g.state.clone())));
            let new = now != *lobby;
            *lobby = now;
            new || turned || setup.is_changed()
        }
        Screen::Playing => turned,
    };
    if !changed {
        return;
    }
    for e in &old {
        commands.entity(e).despawn();
    }
    match (*screen, game) {
        (Screen::Menu, _) => menu_page(&mut commands, &setup, &servers),
        (Screen::Lobby, Some(g)) => lobby_page(&mut commands, &g, &setup, &icons, &minimap),
        (Screen::Playing, Some(g)) if *overlay != Overlay::None => panel(&mut commands, &g, *overlay),
        _ => {}
    }
}

/// Most matches shown for a server.
const SHOWN: usize = 4;

fn menu_page(commands: &mut Commands, setup: &Setup, servers: &Servers) {
    let s = Style { t: Faction::NeoAlliance.theme() };
    let rust = Faction::StarFederation.theme().accent;
    commands.spawn(page(1.0)).with_children(|root| {
        root.spawn((Node { align_items: AlignItems::Baseline, ..default() }, Pickable::IGNORE)).with_children(|r| {
            s.text(r, "HEX", 62.0, s.t.accent);
            s.text(r, "FRONT", 62.0, rust);
        });
        root.spawn(Node { column_gap: px(22), align_items: AlignItems::Start, ..default() }).with_children(|columns| {
            columns.spawn(s.box_(px(370))).with_children(|b| {
                s.text(b, "Your name", 12.0, s.t.dim);
                s.field(b, Field::Name, &setup.name, "Commander", setup.typing == Some(Field::Name), 328.0);
                s.text(b, "New matches: landscape", 12.0, s.t.dim);
                b.spawn(row()).with_children(|r| {
                    s.button(r, "Any", setup.biome.is_none(), Choice::NewBiome(None));
                    for biome in Biome::ALL {
                        s.button(r, biome.name(), setup.biome == Some(biome), Choice::NewBiome(Some(biome)));
                    }
                });
                s.text(b, "New matches: speed", 12.0, s.t.dim);
                b.spawn(row()).with_children(|r| {
                    for x in [0.25, 0.5, 1.0, 2.0] {
                        s.button(r, format!("{x}x"), setup.speed == x, Choice::NewSpeed(x));
                    }
                });
                s.text(b, "Slower matches give an AI opponent time to think.", 11.5, s.t.dim);
                s.text(b, "New matches: observers", 12.0, s.t.dim);
                b.spawn(row()).with_children(|r| {
                    s.button(r, "Welcome", setup.watchable, Choice::NewWatchable(true));
                    s.button(r, "Nobody may watch", !setup.watchable, Choice::NewWatchable(false));
                });
                b.spawn(Node { height: px(6), ..default() });
                s.button(b, "Practise alone", false, Choice::Practice);
            });
            columns.spawn(s.box_(px(620))).with_children(|b| {
                s.text(b, "SERVERS", 15.0, s.t.accent);
                b.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(9), min_height: px(230), ..default() }).with_children(|list| {
                    for info in servers.list.iter().take(5) {
                        list.spawn(Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(10), ..default() })
                            .with_children(|r| {
                                r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                                    s.text(c, &info.name, 15.0, s.t.text);
                                    let what = match info.matches.len() {
                                        0 => "No matches".into(),
                                        n if n > SHOWN => format!("{n} matches, of which these are the first"),
                                        1 => "1 match".into(),
                                        n => format!("{n} matches"),
                                    };
                                    s.text(c, format!("{what}  -  {}", info.url), 11.0, s.t.dim);
                                });
                                s.button(r, "New match", false, Choice::Create(info.url.clone()));
                            });
                        for m in info.matches.iter().take(SHOWN) {
                            list.spawn((
                                Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, padding: UiRect::axes(px(12), px(5)), ..default() },
                                BackgroundColor(s.t.button.with_alpha(0.55)),
                            ))
                            .with_children(|r| {
                                let who = m.players.join(" against ");
                                let who = if m.open() { format!("{who} is waiting") } else { who };
                                r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                                    s.text(c, format!("{}   {who}", m.code), 13.0, s.t.text);
                                    let state = if m.started { "being played" } else { "in the lobby" };
                                    s.text(c, format!("{state}, {} map, speed {}x", m.biome.name(), m.speed), 11.0, s.t.dim);
                                });
                                r.spawn(Node { column_gap: px(8), ..default() }).with_children(|r| {
                                    if m.watchable {
                                        s.button(r, "Watch", false, Choice::Watch(info.url.clone(), m.code.clone()));
                                    }
                                    if m.open() {
                                        s.button(r, "Join", true, Choice::Join(info.url.clone(), m.code.clone()));
                                    }
                                });
                            });
                        }
                    }
                    if servers.list.is_empty() {
                        s.text(list, if servers.note.is_empty() { "Looking for servers..." } else { &servers.note }, 13.0, s.t.dim);
                    } else if !servers.note.is_empty() {
                        s.text(list, &servers.note, 12.0, s.t.dim);
                    }
                });
                s.text(b, "A server that is not on the list", 12.0, s.t.dim);
                b.spawn(row()).with_children(|r| {
                    s.field(r, Field::Address, &setup.address, "Address, such as localhost", setup.typing == Some(Field::Address), 420.0);
                    s.button(r, "Look", false, Choice::Connect);
                });
            });
        });
        s.text(root, if setup.note.is_empty() { " " } else { &setup.note }, 15.0, rust);
    });
}

fn lobby_page(commands: &mut Commands, game: &Game, setup: &Setup, icons: &Icons, minimap: &MinimapImage) {
    const MAP: f32 = 430.0;
    let Some(lobby) = &game.lobby else { return };
    // `None` for someone who watches.
    let me = lobby.players.get(game.you as usize);
    let s = Style { t: game.faction().theme() };
    let (host, alone) = (game.you == 0, !game.online());
    commands.spawn(page(0.86)).with_children(|root| {
        let title = if alone { "PRACTICE".into() } else { format!("MATCH {}", game.code) };
        s.text(root, title, 30.0, PALE);
        root.spawn(Node { column_gap: px(22), align_items: AlignItems::Start, ..default() }).with_children(|columns| {
            columns.spawn(s.box_(Val::Auto)).with_children(|b| {
                let label = if me.is_some() { "Choose where to start" } else { "Where they start" };
                s.text(b, label, 13.0, s.t.dim);
                b.spawn((Node { width: px(MAP), height: px(MAP), ..default() }, ImageNode::new(minimap.0.clone()))).with_children(|map| {
                    let world = game.map.world_size() + 2.0;
                    for (i, h) in lobby.starts.iter().enumerate() {
                        let at = (h.to_plane() + 1.0) / world * MAP - 17.0;
                        let taken = lobby.players.iter().position(|p| p.start as usize == i);
                        let base = taken.map_or(Color::srgba(0.05, 0.06, 0.08, 0.8), |p| player_color(p as u8));
                        let mut b = map.spawn((
                            MenuButton { base, hover: if taken.is_some() { base } else { s.t.hover } },
                            Node {
                                position_type: PositionType::Absolute,
                                left: px(at.x),
                                top: px(at.y),
                                width: px(34),
                                height: px(34),
                                border: UiRect::all(px(2)),
                                border_radius: BorderRadius::MAX,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                ..default()
                            },
                            BackgroundColor(base),
                            BorderColor::all(Color::WHITE),
                        ));
                        let color = if taken.is_some() { Color::BLACK } else { Color::WHITE };
                        b.with_children(|b| s.text(b, format!("{}", i + 1), 16.0, color));
                        if me.is_some() {
                            clickable(&mut b, UiAction::Menu(Choice::Start(i as u8)));
                        }
                    }
                });
                b.spawn(row()).with_children(|r| {
                    s.text(r, "Map seed:", 13.0, s.t.dim);
                    s.text(r, &game.info.seed, 15.0, s.t.accent);
                });
                if host {
                    b.spawn(row()).with_children(|r| {
                        s.field(r, Field::Seed, &setup.seed, "Any text", setup.typing == Some(Field::Seed), 214.0);
                        s.button(r, "Generate", false, Choice::Generate);
                        s.button(r, "Random", false, Choice::RandomMap);
                    });
                    s.text(b, "The same seed always makes the same map. Capitals don't matter.", 11.5, s.t.dim);
                }
                b.spawn(row()).with_children(|r| {
                    for biome in Biome::ALL.into_iter().filter(|b| host || *b == game.info.biome) {
                        s.button(r, biome.name(), biome == game.info.biome, Choice::Landscape(biome));
                    }
                });
            });
            columns.spawn(s.box_(px(640))).with_children(|b| {
                s.text(b, if me.is_some() { "Choose your side" } else { "You are watching. The match begins when both players are ready." }, 13.0, s.t.dim);
                b.spawn(Node { column_gap: px(14), ..default() }).with_children(|r| {
                    for (f, me) in Faction::ALL.into_iter().zip(me.into_iter().cycle()) {
                        let t = f.theme();
                        let on = me.faction == f;
                        let mut card = r.spawn((
                            MenuButton { base: if on { t.button } else { t.panel }, hover: t.button },
                            Node {
                                width: px(292),
                                flex_direction: FlexDirection::Column,
                                row_gap: px(7),
                                padding: UiRect::all(px(10)),
                                border: UiRect::all(px(2)),
                                border_radius: BorderRadius::all(px(t.corner)),
                                ..default()
                            },
                            BackgroundColor(t.panel),
                            BorderColor::all(t.edge.with_alpha(if on { 1.0 } else { 0.2 })),
                        ));
                        card.with_children(|c| {
                            c.spawn((
                                Node { width: Val::Percent(100.0), aspect_ratio: Some(720.0 / 400.0), ..default() },
                                ImageNode { image: icons.of(f, "card").unwrap_or_default(), color: if on { Color::WHITE } else { Color::srgb(0.45, 0.45, 0.45) }, ..default() },
                                Pickable::IGNORE,
                            ));
                            c.spawn((Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }, Pickable::IGNORE)).with_children(|r| {
                                r.spawn(picture(icons.of(f, "emblem"), 28.0, 28.0));
                                s.text(r, f.name(), 18.0, t.accent);
                            });
                            s.text(c, f.motto(), 11.0, t.text);
                        });
                        clickable(&mut card, UiAction::Menu(Choice::Side(f)));
                    }
                });
                for (i, p) in lobby.players.iter().enumerate() {
                    b.spawn((
                        Node { align_items: AlignItems::Center, column_gap: px(12), padding: UiRect::axes(px(10), px(6)), ..default() },
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.3)),
                    ))
                    .with_children(|r| {
                        r.spawn((
                            Node { width: px(16), height: px(16), border_radius: BorderRadius::MAX, ..default() },
                            BackgroundColor(player_color(i as u8)),
                        ));
                        let you = if i == game.you as usize { " (you)" } else { "" };
                        s.text(r, format!("{}{you}", p.name), 15.0, s.t.text);
                        s.text(r, format!("{}, start {}", p.faction.name(), p.start + 1), 12.5, s.t.dim);
                        r.spawn(Node { flex_grow: 1.0, ..default() });
                        let (state, color) = match (p.connected, p.ready) {
                            (false, _) => ("CONNECTION LOST", Color::srgb(1.0, 0.42, 0.32)),
                            (_, true) => ("READY", Color::srgb(0.4, 0.95, 0.5)),
                            _ => ("choosing", s.t.dim),
                        };
                        s.text(r, state, 13.0, color);
                    });
                }
                if !lobby.watchers.is_empty() {
                    s.text(b, format!("Watching: {}", lobby.watchers.join(", ")), 13.0, s.t.dim);
                }
                if !lobby.full() {
                    s.text(b, format!("Waiting for an opponent. They can join from the list of servers, or with the code {}.", game.code), 13.0, s.t.accent);
                }
                b.spawn(row()).with_children(|r| {
                    s.text(r, "Speed", 13.0, s.t.dim);
                    if host {
                        for x in [0.25, 0.5, 1.0, 2.0, 4.0] {
                            s.button(r, format!("{x}x"), lobby.speed == x, Choice::Speed(x));
                        }
                    } else {
                        s.text(r, format!("{}x, set by {}", lobby.speed, lobby.players[0].name), 13.0, s.t.text);
                    }
                });
                if let State::Reconnecting(why) | State::Closed(why) = &game.state {
                    s.text(b, why, 14.0, Color::srgb(1.0, 0.42, 0.32));
                }
                b.spawn(Node { column_gap: px(12), margin: UiRect::top(px(6)), ..default() }).with_children(|r| {
                    if let Some(me) = me {
                        let label = match (alone, me.ready) {
                            (true, _) => "Start",
                            (_, true) => "READY. Click to take it back",
                            _ => "Ready",
                        };
                        s.button(r, label, true, Choice::Ready(!me.ready));
                    }
                    s.button(r, "Leave", false, Choice::Leave);
                });
            });
        });
    });
}

fn panel(commands: &mut Commands, game: &Game, which: Overlay) {
    let s = Style { t: game.faction().theme() };
    commands.spawn(page(0.45)).with_children(|root| {
        root.spawn(s.box_(px(460))).with_children(|b| {
            if which == Overlay::End {
                let winner = match &game.view.outcome {
                    Some(Outcome::WonBy(w)) => format!("{} WINS", game.view.players[*w as usize].name.to_uppercase()),
                    _ => String::new(),
                };
                let (title, text) = match (&game.view.outcome, &game.state) {
                    (Some(Outcome::WonBy(_)), _) => (winner.as_str(), "The other side has nothing left.".to_string()),
                    (Some(Outcome::Won), _) => ("VICTORY", "The enemy has nothing left.".to_string()),
                    (Some(Outcome::Lost), _) => ("DEFEAT", "Your last building has fallen.".to_string()),
                    (Some(Outcome::Draw), _) => ("DRAW", "Nobody has anything left.".to_string()),
                    (_, State::Closed(why)) => ("CONNECTION LOST", why.clone()),
                    _ => ("OVER", String::new()),
                };
                s.text(b, title, 34.0, s.t.accent);
                s.text(b, format!("{text} Played for {}:{:02}.", game.view.time as u32 / 60, game.view.time as u32 % 60), 14.0, s.t.text);
                s.button(b, "Back to the start screen", true, Choice::Leave);
                s.button(b, "Look around", false, Choice::Close);
                return;
            }
            s.text(b, "GAME", 24.0, s.t.accent);
            s.text(b, format!("{} map, seed: {}", game.info.biome.name(), game.info.seed), 13.0, s.t.text);
            if game.you == 0 {
                s.text(b, "Speed", 13.0, s.t.dim);
                b.spawn(row()).with_children(|r| {
                    s.button(r, "Pause", game.view.speed == 0.0, Choice::Speed(0.0));
                    for x in [0.25, 0.5, 1.0, 2.0, 4.0] {
                        s.button(r, format!("{x}x"), game.view.speed == x, Choice::Speed(x));
                    }
                });
            }
            s.button(b, "Go on", true, Choice::Close);
            if !game.online() {
                s.button(b, "New map  [F5]", false, Choice::Again { same_map: false });
                s.button(b, "Restart this map  [F6]", false, Choice::Again { same_map: true });
            }
            s.button(b, if game.online() && !game.watching() && game.view.outcome.is_none() { "Give up and leave" } else { "Leave" }, false, Choice::Leave);
        });
    });
}
