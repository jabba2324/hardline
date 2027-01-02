//! HUD: resource bar, side panel (minimap, selection, icon menu), tooltip,
//! toasts and the box-select rectangle. It is built in the colours of the
//! player's faction when a match begins. See menu.rs for the pages before that.

use crate::assets::Icons;
use crate::camera::CameraRig;
use crate::game::*;
use crate::input::{DragBox, PointerOverUi};
use crate::economy::{Plant, Stock};
use crate::doom::countdown;
use crate::skin::{Look, Part, Skin, skin};
use crate::faction::{Faction, Theme, Themed};
use crate::fx::Fx;
use crate::lighting::Clock;
use crate::menu::{MenuButton, PlateButton, Screen};
use crate::play::Game;
use bevy::asset::RenderAssetUsages;
use bevy::picking::events::{PointerClick, PointerDrag, PointerOut, PointerOver};
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;
use hardline_client::{Item, Offer, State};
use hardline_sim::Id;
use hardline_sim::units::{Kind, Stance, Vitals};
use hardline_sim::view::PlayerInfo;

pub const PANEL_W: f32 = 270.0;
const PADDING: f32 = 9.0;
/// All of the panel but its border.
const MINIMAP: f32 = PANEL_W - 2.0;
pub const MINIMAP_RES: u32 = 512;

const LOW: Color = Color::srgb(1.0, 0.42, 0.32);
/// No room for more.
const FULL: Color = Color::srgb(1.0, 0.72, 0.25);
/// What tells of a storm.
const STORMY: Color = Color::srgb(0.62, 0.78, 1.0);
/// Icon buttons to a row.
const COLUMNS: f32 = 3.0;
const GAP: f32 = 4.0;
/// Resources in the order they are shown, by index into `Stock::NAMES`. Steel
/// first: it pays for everything.
const SHOWN: [usize; 4] = [3, 2, 1, 0];

#[derive(Resource)]
pub struct MinimapImage(pub Handle<Image>);

/// Top bar readout for a resource, by index into `Stock::NAMES`.
#[derive(Component)]
/// Whose, for those who watch, and which resource.
pub struct StockText(u8, usize);
/// Loading screen.
#[derive(Component)]
pub struct Curtain;
#[derive(Component)]
pub struct ClockText;
/// A player in the list of them.
#[derive(Component)]
pub struct RosterName(u8);
/// Texts of the selection panel and the tooltip.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Slot {
    Title,
    Body,
    Heading,
    TipTitle,
    TipNote,
    TipBody,
}
/// Everything that goes when the HUD is rebuilt.
#[derive(Component)]
pub struct Hud;
/// What the open tab offers.
#[derive(Component)]
pub struct MenuGrid;

/// Parts of the side panel that come and go.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Section {
    /// What is selected.
    Selection,
    /// Its picture and name.
    Top,
    /// The menu, with its heading.
    Menu,
}

/// Picture of what is selected.
#[derive(Component)]
pub struct Portrait;
#[derive(Component)]
pub struct Tooltip;
/// What there is to say about the place under the pointer, right beside it.
#[derive(Component)]
pub struct PointerNote;

/// Rows of amounts, each with its resource's icon.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Row {
    Makes,
    Uses,
    Cost,
}
/// One resource in a row.
#[derive(Component)]
pub struct Chip(Row, usize);
#[derive(Component)]
pub struct ChipText(Row, usize);

/// What the rows should say.
#[derive(Resource, Default)]
pub struct Amounts {
    makes: Stock,
    uses: Stock,
    cost: Stock,
}

#[derive(Component)]
pub struct ToastText;
#[derive(Component)]
pub struct DragBoxNode;
#[derive(Component)]
pub struct Minimap;
#[derive(Component)]
pub struct MinimapCamera;

#[derive(Component)]
pub struct UiButton {
    pub action: UiAction,
}

/// Parts of an icon button.
#[derive(Component)]
pub struct CellIcon;
#[derive(Component)]
pub struct Badge;
#[derive(Component)]
pub struct Progress;
/// Line at the top for things about the match itself.
#[derive(Component)]
pub struct Banner;

#[derive(Component)]
pub struct Hovered;

pub fn font(size: f32) -> TextFont {
    TextFont { font_size: FontSize::Px(size), ..default() }
}

/// Hide everything behind a line of text until `lift_curtain`.
pub fn curtain(commands: &mut Commands, text: &str) {
    commands
        .spawn((
            Curtain,
            GlobalZIndex(100),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.02, 0.025, 0.03)),
        ))
        .with_children(|c| {
            c.spawn((Text::new(text), font(18.0), TextColor(Color::srgb(0.5, 0.54, 0.58))));
        });
}

pub fn spawn_curtain(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    curtain(&mut commands, "Preparing...");
    // Filled in by fog.rs.
    let size = Extent3d { width: MINIMAP_RES, height: MINIMAP_RES, depth_or_array_layers: 1 };
    let blank = Image::new_fill(size, TextureDimension::D2, &[0, 0, 0, 255], TextureFormat::Rgba8UnormSrgb, RenderAssetUsages::default());
    commands.insert_resource(MinimapImage(images.add(blank)));
    commands.init_resource::<Amounts>();
}

/// A picture, or an empty space of the same size where there is none.
pub fn picture(image: Option<Handle<Image>>, w: f32, h: f32) -> impl Bundle {
    let color = if image.is_some() { Color::WHITE } else { Color::NONE };
    (
        Node { width: px(w), height: px(h), flex_shrink: 0.0, ..default() },
        ImageNode { image: image.unwrap_or_default(), color, ..default() },
        Pickable::IGNORE,
    )
}

/// Amounts of resources, each beside its icon. Filled in by `update_amounts`.
fn amounts(parent: &mut ChildSpawnerCommands, row: Row, label: &str, icons: &Icons, t: &Theme) {
    parent
        .spawn((
            Node { display: Display::None, align_items: AlignItems::Center, column_gap: px(9), min_height: px(17), flex_shrink: 0.0, ..default() },
            Pickable::IGNORE,
            row,
        ))
        .with_children(|r| {
            if !label.is_empty() {
                r.spawn((Text::new(label), font(11.5), TextColor(t.dim), Node { width: px(34), ..default() }, Pickable::IGNORE));
            }
            for i in SHOWN {
                r.spawn((Node { align_items: AlignItems::Center, column_gap: px(3), ..default() }, Pickable::IGNORE, Chip(row, i))).with_children(|c| {
                    c.spawn(picture(icons.get(Stock::NAMES[i]), 15.0, 15.0));
                    c.spawn((Text::new(""), font(12.0), TextColor(t.text), Pickable::IGNORE, ChipText(row, i)));
                });
            }
        });
}

/// Who plays, team by team, for matches of more than two.
fn roster(commands: &mut Commands, game: &Game, icons: &Icons, t: &Theme) {
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(8),
        top: px(46),
        padding: UiRect::axes(px(9), px(7)),
        flex_direction: FlexDirection::Column,
        row_gap: px(3),
        border: UiRect::all(px(1)),
        border_radius: BorderRadius::all(px(t.corner)),
        ..default()
    };
    let look = (skin(t.side, Part::Plate, 0.8), Pickable::IGNORE);
    commands.spawn((Hud, place, look)).with_children(|list| {
        let players = &game.view.players;
        // The player's own team first.
        let own = players.get(game.you as usize).map(|p| p.team);
        let mut order: Vec<usize> = (0..players.len()).collect();
        order.sort_by_key(|i| (Some(players[*i].team) != own, players[*i].team, *i));
        let (mut last, order_first) = (None, order[0]);
        for i in order {
            let p = &players[i];
            let first = last.replace(p.team) != Some(p.team);
            let gap = if first && i != order_first && game.view.teams() { px(3) } else { px(0) };
            list.spawn((Node { align_items: AlignItems::Center, column_gap: px(6), margin: UiRect::top(gap), ..default() }, Pickable::IGNORE)).with_children(|r| {
                let dot = Node { width: px(11), height: px(11), border_radius: BorderRadius::MAX, flex_shrink: 0.0, ..default() };
                r.spawn((dot, BackgroundColor(game.color(i as u8)), Pickable::IGNORE));
                // As wide as the longest, so that what follows lines up.
                let wide = players.iter().map(|p| p.name.chars().count() + if p.ai { 5 } else { 0 }).max().unwrap_or(0) as f32 * 7.6 + 50.0;
                r.spawn((Text::new(""), font(12.5), TextColor(t.text), Node { min_width: px(wide), ..default() }, RosterName(i as u8), Pickable::IGNORE));
                for s in SHOWN.into_iter().filter(|_| game.watching()) {
                    r.spawn((picture(icons.get(Stock::NAMES[s]), 15.0, 15.0), Pickable::IGNORE));
                    r.spawn((Text::new(""), font(11.5), TextColor(t.text), Node { min_width: px(74), ..default() }, StockText(i as u8, s), Pickable::IGNORE));
                }
            });
        }
    });
}

pub fn update_roster(game: Res<Game>, mut names: Query<(&RosterName, &mut Text, &mut TextColor)>) {
    let t = game.faction().theme();
    for (RosterName(who), mut text, mut color) in &mut names {
        let Some(p) = game.view.players.get(*who as usize) else { continue };
        let (note, shade) = match p {
            p if p.out => ("  OUT", t.dim.with_alpha(0.5)),
            p if !p.connected => ("  GONE", LOW),
            _ if *who == game.you => ("  you", t.text),
            _ if game.view.ours(*who) => ("  ally", t.text),
            _ => ("", if game.watching() { t.text } else { t.dim }),
        };
        let label = called(p) + note;
        if text.0 != label {
            text.0 = label;
        }
        color.set_if_neq(TextColor(shade));
    }
}

/// The name of a player, and whether it is an AI.
fn called(p: &PlayerInfo) -> String {
    format!("{}{}", p.name, if p.ai { " (AI)" } else { "" })
}

pub fn build_hud(
    mut commands: Commands,
    screen: Res<Screen>,
    game: Option<Res<Game>>,
    icons: Res<Icons>,
    minimap: Res<MinimapImage>,
    old: Query<Entity, With<Hud>>,
) {
    for e in &old {
        commands.entity(e).despawn();
    }
    let Some(game) = game.filter(|_| *screen == Screen::Playing) else { return };
    let tech = &game.tech;
    let side = game.faction();
    let t = side.theme();
    // Too many for the bar: they get a list of their own.
    let many = game.view.players.len() > 2;
    if many {
        roster(&mut commands, &game, &icons, &t);
    }

    // Top bar.
    commands
        .spawn((
            Hud,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                right: px(PANEL_W),
                height: px(38),
                padding: UiRect::horizontal(px(12)),
                border: UiRect::bottom(px(2)),
                column_gap: px(26),
                align_items: AlignItems::Center,
                ..default()
            },
            skin(side, Part::Bar, 1.0),
        ))
        .with_children(|bar| {
            // Those who watch see what every player has.
            for (who, p) in game.view.players.iter().enumerate().filter(|_| game.watching() && !many) {
                bar.spawn(Node { align_items: AlignItems::Center, column_gap: px(6), ..default() }).with_children(|r| {
                    r.spawn((
                        Node { width: px(12), height: px(12), border_radius: BorderRadius::MAX, ..default() },
                        BackgroundColor(game.color(who as u8)),
                    ));
                    r.spawn((Text::new(called(p)), font(13.0), TextColor(t.text), Node { margin: UiRect::right(px(5)), ..default() }));
                    for i in SHOWN {
                        r.spawn(picture(icons.get(Stock::NAMES[i]), 17.0, 17.0));
                        r.spawn((Text::new(""), font(12.0), TextColor(t.text), Node { min_width: px(34), ..default() }, StockText(who as u8, i)));
                    }
                });
            }
            for i in SHOWN.into_iter().filter(|_| !game.watching()) {
                bar.spawn(Node { align_items: AlignItems::Center, column_gap: px(7), ..default() }).with_children(|r| {
                    r.spawn(picture(icons.get(Stock::NAMES[i]), 24.0, 24.0));
                    // Wide enough for the longest, so that nothing jumps about.
                    r.spawn((Text::new(""), font(15.0), TextColor(t.text), Node { min_width: px(146), flex_shrink: 0.0, ..default() }, StockText(game.you, i)));
                });
            }
            bar.spawn(Node { margin: UiRect::left(Val::Auto), ..default() });
            if game.view.players.len() == 2 && !game.watching() {
                for (i, p) in game.view.players.iter().enumerate() {
                    bar.spawn(Node { align_items: AlignItems::Center, column_gap: px(6), ..default() }).with_children(|r| {
                        r.spawn((
                            Node { width: px(12), height: px(12), border_radius: BorderRadius::MAX, ..default() },
                            BackgroundColor(game.color(i as u8)),
                        ));
                        r.spawn((Text::new(called(p)), font(13.0), TextColor(if i as u8 == game.you { t.text } else { t.dim })));
                    });
                }
            }
            bar.spawn((Text::new(""), font(14.0), TextColor(t.dim), ClockText));
        });

    // Side panel.
    commands
        .spawn((
            Hud,
            Node {
                position_type: PositionType::Absolute,
                right: px(0),
                top: px(0),
                bottom: px(0),
                width: px(PANEL_W),
                padding: UiRect::all(px(PADDING)),
                border: UiRect::left(px(2)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            },
            skin(side, Part::Panel, 1.0),
        ))
        .with_children(|panel| {
            // Minimap with a marker for the camera focus.
            panel
                .spawn((
                    Node {
                        width: px(MINIMAP),
                        height: px(MINIMAP),
                        flex_shrink: 0.0,
                        // Over the panel's padding, from edge to edge.
                        margin: UiRect::new(px(-PADDING), px(-PADDING), px(-PADDING), px(2)),
                        border: UiRect::bottom(px(2)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    ImageNode::new(minimap.0.clone()),
                    Minimap,
                ))
                .observe(minimap_click)
                .observe(minimap_drag)
                .with_children(|m| {
                    m.spawn((
                        Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: px(MINIMAP), ..default() },
                        skin(side, Part::Frame, 1.0),
                        ZIndex(1),
                        Pickable::IGNORE,
                    ));
                    m.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(16),
                            height: px(12),
                            border: UiRect::all(px(2)),
                            ..default()
                        },
                        BorderColor::all(Color::WHITE),
                        Pickable::IGNORE,
                        MinimapCamera,
                    ));
                });

            // Always there, so that the menu is one click away.
            panel.spawn(Node { column_gap: px(GAP), flex_shrink: 0.0, ..default() }).with_children(|row| {
                let hub = tech.buildings.iter().find(|b| b.hub).map_or("", |b| &b.model);
                tab_button(row, "", icons.of(side, hub), &t);
                let turret = tech.buildings.iter().find(|b| b.defence && b.weapon.is_some() && b.side.is_none_or(|s| s == side)).map_or("", |b| &b.model);
                tab_button(row, DEFENCES, icons.of(side, turret), &t);
                for b in tech.buildings.iter().filter(|b| has_tab(b)) {
                    tab_button(row, &b.id, icons.of(side, &b.model), &t);
                }
            });
            strike_button(panel, "SUPER WEAPON  [T]", FULL, Aim::Strike, &t);
            strike_button(panel, "STEALTH BOMBER  [N]", Color::srgb(0.45, 0.78, 1.0), Aim::Bomb, &t);
            wide_button(panel, UiAction::Orders, "Back to orders  [Esc]", &t);
            // Selection.
            panel
                .spawn((Section::Selection, Node { flex_direction: FlexDirection::Column, row_gap: px(3), flex_shrink: 0.0, ..default() }))
                .with_children(|sel| {
                    sel.spawn((Section::Top, Node { column_gap: px(8), align_items: AlignItems::Center, ..default() })).with_children(|top| {
                        top.spawn((
                            Node {
                                border: UiRect::all(px(1)),
                                padding: UiRect::all(px(2)),
                                flex_shrink: 0.0,
                                border_radius: BorderRadius::all(px(t.corner)),
                                ..default()
                            },
                            skin(t.side, Part::Cell, 1.0),
                        ))
                        .with_children(|frame| {
                            frame.spawn((picture(icons.of(side, "emblem"), 60.0, 60.0), Portrait));
                        });
                        top.spawn((Text::new(""), font(11.5), TextColor(t.text), Node { flex_shrink: 1.0, ..default() }, Slot::Title));
                    });
                    amounts(sel, Row::Makes, "Makes", &icons, &t);
                    amounts(sel, Row::Uses, "Uses", &icons, &t);
                    sel.spawn((Text::new(""), font(11.5), TextColor(t.text), Slot::Body));
                });

            wide_button(panel, UiAction::Deploy, "Deploy  [Space]", &t);
            // Three to a row; those that make no sense for what is selected are left out.
            let orders = [
                (UiAction::Aim(Aim::Move), "Move..."),
                (UiAction::Aim(Aim::Attack), "Attack..."),
                (UiAction::Aim(Aim::Reverse), "Reverse [B]"),
                (UiAction::Stop, "Stop  [X]"),
                (UiAction::Aim(Aim::Board), "Get in..."),
                (UiAction::Fly(true), "Take off  [J]"),
                (UiAction::Fly(false), "Land  [J]"),
                (UiAction::Unload, "Unload  [U]"),
                (UiAction::Aim(Aim::Unload), "Unload at..."),
                (UiAction::Lay, "Lay mine  [M]"),
                (UiAction::Aim(Aim::Lay), "Mines at..."),
                (UiAction::Aim(Aim::Salvage), "Salvage..."),
            ];
            panel.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(GAP), row_gap: px(GAP), flex_shrink: 0.0, ..default() }).with_children(|row| {
                for (action, label) in orders {
                    order_button(row, action, label, &t);
                }
            });
            panel.spawn(Node { column_gap: px(GAP), flex_shrink: 0.0, ..default() }).with_children(|row| {
                order_button(row, UiAction::Aim(Aim::Rally), "Rally point  [R]", &t);
                order_button(row, UiAction::Unrally, "No rally point", &t);
            });
            wide_button(panel, UiAction::CancelSite, "Remove this building  [Del]", &t);
            wide_button(panel, UiAction::Power(false), "Shut down  [O]", &t);
            wide_button(panel, UiAction::Power(true), "Start up  [O]", &t);
            panel.spawn(Node { column_gap: px(GAP), flex_shrink: 0.0, ..default() }).with_children(|row| {
                for (stance, name) in Stance::ALL.into_iter().zip(["Cease", "Return", "Pursue", "Attack"]) {
                    stance_button(row, stance, name, &t);
                }
            });
            panel.spawn((Section::Menu, Node::default(), Text::new(""), font(12.0), TextColor(t.accent), Slot::Heading));
            panel
                .spawn((
                    // What doesn't fit scrolls, so that there is always room for the button below.
                    Node {
                        flex_wrap: FlexWrap::Wrap,
                        align_content: AlignContent::FlexStart,
                        column_gap: px(GAP),
                        row_gap: px(GAP),
                        min_height: px(0),
                        overflow: Overflow::scroll_y(),
                        ..default()
                    },
                    ScrollPosition::default(),
                    MenuGrid,
                    Section::Menu,
                ))
                .with_children(|grid| {
                    let key = |i: usize| "1234567890-=[]".get(i..i + 1).unwrap_or("");
                    for u in &tech.units {
                        // Its place among what the same building makes.
                        let by = tech.buildings.iter().find(|b| has_tab(b) && b.produces.contains(&u.id));
                        let place = by.and_then(|b| tech.units.iter().filter(|o| b.produces.contains(&o.id)).position(|o| o.id == u.id));
                        cell(grid, UiAction::Produce(u.id.clone()), &u.name, icons.of(side, &u.model), place.map_or("", key), &t);
                    }
                    for (i, r) in tech.research.iter().enumerate() {
                        // The picture of the new unit or the better building, else one for the upgrade.
                        let unit = r.units.first().and_then(|u| icons.of(side, &tech.unit(u)?.model));
                        let better = r.improves.first().and_then(|i| icons.of(side, &tech.building(i.buildings.first()?)?.model));
                        let opens = r.buildings.first().and_then(|b| icons.of(side, &tech.building(b)?.model));
                        let icon = opens.or(unit).or(better).or_else(|| icons.get(&r.id)).or_else(|| icons.get("upgrade"));
                        cell(grid, UiAction::Research(r.id.clone()), &r.name, icon, key(i), &t);
                    }
                    for tab in ["", DEFENCES].map(|t| Tab(t.into())) {
                        for (i, b) in tech.buildings.iter().filter(|b| tab.lists(b)).enumerate() {
                            cell(grid, UiAction::Build(b.id.clone()), &b.name, icons.of(side, &b.model), key(i), &t);
                        }
                    }
                });
            wide_button(panel, UiAction::CancelProduction, "Cancel last (refund)", &t);
        });

    // Tooltip, beside whichever button the pointer is on.
    commands
        .spawn((
            Hud,
            Tooltip,
            GlobalZIndex(10),
            Pickable::IGNORE,
            Node {
                display: Display::None,
                position_type: PositionType::Absolute,
                right: px(PANEL_W + 8.0),
                width: px(264),
                padding: UiRect::all(px(10)),
                border: UiRect::all(px(1)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                border_radius: BorderRadius::all(px(t.corner)),
                ..default()
            },
            skin(t.side, Part::Plate, 1.0),
        ))
        .with_children(|tip| {
            tip.spawn((Text::new(""), font(14.0), TextColor(t.accent), Slot::TipTitle, Pickable::IGNORE));
            amounts(tip, Row::Cost, "", &icons, &t);
            tip.spawn((Text::new(""), font(11.5), TextColor(LOW), Slot::TipNote, Pickable::IGNORE));
            tip.spawn((Text::new(""), font(11.5), TextColor(t.text), Slot::TipBody, Pickable::IGNORE));
        });

    commands.spawn((
        Hud,
        PointerNote,
        GlobalZIndex(9),
        Pickable::IGNORE,
        Node { display: Display::None, position_type: PositionType::Absolute, max_width: px(250), padding: UiRect::axes(px(9), px(6)), ..default() },
        skin(t.side, Part::Plate, 0.92),
        children![(Text::new(""), font(11.5), TextColor(t.text), Pickable::IGNORE)],
    ));

    // Controls.
    commands.spawn((
        Hud,
        Node { position_type: PositionType::Absolute, left: px(0), right: px(PANEL_W), bottom: px(0), padding: UiRect::axes(px(14), px(3)), ..default() },
        BackgroundColor(t.panel.with_alpha(0.55)),
        Pickable::IGNORE,
        children![(
            Text::new(
                if game.watching() {
                    "WASD pan  |  Wheel zoom  |  Q/E rotate  |  Left select  |  H next player's base  |  G grid  |  F10 menu"
                } else {
                "WASD pan  |  Wheel zoom  |  Q/E rotate  |  Left select  |  Right move, attack, deploy  |  \
                 Ctrl+Right attack anything  |  F1-F4 stance  |  Tab menus  |  H home  |  P pause  |  F10 menu"
                },
            ),
            font(10.5),
            TextColor(t.text.with_alpha(0.75)),
            Pickable::IGNORE,
        )],
    ));

    // Banner.
    commands.spawn((
        Hud,
        Node { position_type: PositionType::Absolute, top: px(48), left: px(0), right: px(PANEL_W), justify_content: JustifyContent::Center, ..default() },
        Pickable::IGNORE,
        children![(
            Text::new(""),
            font(20.0),
            TextColor(t.accent),
            TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.9) },
            Banner,
            Pickable::IGNORE,
        )],
    ));

    // Toast.
    commands.spawn((
        Hud,
        Node {
            position_type: PositionType::Absolute,
            bottom: px(30),
            left: px(0),
            right: px(PANEL_W),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Pickable::IGNORE,
        children![(
            Text::new(""),
            font(18.0),
            TextColor(t.text),
            TextShadow { offset: Vec2::splat(1.5), color: Color::srgba(0.0, 0.0, 0.0, 0.9) },
            ToastText,
            Pickable::IGNORE,
        )],
    ));

    // Drag box.
    commands.spawn((
        Hud,
        Node {
            position_type: PositionType::Absolute,
            border: UiRect::all(px(1)),
            display: Display::None,
            ..default()
        },
        BorderColor::all(Color::srgb(0.4, 1.0, 0.5)),
        BackgroundColor(Color::srgba(0.4, 1.0, 0.5, 0.08)),
        Pickable::IGNORE,
        DragBoxNode,
    ));
}

/// Make a node act when clicked and know when the pointer is on it.
pub fn clickable(button: &mut EntityCommands, action: UiAction) {
    button
        .insert(UiButton { action })
        .observe(|click: On<PointerClick>, q: Query<&UiButton>, mut actions: ResMut<UiActions>, mut fx: ResMut<Fx>| {
            if let Ok(b) = q.get(click.entity) {
                fx.ui(if matches!(b.action, UiAction::Tab(_)) { "tab" } else { "click" });
                actions.0.push(b.action.clone());
            }
        })
        .observe(|over: On<PointerOver>, mut commands: Commands| {
            commands.entity(over.entity).insert(Hovered);
        })
        .observe(|out: On<PointerOut>, mut commands: Commands| {
            commands.entity(out.entity).try_remove::<Hovered>();
        });
}

fn wide_button(parent: &mut ChildSpawnerCommands, action: UiAction, label: &str, t: &Theme) {
    let mut b = parent.spawn((
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::axes(px(9), px(5)),
            border: UiRect::all(px(1)),
            flex_shrink: 0.0,
            border_radius: BorderRadius::all(px(t.corner)),
            ..default()
        },
        skin(t.side, Part::Button, 1.0),
    ));
    b.with_children(|b| {
        b.spawn((Text::new(label), font(12.0), TextColor(t.text), Pickable::IGNORE));
    });
    clickable(&mut b, action);
}

/// Fires the super weapon or sends the bomber, whatever is selected. It shows how far
/// it is charged.
fn strike_button(parent: &mut ChildSpawnerCommands, label: &str, color: Color, aim: Aim, t: &Theme) {
    let mut b = parent.spawn((
        Node {
            width: Val::Percent(100.0),
            padding: UiRect::axes(px(9), px(7)),
            border: UiRect::all(px(1)),
            flex_shrink: 0.0,
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(px(t.corner)),
            ..default()
        },
        skin(t.side, Part::Button, 1.0),
    ));
    b.with_children(|b| {
        b.spawn((Text::new(label), font(12.0), TextColor(color), Pickable::IGNORE));
        let corner = Node { position_type: PositionType::Absolute, top: px(6), right: px(9), ..default() };
        b.spawn((Text::new(""), font(13.0), TextColor(t.text), corner, Pickable::IGNORE, Badge));
        b.spawn((
            Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), height: px(3), width: px(0), ..default() },
            BackgroundColor(color),
            Pickable::IGNORE,
            Progress,
        ));
    });
    clickable(&mut b, UiAction::Aim(aim));
}

/// A third as wide: an order to the units that are selected.
fn order_button(parent: &mut ChildSpawnerCommands, action: UiAction, label: &str, t: &Theme) {
    let mut b = parent.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: Val::Percent(31.0),
            padding: UiRect::axes(px(1), px(4)),
            justify_content: JustifyContent::Center,
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(t.corner)),
            ..default()
        },
        skin(t.side, Part::Button, 1.0),
    ));
    b.with_children(|b| {
        b.spawn((Text::new(label), font(10.5), TextColor(t.text), Pickable::IGNORE));
    });
    clickable(&mut b, action);
}

/// What the buttons for orders are for.
fn explain(action: &UiAction) -> Option<(&'static str, &'static str)> {
    Some(match action {
        UiAction::Aim(Aim::Move) => ("Move", "Then left-click where to. The same as a right click on the ground."),
        UiAction::Aim(Aim::Reverse) => ("Reverse", "Then left-click where to back up to. Slower, but the front stays towards the enemy. For up to three hexagons they do it by themselves."),
        UiAction::Aim(Aim::Attack) => ("Attack", "Then left-click a target: anything at all, even something of your own or a spot on the ground. The same as Ctrl and a right click."),
        UiAction::Stop => ("Stop", "Drop what they are doing."),
        UiAction::Aim(Aim::Board) => ("Get in", "Then left-click one of your vehicles, ships or aircraft that carries infantry. The same as a right click on it."),
        UiAction::Fly(true) => ("Take off", "Crosses anything and shoots from up there, but uses energy."),
        UiAction::Fly(false) => ("Land", "Come down here, or on the nearest land."),
        UiAction::Unload => ("Unload", "Everybody gets off right here; from a ship, at the nearest shore."),
        UiAction::Aim(Aim::Unload) => ("Unload at a place", "Then left-click where: it goes there first, and everybody gets off."),
        UiAction::Lay => ("Lay a mine", "Right where the drone is."),
        UiAction::Aim(Aim::Lay) => ("Lay mines at places", "Then left-click each place; right-click when done."),
        UiAction::Aim(Aim::Salvage) => ("Salvage", "Then left-click a wreck to take it apart for its steel. The same as a right click on it. Left alone they look for wrecks nearby by themselves; after Stop they don't."),
        UiAction::Aim(Aim::Rally) => ("Rally point", "Then left-click where new units go from here. The same as a right click on the ground."),
        UiAction::Unrally => ("No rally point", "New units wait outside again. The same as a right click on the building."),
        UiAction::CancelSite => ("Remove this building", "Gives it up, for the part of its price that is not built yet. All of it, if nobody has begun. A mine without ore only makes room."),
        UiAction::Orders => ("Back to orders", "Shows what the selected units can be told. The tab that is open does the same."),
        UiAction::Deploy => ("Deploy", "Turns the MCV into a Command Hub where it stands."),
        _ => return None,
    })
}

/// One of a row of four: what the selected units do about enemies.
fn stance_button(parent: &mut ChildSpawnerCommands, stance: Stance, name: &str, t: &Theme) {
    let key = Stance::ALL.iter().position(|s| *s == stance).unwrap_or(0) + 1;
    let mut b = parent.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            padding: UiRect::axes(px(2), px(4)),
            border: UiRect::all(px(1)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(t.corner)),
            ..default()
        },
        skin(t.side, Part::Button, 1.0),
    ));
    b.with_children(|b| {
        b.spawn((Text::new(name), font(11.0), TextColor(t.text), Pickable::IGNORE));
        b.spawn((Text::new(format!("F{key}")), font(9.0), TextColor(t.accent), Pickable::IGNORE));
    });
    clickable(&mut b, UiAction::Stance(stance));
}

/// Opens the menu of a type of building. Shows how its work is going.
fn tab_button(parent: &mut ChildSpawnerCommands, id: &str, icon: Option<Handle<Image>>, t: &Theme) {
    let mut b = parent.spawn((
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_width: px(0),
            height: px(34),
            overflow: Overflow::clip(),
            border: UiRect { bottom: px(3), ..UiRect::all(px(1)) },
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            border_radius: BorderRadius::all(px(t.corner)),
            ..default()
        },
        skin(t.side, Part::Cell, 1.0),
    ));
    b.with_children(|b| {
        b.spawn((
            Node { width: px(35), height: px(26), flex_shrink: 0.0, ..default() },
            ImageNode { color: if icon.is_some() { Color::WHITE } else { Color::NONE }, image: icon.unwrap_or_default(), ..default() },
            Pickable::IGNORE,
            CellIcon,
        ));
        b.spawn((
            Text::new(""),
            font(10.0),
            TextColor(t.accent),
            TextShadow { offset: Vec2::ONE, color: Color::BLACK },
            Node { position_type: PositionType::Absolute, top: px(0), right: px(2), ..default() },
            Pickable::IGNORE,
            Badge,
        ));
        b.spawn((
            Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), height: px(3), width: px(0), ..default() },
            BackgroundColor(t.accent),
            Pickable::IGNORE,
            Progress,
        ));
    });
    clickable(&mut b, UiAction::Tab(id.into()));
}

/// Icon button: picture, name, hotkey, a badge and a progress bar.
fn cell(parent: &mut ChildSpawnerCommands, action: UiAction, name: &str, icon: Option<Handle<Image>>, key: &str, t: &Theme) {
    let width = (PANEL_W - 2.0 * PADDING - 2.0 - (COLUMNS - 1.0) * GAP) / COLUMNS;
    let mut c = parent.spawn((
        Node {
            display: Display::None,
            width: px(width),
            min_height: px(75),
            padding: UiRect::new(px(2), px(2), px(3), px(3)),
            border: UiRect::all(px(1)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(t.corner)),
            ..default()
        },
        skin(t.side, Part::Cell, 1.0),
    ));
    let corner = |left: bool| Node {
        position_type: PositionType::Absolute,
        top: px(2),
        left: if left { px(4) } else { Val::Auto },
        right: if left { Val::Auto } else { px(4) },
        ..default()
    };
    c.with_children(|c| {
        c.spawn((
            Node { height: px(44), max_width: Val::Percent(100.0), flex_shrink: 0.0, ..default() },
            ImageNode { color: if icon.is_some() { Color::WHITE } else { Color::NONE }, image: icon.unwrap_or_default(), ..default() },
            Pickable::IGNORE,
            CellIcon,
        ));
        c.spawn((
            Text::new(name),
            font(9.5),
            TextColor(t.text),
            TextLayout::justify(Justify::Center),
            Pickable::IGNORE,
        ));
        if !key.is_empty() {
            c.spawn((Text::new(key), font(10.5), TextColor(t.accent), corner(true), Pickable::IGNORE));
        }
        c.spawn((Text::new(""), font(10.5), TextColor(t.accent), corner(false), Pickable::IGNORE, Badge));
        c.spawn((
            Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), height: px(3), width: px(0), ..default() },
            BackgroundColor(t.accent),
            Pickable::IGNORE,
            Progress,
        ));
    });
    clickable(&mut c, action);
}

fn minimap_to_world(
    pointer: Vec2,
    node: &ComputedNode,
    tf: &UiGlobalTransform,
    map: &crate::map::GameMap,
) -> Option<Vec2> {
    let scale = node.inverse_scale_factor;
    let size = node.size() * scale;
    let centre = tf.translation * scale;
    let rel = (pointer - (centre - size / 2.0)) / size;
    if !(0.0..=1.0).contains(&rel.x) || !(0.0..=1.0).contains(&rel.y) {
        return None;
    }
    let world = map.world_size() + Vec2::splat(2.0);
    Some(rel * world - Vec2::ONE)
}

fn minimap_click(
    click: On<PointerClick>,
    q: Query<(&ComputedNode, &UiGlobalTransform), With<Minimap>>,
    game: Res<Game>,
    mut rig: ResMut<CameraRig>,
) {
    if let Ok((node, tf)) = q.single()
        && let Some(p) = minimap_to_world(click.pointer.position, node, tf, &game.map)
    {
        rig.focus.x = p.x;
        rig.focus.z = p.y;
    }
}

fn minimap_drag(
    drag: On<PointerDrag>,
    q: Query<(&ComputedNode, &UiGlobalTransform), With<Minimap>>,
    game: Res<Game>,
    mut rig: ResMut<CameraRig>,
) {
    if let Ok((node, tf)) = q.single()
        && let Some(p) = minimap_to_world(drag.pointer.position, node, tf, &game.map)
    {
        rig.focus.x = p.x;
        rig.focus.z = p.y;
    }
}

pub fn update_minimap_marker(
    rig: Res<CameraRig>,
    game: Res<Game>,
    mut q: Query<&mut Node, With<MinimapCamera>>,
) {
    let world = game.map.world_size() + Vec2::splat(2.0);
    let rel = (Vec2::new(rig.focus.x, rig.focus.z) + Vec2::ONE) / world;
    let w = (rig.distance / world.x * MINIMAP * 1.6).clamp(10.0, MINIMAP);
    for mut n in &mut q {
        n.width = px(w);
        n.height = px(w * 0.7);
        n.left = px(rel.x * MINIMAP - w / 2.0);
        n.top = px(rel.y * MINIMAP - w * 0.35);
    }
}

type TextOf<'w, 's, T> = Query<'w, 's, (&'static mut Text, &'static mut TextColor), With<T>>;

#[allow(clippy::type_complexity)]
pub fn update_hud(
    game: Res<Game>,
    clock: Res<Clock>,
    toast: Res<Toast>,
    mut texts: ParamSet<(
        Query<(&mut Text, &mut TextColor, &StockText)>,
        TextOf<ClockText>,
        TextOf<ToastText>,
        TextOf<Banner>,
    )>,
) {
    let (economy, theme) = (&game.view.economy, game.faction().theme());
    for (mut t, mut c, StockText(who, i)) in &mut texts.p0() {
        let economy = game.view.economies.get(*who as usize).unwrap_or(economy);
        let (stock, net) = (economy.stock.array(), economy.net.array());
        let room = economy.room.array()[*i];
        let amount = if room > 0.0 { format!("{}/{}", stock[*i] as i32, room as i32) } else { format!("{}", stock[*i] as i32) };
        let label = if game.watching() { amount } else { format!("{amount}  {:+.1}", net[*i] + 0.0) };
        if t.0 != label {
            t.0 = label;
        }
        let short = *i == 0 && economy.power < 0.995 || *i == 1 && economy.flow < 0.995;
        // More of it goes to waste, but nobody minds a full battery.
        let color = if short { LOW } else if *i != 0 && economy.full(*i) { FULL } else { theme.text };
        c.set_if_neq(TextColor(color));
    }
    if let Ok((mut t, mut c)) = texts.p1().single_mut() {
        let (rules, now) = (&game.tech.storm, if clock.is_day() { "Day" } else { "Night" });
        let when = if game.watching() { "Watching".into() } else { format!("{now} {}", clock.days) };
        let label = if game.view.weather.storm {
            format!("{when}  |  LIGHTNING STORM: {:+.0}% power, {:.0}% sight and range", (rules.energy - 1.0) * 100.0, (rules.range - 1.0) * 100.0)
        } else {
            when
        };
        c.0 = if game.view.weather.storm { STORMY } else { theme.dim };
        if t.0 != label {
            t.0 = label;
        }
    }
    if let Ok((mut t, mut c)) = texts.p2().single_mut() {
        // Gone for good, or its shadow would stay.
        let text = if toast.timer > 0.0 { toast.text.as_str() } else { "" };
        if t.0 != text {
            t.0 = text.into();
        }
        c.0 = if toast.urgent { LOW } else { theme.text }.with_alpha(toast.timer.clamp(0.0, 1.0));
    }
    if let Ok((mut t, _)) = texts.p3().single_mut() {
        let gone = game.view.players.iter().find(|p| !p.connected && !p.out);
        let label = match (&game.state, gone) {
            (State::Reconnecting(_), _) => "Lost the connection. Trying to get it back...".into(),
            (State::Closed(why), _) => why.clone(),
            (_, Some(p)) => format!("{} is not connected", p.name),
            _ if game.view.speed == 0.0 => "PAUSED".into(),
            _ => String::new(),
        };
        if t.0 != label {
            t.0 = label;
        }
    }
}

/// What the rules say about the thing behind a button. `at` is the building
/// that is selected, if it makes something.
fn offer(action: &UiAction, game: &Game, at: Option<Id>) -> Option<Offer> {
    let item = match action {
        UiAction::Produce(id) => Item::Unit(id),
        UiAction::Research(id) => Item::Research(id),
        UiAction::Build(id) => Item::Building(id),
        UiAction::Tab(id) => return tab_offer(id, game),
        UiAction::Aim(Aim::Strike) => {
            let (b, how, left) = super_weapon(game)?;
            let note = holds_fire(b, left).unwrap_or_default();
            let about = format!("Then left-click where it hits, anywhere on the map. Everybody is warned, and your own units there are not spared.\n\n{}.", how.describe());
            let name = game.tech.building(&b.def).map_or(String::new(), |d| d.name.clone());
            return Some(Offer { name, about, enabled: note.is_empty(), queued: 1, progress: (left > 0.0).then_some(1.0 - left / how.charge), note, ..default() });
        }
        UiAction::Aim(Aim::Bomb) => {
            let (p, left) = crate::posts::airfield(game)?;
            let (how, note) = (game.tech.landmarks.airfield, crate::posts::grounded(p, left).unwrap_or_default());
            let about = format!("Then left-click where it drops its bomb, anywhere on the map. Nobody can shoot it down.\n\nFor {:.0} seconds everything within {:.0} hexagons stops: vehicles, ships, turrets and buildings, yours too. Aircraft fall out of the sky. Only infantry goes on, without Mech Suits and Cyborgs.", how.stun, how.wide);
            return Some(Offer { name: "Stealth bomber".into(), about, enabled: note.is_empty(), queued: 1, progress: (left > 0.0).then_some(1.0 - left / how.charge), note, ..default() });
        }
        _ => return None,
    };
    let mut o = game.offer(item, at)?;
    if !matches!(action, UiAction::Build(_)) && o.note.is_empty() && maker(game, action, at).is_none() {
        o.note = "Nothing that makes this is working".into();
        o.enabled = false;
    }
    Some(o)
}

/// "3 Marine, Medic", or "nobody".
fn on_board(cargo: &[hardline_sim::view::Passenger], tech: &crate::tech::TechTree) -> String {
    let mut kinds: Vec<(&str, usize)> = vec![];
    for p in cargo {
        let name = tech.unit(&p.def).map_or(p.def.as_str(), |d| d.name.as_str());
        match kinds.iter_mut().find(|k| k.0 == name) {
            Some(k) => k.1 += 1,
            None => kinds.push((name, 1)),
        }
    }
    let parts: Vec<String> = kinds.iter().map(|(name, n)| if *n > 1 { format!("{n} {name}") } else { name.to_string() }).collect();
    if parts.is_empty() { "nobody".into() } else { parts.join(", ") }
}

/// How things are in all buildings of a type.
fn tab_offer(id: &str, game: &Game) -> Option<Offer> {
    let tech = &game.tech;
    if id == DEFENCES {
        let about = "Turrets that fire by themselves, and walls. Better ones need research at an Academy. [Tab] goes to the next.";
        return Some(Offer { name: "Defences".into(), about: about.into(), enabled: true, ..default() });
    }
    let def = tech.buildings.iter().find(|d| if id.is_empty() { d.hub } else { d.id == id })?;
    let all: Vec<_> = owned(game, &def.id).filter(|b| b.site.is_none()).collect();
    let work = || all.iter().filter_map(|b| b.work.as_ref());
    let share = |w: &hardline_sim::view::WorkView| Some(w.progress / tech.item(w.queue.first()?)?.2);
    let progress = work().filter_map(share).reduce(f32::max);
    let made: Vec<&str> = def.produces.iter().filter_map(|u| Some(tech.unit(u)?.name.as_str())).collect();
    let about = match def.researches {
        _ if id.is_empty() => format!("What drones build, and {}s from the hub.", made.join(", ")),
        true => "Research".into(),
        false => format!("Makes: {}.", made.join(", ")),
    };
    let name = if id.is_empty() { "Base".into() } else { format!("{} ({})", def.name, all.len()) };
    let some = id.is_empty() || owned(game, id).next().is_some();
    let note = if some { String::new() } else { "You have none yet".into() };
    Some(Offer { name, about: format!("{about} [Tab] goes to the next."), note, enabled: some, queued: work().map(|w| w.queue.len()).sum(), progress, ..default() })
}

/// The word in a button's corner.
fn badge(action: &UiAction, o: &Offer) -> String {
    match (action, o.progress) {
        (UiAction::Aim(_), _) if o.enabled => "READY".into(),
        (UiAction::Aim(_), _) => o.note.split_once("ing: ").map(|n| n.1).map_or("OFF", |n| n.trim_end_matches(" left")).into(),
        (UiAction::Tab(_), _) => if o.queued > 0 { o.queued.to_string() } else { String::new() },
        _ if o.done => "DONE".into(),
        (UiAction::Research(_), Some(k)) => format!("{:.0}%", k * 100.0),
        (UiAction::Research(_), None) if o.queued > 0 => "NEXT".into(),
        _ if o.queued > 0 => format!("x{}", o.queued),
        _ => String::new(),
    }
}

fn set(texts: &mut Query<(&mut Text, &Slot)>, slot: Slot, to: &str) {
    for (mut t, s) in texts {
        if *s == slot && t.0 != to {
            t.0 = to.into();
        }
    }
}

/// Selection panel, which buttons show, and how they look.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update_side_panel(
    (game, icons): (Res<Game>, Res<Icons>),
    (mode, tab, menu_open): (Res<Mode>, Res<Tab>, Res<MenuOpen>),
    mut amounts: ResMut<Amounts>,
    sel_units: Query<&Unit, With<Selected>>,
    sel_buildings: Query<&Building, With<Selected>>,
    mut texts: Query<(&mut Text, &Slot)>,
    mut portrait: Query<(&mut ImageNode, &mut Node), (With<Portrait>, Without<CellIcon>, Without<Section>)>,
    mut buttons: Query<(&UiButton, &mut Node, &mut Skin, Has<Hovered>, &Children), (Without<Portrait>, Without<MenuButton>, Without<PlateButton>, Without<Section>)>,
    mut cells: Query<&mut ImageNode, (With<CellIcon>, Without<Portrait>)>,
    mut badges: Query<&mut Text, (With<Badge>, Without<Slot>)>,
    mut bars: Query<&mut Node, (With<Progress>, Without<UiButton>, Without<Portrait>, Without<Section>)>,
    mut sections: Query<(&Section, &mut Node), (Without<UiButton>, Without<Portrait>)>,
) {
    let (mut title, mut body) = (String::new(), String::new());
    let (mut makes, mut uses) = (Stock::default(), Stock::default());
    let mut picture = (game.faction(), "emblem".to_string());
    let (tech, you) = (&game.tech, game.you);
    let whose = |who: u8| game.view.players.get(who as usize).map_or((Faction::default(), ""), |p| (p.faction, p.name.as_str()));
    let called = |who: u8, name: &str| if who != you && game.view.ours(who) { format!("{name}'s, your ally") } else { format!("{name}'s") };
    let units: Vec<_> = sel_units.iter().collect();
    // Either the selected units and their orders, or the menu.
    let menu = !game.watching() && (units.is_empty() || menu_open.0);
    let mut at = None;
    if let Some(unit) = units.first() {
        if let Some(d) = tech.unit(&unit.v.def) {
            let (faction, name) = whose(unit.v.owner);
            picture = (faction, d.model.clone());
            title = match (units.len(), &unit.v.own) {
                (1, Some(own)) => {
                    body = if game.watching() { format!("{name}'s") } else { d.description.clone() };
                    if let Some(w) = own.scrap.and_then(|id| game.view.wrecks.iter().find(|w| w.id == id)) {
                        let full = if game.view.economy.full(3) { ", but there is no room for it" } else { "" };
                        body = format!("Taking a wreck apart: {:.0} steel left in it{full}\n{body}", w.steel);
                    }
                    if unit.v.level > 0 {
                        let gains: Vec<String> = (1..=unit.v.level).map(|l| tech.veterans.gains(l)).collect();
                        body = format!("Veteran, level {} ({} kills): {}\n{body}", unit.v.level, own.kills, gains.join(", "));
                    } else if own.kills > 0 {
                        body = format!("{} of {} kills to veteran\n{body}", own.kills, tech.veterans.kills);
                    }
                    if d.carries > 0 {
                        body = format!("On board: {}\n{body}", on_board(&own.cargo, tech));
                    }
                    format!("{}\n{}\n{}", d.name, unit.v.kind.name(), Vitals::seen(d, unit.v.health, own.energy, own.ammo).describe(&crate::tech::UnitDef { health: unit.v.whole, energy: d.energy.max(own.energy), ..d.clone() })) + if unit.v.stunned { "Stopped by an EMP" } else if own.fleeing { "Fleeing" } else if unit.v.pinned { "Suppressed: slow, shoots worse" } else if own.jammed { "Jammed: shoots 35% less far" } else if unit.v.cover { "In cover" } else if unit.v.kind != Kind::Flying && game.map.get(unit.v.hex).is_some_and(|t| t.high) { "High ground: +1 range and sight against below" } else { "" }
                }
                (1, None) => format!("{}\n{}{}\n{}\nHealth {:.0}/{:.0}{}", d.name, unit.v.kind.name(), if unit.v.level > 0 { format!(", veteran level {}", unit.v.level) } else { String::new() }, called(unit.v.owner, name), unit.v.health, unit.v.whole, if unit.v.stunned { "\nStopped by an EMP" } else if unit.v.pinned { "\nSuppressed" } else { "" }),
                (n, _) => format!("{n} units selected"),
            };
        }
    } else if let Some(b) = sel_buildings.iter().next() {
        if let Some(def) = tech.building(&b.v.def) {
            let (faction, name) = whose(b.v.owner);
            picture = (faction, def.model.clone());
            title = format!("{}\nHealth {:.0}/{:.0}\n", def.name, b.v.health, def.health);
            if game.watching() {
                title += &format!("{name}'s\n");
            }
            if b.v.owner != you && !game.watching() {
                title += &(called(b.v.owner, name) + "\n");
                if !b.v.seen {
                    body = "As last seen.\n".into();
                }
            } else if let Some(c) = b.v.site {
                title += &format!("Under construction {:.0}%", c.progress / c.total * 100.0);
                if !c.unaided {
                    body = match c.builders {
                        0 => "Waiting for a Builder Drone\n".to_string(),
                        1 => "1 drone building\n".to_string(),
                        n => format!("{n} drones building\n"),
                    };
                }
            } else if b.v.stunned {
                body = "STOPPED BY AN EMP: nothing works here until it wears off.\n".into();
            } else if !b.v.online {
                body = "OFFLINE: no relay link to a Command Hub. Bridge the gap with a Relay Post.\n".into();
            } else {
                at = Some(b.v.id);
                let ore_tiles = hardline_sim::sites::ore_near(&game.map, b.v.at);
                makes = Plant { def, ore_tiles }.output(game.view.weather.power(&tech.storm));
                uses = def.uses;
                if b.v.off {
                    (makes, uses) = default();
                    body += "SHUT DOWN: uses nothing and does nothing. It still passes on the relay link.\n";
                }
                if let Some(lasts) = game.lasts(def, b.v.at) {
                    let (left, all) = game.ore_around(b.v.at);
                    if lasts > 0.0 {
                        title += &format!("Ore {left:.0}/{all:.0}: {} left\n", countdown(lasts));
                    } else {
                        (makes, uses) = default();
                        title += "NO ORE LEFT\n";
                        body += "Nothing more to dig here, and it costs nothing. Build another mine elsewhere.\n";
                    }
                }
                if def.stormy && game.view.weather.storm && !b.v.off {
                    body += "The storm drives it\n";
                }
                if let Some(w) = &def.weapon {
                    let least = if w.least > 0.0 { format!("{}-", w.least) } else { String::new() };
                    title += &format!("Damage {:.0}, range {least}{}\n", w.damage, w.range);
                    body += "Fires by itself. Right-click a target to choose one.\n";
                }
                if def.shelters > 0 {
                    let inside = game.view.units.iter().filter(|u| u.hex == b.v.at && u.cover).count();
                    title += &format!("Infantry inside {inside}/{}\n", def.shelters);
                }
                if let Some((left, how)) = b.v.charge.zip(def.strike).map(|(c, how)| ((how.charge - c).max(0.0), how)) {
                    title += &if left > 0.0 { format!("Ready in {}\n", countdown(left)) } else { "READY TO FIRE\n".to_string() };
                    body += &format!("{}.\n", how.describe());
                }
                if def.hub {
                    let scene = game.scene();
                    title += &format!("Builder Drones {}/{}\nBuilding sites {}/{}\n", scene.drones + scene.hatching, scene.most_drones(), scene.backlog, scene.most_sites());
                }
                if let Some(work) = &b.v.work
                    && let Some(front) = work.queue.first()
                {
                    let (name, _, total) = tech.item(front).unwrap_or(("", Default::default(), 1.0));
                    let more = if work.queue.len() > 1 { format!(", {} more", work.queue.len() - 1) } else { String::new() };
                    body += &format!("{} {:.0}%{more}\n", name, work.progress / total * 100.0);
                }
            }
            // The menu below needs the room.
            if !menu || b.v.site.is_some() || b.v.owner != you {
                body += &def.description;
            }
        }
    } else {
        title = game.faction().name().into();
        if game.watching() {
            body = "Nothing selected".into();
        }
    }
    if menu && !units.is_empty() {
        (body, makes, uses) = default();
        title = format!("{} selected", if units.len() == 1 { "1 unit".to_string() } else { format!("{} units", units.len()) });
    }
    for (section, mut node) in &mut sections {
        let on = match section {
            Section::Menu => menu,
            Section::Top => !units.is_empty() && !menu || units.is_empty() && !sel_buildings.is_empty() || game.watching(),
            Section::Selection => !body.is_empty() || !units.is_empty() && !menu || units.is_empty() && !sel_buildings.is_empty() || game.watching(),
        };
        let display = if on { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    set(&mut texts, Slot::Title, title.trim_end());
    set(&mut texts, Slot::Body, &body);
    // What the open tab is for, and what is being made there.
    let open = tech.building(&tab.0);
    let maker = open.or(tech.buildings.iter().find(|d| d.hub && tab.0.is_empty()));
    let fronts: Vec<&str> = maker.iter().flat_map(|d| owned(&game, &d.id)).filter_map(|b| Some(tech.item(b.work.as_ref()?.queue.first()?)?.0)).collect();
    let build = if tab.0 == DEFENCES { "DEFENCES" } else { "BUILD" };
    let mut heading = open.map_or(build.to_string(), |d| {
        let n = owned(&game, &d.id).count();
        d.name.to_uppercase() + &if n > 1 { format!(" x{n}") } else { String::new() }
    });
    if let Some(first) = fronts.first() {
        heading += &format!(": {first}{}", if fronts.len() > 1 { format!(" +{}", fronts.len() - 1) } else { String::new() });
    }
    if tab.0.is_empty() && !game.watching() && game.view.economy.owned.contains_key(maker.map_or("", |d| &d.id)) {
        let scene = game.scene();
        heading += &format!("\nDrones {}/{}  |  Building sites {}/{}", scene.drones + scene.hatching, scene.most_drones(), scene.backlog, scene.most_sites());
    }
    set(&mut texts, Slot::Heading, if game.watching() { "" } else { &heading });
    // The selected building counts only for its own tab.
    let at = at.filter(|id| maker.is_some_and(|d| owned(&game, &d.id).any(|b| b.id == *id)));
    let can_cancel = canceller(&game, &tab, at).is_some();
    if amounts.makes != makes || amounts.uses != uses {
        (amounts.makes, amounts.uses) = (makes, uses);
    }
    if let Ok((mut image, mut node)) = portrait.single_mut()
        && let Some(new) = icons.of(picture.0, &picture.1)
        && image.image != new
    {
        image.image = new;
        node.width = px(if picture.1 == "emblem" { 60.0 } else { 80.0 });
    }

    // Their buttons give way to the menu.
    let units = if menu { vec![] } else { units };
    let picked = !sel_units.is_empty();
    let can_deploy = units.iter().any(|u| u.v.owner == you && tech.unit(&u.v.def).is_some_and(|d| d.deploys_into.is_some()));
    let armed = |u: &&&Unit| u.v.owner == you && crate::game::fights(&game, u);
    let stances: Vec<Stance> = units.iter().filter(armed).filter_map(|u| Some(u.v.own.as_ref()?.stance)).collect();
    // Without units, turrets take orders.
    let aims = !picked && sel_buildings.iter().any(|b| can_aim(&game, b));
    for (btn, mut node, mut skin, hovered, children) in &mut buttons {
        let visible = !game.watching() && match &btn.action {
            UiAction::Deploy => can_deploy,
            UiAction::Fly(on) => units.iter().any(|u| u.v.owner == you && can_fly(&game, u) && (u.v.kind == Kind::Flying) != *on),
            UiAction::Stance(_) => !stances.is_empty(),
            UiAction::CancelProduction => menu && can_cancel,
            UiAction::CancelSite => sel_buildings.iter().any(|b| can_abandon(&game, b) || is_empty_mine(&game, b)),
            UiAction::Orders => menu && picked,
            UiAction::Aim(Aim::Rally) => !picked && sel_buildings.iter().any(|b| can_rally(&game, b)),
            UiAction::Unrally => !picked && sel_buildings.iter().any(|b| can_rally(&game, b) && b.v.work.as_ref().is_some_and(|w| w.rally.is_some())),
            UiAction::Power(on) => sel_buildings.iter().any(|b| can_switch(&game, b) && !is_empty_mine(&game, b) && b.v.off == *on),
            UiAction::Produce(id) => menu && maker.is_some_and(|d| d.produces.contains(id)),
            UiAction::Research(_) => menu && open.is_some_and(|d| d.researches),
            UiAction::Build(id) => menu && tech.building(id).is_some_and(|d| tab.lists(d)),
            UiAction::Aim(Aim::Move) => units.iter().any(|u| u.v.owner == you),
            UiAction::Aim(Aim::Reverse) => units.iter().any(|u| can_reverse(&game, u)),
            UiAction::Aim(Aim::Attack) => units.iter().any(|u| can_attack(&game, u)) || aims,
            UiAction::Stop => aims || units.iter().any(|u| u.v.owner == you),
            UiAction::Aim(Aim::Board) => units.iter().any(|u| can_board(&game, u)),
            UiAction::Unload | UiAction::Aim(Aim::Unload) => units.iter().any(|u| can_unload(&game, u)),
            UiAction::Aim(Aim::Salvage) => units.iter().any(|u| can_salvage(&game, u)),
            UiAction::Aim(Aim::Strike) => super_weapon(&game).is_some(),
            UiAction::Aim(Aim::Bomb) => crate::posts::airfield(&game).is_some(),
            UiAction::Lay | UiAction::Aim(Aim::Lay) => units.iter().any(|u| can_lay(&game, u)),
            UiAction::Tab(_) => true,
            UiAction::FocusHome | UiAction::Menu(_) => false,
        };
        let display = if visible { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        if !visible {
            continue;
        }
        let o = offer(&btn.action, &game, at);
        let enabled = o.as_ref().is_none_or(|o| o.enabled);
        let active = match (&btn.action, &*mode) {
            (UiAction::Build(a), Mode::Placing(b)) => a == b,
            (UiAction::Stance(s), _) => stances.contains(s),
            (UiAction::Aim(a), Mode::Aiming(b)) => a == b,
            (UiAction::Tab(id), _) => menu && *id == tab.0,
            _ => false,
        };
        let look = match () {
            _ if active => Look::Pressed,
            _ if !enabled => Look::Off,
            _ if hovered => Look::Hover,
            _ => Look::Normal,
        };
        if skin.look != look {
            skin.look = look;
        }
        let Some(o) = o else { continue };
        // Things still locked are shadows; ones you are only short of are dimmed.
        let badge = badge(&btn.action, &o);
        let lit = o.enabled || o.done || o.progress.is_some();
        let tint = if lit { Color::WHITE } else if o.note.is_empty() { Color::srgb(0.55, 0.55, 0.55) } else { Color::srgba(0.42, 0.42, 0.44, 0.9) };
        for c in children.iter() {
            if let Ok(mut image) = cells.get_mut(c)
                && image.color != Color::NONE
                && image.color != tint
            {
                image.color = tint;
            }
            if let Ok(mut text) = badges.get_mut(c)
                && text.0 != badge
            {
                text.0 = badge.clone();
            }
            if let Ok(mut bar) = bars.get_mut(c) {
                let width = Val::Percent(o.progress.unwrap_or(0.0).clamp(0.0, 1.0) * 100.0);
                if bar.width != width {
                    bar.width = width;
                }
            }
        }
    }
}

/// The wheel moves the menu, if it is longer than the window has room for.
pub fn scroll_menu(wheel: Res<AccumulatedMouseScroll>, over_ui: Res<PointerOverUi>, tab: Res<Tab>, mut grid: Query<(&mut ScrollPosition, &ComputedNode), With<MenuGrid>>) {
    let Ok((mut at, node)) = grid.single_mut() else { return };
    let most = ((node.content_size().y - node.size().y) * node.inverse_scale_factor).max(0.0);
    let lines = match wheel.unit {
        MouseScrollUnit::Line => wheel.delta.y * 40.0,
        MouseScrollUnit::Pixel => wheel.delta.y,
    };
    let to = if tab.is_changed() { 0.0 } else { (at.y - if over_ui.0 { lines } else { 0.0 }).clamp(0.0, most) };
    if at.y != to {
        at.y = to;
    }
}

/// Name, price and purpose of the button under the pointer.
#[allow(clippy::too_many_arguments)]
pub fn update_tooltip(
    game: Res<Game>,
    mut amounts: ResMut<Amounts>,
    over: Query<(&UiButton, &ComputedNode, &UiGlobalTransform), With<Hovered>>,
    mut texts: Query<(&mut Text, &Slot)>,
    mut colors: Query<(&mut TextColor, &Slot)>,
    mut tip: Query<(&mut Node, &ComputedNode, &ComputedUiTargetCamera), With<Tooltip>>,
    cameras: Query<&Camera>,
) {
    let Ok((mut node, size, camera)) = tip.single_mut() else { return };
    let found = over.iter().filter(|(_, n, _)| n.size().x > 0.0).find_map(|(b, n, tf)| {
        let stance = |s: Stance| Offer { name: s.name().into(), about: s.about().into(), enabled: true, ..default() };
        let o = match (&b.action, explain(&b.action)) {
            (UiAction::Stance(s), _) => stance(*s),
            (_, Some((name, about))) => Offer { name: name.into(), about: about.into(), enabled: true, ..default() },
            _ => offer(&b.action, &game, None)?,
        };
        Some((o, (tf.translation.y - n.size().y / 2.0) * n.inverse_scale_factor))
    });
    let display = if found.is_some() { Display::Flex } else { Display::None };
    if node.display != display {
        node.display = display;
    }
    let Some((o, top)) = found else { return };
    let screen = camera.get().and_then(|c| cameras.get(c).ok()?.logical_viewport_size()).map_or(900.0, |s| s.y);
    let top = px(top.min(screen - size.size().y * size.inverse_scale_factor - 30.0).max(4.0));
    if node.top != top {
        node.top = top;
    }
    set(&mut texts, Slot::TipTitle, &o.name);
    let short = o.note.is_empty() && !o.enabled;
    set(&mut texts, Slot::TipNote, if short { "Not enough resources" } else { &o.note });
    let mut about = o.about;
    if let Some((button, ..)) = over.iter().find(|(_, n, _)| n.size().x > 0.0) {
        let (arms, gifts): (Vec<_>, Vec<String>) = match &button.action {
            UiAction::Produce(id) => game.tech.unit(id).map(|d| (d.weapons().collect(), d.gifts().collect())),
            UiAction::Build(id) => game.tech.building(id).map(|d| (d.weapon.iter().collect(), vec![])),
            _ => None,
        }
        .unwrap_or_default();
        let facts: Vec<String> = arms.iter().flat_map(|w| [w.headline()].into_iter().chain(w.bonuses())).chain(gifts).collect();
        if !facts.is_empty() {
            about += &format!("\n\n{}", facts.join("\n"));
        }
    }
    set(&mut texts, Slot::TipBody, &about);
    // Red is for what stands in the way, not for work under way or done.
    let color = if !o.done && o.queued == 0 || short { LOW } else { game.faction().theme().dim };
    for (mut c, _) in colors.iter_mut().filter(|c| *c.1 == Slot::TipNote) {
        c.set_if_neq(TextColor(color));
    }
    if amounts.cost != o.cost {
        amounts.cost = o.cost;
    }
}

/// The ore under the pointer, or what to think of when building there. Beside the
/// pointer, as nothing in the side panel should move while it is on the map.
#[allow(clippy::too_many_arguments)]
pub fn update_pointer_note(
    (game, mode, hint): (Res<Game>, Res<Mode>, Res<PlacementHint>),
    (hover, over_ui, drag): (Res<crate::input::HoverHex>, Res<PointerOverUi>, Res<DragBox>),
    windows: Query<&Window, With<PrimaryWindow>>,
    selected: Query<(), (With<Selected>, Or<(With<Unit>, With<Building>)>)>,
    mut note: Query<(&mut Node, &ComputedNode, &Children), With<PointerNote>>,
    mut texts: Query<&mut Text>,
) {
    let Ok((mut node, size, children)) = note.single_mut() else { return };
    let text = match &*mode {
        _ if over_ui.0 || drag.active() => String::new(),
        Mode::Placing(_) => hint.0.trim_end().to_string(),
        Mode::Normal if selected.is_empty() => match hover.0.and_then(|h| game.ore(h)) {
            Some((left, all)) if left > 0.0 => format!("Iron ore: {left:.0} of {all:.0} left"),
            Some(_) => "Iron ore: all gone".into(),
            None => String::new(),
        },
        _ => String::new(),
    };
    let at = windows.single().ok().and_then(|w| Some((w.cursor_position()?, w.size()))).filter(|_| !text.is_empty());
    let Some((at, screen)) = at else {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    };
    for c in children {
        if let Ok(mut t) = texts.get_mut(*c)
            && t.0 != text
        {
            t.0 = text.clone();
        }
    }
    // Below on the right, or on the other side where there is no room.
    let size = size.size() * size.inverse_scale_factor;
    let room = screen - Vec2::new(PANEL_W, 24.0) - size;
    let beside = |at: f32, room: f32, size: f32| if at + 20.0 > room { at - size - 10.0 } else { at + 20.0 };
    (node.left, node.top) = (px(beside(at.x, room.x, size.x)), px(beside(at.y, room.y, size.y)));
    node.display = Display::Flex;
}

/// Fill in the rows of resource icons.
pub fn update_amounts(
    amounts: Res<Amounts>,
    game: Res<Game>,
    mut rows: Query<(&Row, &mut Node), Without<Chip>>,
    mut chips: Query<(&Chip, &mut Node), Without<Row>>,
    mut texts: Query<(&ChipText, &mut Text, &mut TextColor)>,
) {
    let of = |row: Row| match row {
        Row::Makes => amounts.makes,
        Row::Uses => amounts.uses,
        Row::Cost => amounts.cost,
    };
    let show = |node: &mut Mut<Node>, on: bool| {
        let display = if on { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    };
    for (row, mut node) in &mut rows {
        show(&mut node, of(*row) != Stock::default());
    }
    for (Chip(row, i), mut node) in &mut chips {
        show(&mut node, of(*row).array()[*i] > 0.0);
    }
    let stock = game.view.economy.stock.array();
    let text = game.faction().theme().text;
    for (ChipText(row, i), mut t, mut color) in &mut texts {
        let amount = of(*row).array()[*i];
        let label = format!("{}{}", (amount * 10.0).round() / 10.0, if *row == Row::Cost { "" } else { "/s" });
        if t.0 != label {
            t.0 = label;
        }
        let short = *row == Row::Cost && stock[*i] < amount;
        color.set_if_neq(TextColor(if short { LOW } else { text }));
    }
}

pub fn update_drag_box(drag: Res<DragBox>, mode: Res<Mode>, mut q: Query<&mut Node, With<DragBoxNode>>) {
    let Ok(mut n) = q.single_mut() else { return };
    match drag.start {
        Some(start) if drag.active() && *mode == Mode::Normal => {
            let min = start.min(drag.current);
            let size = (start - drag.current).abs();
            n.display = Display::Flex;
            n.left = px(min.x);
            n.top = px(min.y);
            n.width = px(size.x);
            n.height = px(size.y);
        }
        _ => {
            if n.display != Display::None {
                n.display = Display::None;
            }
        }
    }
}
