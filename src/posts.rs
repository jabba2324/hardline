//! What can be captured, as it looks: the tech buildings with a flag of whoever holds
//! them, the objectives with a light into the sky, how far somebody is with capturing
//! them, and the score.

use hardline_sim::{say, texts::text};
use crate::MapEntity;
use crate::assets::Models;
use crate::camera::MainCamera;
use crate::doom::countdown;
use crate::fx::{Bit, Fx, Look, Pic, any};
use crate::game::{Building, LAMPS, Part, Unit};
use crate::hex::{HEX_WIDTH, Hex};
use crate::input::HoverHex;
use crate::map::{GameMap, WATER_Y};
use crate::play::Game;
use crate::faction::{Theme, Themed};
use crate::ui::{Hud, PANEL_W};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use hardline_sim::Id;
use hardline_sim::landmark::{Landmark, PostView};
use rand::random_range;
use std::f32::consts::{PI, TAU};

/// What belongs to nobody.
pub const NEUTRAL: Color = Color::srgb(0.9, 0.9, 0.86);

/// One that is drawn, and what it was like when it was.
#[derive(Component)]
pub struct PostMark {
    id: Id,
    owner: Option<u8>,
    dark: bool,
    dim: bool,
    ready: bool,
}

impl PostMark {
    fn of(p: &PostView, game: &Game) -> PostMark {
        PostMark { id: p.id, owner: p.owner, dark: p.stunned, dim: !game.sight.sees(p.at), ready: p.reload == Some(0.0) && !p.stunned }
    }

    fn same(&self, o: &PostMark) -> bool {
        (self.owner, self.dark, self.dim, self.ready) == (o.owner, o.dark, o.dim, o.ready)
    }
}

fn stand(map: &GameMap, at: Hex) -> Vec3 {
    map.on_ground(at)
}

fn hue(game: &Game, who: Option<u8>) -> Color {
    who.map_or(NEUTRAL, |o| game.color(o))
}

/// Keep the models up to date. They change so rarely that they are made anew.
pub fn show_posts(mut commands: Commands, game: Res<Game>, models: Res<Models>, old: Query<(Entity, &PostMark)>) {
    let mut done = vec![];
    for (e, mark) in &old {
        match game.view.posts.iter().find(|p| p.id == mark.id) {
            Some(p) if mark.same(&PostMark::of(p, &game)) => done.push(p.id),
            _ => commands.entity(e).despawn(),
        }
    }
    for p in game.view.posts.iter().filter(|p| !done.contains(&p.id)) {
        let mark = PostMark::of(p, &game);
        let (dark, dim, ready) = (mark.dark, mark.dim, mark.ready);
        // With its front to whoever looks from the south, as buildings have it.
        let at = Transform::from_translation(stand(&game.map, p.at)).with_rotation(Quat::from_rotation_y(PI));
        let lens = p.owner.map(|o| models.lens[game.colour(o)].clone());
        commands.spawn((mark, at, Visibility::default(), MapEntity)).with_children(|c| {
            let mut put = |name: &str, tf: Transform| {
                for part in &models.get(name).parts {
                    let lamp = LAMPS.contains(&part.surface.as_str());
                    // The lamps of an objective show whose it is.
                    let material = lens.clone().filter(|_| p.what.objective() && part.surface == "light").unwrap_or(part.material.clone());
                    c.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), tf, Part { material, lamp, dark, dim }));
                }
            };
            put(p.what.id(), Transform::default());
            if ready {
                // On the apron, its nose away from the hangar.
                put("stealth", Transform::from_xyz(0.0, 0.3, -0.62));
            }
            if let Some(o) = p.owner {
                let (size, which) = if p.what.objective() { (0.96, 1) } else { (2.72, 2) };
                c.spawn((
                    Mesh3d(models.band[which].clone()),
                    MeshMaterial3d(models.owners[game.colour(o)].clone()),
                    Transform::from_xyz(0.0, 0.06, 0.0).with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)).with_scale(Vec3::splat(size)),
                    NotShadowCaster,
                ));
            }
        });
    }
}

/// A flag that waves, at the top of a pole.
fn flag(gizmos: &mut Gizmos, foot: Vec3, high: f32, size: f32, color: LinearRgba, now: f32) {
    gizmos.line(foot, foot + Vec3::Y * high, Color::srgb(0.8, 0.8, 0.8));
    for row in 0..=(size * 50.0) as i32 {
        let y = high - row as f32 * 0.0125;
        let cloth = (0..=10).map(|i| {
            let k = i as f32 / 10.0;
            foot + Vec3::new(k * size * 1.6, y - k * 0.06 * size, (now * 5.0 - k * 5.0).sin() * 0.1 * size * k)
        });
        gizmos.linestrip(cloth, Color::from(color * 1.6));
    }
}

/// Flags, the light over an objective, and how much of one is captured.
pub fn mark_posts(mut gizmos: Gizmos, time: Res<Time>, game: Res<Game>, mut fx: ResMut<Fx>) {
    let now = time.elapsed_secs_wrapped();
    for p in &game.view.posts {
        let foot = stand(&game.map, p.at);
        let color = hue(&game, p.owner).to_linear();
        if p.what.objective() {
            // Brighter with somebody at work on it.
            let k = if p.progress > 0.0 || p.contested { 0.75 + 0.25 * (now * 7.0).sin() } else { 0.55 };
            let c = Vec3::new(color.red, color.green, color.blue) * k;
            for (wide, strength) in [(0.5, 0.10), (0.2, 0.35), (0.05, 2.2)] {
                fx.streak(foot, foot + Vec3::Y * 15.0, wide, c * strength);
            }
            fx.glow(foot + Vec3::Y * 0.2, 0.9, c * 0.6);
        } else if p.owner.is_some() {
            flag(&mut gizmos, foot + Vec3::new(-1.9, 0.0, 0.95), 2.4, 0.45, color, now);
        }
        if p.taker.is_none() && !p.contested {
            continue;
        }
        // From where infantry works on it, filled as far as they are.
        let wide = if p.what.objective() { 1.0 } else { (p.what.reach() as f32 + 0.5) * HEX_WIDTH };
        let arc = |gizmos: &mut Gizmos, r: f32, part: f32, c: Color| {
            let n = (96.0 * part).ceil().max(1.0) as i32;
            let pts = (0..=n).map(|i| {
                let a = -TAU / 4.0 + TAU * part * i as f32 / n as f32;
                let q = foot.xz() + Vec2::from_angle(a) * r;
                Vec3::new(q.x, game.map.height_at(q).max(WATER_Y) + 0.12, q.y)
            });
            gizmos.linestrip(pts, c);
        };
        let blink = if p.contested { 0.5 + 0.5 * (now * 9.0).sin() } else { 1.0 };
        let taker = (hue(&game, p.taker).to_linear() * 3.0).with_alpha(0.25 + 0.75 * blink);
        for i in 0..6 {
            let r = wide * (1.0 - 0.012 * i as f32);
            arc(&mut gizmos, r, 1.0, Color::srgba(1.0, 1.0, 1.0, 0.07));
            if p.progress > 0.0 {
                arc(&mut gizmos, r, p.progress, taker.into());
            }
        }
    }
}

/// Sparks run over what an EMP has stopped.
pub fn spark_stunned(time: Res<Time>, mut fx: ResMut<Fx>, game: Res<Game>, units: Query<(&Unit, &GlobalTransform)>, buildings: Query<&Building>) {
    let dt = time.delta_secs();
    let mut over = |at: Vec3, size: f32, often: f32| {
        if rand::random::<f32>() >= often * dt {
            return;
        }
        let mut from = at + any(size) * Vec3::new(1.0, 0.5, 1.0);
        for _ in 0..random_range(3..7) {
            let to = from + any(0.16 + 0.12 * size);
            fx.add(Bit::new(Pic::Streak, Look::Blue, from).going((to - from) * 9.0).size(0.02, 0.006).long(0.1).life(random_range(0.08..0.2)));
            from = to;
        }
        fx.add(Bit::new(Pic::Glow, Look::Blue, from).size(0.3, 0.05).life(0.18).strength(0.8));
        for _ in 0..4 {
            fx.add(Bit::new(Pic::Streak, Look::Blue, from).going(any(1.6) + Vec3::Y).weight(0.6).size(0.016, 0.004).long(0.05).life(0.6));
        }
    };
    for (u, tf) in units.iter().filter(|u| u.0.v.stunned) {
        over(tf.translation() + Vec3::Y * 0.3, 0.4, 7.0);
        let _ = u;
    }
    for b in buildings.iter().filter(|b| b.v.stunned && b.v.seen) {
        let large = b.v.tiles.len() > 1;
        over(b.middle(0.5 * b.height.min(2.0)), if large { 1.4 } else { 0.5 }, if large { 16.0 } else { 6.0 });
    }
    for p in game.view.posts.iter().filter(|p| p.stunned) {
        over(stand(&game.map, p.at) + Vec3::Y * 0.9, 1.5, 16.0);
    }
}

// --- labels ---------------------------------------------------------------------------

/// What it is called and who holds it, over it.
#[derive(Component)]
pub struct PostLabel(Id);

#[derive(Component)]
pub struct LabelLine(u8);

/// What is going on there, in a few words.
fn state(game: &Game, p: &PostView) -> (String, Color) {
    let name = |who: u8| match game.view.players.get(who as usize) {
        _ if who == game.you && !game.watching() => text("words.you").to_string(),
        Some(o) => o.name.clone(),
        None => "?".into(),
    };
    let warn = Color::srgb(1.0, 0.72, 0.3);
    match (p.taker, p.owner) {
        _ if p.stunned => (text("hud.stopped_by_an_emp").into(), Color::srgb(0.5, 0.8, 1.0)),
        _ if p.contested => (say!("hud.contested", new = if p.progress > 0.0 { format!("  {:.0}%", p.progress * 100.0) } else { String::new() }), warn),
        (Some(t), _) if p.progress > 0.0 => (say!("hud.capturing", who = if t == game.you && !game.watching() { text("hud.are").into() } else { name(t) + text("hud.is") }, progress: ".0" = p.progress * 100.0), warn),
        (_, Some(o)) => {
            let bomber = p.reload.filter(|_| game.watching() || game.view.ours(o)).map(|left| if left > 0.0 { say!("hud.bomber", left = countdown(left)) } else { text("hud.bomber_ready").into() });
            (say!("hud.held_by", who = name(o), bomber = bomber.unwrap_or_default()), Color::srgb(0.86, 0.88, 0.9))
        }
        _ => (text("hud.held_by_nobody").into(), Color::srgb(0.66, 0.68, 0.7)),
    }
}

pub fn label_posts(
    mut commands: Commands,
    game: Res<Game>,
    hover: Res<HoverHex>,
    mut labels: Query<(Entity, &PostLabel, &mut Node, &Children)>,
    mut lines: Query<(&LabelLine, &mut Text, &mut TextColor, &mut Node), Without<PostLabel>>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    const WIDE: f32 = 250.0;
    let Ok((cam, cam_tf)) = camera.single() else { return };
    let mut done = vec![];
    for (e, label, mut node, children) in &mut labels {
        let Some(p) = game.view.posts.iter().find(|p| p.id == label.0) else {
            commands.entity(e).despawn();
            continue;
        };
        done.push(p.id);
        let high = if p.what.objective() { 1.6 } else { 3.3 };
        match cam.world_to_viewport(cam_tf, stand(&game.map, p.at) + Vec3::Y * high).ok().filter(|p| p.x < 1e4 && p.y > 40.0) {
            Some(at) => (node.display, node.left, node.top) = (Display::Flex, Val::Px(at.x - WIDE / 2.0), Val::Px(at.y - 34.0)),
            None => node.display = Display::None,
        }
        // What it is good for, with the pointer on it.
        let on = hover.0.is_some_and(|h| h.distance(p.at) <= if p.what.objective() { 0 } else { 1 });
        for c in children.iter() {
            let Ok((line, mut text, mut color, mut node)) = lines.get_mut(c) else { continue };
            let (t, look) = match line.0 {
                0 => (p.what.name().to_string(), if p.owner.is_some() { hue(&game, p.owner).mix(&Color::WHITE, 0.35) } else { NEUTRAL }),
                1 => state(&game, p),
                _ => (if on { say!("hud.infantry_captures_seconds", about = p.what.about(), capture: ".0" = game.tech.landmarks.capture) } else { String::new() }, Color::srgb(0.86, 0.88, 0.9)),
            };
            let display = if t.is_empty() { Display::None } else { Display::Flex };
            if node.display != display {
                node.display = display;
            }
            if text.0 != t {
                text.0 = t;
            }
            color.set_if_neq(TextColor(look));
        }
    }
    for p in game.view.posts.iter().filter(|p| !done.contains(&p.id)) {
        commands
            .spawn((
                PostLabel(p.id),
                MapEntity,
                Node { position_type: PositionType::Absolute, display: Display::None, width: Val::Px(WIDE), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..default() },
                GlobalZIndex(-1),
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                for (i, size) in [13.0, 11.0, 11.0].into_iter().enumerate() {
                    c.spawn((
                        LabelLine(i as u8),
                        Node { padding: UiRect::axes(Val::Px(6.0), Val::Px(1.0)), ..default() },
                        Text::new(""),
                        TextFont { font_size: FontSize::Px(size), ..default() },
                        TextLayout::justify(Justify::Center),
                        TextColor(Color::WHITE),
                        BackgroundColor(Color::srgba(0.03, 0.035, 0.045, 0.72)),
                        Pickable::IGNORE,
                    ));
                }
            });
    }
}

// --- the score ------------------------------------------------------------------------

/// Points of this team: the number, and the bar.
#[derive(Component)]
pub struct Points(u8, bool);

/// The square of this objective, and how far somebody is with it.
#[derive(Component)]
pub struct Chip(u8, bool);

/// All of it, for so many teams.
#[derive(Component)]
pub struct ScoreBar(usize);

/// There is one in a match for territory, and only there.
pub fn show_score(mut commands: Commands, game: Res<Game>, bars: Query<(Entity, &ScoreBar)>) {
    let teams = game.view.points.len();
    if bars.iter().any(|b| b.1.0 == teams) {
        return;
    }
    bars.iter().for_each(|b| commands.entity(b.0).despawn());
    score_bar(&mut commands, &game, &game.faction().theme());
}

/// Across the top in a match for territory: everybody's points, and who holds what.
fn score_bar(commands: &mut Commands, game: &Game, t: &Theme) {
    if game.view.points.is_empty() {
        return;
    }
    let many = game.view.points.len() > 2;
    commands
        .spawn((
            (Hud, ScoreBar(game.view.points.len())),
            Node { position_type: PositionType::Absolute, left: px(0), right: px(PANEL_W), top: px(44), justify_content: JustifyContent::Center, ..default() },
            Pickable::IGNORE,
        ))
        .with_children(|line| {
            line.spawn((
                Node { align_items: AlignItems::Center, column_gap: px(12), padding: UiRect::axes(px(12), px(6)), border: UiRect::all(px(1)), border_radius: BorderRadius::all(px(t.corner)), ..default() },
                crate::skin::skin(t.side, crate::skin::Part::Plate, 0.94),
                Pickable::IGNORE,
            ))
            .with_children(|row| {
                let half = if many { game.view.points.len() } else { 1 };
                for (team, _) in &game.view.points[..half] {
                    team_points(row, game, *team, many, t);
                }
                row.spawn(Node { column_gap: px(5), ..default() }).with_children(|r| {
                    for (i, letter) in ["A", "B", "C"].into_iter().enumerate() {
                        r.spawn((
                            Node { width: px(26), height: px(26), align_items: AlignItems::Center, justify_content: JustifyContent::Center, border: UiRect::all(px(1)), overflow: Overflow::clip(), border_radius: BorderRadius::all(px(t.corner)), ..default() },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(NEUTRAL.with_alpha(0.7)),
                            Chip(i as u8, false),
                            Pickable::IGNORE,
                        ))
                        .with_children(|c| {
                            c.spawn((Node { position_type: PositionType::Absolute, left: px(0), bottom: px(0), width: Val::Percent(100.0), height: px(0), ..default() }, BackgroundColor(Color::NONE), Chip(i as u8, true), Pickable::IGNORE));
                            c.spawn((Text::new(letter), TextFont { font_size: FontSize::Px(14.0), ..default() }, TextColor(Color::WHITE), TextShadow { offset: Vec2::ONE, color: Color::BLACK }, Pickable::IGNORE));
                        });
                    }
                });
                for (team, _) in &game.view.points[half..] {
                    team_points(row, game, *team, many, t);
                }
            });
        });
}

fn team_points(row: &mut ChildSpawnerCommands, game: &Game, team: u8, many: bool, t: &Theme) {
    let who: Vec<(u8, &str)> = game.view.players.iter().enumerate().filter(|(_, p)| p.team == team).map(|(i, p)| (i as u8, p.name.as_str())).collect();
    let color = who.first().map_or(NEUTRAL, |w| game.color(w.0));
    row.spawn(Node { flex_direction: FlexDirection::Column, width: px(if many { 74.0 } else { 190.0 }), row_gap: px(2), ..default() }).with_children(|c| {
        c.spawn(Node { justify_content: JustifyContent::SpaceBetween, column_gap: px(6), ..default() }).with_children(|r| {
            let mut names = who.iter().map(|w| w.1).collect::<Vec<_>>().join(", ");
            let most = if many { 6 } else { 20 };
            if names.chars().count() > most {
                names = names.chars().take(most - 1).chain(['.']).collect();
            }
            r.spawn((Text::new(names), TextFont { font_size: FontSize::Px(11.5), ..default() }, TextColor(t.text), Pickable::IGNORE));
            r.spawn((Text::new("0"), TextFont { font_size: FontSize::Px(11.5), ..default() }, TextColor(t.text), Points(team, false), Pickable::IGNORE));
        });
        c.spawn((Node { height: px(6), width: Val::Percent(100.0), border_radius: BorderRadius::all(px(2)), overflow: Overflow::clip(), ..default() }, BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.6)), Pickable::IGNORE)).with_children(|b| {
            b.spawn((Node { height: px(6), width: px(0), ..default() }, BackgroundColor(color), Points(team, true), Pickable::IGNORE));
        });
    });
}

#[allow(clippy::type_complexity)]
pub fn update_score(
    game: Res<Game>,
    time: Res<Time<Real>>,
    mut texts: Query<(&Points, &mut Text), Without<Chip>>,
    mut bars: Query<(&Points, &mut Node), (Without<Text>, Without<Chip>)>,
    mut chips: Query<(&Chip, &mut Node, &mut BackgroundColor), Without<Points>>,
) {
    let goal = game.tech.landmarks.goal;
    let of = |team: u8| game.view.points.iter().find(|p| p.0 == team).map_or(0.0, |p| p.1);
    for (p, mut t) in &mut texts {
        let label = format!("{:.0}{}", of(p.0).floor(), if game.view.points.len() > 2 { String::new() } else { format!(" / {goal:.0}") });
        if t.0 != label {
            t.0 = label;
        }
    }
    for (p, mut node) in bars.iter_mut().filter(|b| b.0.1) {
        let width = Val::Percent((of(p.0) / goal).clamp(0.0, 1.0) * 100.0);
        if node.width != width {
            node.width = width;
        }
    }
    let beat = 0.55 + 0.45 * (time.elapsed_secs_wrapped() * 7.0).sin();
    for (c, mut node, mut bg) in &mut chips {
        let Some(p) = game.view.posts.iter().find(|p| p.what == Landmark::Objective(c.0)) else { continue };
        if c.1 {
            let height = Val::Percent(p.progress.clamp(0.0, 1.0) * 100.0);
            if node.height != height {
                node.height = height;
            }
            bg.set_if_neq(BackgroundColor(hue(&game, p.taker).with_alpha(0.35 + 0.6 * beat)));
        } else {
            let color = p.owner.map_or(Color::srgba(0.25, 0.26, 0.28, 0.8), |o| game.color(o).with_alpha(0.75));
            bg.set_if_neq(BackgroundColor(if p.contested { color.mix(&Color::WHITE, 0.4 * beat) } else { color }));
        }
    }
}

/// The player's airfield whose bomber is ready first, and the seconds that takes.
pub fn airfield(game: &Game) -> Option<(&PostView, f32)> {
    let mine = game.view.posts.iter().filter(|p| p.owner == Some(game.you) && !game.watching());
    mine.filter_map(|p| Some((p, p.reload?))).min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Why it can't fly right now.
pub fn grounded(p: &PostView, left: f32) -> Option<String> {
    match () {
        _ if p.stunned => Some(text("side_panel.stopped_by_an_emp").into()),
        _ if left > 0.0 => Some(say!("side_panel.reloading_left", left = countdown(left))),
        _ => None,
    }
}
