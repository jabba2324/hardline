//! The houses of towns and cities: the infantry inside, and how they come down. The
//! rules say which kind stands where, and when only a ruin is left of it.

use crate::MapEntity;
use crate::assets::Models;
use crate::combat;
use crate::fx::{Bit, Fx, Look, Pic, any};
use crate::game::{Selected, Unit, draw_hex};
use crate::hex::Hex;
use crate::input::HoverHex;
use crate::map::{GameMap, Terrain};
use crate::men::Man;
use crate::play::Game;
use crate::terrain::Props;
use bevy::prelude::*;
use hardline_sim::rules::yaw;
use hardline_sim::view::Target;
use std::collections::HashSet;

/// How far the walls are from the middle, at most.
const WALLS: f32 = 0.76;
const STOREY: f32 = 0.88;
/// They stand a little nearer to the street than the middle of their hex.
const FORWARD: f32 = 0.1;
/// How long one takes to come down.
const FALLS: f32 = 1.5;

/// One piece of a house, or of a ruin.
#[derive(Component)]
pub struct Wall {
    ruin: bool,
    tall: f32,
}

/// Going down, for so long already.
#[derive(Component)]
pub struct Sinking(f32);

/// Which houses are known to have come down, and which do so just now.
#[derive(Resource, Default)]
pub struct Ruins {
    known: HashSet<Hex>,
    pub falling: Vec<Hex>,
}

pub fn is_house(map: &GameMap, h: Hex) -> bool {
    map.is_house(h)
}

/// The house on a hex or what is left of it: its model, and where it stands, with its
/// door to the street.
pub fn stands(map: &GameMap, h: Hex) -> Option<(String, Transform)> {
    let kind = map.house_kind(h)?;
    let door = map.front(h)?;
    let at = h.to_plane() + door * FORWARD;
    let turn = Quat::from_rotation_y(yaw(door));
    let model = if map.is_house(h) { kind.model.to_owned() } else { format!("{}_ruin", kind.model) };
    Some((model, Transform::from_xyz(at.x, map.height_at(at), at.y).with_rotation(turn)))
}

/// Put up what stands there.
pub fn build(commands: &mut Commands, map: &GameMap, models: &Models, props: &mut Props, h: Hex) {
    let Some((model, tf)) = stands(map, h) else { return };
    let model = models.get(&model);
    for part in &model.parts {
        let wall = Wall { ruin: !map.is_house(h), tall: model.height };
        let e = commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), tf, wall, MapEntity)).id();
        props.0.entry(h).or_default().push(e);
    }
}

/// Swap houses that are gone for their ruins.
#[allow(clippy::too_many_arguments)]
pub fn fall_in(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    models: Res<Models>,
    mut props: ResMut<Props>,
    mut ruins: ResMut<Ruins>,
    fog: Option<ResMut<crate::fog::Fog>>,
    mut fx: ResMut<Fx>,
    walls: Query<&Wall>,
    mut sinking: Query<(Entity, &Wall, &mut Sinking, &mut Transform)>,
) {
    for (e, wall, mut s, mut tf) in &mut sinking {
        let was = (s.0 / FALLS).powi(2);
        s.0 += time.delta_secs();
        tf.translation.y -= wall.tall * ((s.0 / FALLS).powi(2) - was);
        if s.0 > FALLS {
            commands.entity(e).despawn();
        }
    }
    let fresh: Vec<Hex> = game.view.ruined.iter().filter(|h| !ruins.known.contains(h)).copied().collect();
    let falling = std::mem::take(&mut ruins.falling);
    for h in &fresh {
        ruins.known.insert(*h);
        let here = props.0.entry(*h).or_default();
        let old: Vec<Entity> = here.iter().copied().filter(|e| walls.get(*e).is_ok_and(|w| !w.ruin)).collect();
        if old.is_empty() {
            continue;
        }
        here.retain(|e| !old.contains(e));
        let tall = walls.get(old[0]).map_or(1.0, |w| w.tall);
        for e in old {
            if falling.contains(h) {
                commands.entity(e).insert(Sinking(0.0));
            } else {
                commands.entity(e).despawn();
            }
        }
        if falling.contains(h) {
            combat::house_falls(&mut fx, &game.map, game.map.on_ground(*h), tall);
        }
        build(&mut commands, &game.map, &models, &mut props, *h);
    }
    if !fresh.is_empty()
        && let Some(mut fog) = fog
    {
        fog.redraw_land(&game.map);
    }
}

/// Smoke from those that have been hit.
pub fn smoulder(time: Res<Time>, game: Res<Game>, models: Res<Models>, mut fx: ResMut<Fx>) {
    let dt = time.delta_secs();
    for (h, left) in &game.view.battered {
        let worse = (70.0 - *left as f32) / 70.0;
        let middle = h.to_plane();
        let Some(roof) = roof(&game.map, &models, middle).filter(|_| worse > 0.0) else { continue };
        let foot = game.map.height_at(middle);
        for i in 0..1 + (worse * 4.0) as i32 {
            let a = (h.q as f32 * 1.7 + h.r as f32 * 0.9 + i as f32 * 2.4).sin_cos();
            let p = Vec3::new(middle.x + a.0 * 0.6, foot + (roof - foot).min(3.6) * (0.5 + 0.45 * a.1.abs()), middle.y + a.1 * 0.6);
            if rand::random::<f32>() < 4.0 * dt {
                fx.add(Bit::new(Pic::Smoke, Look::Soot, p).going(Vec3::Y * 1.1 + Vec3::new(0.3, 0.0, 0.14) + any(0.15)).drag(0.2).size(0.14, 0.75).life(2.6).strength(0.75));
            }
            if worse > 0.55 && rand::random::<f32>() < 12.0 * dt {
                fx.lick(p + any(0.1), 0.3, false);
            }
        }
    }
}

/// So much higher than the ground is what those in a ruin stand on.
pub fn heap(map: &GameMap, p: Vec2) -> f32 {
    let h = Hex::from_plane(p);
    if map.get(h).is_none_or(|t| t.terrain != Terrain::Ruin) {
        return 0.0;
    }
    0.42 * (1.0 - (h.to_plane().distance(p) / 0.72).powi(2)).max(0.0).sqrt()
}

/// How high the roof over a point is, if there is a house.
pub fn roof(map: &GameMap, models: &Models, p: Vec2) -> Option<f32> {
    let h = Hex::from_plane(p);
    let (model, tf) = stands(map, h)?;
    Some(tf.translation.y + models.get(&model).height)
}

/// Is whoever is here behind walls?
pub fn indoors(map: &GameMap, at: Vec2) -> bool {
    let h = Hex::from_plane(at);
    is_house(map, h) && h.to_plane().distance(at) < WALLS
}

/// A window on the side towards `other`, for shots from and at those inside.
pub fn window(map: &GameMap, at: Vec2, other: Vec2, pick: u32) -> Vec3 {
    let h = Hex::from_plane(at);
    let middle = h.to_plane();
    let way = (other - middle).normalize_or(Vec2::Y);
    let p = middle + way * (WALLS - 0.05) + way.perp() * (at - middle).dot(way.perp()) * 0.8;
    let storey = pick % map.house_kind(h).map_or(1, |k| k.storeys);
    Vec3::new(p.x, map.height_at(middle) + 0.55 + storey as f32 * STOREY, p.y)
}

/// The house under the pointer, which hides the ground behind it.
pub fn pointed_at(map: &GameMap, models: &Models, ray: Ray3d, ground: Vec3) -> Option<Hex> {
    // Down from where the highest roof could be.
    let far = ray.origin.distance(ground);
    let back = (5.4 / -ray.direction.y.min(-0.1)).min(far);
    let steps = (back / 0.08) as usize;
    (0..steps).map(|i| ray.origin + *ray.direction * (far - back + i as f32 * 0.08)).find_map(|p| {
        let at = p.xz();
        (indoors(map, at) && roof(map, models, at).is_some_and(|y| p.y < y)).then(|| Hex::from_plane(at))
    })
}

/// Nobody sees those inside; the walls would not hide all of their weapons.
pub fn go_indoors(game: Res<Game>, mut men: Query<(&Transform, &mut Visibility), Or<(With<Man>, With<crate::beasts::Beast>)>>) {
    for (tf, mut seen) in &mut men {
        let hidden = indoors(&game.map, tf.translation.xz());
        seen.set_if_neq(if hidden { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// How much is left of a house that is being shot at, or that the pointer is on.
pub fn show_damage(mut gizmos: Gizmos, game: Res<Game>, models: Res<Models>, hover: Res<HoverHex>, cam: Query<&GlobalTransform, With<Camera3d>>, guns: Query<&Unit, With<Selected>>) {
    let Ok(cam) = cam.single() else { return };
    let meant: HashSet<Hex> = guns.iter().filter_map(|u| u.v.own.as_ref()?.attack).filter_map(|t| if let Target::Ground(h) = t { Some(h) } else { None }).chain(hover.0).collect();
    for (h, left) in game.view.battered.iter().filter(|b| meant.contains(&b.0)) {
        let Some(y) = roof(&game.map, &models, h.to_plane()) else { continue };
        let at = h.to_plane().extend(y + 0.35).xzy();
        let (side, k) = (*cam.right() * 0.7, *left as f32 / 100.0);
        let color = if k > 0.6 { Color::srgb(0.3, 1.2, 0.4) } else if k > 0.3 { Color::srgb(1.4, 0.9, 0.2) } else { Color::srgb(1.6, 0.25, 0.15) };
        for i in 0..4 {
            let up = *cam.up() * 0.022 * i as f32;
            gizmos.line(at - side + up, at - side + side * 2.0 * k + up, color);
            gizmos.line(at - side + side * 2.0 * k + up, at + side + up, Color::srgb(0.07, 0.07, 0.07));
        }
    }
}

/// Whose a house is, for as long as there is somebody in it.
pub fn mark_houses(mut gizmos: Gizmos, time: Res<Time<Real>>, game: Res<Game>, units: Query<&Unit>) {
    let mut held: Vec<(Hex, u8)> = units.iter().filter(|u| u.kind.hides() && is_house(&game.map, u.v.hex)).map(|u| (u.v.hex, u.v.owner)).collect();
    held.sort_by_key(|h| (h.0.q, h.0.r));
    held.dedup();
    for (h, owner) in held {
        let color = game.color(owner).to_linear();
        for (size, strength) in [(0.86, 1.0), (0.82, 0.6), (0.78, 0.25)] {
            draw_hex(&mut gizmos, &game.map, h, size, (color * 2.5).with_alpha(strength).into());
        }
        // A flag over the roof, as other houses may hide the ground.
        let middle = h.to_plane();
        let Some(storeys) = game.map.house_kind(h).map(|k| k.storeys as f32) else { continue };
        let foot = Vec3::new(middle.x, game.map.height_at(middle) + storeys * STOREY + 0.6, middle.y);
        gizmos.line(foot, foot + Vec3::Y * 0.75, Color::srgb(0.8, 0.8, 0.8));
        let now = time.elapsed_secs_wrapped() * 5.0;
        for row in 0..=24 {
            let y = 0.75 - row as f32 * 0.0125;
            let cloth = (0..=8).map(|i| {
                let k = i as f32 / 8.0;
                foot + Vec3::new(k * 0.48, y - k * 0.03, (now - k * 5.0).sin() * 0.05 * k)
            });
            gizmos.linestrip(cloth, Color::from(color * 1.6));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::{Biome, MapSettings};
    use hardline_sim::houses::kinds;

    #[test]
    fn every_house_has_a_model_and_a_ruin() {
        for k in Biome::ALL.into_iter().flat_map(|b| kinds(b).0) {
            for model in [k.model.to_owned(), format!("{}_ruin", k.model)] {
                let file = crate::assets::assets_dir().join(format!("models/{model}.glb"));
                assert!(file.is_file(), "{file:?} is missing");
            }
        }
        let mut map = GameMap::generate(MapSettings::new(5));
        let all: Vec<Hex> = map.iter().map(|t| t.0).filter(|h| is_house(&map, *h)).collect();
        assert!(all.len() > 10);
        for h in &all {
            let (_, tf) = stands(&map, *h).unwrap();
            // Shots leave on the side of the target, outside the walls.
            let middle = h.to_plane();
            let w = window(&map, middle, middle + Vec2::X * 5.0, 0);
            assert!((w.x - middle.x - (WALLS - 0.05)).abs() < 1e-4 && w.y > tf.translation.y + 0.3);
        }
        let (whole, at) = stands(&map, all[0]).unwrap();
        assert!(map.collapse(all[0]));
        assert_eq!(stands(&map, all[0]).unwrap(), (whole + "_ruin", at));
    }
}
