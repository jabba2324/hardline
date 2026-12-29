//! The towns: which house stands where, and the infantry inside. The rules only
//! know that a hex has a house; what it looks like is decided here.

use crate::assets::Models;
use crate::faction::player_color;
use crate::game::{Unit, draw_hex};
use crate::hex::Hex;
use crate::map::{Biome, GameMap, Terrain, Town};
use crate::men::Man;
use crate::play::Game;
use bevy::prelude::*;
use hexfront_sim::rules::yaw;
use hexfront_sim::units::Kind;

/// How far the walls are from the middle, at most.
const WALLS: f32 = 0.76;
const STOREY: f32 = 0.88;
/// They stand a little nearer to the street than the middle of their hex.
const FORWARD: f32 = 0.1;

struct House {
    model: &'static str,
    /// Rows of windows to fire from.
    storeys: u32,
    /// How many of a hundred are like that.
    share: u32,
}

fn houses(biome: Biome) -> [House; 4] {
    let h = |model, storeys, share| House { model, storeys, share };
    match biome {
        Biome::Alpine => [h("town_alpine_a", 1, 40), h("town_alpine_b", 2, 36), h("town_alpine_d", 3, 24), h("town_alpine_c", 1, 0)],
        Biome::Desert => [h("town_desert_a", 1, 32), h("town_desert_b", 1, 28), h("town_desert_c", 2, 22), h("town_desert_d", 3, 18)],
        Biome::Tundra => [h("town_tundra_a", 1, 32), h("town_tundra_b", 1, 18), h("town_tundra_c", 1, 28), h("town_tundra_d", 3, 22)],
        Biome::Moon => [h("town_moon_a", 1, 34), h("town_moon_b", 1, 28), h("town_moon_c", 2, 20), h("town_moon_d", 3, 18)],
    }
}

pub fn is_house(map: &GameMap, h: Hex) -> bool {
    map.get(h).is_some_and(|t| t.terrain == Terrain::House)
}

fn town(map: &GameMap, h: Hex) -> Option<&Town> {
    map.towns.iter().min_by_key(|t| t.centre.distance(h))
}

/// A number that belongs to this hex on this map.
fn lot(map: &GameMap, h: Hex) -> u32 {
    let mut v = map.seed ^ ((h.q as u32 as u64) << 32 | h.r as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    v = (v ^ (v >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    v = (v ^ (v >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (v >> 33) as u32
}

fn house(map: &GameMap, h: Hex) -> Option<House> {
    // The church stands where the streets meet.
    let church = town(map, h).is_some_and(|t| map.biome == Biome::Alpine && t.centre.neighbor(0) == h);
    if church {
        return Some(House { model: "town_alpine_c", storeys: 2, share: 0 });
    }
    let mut left = lot(map, h) % 100;
    houses(map.biome).into_iter().filter(|_| is_house(map, h)).find(|k| {
        let found = left < k.share;
        left = left.saturating_sub(k.share);
        found
    })
}

/// The house on a hex: its model, and where it stands, with its door to the street.
pub fn stands(map: &GameMap, h: Hex) -> Option<(&'static str, Transform)> {
    let kind = house(map, h)?;
    let door = town(map, h)?.front(h);
    let at = h.to_plane() + door * FORWARD;
    let turn = Quat::from_rotation_y(yaw(door));
    Some((kind.model, Transform::from_xyz(at.x, map.height_at(at), at.y).with_rotation(turn)))
}

/// How high the roof over a point is, if there is a house.
pub fn roof(map: &GameMap, models: &Models, p: Vec2) -> Option<f32> {
    let h = Hex::from_plane(p);
    let (model, tf) = stands(map, h)?;
    Some(tf.translation.y + models.get(model).height)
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
    let storey = pick % house(map, h).map_or(1, |k| k.storeys);
    Vec3::new(p.x, map.height_at(middle) + 0.55 + storey as f32 * STOREY, p.y)
}

/// The house under the pointer, which hides the ground behind it.
pub fn pointed_at(map: &GameMap, models: &Models, ray: Ray3d, ground: Vec3) -> Option<Hex> {
    // Down from where the highest roof could be.
    let far = ray.origin.distance(ground);
    let back = (4.6 / -ray.direction.y.min(-0.1)).min(far);
    let steps = (back / 0.08) as usize;
    (0..steps).map(|i| ray.origin + *ray.direction * (far - back + i as f32 * 0.08)).find_map(|p| {
        let at = p.xz();
        (indoors(map, at) && roof(map, models, at).is_some_and(|y| p.y < y)).then(|| Hex::from_plane(at))
    })
}

/// Nobody sees those inside; the walls would not hide all of their weapons.
pub fn go_indoors(game: Res<Game>, mut men: Query<(&Transform, &mut Visibility), With<Man>>) {
    for (tf, mut seen) in &mut men {
        let hidden = indoors(&game.map, tf.translation.xz());
        seen.set_if_neq(if hidden { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// Whose a house is, for as long as there is somebody in it.
pub fn mark_houses(mut gizmos: Gizmos, time: Res<Time<Real>>, game: Res<Game>, units: Query<&Unit>) {
    let mut held: Vec<(Hex, u8)> = units.iter().filter(|u| u.kind == Kind::Infantry && is_house(&game.map, u.v.hex)).map(|u| (u.v.hex, u.v.owner)).collect();
    held.sort_by_key(|h| (h.0.q, h.0.r));
    held.dedup();
    for (h, owner) in held {
        let color = player_color(owner).to_linear();
        for (size, strength) in [(0.86, 1.0), (0.82, 0.6), (0.78, 0.25)] {
            draw_hex(&mut gizmos, &game.map, h, size, (color * 2.5).with_alpha(strength).into());
        }
        // A flag over the roof, as other houses may hide the ground.
        let middle = h.to_plane();
        let Some(storeys) = house(&game.map, h).map(|k| k.storeys as f32) else { continue };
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
    use crate::map::MapSettings;

    #[test]
    fn every_house_has_a_model_and_stays_the_same() {
        for biome in [Biome::Alpine, Biome::Desert, Biome::Tundra, Biome::Moon] {
            let kinds = houses(biome);
            assert_eq!(kinds.iter().map(|k| k.share).sum::<u32>(), 100);
            for k in kinds {
                let file = crate::assets::assets_dir().join(format!("models/{}.glb", k.model));
                assert!(file.is_file(), "{file:?} is missing");
            }
        }
        let map = GameMap::generate(MapSettings::new(5));
        let all: Vec<Hex> = map.iter().map(|t| t.0).filter(|h| is_house(&map, *h)).collect();
        assert!(all.len() > 10);
        let mut seen = std::collections::HashSet::new();
        for h in all {
            let (model, tf) = stands(&map, h).unwrap();
            assert_eq!((model, tf), stands(&map, h).unwrap());
            seen.insert(model);
            // Shots leave on the side of the target, outside the walls.
            let middle = h.to_plane();
            let w = window(&map, middle, middle + Vec2::X * 5.0, 0);
            assert!((w.x - middle.x - (WALLS - 0.05)).abs() < 1e-4 && w.y > tf.translation.y + 0.3);
        }
        assert!(seen.len() >= 3, "{seen:?}");
    }
}
