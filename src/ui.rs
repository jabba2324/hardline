//! HUD: resource bar, side panel (minimap, selection, icon menu), tooltip,
//! toasts, the box-select rectangle and the choice of factions. It is built anew
//! in the player's faction's colours whenever they change sides.

use crate::assets::Icons;
use crate::camera::CameraRig;
use crate::game::*;
use crate::input::DragBox;
use crate::tech::TechTree;
use crate::GameMapRes;
use crate::economy::{Economy, Plant, Stock};
use crate::faction::{Faction, Picker, Player, Theme};
use crate::lighting::Clock;
use crate::units::Vitals;
use bevy::asset::RenderAssetUsages;
use bevy::picking::events::{PointerClick, PointerDrag, PointerOut, PointerOver};
use bevy::picking::Pickable;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::ui::UiGlobalTransform;

pub const PANEL_W: f32 = 270.0;
const MINIMAP: f32 = 180.0;
const MINIMAP_RES: u32 = 256;

const LOW: Color = Color::srgb(1.0, 0.42, 0.32);
const ENERGY: Color = Color::srgb(0.98, 0.8, 0.25);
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
pub struct StockText(usize);
/// Loading screen.
#[derive(Component)]
pub struct Curtain;
#[derive(Component)]
pub struct EnergyBar;
#[derive(Component)]
pub struct ClockText;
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
/// Picture of what is selected.
#[derive(Component)]
pub struct Portrait;
#[derive(Component)]
pub struct Tooltip;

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
/// One of the sides to choose from.
#[derive(Component)]
pub struct Card;

#[derive(Component)]
pub struct Hovered;

fn font(size: f32) -> TextFont {
    TextFont { font_size: FontSize::Px(size), ..default() }
}

pub fn minimap_image(map: &crate::map::GameMap) -> Image {
    Image::new(
        Extent3d { width: MINIMAP_RES, height: MINIMAP_RES, depth_or_array_layers: 1 },
        TextureDimension::D2,
        map.to_rgba(MINIMAP_RES, MINIMAP_RES),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

pub fn spawn_curtain(mut commands: Commands, mut images: ResMut<Assets<Image>>, map: Res<GameMapRes>) {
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
            c.spawn((Text::new("Preparing the landscape..."), font(18.0), TextColor(Color::srgb(0.5, 0.54, 0.58))));
        });
    commands.insert_resource(MinimapImage(images.add(minimap_image(&map.0))));
    commands.init_resource::<Amounts>();
}

/// A picture, or an empty space of the same size where there is none.
fn picture(image: Option<Handle<Image>>, w: f32, h: f32) -> impl Bundle {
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

pub fn build_hud(
    mut commands: Commands,
    tech: Res<TechTree>,
    icons: Res<Icons>,
    player: Res<Player>,
    minimap: Res<MinimapImage>,
    old: Query<Entity, With<Hud>>,
) {
    for e in &old {
        commands.entity(e).despawn();
    }
    let side = player.faction;
    let t = side.theme();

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
            BackgroundColor(t.panel),
            BorderColor::all(t.edge),
        ))
        .with_children(|bar| {
            for i in SHOWN {
                bar.spawn(Node { align_items: AlignItems::Center, column_gap: px(7), ..default() }).with_children(|r| {
                    r.spawn(picture(icons.get(Stock::NAMES[i]), 24.0, 24.0));
                    r.spawn((Text::new(""), font(15.0), TextColor(t.text), StockText(i)));
                    if i == 0 {
                        // Battery gauge.
                        r.spawn((
                            Node { width: px(90), height: px(8), border_radius: BorderRadius::all(px(2)), ..default() },
                            BackgroundColor(t.button),
                        ))
                        .with_children(|g| {
                            g.spawn((
                                Node { width: px(0), height: Val::Percent(100.0), border_radius: BorderRadius::all(px(2)), ..default() },
                                BackgroundColor(ENERGY),
                                EnergyBar,
                            ));
                        });
                    }
                });
            }
            bar.spawn((Text::new(""), font(14.0), TextColor(t.dim), Node { margin: UiRect::left(Val::Auto), ..default() }, ClockText));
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
                padding: UiRect::all(px(9)),
                border: UiRect::left(px(2)),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                ..default()
            },
            BackgroundColor(t.panel),
            BorderColor::all(t.edge),
        ))
        .with_children(|panel| {
            if side == Faction::StarFederation {
                for (x, y) in [(true, true), (true, false), (false, true), (false, false)] {
                    let near = |on: bool| if on { px(5) } else { Val::Auto };
                    panel.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            width: px(7),
                            height: px(7),
                            left: near(x),
                            right: near(!x),
                            top: near(y),
                            bottom: near(!y),
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(t.edge),
                        Pickable::IGNORE,
                    ));
                }
            }
            // Minimap with a marker for the camera focus.
            panel
                .spawn((
                    Node {
                        width: px(MINIMAP),
                        height: px(MINIMAP),
                        flex_shrink: 0.0,
                        align_self: AlignSelf::Center,
                        border: UiRect::all(px(1)),
                        ..default()
                    },
                    BorderColor::all(t.edge),
                    ImageNode::new(minimap.0.clone()),
                    Minimap,
                ))
                .observe(minimap_click)
                .observe(minimap_drag)
                .with_children(|m| {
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

            // Selection.
            panel
                .spawn(Node { flex_direction: FlexDirection::Column, row_gap: px(3), min_height: px(158), flex_shrink: 0.0, ..default() })
                .with_children(|sel| {
                    sel.spawn(Node { column_gap: px(8), align_items: AlignItems::Center, min_height: px(84), ..default() }).with_children(|top| {
                        top.spawn((
                            Node {
                                border: UiRect::all(px(1)),
                                padding: UiRect::all(px(2)),
                                flex_shrink: 0.0,
                                border_radius: BorderRadius::all(px(t.corner)),
                                ..default()
                            },
                            BackgroundColor(t.button),
                            BorderColor::all(t.edge),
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
            panel.spawn((Text::new(""), font(12.0), TextColor(t.accent), Slot::Heading));
            panel
                .spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: px(GAP), row_gap: px(GAP), flex_shrink: 0.0, ..default() })
                .with_children(|grid| {
                    for u in &tech.units {
                        cell(grid, UiAction::Produce(u.id.clone()), &u.name, icons.of(side, &u.model), "", &t);
                    }
                    for r in &tech.research {
                        // A new unit's own picture, else one for the upgrade.
                        let unit = r.unit.as_ref().and_then(|u| icons.of(side, &tech.unit(u)?.model));
                        let icon = unit.or_else(|| icons.get(&r.id)).or_else(|| icons.get("upgrade"));
                        cell(grid, UiAction::Research(r.id.clone()), &r.name, icon, "", &t);
                    }
                    for (i, b) in tech.buildings.iter().filter(|b| b.placeable).enumerate() {
                        let key = "1234567890-=".get(i..i + 1).unwrap_or("");
                        cell(grid, UiAction::Build(b.id.clone()), &b.name, icons.of(side, &b.model), key, &t);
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
            BackgroundColor(t.panel.with_alpha(0.97)),
            BorderColor::all(t.edge),
        ))
        .with_children(|tip| {
            tip.spawn((Text::new(""), font(14.0), TextColor(t.accent), Slot::TipTitle, Pickable::IGNORE));
            amounts(tip, Row::Cost, "", &icons, &t);
            tip.spawn((Text::new(""), font(11.5), TextColor(LOW), Slot::TipNote, Pickable::IGNORE));
            tip.spawn((Text::new(""), font(11.5), TextColor(t.text), Slot::TipBody, Pickable::IGNORE));
        });

    // Controls.
    commands.spawn((
        Hud,
        Node { position_type: PositionType::Absolute, left: px(0), right: px(PANEL_W), bottom: px(0), padding: UiRect::axes(px(14), px(3)), ..default() },
        BackgroundColor(t.panel.with_alpha(0.55)),
        Pickable::IGNORE,
        children![(
            Text::new(
                "WASD pan  |  Wheel zoom  |  Q/E rotate  |  Left select, drag box  |  Right move  |  Ctrl+Right attack  |  \
                 Space deploy  |  1-0 - = build  |  H home  |  G grid  |  F5 new map  |  F6 restart  |  F7 faction",
            ),
            font(10.5),
            TextColor(t.text.with_alpha(0.75)),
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
fn clickable(button: &mut EntityCommands, action: UiAction) {
    button
        .insert(UiButton { action })
        .observe(|click: On<PointerClick>, q: Query<&UiButton>, mut actions: ResMut<UiActions>| {
            if let Ok(b) = q.get(click.entity) {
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
        BackgroundColor(t.button),
        BorderColor::all(t.edge.with_alpha(0.35)),
    ));
    b.with_children(|b| {
        b.spawn((Text::new(label), font(12.0), TextColor(t.text), Pickable::IGNORE));
    });
    clickable(&mut b, action);
}

/// Icon button: picture, name, hotkey, a badge and a progress bar.
fn cell(parent: &mut ChildSpawnerCommands, action: UiAction, name: &str, icon: Option<Handle<Image>>, key: &str, t: &Theme) {
    let width = (PANEL_W - 2.0 * 9.0 - 2.0 - (COLUMNS - 1.0) * GAP) / COLUMNS;
    let mut c = parent.spawn((
        Node {
            display: Display::None,
            width: px(width),
            min_height: px(83),
            padding: UiRect::new(px(2), px(2), px(3), px(3)),
            border: UiRect::all(px(1)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(t.corner)),
            ..default()
        },
        BackgroundColor(t.button),
        BorderColor::all(t.edge.with_alpha(0.35)),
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
            Node { height: px(52), max_width: Val::Percent(100.0), flex_shrink: 0.0, ..default() },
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

/// Ask which side to play. The game waits until it is answered or put away.
pub fn open_picker(commands: &mut Commands, icons: &Icons) {
    commands.queue(|w: &mut World| w.resource_mut::<Time<Virtual>>().pause());
    let pale = Color::srgb(0.88, 0.90, 0.92);
    commands
        .spawn((
            Picker,
            GlobalZIndex(50),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: px(26),
                ..default()
            },
            BackgroundColor(Color::srgba(0.012, 0.015, 0.02, 0.9)),
        ))
        .with_children(|root| {
            root.spawn((Text::new("CHOOSE YOUR SIDE"), font(30.0), TextColor(pale)));
            root.spawn(Node { column_gap: px(34), justify_content: JustifyContent::Center, width: Val::Percent(100.0), ..default() }).with_children(|row| {
                for f in Faction::ALL {
                    let t = f.theme();
                    let mut card = row.spawn((
                        Card,
                        Node {
                            width: px(560),
                            max_width: Val::Percent(46.0),
                            flex_direction: FlexDirection::Column,
                            align_items: AlignItems::Center,
                            padding: UiRect::all(px(18)),
                            row_gap: px(12),
                            border: UiRect::all(px(2)),
                            border_radius: BorderRadius::all(px(t.corner * 2.0)),
                            ..default()
                        },
                        BackgroundColor(t.panel),
                        BorderColor::all(t.edge.with_alpha(0.4)),
                    ));
                    card.with_children(|c| {
                        c.spawn((
                            Node { width: Val::Percent(100.0), aspect_ratio: Some(720.0 / 400.0), ..default() },
                            ImageNode::new(icons.of(f, "card").unwrap_or_default()),
                            Pickable::IGNORE,
                        ));
                        c.spawn((Node { align_items: AlignItems::Center, column_gap: px(12), ..default() }, Pickable::IGNORE)).with_children(|r| {
                            r.spawn(picture(icons.of(f, "emblem"), 46.0, 46.0));
                            r.spawn((Text::new(f.name()), font(28.0), TextColor(t.accent), Pickable::IGNORE));
                        });
                        c.spawn((Text::new(f.motto()), font(13.0), TextColor(t.text), Pickable::IGNORE));
                    });
                    clickable(&mut card, UiAction::Join(f));
                }
            });
            root.spawn((
                Text::new("Both sides play by the same rules. F7 changes sides later and restarts the map."),
                font(12.0),
                TextColor(pale.with_alpha(0.6)),
            ));
        });
}

pub fn light_cards(mut cards: Query<(&UiButton, &mut BorderColor, Has<Hovered>), With<Card>>) {
    for (b, mut border, hovered) in &mut cards {
        if let UiAction::Join(f) = b.action {
            let color = f.theme().edge.with_alpha(if hovered { 1.0 } else { 0.4 });
            border.set_if_neq(BorderColor::all(color));
        }
    }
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
    map: Res<GameMapRes>,
    mut rig: ResMut<CameraRig>,
) {
    if let Ok((node, tf)) = q.single()
        && let Some(p) = minimap_to_world(click.pointer.position, node, tf, &map.0)
    {
        rig.focus.x = p.x;
        rig.focus.z = p.y;
    }
}

fn minimap_drag(
    drag: On<PointerDrag>,
    q: Query<(&ComputedNode, &UiGlobalTransform), With<Minimap>>,
    map: Res<GameMapRes>,
    mut rig: ResMut<CameraRig>,
) {
    if let Ok((node, tf)) = q.single()
        && let Some(p) = minimap_to_world(drag.pointer.position, node, tf, &map.0)
    {
        rig.focus.x = p.x;
        rig.focus.z = p.y;
    }
}

pub fn update_minimap_marker(
    rig: Res<CameraRig>,
    map: Res<GameMapRes>,
    mut q: Query<&mut Node, With<MinimapCamera>>,
) {
    let world = map.0.world_size() + Vec2::splat(2.0);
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
    economy: Res<Economy>,
    clock: Res<Clock>,
    tech: Res<TechTree>,
    toast: Res<Toast>,
    player: Res<Player>,
    mut texts: ParamSet<(
        Query<(&mut Text, &mut TextColor, &StockText)>,
        TextOf<ClockText>,
        TextOf<ToastText>,
    )>,
    mut gauge: Query<&mut Node, With<EnergyBar>>,
) {
    let (stock, net) = (economy.stock.array(), economy.net.array());
    for (mut t, mut c, StockText(i)) in &mut texts.p0() {
        let amount = if *i == 0 {
            format!("{}/{}", stock[0] as i32, economy.energy_cap as i32)
        } else {
            format!("{}", stock[*i] as i32)
        };
        let label = format!("{amount}  {:+.1}", net[*i] + 0.0);
        if t.0 != label {
            t.0 = label;
        }
        c.0 = if *i == 0 && economy.power < 0.995 { LOW } else { player.faction.theme().text };
    }
    if let Ok(mut n) = gauge.single_mut() {
        n.width = Val::Percent(economy.stock.energy / economy.energy_cap.max(1.0) * 100.0);
    }
    if let Ok((mut t, _)) = texts.p1().single_mut() {
        let (now, next) = if clock.is_day() { ("sun", "sunset") } else { ("night", "sunrise") };
        let sun = if clock.is_day() { format!(" {:.0}%", economy.sun * 100.0) } else { String::new() };
        let label = format!("Day {}, {now}{sun}  |  {next} in {:.0}s", clock.days, clock.until_change(tech.day_length));
        if t.0 != label {
            t.0 = label;
        }
    }
    if let Ok((mut t, mut c)) = texts.p2().single_mut() {
        if t.0 != toast.text {
            t.0 = toast.text.clone();
        }
        c.0 = player.faction.theme().text.with_alpha(toast.timer.clamp(0.0, 1.0));
    }
}

/// A button's state and what its tooltip says.
#[derive(Default)]
struct Offer {
    name: String,
    about: String,
    cost: Stock,
    /// Why it can't be had right now.
    note: String,
    badge: String,
    /// How far the one being made is, 0..1.
    progress: f32,
    enabled: bool,
}

/// Every production queue, and which belongs to the selected building.
type Queues<'w, 's> = Query<'w, 's, (&'static Production, Has<Selected>)>;

fn offer(action: &UiAction, tech: &TechTree, economy: &Economy, drones: bool, queues: &Queues) -> Option<Offer> {
    let mut o = Offer::default();
    match action {
        UiAction::Produce(id) => {
            let def = tech.unit(id)?;
            (o.name, o.about, o.cost) = (def.name.clone(), format!("{}. {}", def.kind.name(), def.description), def.cost);
            if let Some(r) = tech.locked_by(id) {
                o.note = format!("Research {} first", r.name);
            }
            if let Some((p, _)) = queues.iter().find(|q| q.1) {
                let n = p.queue.iter().filter(|q| *q == id).count();
                if n > 0 {
                    o.badge = format!("x{n}");
                }
                if p.queue.front() == Some(id) {
                    o.progress = p.progress / def.build_time;
                }
            }
        }
        UiAction::Research(id) => {
            let def = tech.research(id)?;
            (o.name, o.about, o.cost) = (def.name.clone(), tech.effect(def), def.cost);
            let first = tech.research_first(def);
            if tech.done.contains(id) {
                (o.badge, o.note) = ("DONE".into(), "Researched".into());
            } else if let Some((p, _)) = queues.iter().find(|(p, _)| p.queue.contains(id)) {
                o.note = "In progress".into();
                if p.queue.front() == Some(id) {
                    o.progress = p.progress / def.time;
                    o.badge = format!("{:.0}%", o.progress * 100.0);
                } else {
                    o.badge = "NEXT".into();
                }
            } else if !first.is_empty() {
                o.note = format!("Needs {}", first.join(", "));
            }
        }
        UiAction::Build(id) => {
            let def = tech.building(id)?;
            (o.name, o.about, o.cost) = (def.name.clone(), def.description.clone(), def.cost);
            let missing = tech.missing(def, &economy.owned);
            if !missing.is_empty() {
                o.note = format!("Needs {}", missing.join(", "));
            } else if !drones {
                o.note = "Needs a Builder Drone".into();
            }
        }
        _ => return None,
    }
    o.enabled = o.note.is_empty() && economy.stock.covers(o.cost);
    Some(o)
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
    tech: Res<TechTree>,
    economy: Res<Economy>,
    (player, icons): (Res<Player>, Res<Icons>),
    (mode, hint): (Res<Mode>, Res<PlacementHint>),
    mut amounts: ResMut<Amounts>,
    sel_units: Query<(&Unit, &Faction, &Vitals), With<Selected>>,
    drones: Query<(), With<crate::drone::Drone>>,
    sel_buildings: Query<(&Building, &Faction, &Hull, Option<&Construction>, Option<&Production>), With<Selected>>,
    queues: Queues,
    mut texts: Query<(&mut Text, &Slot)>,
    mut portrait: Query<(&mut ImageNode, &mut Node), (With<Portrait>, Without<CellIcon>)>,
    mut buttons: Query<(&UiButton, &mut Node, &mut BackgroundColor, &mut BorderColor, Has<Hovered>, &Children), (Without<Portrait>, Without<Card>)>,
    mut cells: Query<&mut ImageNode, (With<CellIcon>, Without<Portrait>)>,
    mut badges: Query<&mut Text, (With<Badge>, Without<Slot>)>,
    mut bars: Query<&mut Node, (With<Progress>, Without<UiButton>, Without<Portrait>)>,
) {
    let (mut title, mut body) = (String::new(), String::new());
    let (mut makes, mut uses) = (Stock::default(), Stock::default());
    let mut producing: Vec<String> = vec![];
    let mut has_queue = false;
    let mut researching = false;
    // Factories and academies show what they make in place of the build menu.
    let mut own_menu = false;
    let mut picture = (player.faction, "emblem".to_string());
    let units: Vec<_> = sel_units.iter().collect();
    if let Some((unit, faction, vitals)) = units.first() {
        if let Some(d) = tech.unit(&unit.def) {
            picture = (**faction, d.model.clone());
            if units.len() == 1 {
                title = format!("{}\n{}\n{}", d.name, d.kind.name(), vitals.describe(d));
                body = d.description.clone();
            } else {
                title = format!("{} units selected", units.len());
            }
        }
    } else if let Some((b, faction, hull, cons, prod)) = sel_buildings.iter().next() {
        if let Some(def) = tech.building(&b.def) {
            picture = (*faction, def.model.clone());
            title = format!("{}\nHealth {:.0}/{:.0}\n", def.name, hull.health, hull.max);
            if let Some(c) = cons {
                title += &format!("Under construction {:.0}%", c.progress / c.total * 100.0);
                if !c.unaided {
                    body = match c.builders {
                        0 => "Waiting for a Builder Drone\n".to_string(),
                        1 => "1 drone building\n".to_string(),
                        n => format!("{n} drones building\n"),
                    };
                }
            } else if !b.online {
                body = "OFFLINE: no relay link to a Command Hub. Bridge the gap with a Relay Post.\n".into();
            } else {
                makes = Plant { def, ore_tiles: b.ore_tiles }.output(if def.solar { economy.sun } else { 1.0 });
                uses = def.uses;
                if def.solar && economy.sun == 0.0 {
                    body += "No sun: producing nothing\n";
                }
                if def.storage > 0.0 {
                    title += &format!("Stores {:.0} energy\n", def.storage);
                }
                if let Some(p) = prod {
                    producing = def.produces.clone();
                    researching = def.researches;
                    own_menu = !def.hub;
                    if let Some(front) = p.queue.front() {
                        has_queue = true;
                        let (name, _, total) = tech.item(front).unwrap_or(("", Default::default(), 1.0));
                        let more = if p.queue.len() > 1 { format!(", {} more", p.queue.len() - 1) } else { String::new() };
                        body += &format!("{} {:.0}%{more}\n", name, p.progress / total * 100.0);
                    }
                }
            }
            body += &def.description;
        }
    } else {
        title = player.faction.name().into();
        body = match &*mode {
            Mode::Placing(id) if hint.0.is_empty() => {
                format!("Placing...\n{}", tech.building(id).map_or("", |d| d.description.as_str()))
            }
            Mode::Placing(_) => hint.0.to_string(),
            Mode::Normal => "Nothing selected".into(),
        };
    }
    set(&mut texts, Slot::Title, title.trim_end());
    set(&mut texts, Slot::Body, &body);
    set(&mut texts, Slot::Heading, if researching { "RESEARCH" } else if own_menu { "PRODUCE" } else { "BUILD" });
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

    let t = player.faction.theme();
    let can_deploy = units.iter().any(|(u, ..)| tech.unit(&u.def).is_some_and(|d| d.deploys_into.is_some()));
    for (btn, mut node, mut bg, mut border, hovered, children) in &mut buttons {
        let visible = match &btn.action {
            UiAction::Deploy => can_deploy,
            UiAction::CancelProduction => has_queue,
            UiAction::Produce(id) => producing.contains(id),
            UiAction::Research(_) => researching,
            UiAction::Build(_) => !own_menu,
            UiAction::FocusHome | UiAction::Join(_) => false,
        };
        let display = if visible { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        if !visible {
            continue;
        }
        let o = offer(&btn.action, &tech, &economy, !drones.is_empty(), &queues);
        let enabled = o.as_ref().is_none_or(|o| o.enabled);
        let active = matches!((&btn.action, &*mode), (UiAction::Build(a), Mode::Placing(b)) if a == b);
        bg.set_if_neq(BackgroundColor(match () {
            _ if active => t.active,
            _ if !enabled => t.off,
            _ if hovered => t.hover,
            _ => t.button,
        }));
        border.set_if_neq(BorderColor::all(if hovered || active { t.edge } else { t.edge.with_alpha(0.35) }));
        let Some(o) = o else { continue };
        // Things still locked are shadows; ones you are only short of are dimmed.
        let lit = o.enabled || o.badge == "DONE" || o.progress > 0.0;
        let tint = if lit { Color::WHITE } else if o.note.is_empty() { Color::srgb(0.55, 0.55, 0.55) } else { Color::srgba(0.42, 0.42, 0.44, 0.9) };
        for c in children.iter() {
            if let Ok(mut image) = cells.get_mut(c)
                && image.color != Color::NONE
                && image.color != tint
            {
                image.color = tint;
            }
            if let Ok(mut text) = badges.get_mut(c)
                && text.0 != o.badge
            {
                text.0 = o.badge.clone();
            }
            if let Ok(mut bar) = bars.get_mut(c) {
                let width = Val::Percent(o.progress.clamp(0.0, 1.0) * 100.0);
                if bar.width != width {
                    bar.width = width;
                }
            }
        }
    }
}

/// Name, price and purpose of the button under the pointer.
#[allow(clippy::too_many_arguments)]
pub fn update_tooltip(
    tech: Res<TechTree>,
    economy: Res<Economy>,
    mut amounts: ResMut<Amounts>,
    drones: Query<(), With<crate::drone::Drone>>,
    queues: Queues,
    over: Query<(&UiButton, &ComputedNode, &UiGlobalTransform), With<Hovered>>,
    mut texts: Query<(&mut Text, &Slot)>,
    (player, mut colors): (Res<Player>, Query<(&mut TextColor, &Slot)>),
    mut tip: Query<(&mut Node, &ComputedNode, &ComputedUiTargetCamera), With<Tooltip>>,
    cameras: Query<&Camera>,
) {
    let Ok((mut node, size, camera)) = tip.single_mut() else { return };
    let found = over.iter().filter(|(_, n, _)| n.size().x > 0.0).find_map(|(b, n, tf)| {
        Some((offer(&b.action, &tech, &economy, !drones.is_empty(), &queues)?, (tf.translation.y - n.size().y / 2.0) * n.inverse_scale_factor))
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
    set(&mut texts, Slot::TipBody, &o.about);
    // Red is for what stands in the way, not for work under way or done.
    let color = if o.badge.is_empty() || short { LOW } else { player.faction.theme().dim };
    for (mut c, _) in colors.iter_mut().filter(|c| *c.1 == Slot::TipNote) {
        c.set_if_neq(TextColor(color));
    }
    if amounts.cost != o.cost {
        amounts.cost = o.cost;
    }
}

/// Fill in the rows of resource icons.
pub fn update_amounts(
    amounts: Res<Amounts>,
    economy: Res<Economy>,
    player: Res<Player>,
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
    let stock = economy.stock.array();
    let text = player.faction.theme().text;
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
