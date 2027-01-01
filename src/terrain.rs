//! Draws a map: the ground surface, water, houses, and scattered trees and rocks.

use crate::MapEntity;
use crate::trees::Tree;
use crate::play::Game;
use crate::assets::{GroundTextures, Models, Surfaces};
use crate::game::Mode;
use crate::ground::{CELL, MARGIN};
use crate::hex::Hex;
use crate::map::{Biome, GameMap, Terrain, WATER_Y};
use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::light::NotShadowCaster;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use rand::{Rng, SeedableRng, rngs::StdRng};
use std::collections::{HashMap, HashSet};

/// Grid cells per mesh chunk side.
const CHUNK: usize = 64;

pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainExt>;
pub type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterExt>;

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct TerrainUniform {
    /// margin, 1 / size x, 1 / size z, hex grid strength
    frame: Vec4,
    /// rgb tint, water height
    tint: Vec4,
    /// How grey and how dusty the ground is, 0..1; two unused
    dust: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct TerrainExt {
    #[uniform(100)]
    uniform: TerrainUniform,
    #[texture(101, dimension = "2d_array")]
    #[sampler(103)]
    albedo: Handle<Image>,
    #[texture(102, dimension = "2d_array")]
    normal: Handle<Image>,
    #[texture(104)]
    #[sampler(106)]
    splat_a: Handle<Image>,
    #[texture(105)]
    splat_b: Handle<Image>,
    #[texture(107)]
    surface: Handle<Image>,
    #[texture(108)]
    fog: Handle<Image>,
}

impl MaterialExtension for TerrainExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/terrain.wesl".into()
    }
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct WaterUniform {
    /// margin, 1 / size x, 1 / size z, water height
    frame: Vec4,
    shallow: Vec4,
    deep: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct WaterExt {
    #[uniform(100)]
    uniform: WaterUniform,
    #[texture(101)]
    #[sampler(102)]
    surface: Handle<Image>,
    #[texture(103)]
    fog: Handle<Image>,
}

impl MaterialExtension for WaterExt {
    fn fragment_shader() -> ShaderRef {
        "shaders/water.wesl".into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// A piece of the ground mesh, by its first grid point.
#[derive(Component)]
pub struct Chunk(usize, usize);

/// Rebuild the ground meshes around newly levelled building sites.
pub fn redraw_levelled(
    mut game: ResMut<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut chunks: Query<(&Chunk, &mut Mesh3d)>,
) {
    if game.levelled.is_empty() {
        return;
    }
    let sites = std::mem::take(&mut game.levelled);
    let side = CHUNK as f32 * CELL;
    for (Chunk(x, z), mut mesh) in &mut chunks {
        let lo = Vec2::new(*x as f32, *z as f32) * CELL - Vec2::splat(MARGIN);
        if sites.iter().any(|(c, r)| c.distance(c.clamp(lo, lo + side)) <= *r) {
            mesh.0 = meshes.add(chunk_mesh(&game.map, *x, *z));
        }
    }
}

/// Nature props standing on a tile, so building over the tile can clear them.
#[derive(Resource, Default)]
pub struct Props(pub HashMap<Hex, Vec<Entity>>);

/// The current map's materials, to toggle the grid and show the fog of war.
#[derive(Resource)]
pub struct GroundMaterial {
    pub ground: Handle<TerrainMaterial>,
    pub water: Handle<WaterMaterial>,
}

fn data_image(nx: usize, nz: usize, format: TextureFormat, data: Vec<u8>) -> Image {
    let size = Extent3d { width: nx as u32, height: nz as u32, depth_or_array_layers: 1 };
    let mut img = Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD);
    img.sampler = ImageSampler::linear();
    img
}

#[allow(clippy::too_many_arguments)]
pub fn spawn_terrain(
    commands: &mut Commands,
    map: &GameMap,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    grounds: &mut Assets<TerrainMaterial>,
    waters: &mut Assets<WaterMaterial>,
    textures: &GroundTextures,
    models: &Models,
    surfaces: &Surfaces,
    fog: &Handle<Image>,
) -> Props {
    let g = &map.ground;
    // Texel centres sit on grid points, half a cell in from the texture's edge.
    let extent = Vec2::new(g.nx as f32, g.nz as f32) * CELL;
    let frame = |w: f32| Vec4::new(MARGIN + CELL * 0.5, 1.0 / extent.x, 1.0 / extent.y, w);
    let splat = |from: usize| {
        g.layers.iter().flat_map(|w| [w[from], w[from + 1], w[from + 2], w[from + 3]]).collect::<Vec<u8>>()
    };
    let surface = images.add(surface_image(g));

    let tint = match map.biome {
        Biome::Moon => Vec3::new(0.92, 0.91, 0.89),
        Biome::Desert => Vec3::new(1.0, 0.94, 0.86),
        _ => Vec3::ONE,
    };
    let road = match map.biome {
        Biome::Alpine => 0.0,
        Biome::Desert => 1.0,
        Biome::Tundra => 2.0,
        Biome::Moon => 3.0,
        Biome::City => 4.0,
    };
    let dust = if map.biome == Biome::Moon { Vec4::new(0.96, 0.55, road, 0.0) } else { Vec4::new(0.0, 0.0, road, 0.0) };
    let material = grounds.add(ExtendedMaterial {
        base: StandardMaterial { reflectance: 0.3, ..default() },
        extension: TerrainExt {
            uniform: TerrainUniform { frame: frame(0.0), tint: tint.extend(WATER_Y), dust },
            albedo: textures.albedo.clone(),
            normal: textures.normal.clone(),
            splat_a: images.add(data_image(g.nx, g.nz, TextureFormat::Rgba8Unorm, splat(0))),
            splat_b: images.add(data_image(g.nx, g.nz, TextureFormat::Rgba8Unorm, splat(4))),
            surface: surface.clone(),
            fog: fog.clone(),
        },
    });
    for z in (0..g.nz - 1).step_by(CHUNK) {
        for x in (0..g.nx - 1).step_by(CHUNK) {
            commands.spawn((Mesh3d(meshes.add(chunk_mesh(map, x, z))), MeshMaterial3d(material.clone()), Chunk(x, z), MapEntity));
        }
    }

    // Colours are what the water scatters back, linear.
    let (shallow, deep) = match map.biome {
        Biome::Moon => (Vec4::new(0.060, 0.072, 0.082, 1.0), Vec4::new(0.008, 0.012, 0.018, 1.0)),
        Biome::Tundra => (Vec4::new(0.05, 0.12, 0.125, 1.0), Vec4::new(0.006, 0.026, 0.038, 1.0)),
        Biome::Desert => (Vec4::new(0.055, 0.19, 0.175, 1.0), Vec4::new(0.006, 0.05, 0.075, 1.0)),
        Biome::City => (Vec4::new(0.055, 0.105, 0.09, 1.0), Vec4::new(0.007, 0.024, 0.032, 1.0)),
        Biome::Alpine => (Vec4::new(0.045, 0.135, 0.12, 1.0), Vec4::new(0.005, 0.032, 0.048, 1.0)),
    };
    let size = map.world_size();
    let water = waters.add(ExtendedMaterial {
        base: StandardMaterial {
            alpha_mode: AlphaMode::Blend,
            reflectance: 0.36, // water's 2% at normal incidence
            ..default()
        },
        extension: WaterExt { uniform: WaterUniform { frame: frame(WATER_Y), shallow, deep }, surface, fog: fog.clone() },
    });
    commands.insert_resource(Dug::default());
    commands.insert_resource(GroundMaterial { ground: material, water: water.clone() });
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(size.x + 1200.0, size.y + 1200.0))),
        MeshMaterial3d(water),
        Transform::from_xyz(size.x / 2.0, WATER_Y, size.y / 2.0),
        NotShadowCaster,
        MapEntity,
    ));

    spawn_props(commands, map, models, surfaces)
}

/// Height, ore and roads, for the shaders.
fn surface_image(g: &hardline_sim::ground::Ground) -> Image {
    let data = g.heights.iter().zip(&g.ore).zip(&g.roads).flat_map(|((h, o), [near, wear])| [*h, *o, *near, *wear]).flat_map(|v| half(v).to_le_bytes()).collect();
    data_image(g.nx, g.nz, TextureFormat::Rgba16Float, data)
}

/// Rocks with ore in them, and how large they were.
#[derive(Component)]
pub struct OreRock(Hex, Vec3);

/// How much ore was left on each tile when the ground was last drawn, in tenths.
#[derive(Resource, Default)]
pub struct Dug(HashMap<Hex, u8>);

/// Deposits fade while they are dug up, and are gone from the ground and the minimap
/// in the end.
#[allow(clippy::too_many_arguments)]
pub fn fade_ore(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut game: ResMut<Game>,
    mut dug: ResMut<Dug>,
    mut wait: Local<f32>,
    ground: Option<Res<GroundMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut grounds: ResMut<Assets<TerrainMaterial>>,
    mut waters: ResMut<Assets<WaterMaterial>>,
    fog: Option<ResMut<crate::fog::Fog>>,
    mut rocks: Query<(Entity, &OreRock, &mut Transform)>,
) {
    *wait -= time.delta_secs();
    let Some(ground) = ground.filter(|_| *wait <= 0.0) else { return };
    *wait = 1.5;
    let changed: Vec<Hex> = game.view.ore.iter().filter(|(h, left)| dug.0.get(h).copied().unwrap_or(10) != left.div_ceil(10)).map(|o| o.0).collect();
    if changed.is_empty() {
        return;
    }
    let left: HashMap<Hex, u8> = game.view.ore.iter().copied().collect();
    let ore: HashSet<Hex> = game.map.iter().filter(|(_, t)| t.ore).map(|(h, _)| h).collect();
    // What is nearly empty can still be made out.
    let shows = |h: Hex| if ore.contains(&h) { 0.45 + 0.55 * left.get(&h).map_or(1.0, |l| *l as f32 / 100.0) } else { 0.0 };
    let map = &mut game.0.map;
    let mut fresh = std::mem::take(&mut map.ground);
    fresh.stain(map.seed, &changed, shows);
    map.ground = fresh;
    // A new picture altogether, so that the materials pick it up.
    let surface = images.add(surface_image(&map.ground));
    if let Some(mut m) = grounds.get_mut(&ground.ground) {
        m.extension.surface = surface.clone();
    }
    if let Some(mut m) = waters.get_mut(&ground.water) {
        m.extension.surface = surface;
    }
    for (e, OreRock(h, size), mut tf) in &mut rocks {
        if changed.contains(h) {
            if ore.contains(h) {
                tf.scale = *size * shows(*h);
            } else {
                commands.entity(e).despawn();
            }
        }
    }
    if changed.iter().any(|h| !ore.contains(h))
        && let Some(mut fog) = fog
    {
        fog.redraw_land(map);
    }
    dug.0.extend(changed.into_iter().map(|h| (h, left[&h].div_ceil(10))));
}

/// f32 to IEEE half, for values in a normal range.
fn half(v: f32) -> u16 {
    if v.abs() < 6.2e-5 {
        return 0;
    }
    let b = v.to_bits();
    let exp = ((b >> 23) & 0xff) as i32 - 112;
    ((b >> 16) & 0x8000) as u16 | ((exp.clamp(1, 30) as u32) << 10) as u16 | ((b >> 13) & 0x3ff) as u16
}

fn chunk_mesh(map: &GameMap, x0: usize, z0: usize) -> Mesh {
    let g = &map.ground;
    let x1 = (x0 + CHUNK).min(g.nx - 1);
    let z1 = (z0 + CHUNK).min(g.nz - 1);
    let (mut positions, mut normals, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
    for z in z0..=z1 {
        for x in x0..=x1 {
            let (px, pz) = (x as f32 * CELL - MARGIN, z as f32 * CELL - MARGIN);
            positions.push([px, g.heights[z * g.nx + x], pz]);
            normals.push(g.normal_at_index(x, z).to_array());
            uvs.push([px, pz]);
        }
    }
    let w = (x1 - x0 + 1) as u32;
    for z in 0..(z1 - z0) as u32 {
        for x in 0..w - 1 {
            let i = z * w + x;
            indices.extend_from_slice(&[i, i + w, i + 1, i + 1, i + w, i + w + 1]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// Something to scatter: model, how many (min, max), scale range, spread.
struct Scatter {
    models: &'static [&'static str],
    chance: f64,
    count: (u32, u32),
    scale: (f32, f32),
}

fn scatter(biome: Biome, terrain: Terrain) -> Vec<Scatter> {
    let s = |models, chance, count, scale| Scatter { models, chance, count, scale };
    const CONIFERS: &[&str] = &["conifer_a", "conifer_b"];
    const MIXED: &[&str] = &["conifer_a", "conifer_b", "conifer_b", "broadleaf_a", "broadleaf_b"];
    const BROAD: &[&str] = &["broadleaf_a", "broadleaf_b"];
    const SHRUB: &[&str] = &["shrub"];
    const ROCK: &[&str] = &["rock"];
    const BOULDER: &[&str] = &["boulder", "rock"];
    match (biome, terrain) {
        (Biome::Alpine, Terrain::Forest) => vec![s(MIXED, 1.0, (4, 6), (0.7, 1.2)), s(SHRUB, 0.6, (1, 3), (0.7, 1.2))],
        (Biome::Alpine, Terrain::Plains) => vec![s(BROAD, 0.05, (1, 2), (0.7, 1.1)), s(SHRUB, 0.16, (1, 3), (0.5, 1.0))],
        (Biome::Alpine, Terrain::Hills) => vec![s(CONIFERS, 0.3, (1, 3), (0.5, 0.95)), s(ROCK, 0.3, (1, 2), (0.4, 1.0))],
        (Biome::Tundra, Terrain::Forest) => vec![s(CONIFERS, 1.0, (4, 6), (0.65, 1.15))],
        (Biome::Tundra, Terrain::Plains) => vec![s(CONIFERS, 0.04, (1, 2), (0.5, 0.9)), s(ROCK, 0.05, (1, 2), (0.3, 0.7))],
        (Biome::Tundra, Terrain::Hills) => vec![s(CONIFERS, 0.18, (1, 3), (0.45, 0.8)), s(ROCK, 0.3, (1, 2), (0.4, 1.0))],
        (Biome::Desert, Terrain::Forest) => vec![s(SHRUB, 1.0, (4, 8), (0.8, 1.7)), s(BROAD, 0.45, (1, 2), (0.45, 0.8))],
        (Biome::Desert, Terrain::Plains) => vec![s(SHRUB, 0.18, (1, 3), (0.4, 1.0)), s(ROCK, 0.05, (1, 2), (0.3, 0.8))],
        // Nothing grows there: cover is a field of boulders.
        (Biome::Moon, Terrain::Forest) => vec![s(BOULDER, 1.0, (3, 6), (0.6, 1.35)), s(ROCK, 1.0, (2, 5), (0.3, 0.8))],
        (Biome::Moon, Terrain::Hills) => vec![s(ROCK, 0.5, (1, 3), (0.4, 1.1))],
        (Biome::Moon, Terrain::Plains) => vec![s(ROCK, 0.10, (1, 3), (0.2, 0.7))],
        (Biome::City, Terrain::Forest) => vec![s(&["broadleaf_a", "broadleaf_b", "dead_tree"], 1.0, (3, 5), (0.7, 1.15)), s(SHRUB, 0.7, (1, 3), (0.6, 1.1))],
        (Biome::City, Terrain::Plains) => vec![s(&["dead_tree", "broadleaf_a"], 0.03, (1, 2), (0.6, 0.95)), s(SHRUB, 0.07, (1, 3), (0.35, 0.7)), s(ROCK, 0.05, (1, 2), (0.2, 0.4))],
        (_, Terrain::Hills) => vec![s(ROCK, 0.5, (1, 3), (0.4, 1.1)), s(SHRUB, 0.15, (1, 2), (0.5, 0.9))],
        (_, Terrain::Mountain) => vec![s(BOULDER, 0.7, (1, 3), (0.6, 1.5))],
        (_, Terrain::Beach) => vec![s(ROCK, 0.07, (1, 3), (0.2, 0.6))],
        _ => vec![],
    }
}

fn spawn_props(commands: &mut Commands, map: &GameMap, models: &Models, surfaces: &Surfaces) -> Props {
    let mut rng = StdRng::seed_from_u64(map.seed ^ 0x5eed);
    let snowy = surfaces.get("needles_snow");
    let mut props = Props::default();
    let roads: HashSet<Hex> = map.roads.iter().flat_map(|r| [r.from, r.to]).collect();
    for (hex, tile) in map.iter() {
        crate::towns::build(commands, map, models, &mut props, hex);
        if map.is_street(hex) {
            furnish(commands, map, models, &mut props, hex);
            continue;
        }
        let mut list = scatter(map.biome, tile.terrain);
        // Some of a cliff has come down.
        if tile.terrain.ground_cost().is_some() && !tile.high && !tile.ramp && hex.neighbors().any(|n| map.get(n).is_some_and(|t| t.high) && map.is_cliff(hex, n)) {
            list.push(Scatter { models: &["boulder", "rock"], chance: 0.55, count: (1, 4), scale: (0.3, 0.8) });
        }
        if tile.ore {
            list.retain(|s| s.models == ["rock"]);
            list.push(Scatter { models: &["ore_rock"], chance: 1.0, count: (1, 3), scale: (0.5, 1.0) });
        }
        for s in list {
            if !rng.random_bool(s.chance) {
                continue;
            }
            for _ in 0..rng.random_range(s.count.0..s.count.1) {
                let at = hex.to_plane()
                    + Vec2::from_angle(rng.random_range(0.0..std::f32::consts::TAU)) * 0.85 * rng.random::<f32>().sqrt();
                let y = map.height_at(at);
                // Nothing grows on a road.
                let on_road = roads.contains(&hex) && map.roads.iter().any(|r| (r.from == hex || r.to == hex) && r.runs_by(at, 0.65));
                if y < WATER_Y + 0.03 || on_road {
                    continue;
                }
                let name = s.models[rng.random_range(0..s.models.len())];
                let size = rng.random_range(s.scale.0..s.scale.1);
                let tf = Transform::from_xyz(at.x, y - 0.02, at.y)
                    .with_rotation(Quat::from_rotation_y(rng.random_range(0.0..std::f32::consts::TAU)))
                    .with_scale(Vec3::new(size, size * rng.random_range(0.88..1.14), size));
                let tall = models.get(name).height * tf.scale.y;
                for (i, part) in models.get(name).parts.iter().enumerate() {
                    let material = if part.surface == "needles" && map.biome == Biome::Tundra {
                        snowy.clone()
                    } else {
                        part.material.clone()
                    };
                    let e = commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(material), tf, MapEntity)).id();
                    if matches!(name, "conifer_a" | "conifer_b" | "broadleaf_a" | "broadleaf_b" | "shrub") {
                        commands.entity(e).insert(Tree::new(tf, tall, i == 0));
                    }
                    if name == "ore_rock" {
                        commands.entity(e).insert(OreRock(hex, tf.scale));
                    }
                    props.0.entry(hex).or_default().push(e);
                }
            }
        }
    }
    props
}

/// What is left standing at the kerbs of a city. Nobody has to drive round it.
fn furnish(commands: &mut Commands, map: &GameMap, models: &Models, props: &mut Props, h: Hex) {
    let (pick, middle) = (map.lot(h), h.to_plane());
    // Away from the other half of the street.
    let Some(kerb) = h.neighbors().filter(|n| !map.is_street(*n) && map.get(*n).is_some_and(|t| !t.terrain.is_water())).map(|n| n.to_plane() - middle).reduce(|a, b| a + b) else { return };
    let kerb = kerb.normalize_or_zero();
    let (name, at, turn) = match pick % 40 {
        0..6 => ("city_lamp", middle + kerb * 0.8, hardline_sim::rules::yaw(-kerb)),
        6..9 => ("city_car", middle + kerb * 0.58, hardline_sim::rules::yaw(kerb.perp()) + (pick % 7) as f32 * 0.09 - 0.27),
        _ => return,
    };
    if kerb == Vec2::ZERO || map.height_at(at) < WATER_Y + 0.05 {
        return;
    }
    let tf = Transform::from_xyz(at.x, map.height_at(at), at.y).with_rotation(Quat::from_rotation_y(turn));
    for part in &models.get(name).parts {
        props.0.entry(h).or_default().push(commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), tf, MapEntity)).id());
    }
}

/// Remove props standing on the given tiles (when a building goes up).
pub fn clear_props(commands: &mut Commands, props: &mut Props, tiles: &[Hex]) {
    for h in tiles {
        for e in props.0.remove(h).unwrap_or_default() {
            commands.entity(e).try_despawn();
        }
    }
}

/// Foliage and rock colours that depend on the map.
pub fn tint_surfaces(biome: Biome, surfaces: &Surfaces, materials: &mut Assets<StandardMaterial>) {
    let (leaves, rock) = match biome {
        Biome::Alpine => (Color::WHITE, Color::WHITE),
        Biome::City => (Color::srgb(0.92, 0.88, 0.74), Color::srgb(0.95, 0.94, 0.92)),
        Biome::Tundra => (Color::WHITE, Color::srgb(0.92, 0.95, 1.0)),
        Biome::Desert => (Color::srgb(1.12, 1.0, 0.72), Color::srgb(1.12, 0.88, 0.68)),
        Biome::Moon => (Color::WHITE, Color::srgb(0.93, 0.95, 1.0)),
    };
    for (name, color) in [("leaves", leaves), ("rock", rock)] {
        if let Some(mut m) = materials.get_mut(&surfaces.get(name)) {
            m.base_color = color;
        }
    }
}

/// Fade the hex grid in while choosing where to build, or when toggled on.
pub fn fade_grid(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mode: Res<Mode>,
    ground: Option<Res<GroundMaterial>>,
    mut materials: ResMut<Assets<TerrainMaterial>>,
    mut pinned: Local<bool>,
    mut shown: Local<f32>,
) {
    if keys.just_pressed(KeyCode::KeyG) {
        *pinned = !*pinned;
    }
    let want = if *pinned || matches!(*mode, Mode::Placing(_)) { 1.0 } else { 0.0 };
    let Some(ground) = ground else { return };
    if *shown == want && !ground.is_changed() {
        return;
    }
    *shown += (want - *shown).clamp(-1.0, 1.0) * (time.delta_secs() * 10.0).min(1.0);
    if (*shown - want).abs() < 0.02 {
        *shown = want;
    }
    if let Some(mut m) = materials.get_mut(&ground.ground) {
        m.extension.uniform.frame.w = *shown;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ground_triangles_face_up() {
        let map = GameMap::generate(crate::map::MapSettings::new(7));
        let mesh = chunk_mesh(&map, 64, 64);
        let pos = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let idx: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for t in idx.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(pos[t[i]]));
            assert!((b - a).cross(c - a).y > 0.0);
        }
    }

    #[test]
    fn halves_round_trip() {
        for v in [0.0f32, 0.5, 1.0, 1.168, 3.7, -0.9, 7.25] {
            let h = half(v) as u32;
            let back = if h == 0 { 0.0 } else { f32::from_bits((h & 0x8000) << 16 | (((h >> 10) & 0x1f) + 112) << 23 | (h & 0x3ff) << 13) };
            assert!((back - v).abs() < 0.004, "{v} -> {back}");
        }
    }
}
