//! Fog of war. The land is known, but what is out of sight is darker, and shows
//! nothing of the enemy but buildings as last seen. The server doesn't tell us
//! about anything else, so there is nothing to give away here.

use crate::game::{Building, Unit};
use crate::ground::{CELL, MARGIN};
use crate::hex::Hex;
use crate::map::MapInfo;
use crate::map::GameMap;
use crate::play::Game;
use crate::terrain::{GroundMaterial, Props, TerrainMaterial, WaterMaterial};
use crate::ui::{MINIMAP_RES, MinimapImage};
use bevy::asset::AssetId;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

/// Texels to a unit of length.
const FINE: f32 = 1.3;
const NOWHERE: usize = usize::MAX;

/// Which tile, row by row, is at a point.
fn tile_at(map: &GameMap, p: Vec2) -> usize {
    let h = Hex::from_plane(p);
    if !map.contains(h) {
        return NOWHERE;
    }
    let (c, r) = h.to_offset();
    (r * map.width + c) as usize
}

/// How well each spot can be seen, as the ground and water shaders read it.
#[derive(Resource)]
pub struct Fog {
    pub image: Handle<Image>,
    size: UVec2,
    tiles: Vec<usize>,
    goal: Vec<f32>,
    shown: Vec<f32>,
    /// Tiles in sight when this was last worked out.
    seen: Vec<bool>,
    fading: bool,
    /// The map as the minimap shows it, and which tile each pixel is on.
    land: Vec<u8>,
    pixels: Vec<usize>,
}

impl Fog {
    pub fn new(map: &GameMap, images: &mut Assets<Image>) -> Fog {
        let extent = Vec2::new(map.ground.nx as f32, map.ground.nz as f32) * CELL;
        let size = (extent * FINE).ceil().as_uvec2();
        let spots = |size: UVec2, extent: Vec2, corner: Vec2| {
            let at = move |x: u32, y: u32| (Vec2::new(x as f32, y as f32) + 0.5) / size.as_vec2() * extent + corner;
            (0..size.y).flat_map(move |y| (0..size.x).map(move |x| at(x, y))).map(|p| tile_at(map, p)).collect::<Vec<_>>()
        };
        let n = (size.x * size.y) as usize;
        let side = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
        let mut image = Image::new(side, TextureDimension::D2, vec![255; n], TextureFormat::R8Unorm, RenderAssetUsages::default());
        image.sampler = ImageSampler::linear();
        Fog {
            image: images.add(image),
            size,
            tiles: spots(size, extent, Vec2::splat(-MARGIN - CELL * 0.5)),
            goal: vec![1.0; n],
            shown: vec![1.0; n],
            seen: vec![true; (map.width * map.height) as usize],
            fading: false,
            land: map.to_rgba(MINIMAP_RES, MINIMAP_RES),
            pixels: spots(UVec2::splat(MINIMAP_RES), map.world_size() + 2.0, Vec2::NEG_ONE),
        }
    }

    /// The minimap's land has changed.
    pub fn redraw_land(&mut self, map: &GameMap) {
        self.land = map.to_rgba(MINIMAP_RES, MINIMAP_RES);
    }

    /// Soften the outline of what is in sight.
    fn blur(&mut self) {
        let (w, h) = (self.size.x as usize, self.size.y as usize);
        for step in [1, w, 1, w] {
            let from = self.goal.clone();
            for i in 0..from.len() {
                let (x, y) = (i % w, i / w);
                let edge = if step == 1 { x == 0 || x + 1 == w } else { y == 0 || y + 1 == h };
                if !edge {
                    self.goal[i] = (from[i - step] + from[i] * 2.0 + from[i + step]) * 0.25;
                }
            }
        }
    }
}

/// Darker versions of materials, for scenery and buildings out of sight.
#[derive(Resource, Default)]
pub struct Dim {
    dark: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
    lit: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
}

impl Dim {
    pub fn of(&mut self, lit: &Handle<StandardMaterial>, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        if let Some(dark) = self.dark.get(&lit.id()) {
            return dark.clone();
        }
        let Some(mut m) = materials.get(lit).cloned() else { return lit.clone() };
        let c = m.base_color.to_linear();
        m.base_color = LinearRgba::new(c.red * 0.3, c.green * 0.3, c.blue * 0.33, c.alpha).into();
        m.emissive = LinearRgba::BLACK;
        let dark = materials.add(m);
        self.dark.insert(lit.id(), dark.clone());
        self.lit.insert(dark.id(), lit.clone());
        dark
    }

    /// The original of one of the above.
    fn undo(&self, dark: &Handle<StandardMaterial>) -> Option<Handle<StandardMaterial>> {
        self.lit.get(&dark.id()).cloned()
    }
}

#[allow(clippy::too_many_arguments)]
pub fn update_fog(
    time: Res<Time<Real>>,
    game: Res<Game>,
    fog: Option<ResMut<Fog>>,
    ground: Option<Res<GroundMaterial>>,
    props: Res<Props>,
    mut dim: ResMut<Dim>,
    mut images: ResMut<Assets<Image>>,
    mut grounds: ResMut<Assets<TerrainMaterial>>,
    mut waters: ResMut<Assets<WaterMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut worn: Query<&mut MeshMaterial3d<StandardMaterial>>,
) {
    let (Some(mut fog), Some(ground)) = (fog, ground) else { return };
    let fog = &mut *fog;
    let now = game.sight.tiles();
    // In the lobby everything is lit, to choose where to start.
    if game.lobby.is_none() && now.len() == fog.seen.len() && now != fog.seen {
        for (h, _) in game.map.iter() {
            let (c, r) = h.to_offset();
            let i = (r * game.map.width + c) as usize;
            if now[i] == fog.seen[i] {
                continue;
            }
            for e in props.0.get(&h).into_iter().flatten() {
                if let Ok(mut m) = worn.get_mut(*e) {
                    m.0 = if now[i] { dim.undo(&m.0).unwrap_or(m.0.clone()) } else { dim.of(&m.0, &mut materials) };
                }
            }
        }
        fog.seen = now.to_vec();
        for (goal, tile) in fog.goal.iter_mut().zip(&fog.tiles) {
            *goal = if *tile != NOWHERE && fog.seen[*tile] { 1.0 } else { 0.0 };
        }
        fog.blur();
        fog.fading = true;
    }
    if !fog.fading {
        return;
    }
    let step = time.delta_secs() * 3.0;
    fog.fading = false;
    for (shown, goal) in fog.shown.iter_mut().zip(&fog.goal) {
        let to_go = goal - *shown;
        *shown += to_go.clamp(-step, step);
        fog.fading |= to_go.abs() > step;
    }
    if let Some(mut image) = images.get_mut(&fog.image) {
        image.data = Some(fog.shown.iter().map(|v| (v * 255.0) as u8).collect());
    }
    // The picture is a new one to the GPU, so the materials have to pick it up.
    grounds.get_mut(&ground.ground);
    waters.get_mut(&ground.water);
}

/// The lobby shows the map as a picture. The host may have another one made.
pub fn draw_lobby_map(
    mut commands: Commands,
    game: Res<Game>,
    mut images: ResMut<Assets<Image>>,
    mut drawn: Local<Option<(String, MapInfo)>>,
) {
    let now = game.lobby.is_some().then(|| (game.code.clone(), game.info.clone()));
    if *drawn != now {
        if now.is_some() {
            commands.insert_resource(Fog::new(&game.map, &mut images));
        }
        *drawn = now;
    }
}

/// Land, darker out of sight, and everybody's units and buildings.
pub fn draw_minimap(
    game: Res<Game>,
    fog: Option<Res<Fog>>,
    minimap: Res<MinimapImage>,
    mut images: ResMut<Assets<Image>>,
    units: Query<&Unit>,
    buildings: Query<&Building>,
    time: Res<Time<Real>>,
    mut wait: Local<f32>,
) {
    *wait -= time.delta_secs();
    let Some(fog) = fog.filter(|_| *wait <= 0.0) else { return };
    *wait = 0.12;
    let mut data = fog.land.clone();
    if game.lobby.is_none() {
        for (px, tile) in data.chunks_exact_mut(4).zip(&fog.pixels) {
            if *tile == NOWHERE || !fog.seen[*tile] {
                px[..3].iter_mut().for_each(|c| *c = (*c as u16 * 9 / 20) as u8);
            }
        }
        let world = game.map.world_size() + 2.0;
        let blink = time.elapsed_secs_wrapped().fract() < 0.5;
        for p in &game.view.posts {
            let taken = p.taker.filter(|_| blink && p.progress > 0.0).or(p.owner);
            let c = taken.map_or(crate::posts::NEUTRAL, |o| game.color(o)).to_srgba().to_u8_array();
            let size = (if p.what.objective() { 6 } else { 5 }) * MINIMAP_RES as i32 / 256;
            let q = ((p.at.to_plane() + 1.0) / world * MINIMAP_RES as f32).as_ivec2();
            for y in -size..=size {
                for x in -size..=size {
                    // Standing on a corner, so that it isn't taken for a building.
                    let (r, far) = (q + IVec2::new(x, y), x.abs() + y.abs());
                    if far <= size && r.cmpge(IVec2::ZERO).all() && r.cmplt(IVec2::splat(MINIMAP_RES as i32)).all() {
                        let i = (r.y as usize * MINIMAP_RES as usize + r.x as usize) * 4;
                        let hole = !p.what.objective() && far * 5 < size * 2;
                        for k in 0..3 {
                            data[i + k] = if far * 4 > size * 3 || hole { 10 } else { c[k] };
                        }
                    }
                }
            }
        }
        let mut dot = |at: Vec2, who: u8, size: i32| {
            let c = game.color(who).to_srgba().to_u8_array();
            let size = size * MINIMAP_RES as i32 / 256;
            let p = ((at + 1.0) / world * MINIMAP_RES as f32).as_ivec2();
            for y in -size..=size {
                for x in -size..=size {
                    let q = p + IVec2::new(x, y);
                    if q.cmpge(IVec2::ZERO).all() && q.cmplt(IVec2::splat(MINIMAP_RES as i32)).all() {
                        let i = (q.y as usize * MINIMAP_RES as usize + q.x as usize) * 4;
                        let edge = x.abs().max(y.abs()) == size;
                        for k in 0..3 {
                            data[i + k] = if edge { c[k] / 3 } else { c[k] };
                        }
                    }
                }
            }
        };
        for b in &buildings {
            dot(b.v.at.to_plane(), b.v.owner, if b.v.tiles.len() > 1 { 5 } else { 3 });
        }
        for u in units.iter().filter(|u| u.kind != hardline_sim::units::Kind::Mine) {
            dot(u.v.at.into(), u.v.owner, 2);
        }
    }
    if let Some(mut image) = images.get_mut(&minimap.0) {
        image.data = Some(data);
    }
}
