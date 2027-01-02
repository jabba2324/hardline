//! Mouse and keyboard: hover, selection (click and box), orders to units,
//! building placement and hotkeys.

use hardline_sim::texts::text;
use crate::assets::Models;
use crate::camera::{MainCamera, ray_to_ground};
use crate::combat::Weapon;
use crate::game::*;
use crate::hex::Hex;
use crate::menu::{Choice, Overlay};
use crate::play::{Entities, Game, Pending};
use crate::towns;
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::PointerId;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::{CursorIcon, CustomCursor, CustomCursorImage, PrimaryWindow};
use hardline_client::Action;
use hardline_sim::Id;
use hardline_sim::proto::Command;
use hardline_sim::units::{Kind, Stance};
use hardline_sim::view::Target;

#[derive(Resource, Default)]
pub struct PointerOverUi(pub bool);

/// The hex under the cursor, if any.
#[derive(Resource, Default)]
pub struct HoverHex(pub Option<Hex>);

/// An MCV under the cursor that a right click would deploy, and whether it can
/// be done where it stands.
#[derive(Resource, Default, Debug, PartialEq)]
pub struct DeployHint(pub Option<(Id, bool)>);

/// The cursors for that, instead of the system's.
#[derive(Resource)]
pub struct Cursors {
    deploy: CursorIcon,
    blocked: CursorIcon,
}

pub fn make_cursors(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut cursor = |blocked: bool| {
        let image = Image::new(
            Extent3d { width: CURSOR, height: CURSOR, depth_or_array_layers: 1 },
            TextureDimension::D2,
            deploy_picture(blocked),
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        );
        let middle = CURSOR as u16 / 2;
        CursorIcon::Custom(CustomCursor::Image(CustomCursorImage { handle: images.add(image), hotspot: (middle, middle), ..default() }))
    };
    let cursors = Cursors { deploy: cursor(false), blocked: cursor(true) };
    commands.insert_resource(cursors);
}

/// Side of the cursors, in pixels.
pub const CURSOR: u32 = 44;

/// An arrow down onto a pad; crossed out in red when it is blocked. RGBA.
pub fn deploy_picture(blocked: bool) -> Vec<u8> {
    // Distances to each shape, negative inside.
    let slab = |p: Vec2, at: Vec2, half: Vec2| {
        let d = (p - at).abs() - half;
        d.max(Vec2::ZERO).length() + d.max_element().min(0.0)
    };
    let arrow = |p: Vec2| {
        let shaft = slab(p, Vec2::new(0.0, -8.5), Vec2::new(2.8, 6.0));
        let head = (Vec2::new(p.x.abs(), p.y - 7.0).dot(Vec2::new(1.0, 1.0).normalize())).max(-3.5 - p.y);
        let pad = slab(p, Vec2::new(0.0, 12.0), Vec2::new(12.0, 1.8));
        let ends = slab(Vec2::new(p.x.abs(), p.y), Vec2::new(11.0, 9.0), Vec2::new(1.6, 4.5));
        shaft.min(head).min(pad).min(ends)
    };
    let sign = |p: Vec2| {
        let ring = (p.length() - 18.0).abs() - 1.9;
        let bar = slab(Vec2::from_angle(0.785).rotate(p), Vec2::ZERO, Vec2::new(18.0, 1.9));
        ring.min(bar)
    };
    let cover = |d: f32| (0.5 - d).clamp(0.0, 1.0);
    let mut out = Vec::with_capacity((CURSOR * CURSOR * 4) as usize);
    for y in 0..CURSOR {
        for x in 0..CURSOR {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - Vec2::splat(CURSOR as f32 / 2.0);
            let (a, s) = (arrow(p), if blocked { sign(p) } else { f32::MAX });
            // A dark edge, so that it shows on any ground.
            let edge = cover(a.min(s) - 1.8);
            let main = if blocked { Vec3::splat(0.8) } else { Vec3::new(0.4, 1.0, 0.5) };
            let color = Vec3::splat(0.03).lerp(main, cover(a)).lerp(Vec3::new(0.95, 0.16, 0.1), cover(s));
            out.extend((color * 255.0).to_array().map(|c| c as u8));
            out.push((edge * 255.0) as u8);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
pub fn hint_deploy(
    mut commands: Commands,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    (over_ui, mode, overlay, hover): (Res<PointerOverUi>, Res<Mode>, Res<Overlay>, Res<HoverHex>),
    game: Res<Game>,
    cursors: Res<Cursors>,
    units: Query<(&Unit, &GlobalTransform, Has<Selected>)>,
    mut hint: ResMut<DeployHint>,
) {
    let (Ok((window, w)), Ok((cam, cam_tf))) = (windows.single(), cams.single()) else { return };
    let mine = |u: &Unit| u.v.owner == game.you && !game.watching();
    // With others selected, a right click there is an order to them.
    let others = units.iter().any(|(u, _, selected)| selected && mine(u));
    let found = w.cursor_position().filter(|_| !over_ui.0 && *mode == Mode::Normal && *overlay == Overlay::None).and_then(|cursor| {
        units.iter().filter(|(u, _, selected)| mine(u) && (*selected || !others)).find_map(|(u, tf, _)| {
            let def = game.tech.unit(&u.v.def).and_then(|d| game.tech.building(d.deploys_into.as_ref()?))?;
            let near = cam.world_to_viewport(cam_tf, tf.translation() + Vec3::Y * 0.3).is_ok_and(|p| p.distance(cursor) < 22.0);
            if !near && hover.0 != Some(u.v.hex) {
                return None;
            }
            let still = u.v.own.as_ref().is_some_and(|o| o.path.is_empty());
            Some((u.v.id, still && game.scene().placement(def, u.v.hex, Some(u.v.hex)).is_ok()))
        })
    });
    if hint.0 == found {
        return;
    }
    // The picture only depends on whether it can be done.
    if hint.0.map(|h| h.1) != found.map(|h| h.1) {
        commands.entity(window).insert(match found {
            Some((_, true)) => cursors.deploy.clone(),
            Some((_, false)) => cursors.blocked.clone(),
            None => CursorIcon::default(),
        });
    }
    hint.0 = found;
}

/// Outside a match the cursor is the usual one.
pub fn drop_hint(mut commands: Commands, mut hint: ResMut<DeployHint>, windows: Query<Entity, With<PrimaryWindow>>) {
    if hint.0.take().is_some()
        && let Ok(window) = windows.single()
    {
        commands.entity(window).insert(CursorIcon::default());
    }
}

/// Box selection in progress (screen coordinates).
#[derive(Resource, Default)]
pub struct DragBox {
    pub start: Option<Vec2>,
    pub current: Vec2,
}

impl DragBox {
    pub fn active(&self) -> bool {
        self.start.is_some_and(|s| s.distance(self.current) > 6.0)
    }
}

pub fn update_pointer_over_ui(
    hover: Option<Res<HoverMap>>,
    nodes: Query<(), With<Node>>,
    mut over: ResMut<PointerOverUi>,
) {
    over.0 = hover.is_some_and(|h| {
        h.get(&PointerId::Mouse)
            .is_some_and(|hits| hits.keys().any(|e| nodes.contains(*e)))
    });
}

pub fn update_hover_hex(
    windows: Query<&Window, With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    (game, mode, models): (Res<Game>, Res<Mode>, Option<Res<Models>>),
    mut hover: ResMut<HoverHex>,
) {
    hover.0 = None;
    let (Ok(window), Ok((cam, cam_tf))) = (windows.single(), cams.single()) else { return };
    let Some(cursor) = window.cursor_position() else { return };
    let Ok(ray) = cam.viewport_to_world(cam_tf, cursor) else { return };
    if let Some(p) = ray_to_ground(&game.map, ray) {
        let house = models.filter(|_| !matches!(*mode, Mode::Placing(_))).and_then(|m| towns::pointed_at(&game.map, &m, ray, p));
        let h = house.unwrap_or_else(|| Hex::from_plane(Vec2::new(p.x, p.z)));
        if game.map.contains(h) {
            hover.0 = Some(h);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn mouse_input(
    mut commands: Commands,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cams: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    over_ui: Res<PointerOverUi>,
    hover: Res<HoverHex>,
    mut drag: ResMut<DragBox>,
    mut mode: ResMut<Mode>,
    mut game: ResMut<Game>,
    ids: Res<Entities>,
    mut toast: ResMut<Toast>,
    units: Query<(Entity, &Unit, &GlobalTransform, Has<Weapon>)>,
    selected: Query<Entity, With<Selected>>,
    (hint, mut pending): (Res<DeployHint>, ResMut<Pending>),
    guns: Query<&Building, With<Selected>>,
) {
    let Ok(window) = windows.single() else { return };
    let Some(cursor) = window.cursor_position() else {
        drag.start = None;
        return;
    };
    let Ok((cam, cam_tf)) = cams.single() else { return };
    drag.current = cursor;
    let you = game.you;
    let unit_at_cursor = |want: &dyn Fn(Entity) -> bool| {
        units
            .iter()
            .filter(|u| want(u.0))
            .filter_map(|(e, _, tf, _)| Some((e, cam.world_to_viewport(cam_tf, tf.translation() + Vec3::Y * 0.3).ok()?.distance(cursor))))
            .filter(|(_, d)| *d < 30.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(e, _)| e)
    };
    // The drones of a ship do as they please.
    let launched = |u: &Unit| u.v.owner == you && game.tech.is_launched(&u.v.def);
    // Those in the house under the pointer; they can't be seen themselves.
    let inside: Vec<(Entity, u8)> = hover
        .0
        .filter(|h| towns::is_house(&game.map, *h))
        .map(|h| units.iter().filter(|u| u.1.kind.hides() && u.1.v.hex == h).map(|u| (u.0, u.1.v.owner)).collect())
        .unwrap_or_default();
    // The player's own units that are selected: entity, id, can fight.
    let picked: Vec<(Entity, Id, bool)> =
        selected.iter().filter_map(|e| units.get(e).ok()).filter(|u| u.1.v.owner == you).map(|u| (u.0, u.1.v.id, u.3)).collect();

    if buttons.just_pressed(MouseButton::Left) && !over_ui.0 {
        drag.start = Some(cursor);
    }

    // What a button of the HUD asked for, now that there is a place for it.
    let mut aimed = None;
    if buttons.just_released(MouseButton::Left) {
        let Some(start) = drag.start.take() else { return };
        let additive = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);

        if let Mode::Placing(id) = mode.clone() {
            if let Some(at) = hover.0 {
                let checked = game.scene().placement_from_menu(&id, at);
                let wall = game.tech.building(&id).is_some_and(|d| d.wall);
                match checked {
                    Ok(_) => {
                        // Idle drones the player has selected take the job.
                        game.order(Command::Build { building: id, at, drones: picked.iter().map(|p| p.1).collect() });
                        // One piece makes no wall.
                        if !additive && !wall {
                            *mode = Mode::Normal;
                        }
                    }
                    Err(e) => toast.refuse(e),
                }
            }
            return;
        }

        if let Mode::Aiming(aim) = *mode {
            aimed = Some(aim);
        } else if start.distance(cursor) > 6.0 {
            // Box select units.
            let min = start.min(cursor);
            let max = start.max(cursor);
            if !additive {
                for e in &selected {
                    commands.entity(e).remove::<Selected>();
                }
            }
            for (e, u, tf, _) in &units {
                if u.v.owner == you
                    && !launched(u)
                    && u.v.kind != Kind::Mine
                    && let Ok(p) = cam.world_to_viewport(cam_tf, tf.translation())
                    && p.cmpge(min).all()
                    && p.cmple(max).all()
                {
                    commands.entity(e).insert(Selected);
                }
            }
            return;
        }

        // Click: nearest unit on screen, else a building, else clear.
        if aimed.is_none() {
            let building = || hover.0.and_then(|h| ids.0.get(game.occupied.get(&h)?).copied());
            // A click on a house selects everybody in it.
            if let Some((_, owner)) = inside.first() {
                for e in selected.iter().filter(|e| !additive && !inside.iter().any(|i| i.0 == *e)) {
                    commands.entity(e).remove::<Selected>();
                }
                for (e, _) in inside.iter().take(if *owner == you { usize::MAX } else { 1 }) {
                    commands.entity(*e).insert(Selected);
                }
                return;
            }
            let target = unit_at_cursor(&|e| units.get(e).is_ok_and(|u| !launched(u.1))).or_else(building);
            if !additive {
                for e in &selected {
                    if Some(e) != target {
                        commands.entity(e).remove::<Selected>();
                    }
                }
            }
            if let Some(e) = target {
                if additive && selected.contains(e) {
                    commands.entity(e).remove::<Selected>();
                } else {
                    commands.entity(e).insert(Selected);
                }
            }
        }
    }

    let right = buttons.just_pressed(MouseButton::Right);
    if right && *mode != Mode::Normal {
        *mode = Mode::Normal;
        return;
    }
    if right || aimed.is_some() {
        // On the MCV itself. If it can't, the answer says why.
        if let Some((id, _)) = hint.0.filter(|_| aimed.is_none()) {
            pending.deploy(&mut game, id);
            return;
        }
        // Without units, buildings that make some are told where to send them.
        let posts: Vec<Id> = guns.iter().filter(|b| picked.is_empty() && can_rally(&game, b)).map(|b| b.v.id).collect();
        // A super weapon fires whatever is selected, and so does a bomber.
        if aimed == Some(Aim::Bomb) {
            let Some(to) = hover.0.filter(|_| !over_ui.0) else { return };
            *mode = Mode::Normal;
            if let Some(at) = crate::posts::airfield(&game).map(|p| p.0.id) {
                game.order(Command::Strike { at, to });
            }
            return;
        }
        if aimed == Some(Aim::Strike) {
            let Some(to) = hover.0.filter(|_| !over_ui.0) else { return };
            *mode = Mode::Normal;
            if let Some(at) = super_weapon(&game).map(|w| w.0.id) {
                game.order(Command::Strike { at, to });
            }
            return;
        }
        // Turrets that are selected take the order.
        let guns: Vec<Id> = guns.iter().filter(|b| picked.is_empty() && can_aim(&game, b)).map(|b| b.v.id).collect();
        if picked.is_empty() && guns.is_empty() && posts.is_empty() {
            *mode = Mode::Normal;
            return;
        }
        let Some(goal) = hover.0.filter(|_| !over_ui.0) else { return };
        if aimed == Some(Aim::Rally) || aimed.is_none() && guns.is_empty() && !posts.is_empty() {
            *mode = Mode::Normal;
            for at in posts {
                // On the building itself: they stay there.
                let to = (game.occupied.get(&goal) != Some(&at)).then_some(goal);
                game.order(Command::Rally { at, to });
            }
            return;
        }
        let which = |able: &dyn Fn(&Unit) -> bool| -> Vec<Id> { picked.iter().filter(|p| units.get(p.0).is_ok_and(|u| able(u.1))).map(|p| p.1).collect() };
        match aimed {
            // For several mines in a row.
            Some(Aim::Lay) => {
                let units = which(&|u| can_lay(&game, u));
                if units.is_empty() {
                    *mode = Mode::Normal;
                } else {
                    game.order(Command::Lay { units, to: Some(goal) });
                }
                return;
            }
            Some(Aim::Reverse) => {
                *mode = Mode::Normal;
                game.order(Command::Reverse { units: which(&|_| true), to: goal });
                return;
            }
            Some(Aim::Move) => {
                *mode = Mode::Normal;
                game.order(Command::Move { units: which(&|_| true), to: goal });
                return;
            }
            Some(Aim::Unload) => {
                *mode = Mode::Normal;
                let units = which(&|u| can_unload(&game, u));
                if !units.is_empty() {
                    game.order(Command::Unload { units, to: Some(goal) });
                }
                return;
            }
            Some(Aim::Attack) => *mode = Mode::Normal,
            Some(Aim::Board | Aim::Rally | Aim::Salvage | Aim::Strike | Aim::Bomb) | None => {}
        }
        // Scrap Collectors go for a wreck; whoever else is selected goes along.
        let collectors = which(&|u| can_salvage(&game, u));
        if aimed == Some(Aim::Salvage) || aimed.is_none() && !collectors.is_empty() {
            match game.wreck_at(goal).map(|w| w.id) {
                Some(wreck) if !collectors.is_empty() => {
                    *mode = Mode::Normal;
                    let others: Vec<Id> = picked.iter().map(|p| p.1).filter(|id| !collectors.contains(id)).collect();
                    if aimed.is_none() && !others.is_empty() {
                        game.order(Command::Move { units: others, to: goal });
                    }
                    game.order(Command::Salvage { units: collectors, wreck });
                    return;
                }
                _ if aimed.is_some() => {
                    toast.refuse(text("orders.there_no_wreck"));
                    return;
                }
                _ => {}
            }
        }
        let forced = aimed == Some(Aim::Attack) || aimed.is_none() && (keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight));
        // Enemies get attacked. With Ctrl anything does: own units and
        // buildings, or a spot on the ground.
        let fair = |owner: u8| forced || !game.view.ours(owner);
        // Ctrl on a house always means the house itself, and so does the button unless there
        // are enemies inside.
        let ctrl = keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight);
        let house = forced && towns::is_house(&game.map, goal) && (ctrl || inside.iter().all(|i| game.view.ours(i.1)));
        let hidden = inside.iter().find(|i| fair(i.1) && !picked.iter().any(|p| p.0 == i.0)).map(|i| i.0);
        let unit = hidden.or_else(|| unit_at_cursor(&|e| !picked.iter().any(|p| p.0 == e) && units.get(e).is_ok_and(|u| fair(u.1.v.owner))));
        let building = game.occupied.get(&goal).filter(|id| game.view.buildings.iter().any(|b| b.id == **id && fair(b.owner)));
        let target = match (unit.and_then(|e| units.get(e).ok()), building) {
            _ if house => Some(Target::Ground(goal)),
            (Some(u), _) => Some(Target::Unit(u.1.v.id)),
            (_, Some(b)) => Some(Target::Building(*b)),
            _ => forced.then_some(Target::Ground(goal)),
        };
        // Infantry goes on board one of its own ships or vehicles.
        if target.is_none() || aimed == Some(Aim::Board) {
            let ship = unit_at_cursor(&|e| units.get(e).is_ok_and(|u| u.1.v.owner == you && game.tech.unit(&u.1.v.def).is_some_and(|d| d.carries > 0)));
            let foot: Vec<Id> = picked.iter().filter(|p| units.get(p.0).is_ok_and(|u| u.1.kind.berths().is_some())).map(|p| p.1).collect();
            if let Some(u) = ship.and_then(|e| units.get(e).ok())
                && !foot.is_empty()
            {
                let ship = u.1.v.id;
                *mode = Mode::Normal;
                game.order(Command::Board { units: foot, ship });
                return;
            }
            if aimed.is_some() {
                toast.refuse(text("orders.click_one_own_carries"));
                return;
            }
        }
        if !guns.is_empty() {
            game.order(Command::Attack { units: guns, target: target.unwrap_or(Target::Ground(goal)) });
            return;
        }
        match target {
            Some(target) => {
                // Supply drones have no gun, but know what to do about a mine.
                let mine = matches!(target, Target::Unit(id) if game.view.units.iter().any(|u| u.id == id && u.kind == Kind::Mine));
                // And mine drones what to do with a spot on the ground.
                let spot = matches!(target, Target::Ground(_));
                let able = |p: &&(Entity, Id, bool)| p.2 || spot && units.get(p.0).is_ok_and(|u| can_lay(&game, u.1)) || mine && units.get(p.0).is_ok_and(|u| game.tech.unit(&u.1.v.def).is_some_and(|d| d.defuses.is_some()));
                let units: Vec<Id> = picked.iter().filter(able).map(|p| p.1).collect();
                if units.is_empty() {
                    toast.refuse(text("orders.nothing_selected_can_fire"));
                } else {
                    game.order(Command::Attack { units, target });
                }
            }
            None => {
                game.order(Command::Move { units: picked.iter().map(|p| p.1).collect(), to: goal });
            }
        }
    }
}

/// Keys that act on the match (camera keys live in camera.rs).
#[allow(clippy::too_many_arguments)]
pub fn keyboard_input(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut mode: ResMut<Mode>,
    mut actions: ResMut<UiActions>,
    mut overlay: ResMut<Overlay>,
    mut game: ResMut<Game>,
    (tab, open): (Res<Tab>, Res<MenuOpen>),
    selected: Query<(Entity, Option<&Unit>), With<Selected>>,
    switched: Query<&Building, With<Selected>>,
) {
    if keys.just_pressed(KeyCode::F10) || keys.just_pressed(KeyCode::Escape) && *overlay != Overlay::None {
        *overlay = if *overlay == Overlay::None { Overlay::Pause } else { Overlay::None };
    } else if keys.just_pressed(KeyCode::Escape) {
        // Those who were to be told where stay selected.
        let aiming = matches!(*mode, Mode::Aiming(_));
        // And those whose orders come back.
        let back = *mode == Mode::Normal && open.0 && selected.iter().any(|s| s.1.is_some());
        if back {
            actions.0.push(UiAction::Orders);
        } else if *mode != Mode::Normal {
            *mode = Mode::Normal;
        } else if selected.is_empty() {
            *overlay = Overlay::Pause;
        }
        for (e, _) in selected.iter().filter(|_| !aiming && !open.0) {
            commands.entity(e).remove::<Selected>();
        }
    }
    if keys.just_pressed(KeyCode::Space) || keys.just_pressed(KeyCode::Enter) {
        actions.0.push(UiAction::Deploy);
    }
    if keys.just_pressed(KeyCode::KeyH) {
        actions.0.push(UiAction::FocusHome);
    }
    if keys.just_pressed(KeyCode::KeyO)
        && let Some(b) = switched.iter().find(|b| can_switch(&game, b))
    {
        actions.0.push(UiAction::Power(b.v.off));
    }
    // Up if any of them is still on the ground.
    if keys.just_pressed(KeyCode::KeyJ) {
        let jets: Vec<&Unit> = selected.iter().filter_map(|s| s.1).filter(|u| u.v.owner == game.you && can_fly(&game, u)).collect();
        if !jets.is_empty() {
            actions.0.push(UiAction::Fly(jets.iter().any(|u| u.v.kind != Kind::Flying)));
        }
    }
    if keys.just_pressed(KeyCode::KeyU) {
        actions.0.push(UiAction::Unload);
    }
    if keys.just_pressed(KeyCode::KeyM) {
        actions.0.push(UiAction::Lay);
    }
    if keys.just_pressed(KeyCode::KeyB) && selected.iter().filter_map(|s| s.1).any(|u| can_reverse(&game, u)) {
        actions.0.push(UiAction::Aim(Aim::Reverse));
    }
    if keys.just_pressed(KeyCode::KeyR) && switched.iter().any(|b| can_rally(&game, b)) {
        actions.0.push(UiAction::Aim(Aim::Rally));
    }
    if keys.just_pressed(KeyCode::KeyT) && super_weapon(&game).is_some() {
        actions.0.push(UiAction::Aim(Aim::Strike));
    }
    if keys.just_pressed(KeyCode::KeyN) && crate::posts::airfield(&game).is_some() {
        actions.0.push(UiAction::Aim(Aim::Bomb));
    }
    if keys.just_pressed(KeyCode::Delete) || keys.just_pressed(KeyCode::Backspace) {
        actions.0.push(UiAction::CancelSite);
    }
    if keys.just_pressed(KeyCode::KeyX) {
        actions.0.push(UiAction::Stop);
    }
    if keys.just_pressed(KeyCode::KeyP) {
        let speed = if game.view.speed == 0.0 { 1.0 } else { 0.0 };
        game.act(Action::Speed(speed));
    }
    // Practice: a new map, or the same one again, which is handy when tweaking
    // tech.ron or the generator.
    if keys.just_pressed(KeyCode::F5) || keys.just_pressed(KeyCode::F6) {
        actions.0.push(UiAction::Menu(Choice::Again { same_map: keys.just_pressed(KeyCode::F6) }));
    }
    for (key, stance) in [KeyCode::F1, KeyCode::F2, KeyCode::F3, KeyCode::F4].into_iter().zip(Stance::ALL) {
        if keys.just_pressed(key) {
            actions.0.push(UiAction::Stance(stance));
        }
    }
    let digits = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
        KeyCode::Minus,
        KeyCode::Equal,
        KeyCode::BracketLeft,
        KeyCode::BracketRight,
    ];
    // What the open tab shows, in that order.
    let shown: Vec<UiAction> = match game.tech.building(&tab.0) {
        Some(d) if d.researches => game.tech.research.iter().map(|r| UiAction::Research(r.id.clone())).collect(),
        Some(d) => game.tech.units.iter().filter(|u| d.produces.contains(&u.id)).map(|u| UiAction::Produce(u.id.clone())).collect(),
        None => game.tech.buildings.iter().filter(|b| tab.lists(b)).map(|b| UiAction::Build(b.id.clone())).collect(),
    };
    // Nobody should order what they can't see.
    let showing = open.0 || selected.iter().all(|s| s.1.is_none());
    for (key, action) in digits.iter().zip(shown).filter(|_| showing) {
        if keys.just_pressed(*key) {
            actions.0.push(action);
        }
    }
    if keys.just_pressed(KeyCode::Tab) && !showing {
        actions.0.push(UiAction::Tab(tab.0.clone()));
    } else if keys.just_pressed(KeyCode::Tab) {
        // The next one there is, and round to the first.
        let mut all = vec![String::new(), DEFENCES.into()];
        all.extend(game.tech.buildings.iter().filter(|d| has_tab(d) && owned(&game, &d.id).next().is_some()).map(|d| d.id.clone()));
        let here = all.iter().position(|t| *t == tab.0).unwrap_or(0);
        let back = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        let to = (here + if back { all.len() - 1 } else { 1 }) % all.len();
        actions.0.push(UiAction::Tab(all.swap_remove(to)));
    }
}
