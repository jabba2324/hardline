//! What there is outside of a match: the start screen with its list of servers,
//! the lobby, and the panels for pausing and for the end. Pages are built anew
//! whenever something on them changes.

use hardline_sim::{say, texts::text};
use crate::Args;
use crate::assets::{Icons, assets_dir};
use crate::skin::{Look, Part, Skin, skin};
use crate::faction::{Faction, Theme, Themed, PLAYERS};
use crate::game::{UiAction, UiActions};
use crate::map::{Biome, LONGEST_SEED, MOST_PLAYERS, Size};
use crate::play::{Game, HZ};
use crate::show::Stage;
use crate::options::{LIMITS, Much, Options, SCALES};
use crate::sound::{Group, Volumes};
use crate::ui::{Hovered, MinimapImage, clickable, font, picture};
use crate::{World3d, WorldGone};
use crate::settings;
use bevy::clipboard::Clipboard;
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::picking::events::PointerClick;
use bevy::prelude::*;
use bevy::window::WindowCloseRequested;
use hardline_client::{Action, Form, Seat, Session, State, browse, index, lan, look_up, nearby};
use hardline_server::Host;
use hardline_sim::lobby::{COLOURS, parse_colour};
use hardline_sim::landmark::{Landmark, Mode as Goal};
use hardline_sim::proto::{Command, ServerInfo, VERSION, clean_name};
use hardline_sim::tech::{EMBEDDED, TechTree};
use hardline_sim::view::Outcome;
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

/// Which page of the start screen.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub enum Front {
    #[default]
    Title,
    Online,
    Lan,
    /// Settings for a new match on the server at this address, or hosted here.
    New(Option<String>),
    Options,
}

impl Front {
    /// Where Escape and the Back button lead.
    fn back(&self) -> Front {
        match self {
            Front::New(Some(_)) => Front::Online,
            Front::New(None) => Front::Lan,
            _ => Front::Title,
        }
    }
}

/// The server in this program, while it hosts a match.
#[derive(Resource, Default)]
pub struct Hosting(Option<Host>);

/// A panel over a match.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub enum Overlay {
    #[default]
    None,
    Pause,
    Options,
    /// The player is out, but the match goes on.
    Out,
    End,
    /// Closing the window would end the match for others too.
    Quit,
}

/// What the buttons on these pages do.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Page(Front),
    Exit,
    /// Not on the menu; for playtests.
    Practice,
    /// Host a match in this program.
    Host,
    /// Open a lobby on the server at this address.
    Create(String),
    /// Address and code.
    Join(String, String),
    Watch(String, String),
    /// Look at the server whose address was typed in.
    Connect,
    /// The war behind the start screen, on or off.
    Battle(bool),
    /// Louder, or quieter.
    Volume(Group, bool),
    /// How everything is to sound and look from now on.
    Options(Options),
    /// To another panel over the match.
    Panel(Overlay),
    NewSpeed(f32),
    /// What it takes to win.
    NewMode(Goal),
    Mode(Goal),
    NewBiome(Option<Biome>),
    /// How many can play.
    NewSeats(u8),
    Seats(u8),
    Team(u8),
    /// Whether AI players are kept out.
    NewHumans(bool),
    Humans(bool),
    /// Whether others may watch.
    NewWatchable(bool),
    /// A map from the seed typed in, or a random one if there is none.
    Generate,
    RandomMap,
    Landscape(Biome),
    Side(Faction),
    Start(u8),
    Colour(u8),
    Ready(bool),
    Reveal(bool),
    /// Put this on the clipboard.
    Copy(String),
    Speed(f32),
    /// Lose, and stay to see the rest.
    GiveUp,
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
    humans: bool,
    seats: u8,
    mode: Goal,
    typing: Option<Field>,
    /// Why the last attempt failed, or what is going on.
    pub note: String,
}

impl Setup {
    pub fn new(args: &Args) -> Setup {
        Setup {
            name: args.name.clone().unwrap_or_else(|| text("main_menu.commander").into()),
            address: args.server.clone().unwrap_or_default(),
            index: args.index.clone().unwrap_or_else(index::default),
            seed: String::new(),
            speed: 1.0,
            biome: args.biome,
            watchable: true,
            humans: false,
            seats: args.players.clamp(2, MOST_PLAYERS),
            mode: args.mode,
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
    asked: bool,
    asking: Option<Mutex<Receiver<Found>>>,
    next: f32,
}

/// A way into a match, and the server that runs it if that is in here.
type Opened = (Session, Option<Host>);

/// A match being got into.
#[derive(Resource, Default)]
pub struct Opening {
    session: Option<Mutex<Receiver<Result<Opened, String>>>>,
    /// Go straight through the lobby with this side and start.
    quick: Option<(Faction, u8)>,
}

impl Opening {
    /// On the way into a match.
    pub fn busy(&self) -> bool {
        self.session.is_some() || self.quick.is_some()
    }

    fn open(&mut self, seat: Seat, setup: &mut Setup, quick: Option<(Faction, u8)>) {
        let name = setup.name.clone();
        self.begin(move || Ok((Session::open(seat, &name, HZ, Form::Compact)?, None)), setup, quick);
    }

    fn begin(&mut self, open: impl FnOnce() -> Result<Opened, String> + Send + 'static, setup: &mut Setup, quick: Option<(Faction, u8)>) {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(open());
        });
        self.session = Some(Mutex::new(rx));
        self.quick = quick;
        setup.note = text("main_menu.getting_ready").into();
    }

    /// Start a server in here and open a lobby on it.
    fn host(&mut self, setup: &mut Setup, seed: Option<String>) {
        let (name, biome, speed, watchable, seats, mode, humans) = (setup.name.clone(), setup.biome, setup.speed, setup.watchable, setup.seats, setup.mode, setup.humans);
        let open = move || {
            let host = Host::start(say!("main_menu.game_of", name = clean_name(&name)), tech_file())?;
            let seat = Seat::Create { address: host.address(), seed, biome, speed, watchable, seats, mode, humans };
            Ok((Session::open(seat, &name, HZ, Form::Compact)?, Some(host)))
        };
        self.begin(open, setup, None);
    }

    pub fn practice(&mut self, setup: &mut Setup, seed: Option<String>, quick: Option<(Faction, u8)>) {
        self.open(Seat::Practice { seed, biome: setup.biome, tech: tech_file() }, setup, quick);
    }
}

/// Read every time, so that changes to it show up in the next match.
pub fn tech_file() -> String {
    let text = std::fs::read_to_string(assets_dir().join("data/tech.ron")).unwrap_or_else(|_| EMBEDDED.into());
    if let Err(e) = TechTree::parse(&text) {
        warn!("tech.ron can't be used, so the one built in is: {e}");
        return EMBEDDED.into();
    }
    text
}

/// Start what the command line asks for, once everything is loaded.
pub fn kick_off(args: Res<Args>, mut front: ResMut<Front>, mut setup: ResMut<Setup>, mut servers: ResMut<Servers>, mut opening: ResMut<Opening>) {
    if !setup.address.is_empty() {
        servers.own = Some(setup.address.clone());
        *front = Front::Online;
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
    mut hosting: ResMut<Hosting>,
    args: Res<Args>,
) {
    let Some(rx) = &opening.session else { return };
    let result = match rx.lock().unwrap().try_recv() {
        Err(TryRecvError::Empty) => return,
        Err(TryRecvError::Disconnected) => Err(text("main_menu.didnt_work").into()),
        Ok(r) => r,
    };
    opening.session = None;
    match result {
        Ok((mut session, host)) => {
            hosting.0 = host;
            setup.note.clear();
            // The same colour as last time, if nobody else has it.
            let used = |c: u8| session.lobby.as_ref().is_none_or(|l| l.players.iter().any(|p| p.colour == c));
            let own = settings::get("colour").and_then(|c| parse_colour(&c)).filter(|c| args.playtest.is_none() && !session.watching() && !used(*c));
            if own.is_some() {
                session.act(Action::Choose { faction: None, start: None, colour: own, team: None });
            }
            if let Some((side, start)) = opening.quick.take() {
                session.act(Action::Choose { faction: Some(side), start: Some(start), colour: None, team: None });
                session.act(Action::Ready(true));
                if let (Some(day), Some(game)) = (args.time, session.practice()) {
                    game.day = day;
                }
            }
            info!("entered match {:?}: seed {}, {} biome", session.code, session.info.seed, session.map.biome.name());
            commands.insert_resource(Game(session));
            commands.insert_resource(World3d::None);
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
    (mut ended, mut lost): (Local<bool>, Local<bool>),
) {
    let now = match &game {
        Some(g) if g.is_show() => Screen::Menu,
        Some(g) if g.lobby.is_some() && opening.quick.is_none() => Screen::Lobby,
        Some(_) => Screen::Playing,
        None if opening.quick.is_some() => return,
        None => Screen::Menu,
    };
    if screen.set_if_neq(now) {
        *overlay = Overlay::None;
        (*ended, *lost) = (false, false);
    }
    // Out, while others play on.
    let out = game.as_ref().is_some_and(|g| g.view.outcome.is_none() && g.view.players.get(g.you as usize).is_some_and(|p| p.out));
    if out && !std::mem::replace(&mut *lost, out) {
        *overlay = Overlay::Out;
    }
    let over = game.is_some_and(|g| g.view.outcome.is_some() || matches!(g.state, State::Closed(_)));
    if over && !std::mem::replace(&mut *ended, over) {
        *overlay = Overlay::End;
    }
}

/// Keep the list of servers fresh while it is being looked at.
pub fn look_for_servers(time: Res<Time<Real>>, screen: Res<Screen>, front: Res<Front>, setup: Res<Setup>, mut servers: ResMut<Servers>) {
    if *screen != Screen::Menu || !matches!(*front, Front::Online | Front::Lan) {
        return;
    }
    let local = *front == Front::Lan;
    if let Some(rx) = &servers.asking {
        let Ok((listed, own)) = rx.lock().unwrap().try_recv() else { return };
        let s = servers.bypass_change_detection();
        s.asking = None;
        s.next = time.elapsed_secs() + if local { 1.5 } else { 4.0 };
        let mut note = String::new();
        let mut list = listed.unwrap_or_else(|_| {
            note = if local { text("main_menu.cant_look_for_games") } else { text("main_menu.server_list_cant_be") }.into();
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
        if list != servers.list || note != servers.note || !servers.asked {
            (servers.list, servers.note, servers.asked) = (list, note, true);
        }
    } else if time.elapsed_secs() >= servers.next {
        let (tx, rx) = channel();
        let (index, own, name) = (setup.index.clone(), servers.own.clone(), setup.name.clone());
        std::thread::spawn(move || {
            let all = if local { nearby() } else { browse(&index) };
            let _ = tx.send((all, own.map(|url| look_up(&url, &name))));
        });
        servers.bypass_change_detection().asking = Some(Mutex::new(rx));
    }
}

/// Escape leads back to the page before. Comes before `type_text`, where it only
/// ends the typing.
pub fn go_back(keys: Res<ButtonInput<KeyCode>>, screen: Res<Screen>, front: Res<Front>, setup: Res<Setup>, mut actions: ResMut<UiActions>) {
    if *screen == Screen::Menu && setup.typing.is_none() && *front != Front::Title && keys.just_pressed(KeyCode::Escape) {
        actions.0.push(UiAction::Menu(Choice::Page(front.back())));
    }
}

/// Would others lose their match if this program ended?
fn has_company(game: &Session, hosting: &Hosting) -> bool {
    let players = game.lobby.as_ref().map_or(game.view.players.len(), |l| l.players.len());
    hosting.0.is_some() && players > 1 && game.view.outcome.is_none()
}

/// The window is to be closed. Asks first if that would end a match for others.
pub fn close_window(
    mut asked: MessageReader<WindowCloseRequested>,
    game: Option<Res<Game>>,
    hosting: Res<Hosting>,
    mut overlay: ResMut<Overlay>,
    mut actions: ResMut<UiActions>,
) {
    if asked.read().count() == 0 {
        return;
    }
    // Asking twice is an answer.
    if *overlay != Overlay::Quit && game.is_some_and(|g| has_company(&g, &hosting)) {
        *overlay = Overlay::Quit;
    } else {
        actions.0.push(UiAction::Menu(Choice::Exit));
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
    (mut front, mut hosting, mut clipboard): (ResMut<Front>, ResMut<Hosting>, ResMut<Clipboard>),
    (mut stage, mut volumes, mut options, mut gone, mut exit): (ResMut<Stage>, ResMut<Volumes>, ResMut<Options>, MessageWriter<WorldGone>, MessageWriter<AppExit>),
) {
    let mut chosen = vec![];
    actions.bypass_change_detection().0.retain(|a| {
        if let UiAction::Menu(c) = a {
            chosen.push(c.clone());
        }
        !matches!(a, UiAction::Menu(_))
    });
    // Whatever is chosen, it isn't about the war behind the menu.
    game.take_if(|g| g.is_show());
    for c in chosen {
        let busy = opening.session.is_some();
        match (c, &mut game) {
            (Choice::Close, _) => *overlay = Overlay::None,
            (Choice::Panel(to), _) => *overlay = to,
            (Choice::Options(o), _) => {
                *options = o;
                if args.playtest.is_none() {
                    o.save();
                }
            }
            (Choice::Page(to), None) if !busy => {
                setup.typing = None;
                setup.note.clear();
                // The one list is not to show up on the page of the other.
                *servers = Servers { own: servers.own.take(), ..default() };
                *front = to;
            }
            (Choice::Exit, game) => {
                if let Some(g) = game {
                    g.act(Action::Leave);
                }
                // Tells those still there, before this program is gone.
                drop(hosting.0.take());
                exit.write(AppExit::Success);
            }
            (Choice::Battle(on), _) => stage.switch(on),
            (Choice::Volume(what, up), _) => volumes.turn(what, up, args.playtest.is_none()),
            (Choice::NewSpeed(x), _) => setup.speed = x,
            (Choice::NewBiome(b), _) => setup.biome = b,
            (Choice::NewWatchable(w), _) => setup.watchable = w,
            (Choice::NewHumans(on), _) => setup.humans = on,
            (Choice::Humans(on), Some(g)) => drop(g.act(Action::Humans(on))),
            (Choice::NewSeats(n), _) => setup.seats = n,
            (Choice::NewMode(m), _) => setup.mode = m,
            (Choice::Mode(m), Some(g)) => drop(g.act(Action::Mode(m))),
            (Choice::Connect, _) => {
                let to = setup.address.trim().to_string();
                servers.own = (!to.is_empty()).then_some(to);
                servers.next = 0.0;
            }
            (Choice::Practice, None) if !busy => opening.practice(&mut setup, args.seed.clone(), None),
            (Choice::Create(address), None) if !busy => {
                let (biome, speed, watchable, seats, mode, humans) = (setup.biome, setup.speed, setup.watchable, setup.seats, setup.mode, setup.humans);
                opening.open(Seat::Create { address, seed: args.seed.clone(), biome, speed, watchable, seats, mode, humans }, &mut setup, None);
                *front = front.back();
            }
            (Choice::Host, None) if !busy => {
                opening.host(&mut setup, args.seed.clone());
                *front = Front::Lan;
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
            (Choice::Side(f), Some(g)) => drop(g.act(Action::Choose { faction: Some(f), start: None, colour: None, team: None })),
            (Choice::Start(s), Some(g)) => drop(g.act(Action::Choose { faction: None, start: Some(s), colour: None, team: None })),
            (Choice::Colour(c), Some(g)) => {
                if args.playtest.is_none() {
                    settings::set("colour", COLOURS[c as usize % COLOURS.len()]);
                }
                g.act(Action::Choose { faction: None, start: None, colour: Some(c), team: None });
            }
            (Choice::Team(t), Some(g)) => drop(g.act(Action::Choose { faction: None, start: None, colour: None, team: Some(t) })),
            (Choice::Seats(n), Some(g)) => {
                setup.seats = n;
                g.act(Action::Seats(n));
            }
            (Choice::GiveUp, Some(g)) => {
                g.order(Command::Surrender);
                *overlay = Overlay::None;
            }
            (Choice::Ready(r), Some(g)) => drop(g.act(Action::Ready(r))),
            (Choice::Reveal(on), Some(g)) => drop(g.act(Action::Reveal(on))),
            (Choice::Copy(what), _) => {
                setup.note = match clipboard.set_text(what) {
                    Ok(_) => text("lobby.copied").into(),
                    Err(e) => say!("lobby.cant_copy", e: "?" = e),
                }
            }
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
                if let Some(host) = hosting.0.take() {
                    // It says goodbye first; nobody has to wait for that.
                    std::thread::spawn(move || drop(host));
                }
                setup.note.clear();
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

/// The same for one that is a plate. Those that are `on` stay pressed.
#[derive(Component)]
pub struct PlateButton {
    on: bool,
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
        let mut b = p.spawn((
            PlateButton { on },
            Node {
                padding: UiRect::axes(px(14), px(8)),
                border: UiRect::all(px(1)),
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                border_radius: BorderRadius::all(px(self.t.corner)),
                ..default()
            },
            skin(self.t.side, Part::Button, 1.0),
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
            skin(self.t.side, Part::Field, 1.0),
            BorderColor::all(if typing { self.t.accent } else { Color::NONE }),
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
            skin(self.t.side, Part::Panel, 1.0),
        )
    }
}

fn row() -> Node {
    Node { column_gap: px(8), row_gap: px(8), align_items: AlignItems::Center, flex_wrap: FlexWrap::Wrap, ..default() }
}

/// Room between what is on the left and what is on the right.
fn apart() -> Node {
    Node { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: px(10), ..default() }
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

pub fn light_buttons(mut buttons: Query<(&MenuButton, &mut BackgroundColor, Has<Hovered>)>, mut plates: Query<(&PlateButton, &mut Skin, Has<Hovered>)>) {
    for (b, mut skin, hovered) in &mut plates {
        let look = if b.on { Look::Pressed } else if hovered { Look::Hover } else { Look::Normal };
        if skin.look != look {
            skin.look = look;
        }
    }
    for (b, mut color, hovered) in &mut buttons {
        color.set_if_neq(BackgroundColor(if hovered { b.hover } else { b.base }));
    }
}

#[allow(clippy::too_many_arguments)]
pub fn build_pages(
    mut commands: Commands,
    (screen, overlay): (Res<Screen>, Res<Overlay>),
    (front, setup, servers, hosting, stage, volumes, options): (Res<Front>, Res<Setup>, Res<Servers>, Res<Hosting>, Res<Stage>, Res<Volumes>, Res<Options>),
    mut battle: Local<bool>,
    game: Option<Res<Game>>,
    icons: Res<Icons>,
    minimap: Res<MinimapImage>,
    old: Query<Entity, With<Page>>,
    mut lobby: Local<Option<(hardline_sim::lobby::Lobby, State)>>,
) {
    let turned = screen.is_changed() || volumes.is_changed() || options.is_changed() || overlay.is_changed() || std::mem::replace(&mut *battle, stage.on) != stage.on;
    let changed = match *screen {
        Screen::Loading => false,
        Screen::Menu => turned || front.is_changed() || setup.is_changed() || servers.is_changed(),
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
    let chosen = Chosen { options: *options, volumes: *volumes, battle: stage.on };
    match (*screen, game) {
        (Screen::Menu, _) => start_page(&mut commands, &front, &setup, &servers, &chosen),
        (Screen::Lobby, Some(g)) => {
            lobby_page(&mut commands, &g, &setup, &hosting, &icons, &minimap);
            if *overlay == Overlay::Quit {
                panel(&mut commands, &g, *overlay, &hosting, &chosen);
            }
        }
        (Screen::Playing, Some(g)) if *overlay != Overlay::None => panel(&mut commands, &g, *overlay, &hosting, &chosen),
        _ => {}
    }
}

/// Most matches shown for a server.
const SHOWN: usize = 4;

fn start_page(commands: &mut Commands, front: &Front, setup: &Setup, servers: &Servers, chosen: &Chosen) {
    let s = Style { t: Faction::NeoAlliance.theme() };
    let rust = Faction::StarFederation.theme().accent;
    if *front == Front::Title {
        return title_page(commands, &s, rust, &setup.note);
    }
    commands.spawn(page(0.62)).with_children(|root| {
        root.spawn(Node::default()).with_children(|r| name(r, &s, rust, 62.0));
        match front {
            Front::New(at) => new_page(root, &s, at.as_deref(), setup),
            Front::Options => options_page(root, &s, chosen, true, Choice::Page(Front::Title)),
            _ => servers_page(root, &s, *front == Front::Lan, setup, servers),
        }
        s.text(root, if setup.note.is_empty() { " " } else { &setup.note }, 15.0, rust);
    });
}

/// The name of the game, over a hard line between the two sides.
fn name(root: &mut ChildSpawnerCommands, s: &Style, rust: Color, size: f32) {
    root.spawn((Node { flex_direction: FlexDirection::Column, align_self: AlignSelf::FlexStart, row_gap: px(size * 0.06), ..default() }, Pickable::IGNORE)).with_children(|c| {
        c.spawn((Node { align_items: AlignItems::Baseline, column_gap: px(size * 0.08), ..default() }, Pickable::IGNORE)).with_children(|r| {
            s.text(r, "HARD", size, PALE);
            s.text(r, "LINE", size, rust);
        });
        c.spawn((Node { height: px((size * 0.05).max(2.0)), ..default() }, Pickable::IGNORE)).with_children(|r| {
            for color in [s.t.accent, rust] {
                r.spawn((Node { flex_grow: 1.0, height: Val::Percent(100.0), ..default() }, BackgroundColor(color), Pickable::IGNORE));
            }
        });
    });
}

/// On the left, with a view of the war beside it.
fn title_page(commands: &mut Commands, s: &Style, rust: Color, note: &str) {
    let dark = |a: f32| Color::srgba(0.012, 0.016, 0.022, a);
    let strip = (
        Page,
        GlobalZIndex(50),
        Node {
            position_type: PositionType::Absolute,
            width: px(860),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            padding: UiRect { left: px(96), ..default() },
            row_gap: px(16),
            ..default()
        },
        BackgroundGradient::from(LinearGradient::to_right(vec![
            ColorStop::percent(dark(0.93), 0.0),
            ColorStop::percent(dark(0.84), 45.0),
            ColorStop::percent(dark(0.0), 100.0),
        ])),
        Pickable::IGNORE,
    );
    commands.spawn(strip).with_children(|root| {
        name(root, s, rust, 104.0);
        root.spawn(Node { height: px(14), ..default() });
        title_items(root, s);
        s.text(root, if note.is_empty() { " " } else { note }, 15.0, rust);
        root.spawn(Node { position_type: PositionType::Absolute, left: px(96), bottom: px(28), align_items: AlignItems::Center, column_gap: px(16), ..default() })
            .with_children(|r| {
                s.text(r, say!("main_menu.version", version = env!("CARGO_PKG_VERSION")), 12.0, s.t.dim);
            });
    });
}

/// What the options page shows.
struct Chosen {
    options: Options,
    volumes: Volumes,
    battle: bool,
}

/// Sound on the left, and the picture on the right.
fn options_page(root: &mut ChildSpawnerCommands, s: &Style, chosen: &Chosen, title: bool, back: Choice) {
    let o = chosen.options;
    let line = |p: &mut ChildSpawnerCommands, name: &str, buttons: &[(&str, bool, Choice)]| {
        p.spawn(row()).with_children(|r| {
            r.spawn(Node { width: px(132), ..default() }).with_children(|r| s.text(r, name, 13.0, s.t.dim));
            for (label, on, choice) in buttons {
                s.button(r, *label, *on, choice.clone());
            }
        });
    };
    let loud = |p: &mut ChildSpawnerCommands, name: &str, v: u8, turn: [Choice; 2]| {
        let [down, up] = turn;
        p.spawn(row()).with_children(|r| {
            r.spawn(Node { width: px(132), ..default() }).with_children(|r| s.text(r, name, 13.0, s.t.dim));
            s.button(r, "-", false, down);
            r.spawn(Node { width: px(48), justify_content: JustifyContent::Center, ..default() }).with_children(|r| s.text(r, if v == 0 { text("words.off").into() } else { format!("{v}%") }, 14.0, s.t.text));
            s.button(r, "+", false, up);
        });
    };
    let set = |to: Options| Choice::Options(to);
    let switch = |on: bool, to: [Options; 2]| [(text("options.on"), on, set(to[0])), (text("options.off"), !on, set(to[1]))];
    let levels = |now: Much, lowest: &'static str, to: &dyn Fn(Much) -> Options| Much::ALL.map(|m| ([lowest, text("options.medium"), text("options.high")][m as usize], now == m, set(to(m))));
    root.spawn(Node { column_gap: px(16), align_items: AlignItems::FlexStart, ..default() }).with_children(|sides| {
        sides.spawn(s.box_(px(370))).with_children(|b| {
            s.text(b, text("options.sound_title"), 15.0, s.t.accent);
            loud(b, text("options.everything"), o.volume, [set(o.louder(false)), set(o.louder(true))]);
            for g in Group::ALL {
                loud(b, g.title(), chosen.volumes.0[g as usize], [Choice::Volume(g, false), Choice::Volume(g, true)]);
            }
            line(b, text("options.mute"), &switch(o.mute, [Options { mute: true, ..o }, Options { mute: false, ..o }]));
            line(b, text("options.background"), &switch(o.behind, [Options { behind: true, ..o }, Options { behind: false, ..o }]));
            s.text(b, text("options.whether_hear_game_while"), 12.0, s.t.dim);
            s.button(b, text("main_menu.back"), true, back);
        });
        sides.spawn(s.box_(px(640))).with_children(|b| {
            s.text(b, text("options.graphics_title"), 15.0, s.t.accent);
            let quality = o.quality();
            let mut all: Vec<_> = Much::ALL.map(|q| ([text("options.low"), text("options.medium"), text("options.high")][q as usize], quality == Some(q), set(o.of_quality(q)))).into();
            if quality.is_none() {
                all.push((text("options.custom"), true, set(o)));
            }
            line(b, text("options.quality"), &all);
            line(b, text("options.shadows"), &levels(o.shadows, text("options.off"), &|m| Options { shadows: m, ..o }));
            line(b, text("options.anti_aliasing"), &levels(o.smooth, text("options.off"), &|m| Options { smooth: m, ..o }));
            line(b, text("options.effects"), &levels(o.effects, text("options.low"), &|m| Options { effects: m, ..o }));
            let scales = SCALES.map(|x| (format!("{x}%"), x));
            line(b, text("options.render_scale"), &scales.each_ref().map(|(name, x)| (name.as_str(), o.scale == *x, set(Options { scale: *x, ..o }))));
            s.text(b, text("options.smaller_scale_draws_world"), 12.0, s.t.dim);
            line(b, text("options.display"), &[(text("options.window"), !o.full_screen, set(Options { full_screen: false, ..o })), (text("options.full_screen"), o.full_screen, set(Options { full_screen: true, ..o }))]);
            line(b, text("options.v_sync"), &switch(o.vsync, [Options { vsync: true, ..o }, Options { vsync: false, ..o }]));
            let limits = LIMITS.map(|x| (if x == 0 { text("options.none").into() } else { x.to_string() }, x));
            line(b, text("options.frame_limit"), &limits.each_ref().map(|(name, x)| (name.as_str(), o.limit == *x, set(Options { limit: *x, ..o }))));
            line(b, text("options.show_fps"), &switch(o.rate, [Options { rate: true, ..o }, Options { rate: false, ..o }]));
            if title {
                line(b, text("options.title_battle"), &[(text("options.on"), chosen.battle, Choice::Battle(true)), (text("options.off"), !chosen.battle, Choice::Battle(false))]);
            }
        });
    });
}

fn title_items(root: &mut ChildSpawnerCommands, s: &Style) {
    let mut item = |label: &str, about: &str, choice: Choice| {
        let mut b = root.spawn((
            PlateButton { on: false },
            Node {
                width: px(380),
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                padding: UiRect::axes(px(20), px(13)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(s.t.corner)),
                ..default()
            },
            skin(s.t.side, Part::Button, 1.0),
        ));
        b.with_children(|b| {
            s.text(b, label, 21.0, s.t.text);
            if !about.is_empty() {
                s.text(b, about, 12.0, s.t.dim);
            }
        });
        clickable(&mut b, UiAction::Menu(choice));
    };
    item(text("main_menu.online_play"), text("main_menu.matches_servers"), Choice::Page(Front::Online));
    item(text("main_menu.lan_skirmish"), text("main_menu.host_match_alone_or"), Choice::Page(Front::Lan));
    item(text("main_menu.options"), text("main_menu.sound_graphics"), Choice::Page(Front::Options));
    item(text("main_menu.exit"), "", Choice::Exit);
}

/// What a new match is to be like.
fn new_page(root: &mut ChildSpawnerCommands, s: &Style, at: Option<&str>, setup: &Setup) {
    root.spawn(s.box_(px(560))).with_children(|b| {
        s.text(b, text("main_menu.new_match"), 15.0, s.t.accent);
        s.text(b, text("main_menu.landscape"), 12.0, s.t.dim);
        b.spawn(row()).with_children(|r| {
            s.button(r, text("main_menu.any"), setup.biome.is_none(), Choice::NewBiome(None));
            for biome in Biome::ALL {
                s.button(r, biome.title(), setup.biome == Some(biome), Choice::NewBiome(Some(biome)));
            }
        });
        s.text(b, text("main_menu.to_win"), 12.0, s.t.dim);
        b.spawn(row()).with_children(|r| {
            for m in Goal::ALL {
                s.button(r, m.name(), setup.mode == m, Choice::NewMode(m));
            }
            s.text(r, setup.mode.about(), 12.0, s.t.dim);
        });
        s.text(b, text("main_menu.players_about"), 12.0, s.t.dim);
        b.spawn(row()).with_children(|r| {
            for n in 2..=MOST_PLAYERS {
                s.button(r, n.to_string(), setup.seats == n, Choice::NewSeats(n));
            }
        });
        s.text(b, text("main_menu.who_can_play_ai"), 12.0, s.t.dim);
        b.spawn(row()).with_children(|r| {
            s.button(r, text("lobby.everybody"), !setup.humans, Choice::NewHumans(false));
            s.button(r, text("lobby.humans_only"), setup.humans, Choice::NewHumans(true));
        });
        s.text(b, text("main_menu.speed_slower_matches_give"), 12.0, s.t.dim);
        b.spawn(row()).with_children(|r| {
            for x in [0.25, 0.5, 1.0, 2.0] {
                s.button(r, format!("{x}x"), setup.speed == x, Choice::NewSpeed(x));
            }
        });
        s.text(b, text("main_menu.observers"), 12.0, s.t.dim);
        b.spawn(row()).with_children(|r| {
            s.button(r, text("main_menu.welcome"), setup.watchable, Choice::NewWatchable(true));
            s.button(r, text("main_menu.nobody_may_watch"), !setup.watchable, Choice::NewWatchable(false));
        });
        s.text(b, text("main_menu.choose_map_side_where"), 12.0, s.t.dim);
        b.spawn(Node { margin: UiRect::top(px(8)), ..apart() }).with_children(|r| {
            s.button(r, text("main_menu.back"), false, Choice::Page(if at.is_some() { Front::Online } else { Front::Lan }));
            s.button(r, text("main_menu.open_lobby"), true, at.map_or(Choice::Host, |a| Choice::Create(a.into())));
        });
    });
}

fn servers_page(root: &mut ChildSpawnerCommands, s: &Style, local: bool, setup: &Setup, servers: &Servers) {
    root.spawn(s.box_(px(700))).with_children(|b| {
        b.spawn(apart()).with_children(|r| {
            s.text(r, if local { text("main_menu.games_network") } else { text("main_menu.servers") }, 15.0, s.t.accent);
            r.spawn(row()).with_children(|r| {
                s.text(r, text("main_menu.name"), 12.0, s.t.dim);
                s.field(r, Field::Name, &setup.name, text("main_menu.commander"), setup.typing == Some(Field::Name), 220.0);
            });
        });
        b.spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(9), min_height: px(230), ..default() }).with_children(|list| {
            for info in servers.list.iter().take(5) {
                server_row(list, s, info, local);
            }
            let text = match (servers.note.as_str(), local) {
                (note, _) if !note.is_empty() => note,
                _ if !servers.list.is_empty() => "",
                (_, true) if servers.asked => text("main_menu.nobody_hosting_game_right"),
                (_, false) if servers.asked => text("main_menu.there_are_no_servers"),
                (_, true) => text("main_menu.looking_for_games"),
                _ => text("main_menu.looking_for_servers"),
            };
            s.text(list, text, 13.0, s.t.dim);
        });
        s.text(b, if local { text("main_menu.game_doesnt_show_up") } else { text("main_menu.server_not_list") }, 12.0, s.t.dim);
        b.spawn(row()).with_children(|r| {
            let hint = if local { text("main_menu.address_lan") } else { text("main_menu.address_online") };
            s.field(r, Field::Address, &setup.address, hint, setup.typing == Some(Field::Address), 420.0);
            s.button(r, text("main_menu.look"), false, Choice::Connect);
        });
        b.spawn(Node { margin: UiRect::top(px(8)), ..apart() }).with_children(|r| {
            s.button(r, text("main_menu.back"), false, Choice::Page(Front::Title));
            if local {
                s.button(r, text("main_menu.host_game"), true, Choice::Page(Front::New(None)));
            }
        });
    });
}

/// A server and its matches.
fn server_row(list: &mut ChildSpawnerCommands, s: &Style, info: &ServerInfo, local: bool) {
    let ours = info.version == VERSION;
    list.spawn(apart()).with_children(|r| {
        r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
            s.text(c, &info.name, 15.0, s.t.text);
            let what = match info.matches.len() {
                _ if !ours => text("main_menu.another_version_hardline").into(),
                0 => text("main_menu.no_matches").into(),
                n if n > SHOWN => say!("main_menu.matches_which_these_are", n = n),
                1 => text("main_menu.one_match").into(),
                n => say!("main_menu.matches", n = n),
            };
            s.text(c, format!("{what}  -  {}", info.url), 11.0, s.t.dim);
        });
        // Those in somebody's game are for the match they opened.
        if ours && (!local || info.matches.is_empty()) {
            s.button(r, text("main_menu.new_match_button"), false, Choice::Page(Front::New(Some(info.url.clone()))));
        }
    });
    for m in info.matches.iter().filter(|_| ours).take(SHOWN) {
        list.spawn((Node { padding: UiRect::axes(px(12), px(5)), ..apart() }, BackgroundColor(s.t.button.with_alpha(0.55)))).with_children(|r| {
            let mut who = m.players.join(if m.teams { ", " } else { text("words.against") });
            // There is only so much room.
            if who.chars().count() > 46 {
                who = who.chars().take(44).chain("...".chars()).collect();
            }
            r.spawn(Node { flex_direction: FlexDirection::Column, ..default() }).with_children(|c| {
                s.text(c, format!("{}   {who}", m.code), 13.0, s.t.text);
                let state = if m.started { text("main_menu.being_played") } else { text("main_menu.lobby") };
                s.text(c, say!("main_menu.match_line", state = state, mode = m.mode.title(), players = m.players.len(), seats = m.seats, teams = if m.teams { text("main_menu.teams") } else { "" }, humans = if m.humans { text("main_menu.for_humans_only") } else { "" }, biome = m.biome.name(), speed = m.speed), 11.0, s.t.dim);
            });
            r.spawn(Node { column_gap: px(8), ..default() }).with_children(|r| {
                if m.watchable {
                    s.button(r, text("main_menu.watch"), false, Choice::Watch(info.url.clone(), m.code.clone()));
                }
                if m.open() {
                    s.button(r, text("main_menu.join"), true, Choice::Join(info.url.clone(), m.code.clone()));
                }
            });
        });
    }
}

/// How an AI gets into the match.
struct Invitation {
    /// For anyone in a terminal.
    join: String,
    /// What to say to a language model.
    ask: String,
    /// Starts the example bot, if it came along.
    bot: Option<String>,
}

fn invitation(game: &Session, hosting: &Hosting) -> Option<Invitation> {
    let at = match &hosting.0 {
        Some(h) => format!("{}:{}", lan::address(), h.port),
        None => game.address()?.to_string(),
    };
    let exe = std::env::current_exe().ok();
    let beside = |name: &str| exe.as_ref().and_then(|p| Some(p.parent()?.join(name))).filter(|p| p.is_file());
    let in_app = |name: &str| exe.as_ref().and_then(|p| Some(p.parent()?.parent()?.join("Resources").join(name))).filter(|p| p.is_file());
    let quoted = |p: std::path::PathBuf| {
        let p = p.to_string_lossy().into_owned();
        if p.contains(' ') { format!("\"{p}\"") } else { p }
    };
    let cli = beside("hardline-cli").map_or("hardline-cli".into(), quoted);
    let bot = beside("bot.py").or_else(|| in_app("bot.py")).or_else(|| assets_dir().parent().map(|p| p.join("bots/bot.py")).filter(|p| p.is_file()));
    // On Windows they run in WSL, from an archive of their own.
    let bot = bot.or_else(|| cfg!(windows).then(|| "bot.py".into()));
    let bot = bot.map(|p| format!("python3 {} {} --server {at} --level normal", quoted(p), game.code));
    let guide = beside("PLAYING.md").or_else(|| in_app("PLAYING.md"));
    let guide = guide.map(|p| say!("lobby.guide", file = p.display())).unwrap_or_default();
    let join = format!("{cli} join {} --server {at} --name AI", game.code);
    let ask = say!("lobby.play_match_hardline_against", cli = cli, guide = guide, join = join);
    Some(Invitation { join, ask, bot })
}

fn lobby_page(commands: &mut Commands, game: &Game, setup: &Setup, hosting: &Hosting, icons: &Icons, minimap: &MinimapImage) {
    const MAP: f32 = 430.0;
    let Some(lobby) = &game.lobby else { return };
    // `None` for someone who watches.
    let me = lobby.players.get(game.you as usize);
    let s = Style { t: game.faction().theme() };
    let (host, alone) = (game.you == 0, lobby.alone());
    commands.spawn(page(0.86)).with_children(|root| {
        let title = if game.online() { say!("lobby.match", code = game.code) } else { text("lobby.practice").into() };
        s.text(root, title, 30.0, PALE);
        root.spawn(Node { column_gap: px(22), align_items: AlignItems::Start, ..default() }).with_children(|columns| {
            columns.spawn(s.box_(Val::Auto)).with_children(|b| {
                let label = if me.is_some() { text("lobby.choose_where_start") } else { text("lobby.where_they_start") };
                s.text(b, label, 13.0, s.t.dim);
                b.spawn((Node { width: px(MAP), height: px(MAP), ..default() }, ImageNode::new(minimap.0.clone()))).with_children(|map| {
                    let world = game.map.world_size() + 2.0;
                    let goals = game.map.objectives.iter().filter(|_| lobby.mode == Goal::Territory).map(|h| (Landmark::Objective(0), *h));
                    for (what, h) in game.map.landmarks.iter().copied().chain(goals) {
                        let at = (h.to_plane() + 1.0) / world * MAP;
                        map.spawn((
                            Node { position_type: PositionType::Absolute, left: px(at.x - 17.0), top: px(at.y - 13.0), width: px(34), height: px(26), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(4)), ..default() },
                            BackgroundColor(Color::srgba(0.05, 0.06, 0.08, 0.72)),
                            BorderColor::all(if what.objective() { s.t.accent } else { Color::WHITE.with_alpha(0.5) }),
                            Pickable::IGNORE,
                        ))
                        .with_children(|b| {
                            b.spawn((ImageNode::new(icons.get(what.id()).unwrap_or_default()), Node { width: px(32), height: px(24), ..default() }, Pickable::IGNORE));
                        });
                    }
                    for (i, h) in lobby.starts.iter().enumerate() {
                        let at = (h.to_plane() + 1.0) / world * MAP - 17.0;
                        let taken = lobby.players.iter().position(|p| p.start as usize == i);
                        let base = taken.map_or(Color::srgba(0.05, 0.06, 0.08, 0.8), |p| game.color(p as u8));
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
                    s.text(r, text("lobby.map_seed"), 13.0, s.t.dim);
                    s.text(r, &game.info.seed, 15.0, s.t.accent);
                });
                if host {
                    b.spawn(row()).with_children(|r| {
                        s.field(r, Field::Seed, &setup.seed, text("lobby.any_text"), setup.typing == Some(Field::Seed), 214.0);
                        s.button(r, text("lobby.generate"), false, Choice::Generate);
                        s.button(r, text("lobby.random"), false, Choice::RandomMap);
                    });
                    s.text(b, text("lobby.same_seed_always_makes"), 11.5, s.t.dim);
                }
                b.spawn(row()).with_children(|r| {
                    for biome in Biome::ALL.into_iter().filter(|b| host || *b == game.info.biome) {
                        s.button(r, biome.title(), biome == game.info.biome, Choice::Landscape(biome));
                    }
                });
                b.spawn(row()).with_children(|r| {
                    s.text(r, text("lobby.to_win"), 13.0, s.t.dim);
                    for m in Goal::ALL.into_iter().filter(|_| host) {
                        s.button(r, m.name(), lobby.mode == m, Choice::Mode(m));
                    }
                    if !host {
                        s.text(r, lobby.mode.title(), 15.0, s.t.accent);
                    }
                });
                s.text(b, lobby.mode.about(), 12.0, s.t.dim);
                if host && game.online() {
                    b.spawn(row()).with_children(|r| {
                        s.text(r, text("lobby.who_can_play"), 13.0, s.t.dim);
                        s.button(r, text("lobby.everybody"), !lobby.humans, Choice::Humans(false));
                        s.button(r, text("lobby.humans_only"), lobby.humans, Choice::Humans(true));
                    });
                } else if lobby.humans {
                    s.text(b, text("lobby.for_humans_only"), 13.0, s.t.accent);
                }
            });
            columns.spawn(s.box_(px(640))).with_children(|b| {
                s.text(b, if me.is_some() { text("lobby.choose_side") } else { text("lobby.are_watching_match_begins") }, 13.0, s.t.dim);
                b.spawn(Node { column_gap: px(14), ..default() }).with_children(|r| {
                    for (f, me) in Faction::ALL.into_iter().zip(me.into_iter().cycle()) {
                        let t = f.theme();
                        let on = me.faction == f;
                        let mut card = r.spawn((
                            PlateButton { on: false },
                            Node {
                                width: px(292),
                                flex_direction: FlexDirection::Column,
                                row_gap: px(7),
                                padding: UiRect::all(px(10)),
                                border: UiRect::all(px(2)),
                                border_radius: BorderRadius::all(px(t.corner)),
                                ..default()
                            },
                            skin(f, Part::Cell, if on { 1.0 } else { 0.75 }),
                            BorderColor::all(if on { t.accent } else { Color::NONE }),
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
                if let Some(me) = me {
                    b.spawn(row()).with_children(|r| {
                        s.text(r, text("lobby.colour"), 13.0, s.t.dim);
                        for (c, color) in PLAYERS.into_iter().enumerate() {
                            let mine = me.colour as usize == c;
                            // Somebody else's is only a shadow.
                            let taken = !mine && lobby.players.iter().any(|p| p.colour as usize == c);
                            let base = if taken { color.with_alpha(0.12) } else { color };
                            let mut b = r.spawn((
                                MenuButton { base, hover: if taken { base } else { color.mix(&Color::WHITE, 0.35) } },
                                Node { width: px(30), height: px(24), border: UiRect::all(px(2)), border_radius: BorderRadius::all(px(s.t.corner)), ..default() },
                                BackgroundColor(base),
                                BorderColor::all(if mine { Color::WHITE } else { Color::BLACK.with_alpha(0.5) }),
                            ));
                            if !taken {
                                clickable(&mut b, UiAction::Menu(Choice::Colour(c as u8)));
                            }
                        }
                    });
                }
                if host && !game.online() {
                    b.spawn(row()).with_children(|r| {
                        s.text(r, text("lobby.map_for"), 13.0, s.t.dim);
                        for (n, label) in [2, 4, 8].map(|n| (n, say!("lobby.seats", n = n))) {
                            s.button(r, label, lobby.map.size == Size::with_room(n), Choice::Seats(n));
                        }
                    });
                } else if host {
                    b.spawn(row()).with_children(|r| {
                        s.text(r, text("lobby.players"), 13.0, s.t.dim);
                        for n in 2..=MOST_PLAYERS {
                            s.button(r, n.to_string(), lobby.seats == n, Choice::Seats(n));
                        }
                    });
                }
                if let Some(me) = me.filter(|_| lobby.players.len() > 2) {
                    b.spawn(row()).with_children(|r| {
                        s.text(r, text("lobby.team"), 13.0, s.t.dim);
                        for t in 0..lobby.players.len() as u8 {
                            s.button(r, (t + 1).to_string(), me.team == t, Choice::Team(t));
                        }
                        s.text(r, if lobby.teams() { text("lobby.same_number_allies") } else { text("lobby.everybody_against_everybody") }, 12.0, s.t.dim);
                    });
                }
                // Side by side, if there are many.
                let many = lobby.players.len() > 2;
                let mut list = b.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(8), row_gap: px(8), ..default() });
                list.with_children(|b| for (i, p) in lobby.players.iter().enumerate() {
                    b.spawn((
                        Node { width: if many { px(295) } else { Val::Percent(100.0) }, align_items: AlignItems::Center, column_gap: px(12), padding: UiRect::axes(px(10), px(6)), ..default() },
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.3)),
                    ))
                    .with_children(|r| {
                        r.spawn((
                            Node { width: px(16), height: px(16), border_radius: BorderRadius::MAX, ..default() },
                            BackgroundColor(game.color(i as u8)),
                        ));
                        let you = if i == game.you as usize { text("lobby.you") } else { "" };
                        let team = if many { say!("lobby.in_team", team = p.team + 1) } else { String::new() };
                        let side = if many { p.faction.short() } else { p.faction.name() };
                        let direction = if many { FlexDirection::Column } else { FlexDirection::Row };
                        r.spawn(Node { flex_direction: direction, column_gap: px(12), align_items: if many { AlignItems::Start } else { AlignItems::Center }, ..default() }).with_children(|r| {
                            s.text(r, format!("{}{you}{}", p.name, if p.ai { text("lobby.ai") } else { "" }), 15.0, s.t.text);
                            s.text(r, say!("lobby.start", team = team, side = side, start = p.start + 1), 12.0, s.t.dim);
                        });
                        r.spawn(Node { flex_grow: 1.0, ..default() });
                        let (state, color) = match (p.connected, p.ready) {
                            (false, _) => (text("lobby.connection_lost"), Color::srgb(1.0, 0.42, 0.32)),
                            (_, true) => (text("lobby.is_ready"), Color::srgb(0.4, 0.95, 0.5)),
                            _ => (text("lobby.choosing"), s.t.dim),
                        };
                        s.text(r, state, 13.0, color);
                    });
                });
                if !lobby.watchers.is_empty() {
                    s.text(b, say!("lobby.watching", watchers = lobby.watchers.join(", ")), 13.0, s.t.dim);
                }
                if !lobby.full() {
                    let text = if hosting.0.is_some() {
                        text("lobby.others_network_find_this").to_string()
                    } else if many {
                        say!("lobby.others_can_still_join", code = game.code)
                    } else {
                        say!("lobby.waiting_for_an_opponent", code = game.code)
                    };
                    s.text(b, text, 13.0, s.t.accent);
                }
                if lobby.one_side() {
                    s.text(b, text("lobby.are_all_one_team"), 13.0, Color::srgb(1.0, 0.42, 0.32));
                }
                if let Some(minutes) = lobby.closing {
                    let text = say!("lobby.server_closes_this_lobby", minutes = minutes, s = if minutes == 1 { "" } else { "s" });
                    s.text(b, text, 14.0, Color::srgb(1.0, 0.42, 0.32));
                }
                b.spawn(row()).with_children(|r| {
                    s.text(r, text("lobby.speed"), 13.0, s.t.dim);
                    if host {
                        for x in [0.25, 0.5, 1.0, 2.0, 4.0] {
                            s.button(r, format!("{x}x"), lobby.speed == x, Choice::Speed(x));
                        }
                    } else {
                        s.text(r, say!("lobby.speed_set_by", speed = lobby.speed, players = lobby.players[0].name), 13.0, s.t.text);
                    }
                });
                if let State::Reconnecting(why) | State::Closed(why) = &game.state {
                    s.text(b, why, 14.0, Color::srgb(1.0, 0.42, 0.32));
                }
                b.spawn(Node { column_gap: px(12), margin: UiRect::top(px(6)), ..default() }).with_children(|r| {
                    if let Some(me) = me {
                        let label = match (alone, me.ready) {
                            (true, _) => text("lobby.start_alone"),
                            (_, true) => text("lobby.ready_click_take_back"),
                            _ => text("lobby.ready_button"),
                        };
                        s.button(r, label, true, Choice::Ready(!me.ready));
                    }
                    s.button(r, text("lobby.leave"), false, Choice::Leave);
                    if alone {
                        s.button(r, text("lobby.reveal_map"), lobby.reveal, Choice::Reveal(!lobby.reveal));
                    }
                });
                // Last, as it goes away when somebody joins: nothing should move
                // from under the pointer.
                if let Some(to) = invitation(game, hosting).filter(|_| host && !lobby.full() && !lobby.humans) {
                    s.text(b, text("lobby.play_against_an_ai"), 12.0, s.t.dim);
                    b.spawn((Node { padding: UiRect::axes(px(10), px(6)), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45))))
                        .with_children(|b| s.text(b, &to.join, 11.5, s.t.text));
                    b.spawn(row()).with_children(|r| {
                        s.button(r, text("lobby.copy_this"), false, Choice::Copy(to.join));
                        if let Some(bot) = to.bot {
                            s.button(r, text("lobby.copy_for_bot"), false, Choice::Copy(bot));
                        }
                        s.button(r, text("lobby.copy_for_an_llm"), false, Choice::Copy(to.ask));
                        s.text(r, &setup.note, 13.0, s.t.accent);
                    });
                }
            });
        });
    });
}

fn panel(commands: &mut Commands, game: &Game, which: Overlay, hosting: &Hosting, chosen: &Chosen) {
    let s = Style { t: game.faction().theme() };
    commands.spawn(page(0.45)).insert(GlobalZIndex(60)).with_children(|root| {
        if which == Overlay::Options {
            return options_page(root, &s, chosen, false, Choice::Panel(Overlay::Pause));
        }
        root.spawn(s.box_(px(460))).with_children(|b| {
            if which == Overlay::Quit {
                s.text(b, text("match_menu.end_match"), 24.0, s.t.accent);
                s.text(b, text("match_menu.runs_game_if_exit"), 14.0, s.t.text);
                s.button(b, text("match_menu.stay"), true, Choice::Close);
                s.button(b, text("match_menu.end_exit"), false, Choice::Exit);
                return;
            }
            if which == Overlay::Out {
                s.text(b, text("match_menu.you_are_out"), 34.0, s.t.accent);
                let allies = game.view.players.iter().enumerate().any(|(i, p)| !p.out && game.view.ours(i as u8));
                let fate = if allies { text("match_menu.last_command_hub_gone") } else { text("match_menu.last_command_hub_gone_everything") };
                s.text(b, fate, 14.0, s.t.text);
                if has_company(game, hosting) {
                    s.text(b, text("match_menu.match_runs_game_if"), 13.0, s.t.dim);
                }
                s.button(b, text("match_menu.keep_watching"), true, Choice::Close);
                s.button(b, text("lobby.leave"), false, Choice::Leave);
                return;
            }
            if which == Overlay::End {
                let winner = match &game.view.outcome {
                    Some(Outcome::WonBy(w)) => say!("match_menu.wins", names = game.view.names(*w).to_uppercase(), s = if game.view.names(*w).contains(text("words.and")) { "" } else { "S" }),
                    _ => String::new(),
                };
                let (title, how) = match (&game.view.outcome, &game.state) {
                    (Some(Outcome::WonBy(_)), _) => (winner.as_str(), text("match_menu.nothing_other_side_left").to_string()),
                    (Some(Outcome::Won), _) => (text("match_menu.victory"), text("match_menu.nothing_enemy_left").to_string()),
                    (Some(Outcome::Lost), _) => (text("match_menu.defeat"), text("match_menu.nothing_yours_left").to_string()),
                    (Some(Outcome::Draw), _) => (text("match_menu.draw"), text("match_menu.nobody_has_won").to_string()),
                    (_, State::Closed(why)) => (text("lobby.connection_lost"), why.clone()),
                    _ => (text("match_menu.over"), String::new()),
                };
                s.text(b, title, 34.0, s.t.accent);
                s.text(b, say!("match_menu.played_for", how = how, minutes = game.view.time as u32 / 60, seconds: "02" = game.view.time as u32 % 60), 14.0, s.t.text);
                s.button(b, text("match_menu.back_menu"), true, Choice::Leave);
                s.button(b, text("match_menu.look_around"), false, Choice::Close);
                return;
            }
            s.text(b, text("match_menu.title"), 24.0, s.t.accent);
            s.text(b, say!("match_menu.map", biome = game.info.biome.title(), seed = game.info.seed), 13.0, s.t.text);
            if game.you == 0 {
                s.text(b, text("lobby.speed"), 13.0, s.t.dim);
                b.spawn(row()).with_children(|r| {
                    s.button(r, text("match_menu.pause"), game.view.speed == 0.0, Choice::Speed(0.0));
                    for x in [0.25, 0.5, 1.0, 2.0, 4.0] {
                        s.button(r, format!("{x}x"), game.view.speed == x, Choice::Speed(x));
                    }
                });
            }
            s.button(b, text("match_menu.go_on"), true, Choice::Close);
            s.button(b, text("main_menu.options"), false, Choice::Panel(Overlay::Options));
            if !game.online() {
                s.button(b, text("match_menu.new_map_f5"), false, Choice::Again { same_map: false });
                s.button(b, text("match_menu.restart_this_map_f6"), false, Choice::Again { same_map: true });
            }
            let out = game.view.players.get(game.you as usize).is_none_or(|p| p.out);
            if game.view.players.len() > 2 && !out && game.view.outcome.is_none() {
                s.button(b, text("match_menu.surrender_watch_rest"), false, Choice::GiveUp);
            }
            let leave = match (has_company(game, hosting), game.view.players.len()) {
                (true, _) => text("match_menu.end_match_leave"),
                (_, 2..) if !out && game.view.outcome.is_none() => text("match_menu.surrender"),
                _ => text("lobby.leave"),
            };
            s.button(b, leave, false, Choice::Leave);
        });
    });
}
