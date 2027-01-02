//! Models from Blender and the shared surface materials they are dressed in.

use crate::faction::{Faction, PLAYERS, shine};
use crate::ground::LAYERS;
use crate::textures::{Kind, Pixels, mip_chain, read, texture, unpack};
use bevy::gltf::{Gltf, GltfMesh, GltfNode, GltfSkin};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use std::collections::HashMap;
use std::path::PathBuf;

/// The assets folder: next to the executable (a packaged game) or among the
/// resources of an app on macOS, else in the working directory, else in the
/// source tree (running a dev build directly).
pub fn assets_dir() -> PathBuf {
    let exe = std::env::current_exe().ok();
    let beside_exe = exe.as_ref().and_then(|p| Some(p.parent()?.join("assets")));
    let in_app = exe.as_ref().and_then(|p| Some(p.parent()?.parent()?.join("Resources/assets")));
    let cwd = std::env::current_dir().ok().map(|p| p.join("assets"));
    [beside_exe, in_app, cwd]
        .into_iter()
        .flatten()
        .find(|p| p.join("data/tech.ron").is_file())
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"))
}

/// Materials by the names used in tools/blender/make_models.py.
#[derive(Resource)]
pub struct Surfaces(HashMap<&'static str, Handle<StandardMaterial>>);

impl Surfaces {
    pub fn get(&self, name: &str) -> Handle<StandardMaterial> {
        self.0.get(name).or_else(|| self.0.get("metal")).unwrap().clone()
    }
}

/// Ground texture arrays, one layer per entry of `ground::LAYERS`.
#[derive(Resource)]
pub struct GroundTextures {
    pub albedo: Handle<Image>,
    pub normal: Handle<Image>,
}

pub struct Part {
    pub mesh: Handle<Mesh>,
    pub surface: String,
    pub material: Handle<StandardMaterial>,
}

pub struct Model {
    pub parts: Vec<Part>,
    pub height: f32,
    /// For men: what undoes the joints' places at rest, and which joint of `men`
    /// each of the model's is.
    pub skin: Option<(Handle<SkinnedMeshInverseBindposes>, Vec<usize>)>,
    /// For animals: their own joints, in the order of the skin.
    pub rig: Option<std::sync::Arc<crate::beasts::Rig>>,
}

/// Exists once everything is loaded.
#[derive(Resource)]
pub struct Models {
    models: HashMap<String, Model>,
    pub ghost_ok: Handle<StandardMaterial>,
    pub ghost_bad: Handle<StandardMaterial>,
    pub ghost_offline: Handle<StandardMaterial>,
    /// Unit cylinder along Y and unit sphere for the relay lasers.
    pub beam: Handle<Mesh>,
    pub pulse: Handle<Mesh>,
    /// Of each colour that a player can have, and the lens they come from.
    pub beam_core: Vec<Handle<StandardMaterial>>,
    pub beam_glow: Vec<Handle<StandardMaterial>>,
    pub lens: Vec<Handle<StandardMaterial>>,
    /// Buildings waiting to be built.
    pub hologram: Handle<StandardMaterial>,
    /// Those who burnt.
    pub charred: Handle<StandardMaterial>,
    pub ring: [Handle<Mesh>; 3],
    pub ring_material: Handle<StandardMaterial>,
    /// Thin line on the ground round what somebody owns, and its colours, by number.
    pub band: [Handle<Mesh>; 3],
    pub owners: Vec<Handle<StandardMaterial>>,
}

impl Models {
    /// Look up a model by the name used in tech.ron.
    pub fn get(&self, name: &str) -> &Model {
        self.models.get(name).unwrap_or_else(|| panic!("no model '{name}'"))
    }

    pub fn has(&self, faction: Faction, name: &str) -> bool {
        self.models.contains_key(&format!("{}_{name}", faction.prefix()))
    }

    /// A faction's own version of a model.
    pub fn of(&self, faction: Faction, name: &str) -> &Model {
        self.get(&format!("{}_{name}", faction.prefix()))
    }
}

/// HUD pictures by file name, from assets/icons.
#[derive(Resource)]
pub struct Icons(HashMap<String, Handle<Image>>);

impl Icons {
    pub fn get(&self, name: &str) -> Option<Handle<Image>> {
        self.0.get(name).cloned()
    }

    pub fn of(&self, faction: Faction, name: &str) -> Option<Handle<Image>> {
        self.get(&format!("{}_{name}", faction.prefix()))
    }
}

#[derive(Resource)]
pub struct Loading(Vec<(String, Handle<Gltf>)>);

pub fn start_loading(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let dir = assets_dir();
    commands.insert_resource(crate::men::Moves::read(&dir.join("data/men.bin")));
    let mut names: Vec<String> = std::fs::read_dir(dir.join("models"))
        .expect("assets/models")
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".glb").map(str::to_owned))
        .collect();
    names.sort();
    commands.insert_resource(Loading(
        names.into_iter().map(|n| (n.clone(), server.load(format!("models/{n}.glb")))).collect(),
    ));

    let icons = std::fs::read_dir(dir.join("icons"))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_suffix(".png").map(str::to_owned))
        .map(|n| (n.clone(), server.load(format!("icons/{n}.png"))))
        .collect();
    commands.insert_resource(Icons(icons));

    let tex = dir.join("textures");
    let ground = |i: usize, what: &str| read(&tex.join(format!("ground/{}_{what}.png", LAYERS[i])));
    let surface_names = [
        "concrete", "facade", "apron", "corrugated", "tread", "plate", "worn", "hull", "brick", "ashlar", "rockface", "slate", "cobble",
        "timber", "paint", "metal", "rust", "solar", "bark", "ore", "rock", "fur", "hide",
    ];

    // Decoding and mip-mapping dominate start-up, so spread them over threads.
    type Chains = [Vec<u8>; 3];
    let (ground_chains, surfaces, foliage) = std::thread::scope(|s| {
        let ground_jobs: Vec<_> = (0..LAYERS.len())
            .map(|i| {
                s.spawn(move || (mip_chain(&ground(i, "albedo"), Kind::Color), mip_chain(&ground(i, "normal"), Kind::Data)))
            })
            .collect();
        let tex = &tex;
        let surface_jobs: Vec<_> = surface_names
            .iter()
            .map(|name| {
                s.spawn(move || -> (u32, Chains) {
                    let folder = if *name == "rock" { "ground" } else { "surface" };
                    let mut albedo = read(&tex.join(format!("{folder}/{name}_albedo.png")));
                    let packed = read(&tex.join(format!("{folder}/{name}_normal.png")));
                    if *name == "rock" {
                        // Ground textures keep height, not metalness, in alpha.
                        albedo.rgba.chunks_exact_mut(4).for_each(|p| p[3] = 0);
                    }
                    let (normal, orm) = unpack(&albedo, &packed);
                    let chain = |p: &Pixels, k| mip_chain(p, k);
                    (albedo.size, [chain(&albedo, Kind::Color), chain(&normal, Kind::Data), chain(&orm, Kind::Data)])
                })
            })
            .collect();
        let foliage_jobs: Vec<_> = ["needles", "needles_snow", "leaves"]
            .iter()
            .map(|name| {
                s.spawn(move || {
                    let px = read(&tex.join(format!("foliage/{name}.png")));
                    (px.size, mip_chain(&px, Kind::Cutout))
                })
            })
            .collect();
        (
            ground_jobs.into_iter().map(|j| j.join().unwrap()).collect::<Vec<_>>(),
            surface_jobs.into_iter().map(|j| j.join().unwrap()).collect::<Vec<_>>(),
            foliage_jobs.into_iter().map(|j| j.join().unwrap()).collect::<Vec<_>>(),
        )
    });

    let (albedo, normal): (Vec<_>, Vec<_>) = ground_chains.into_iter().unzip();
    commands.insert_resource(GroundTextures {
        albedo: images.add(texture(1024, &albedo, Kind::Color)),
        normal: images.add(texture(1024, &normal, Kind::Data)),
    });

    let mut maps: HashMap<&str, [Handle<Image>; 3]> = HashMap::new();
    for (name, (size, [a, n, o])) in surface_names.into_iter().zip(surfaces) {
        maps.insert(name, [
            images.add(texture(size, &[a], Kind::Color)),
            images.add(texture(size, &[n], Kind::Data)),
            images.add(texture(size, &[o], Kind::Data)),
        ]);
    }
    let textured = |map: &str, tint: Color| {
        let [a, n, o] = maps[map].clone();
        StandardMaterial {
            base_color: tint,
            base_color_texture: Some(a),
            normal_map_texture: Some(n),
            metallic_roughness_texture: Some(o.clone()),
            occlusion_texture: Some(o),
            perceptual_roughness: 1.0,
            metallic: 1.0,
            ..default()
        }
    };
    let glow = |base: Color| StandardMaterial { base_color: base, perceptual_roughness: 0.4, ..default() };
    let bare = |base: Color, rough: f32| StandardMaterial { base_color: base, metallic: 1.0, perceptual_roughness: rough, ..default() };
    let plain = |base: Color, rough: f32| StandardMaterial { base_color: base, perceptual_roughness: rough, ..default() };
    let mut set: HashMap<&'static str, StandardMaterial> = HashMap::from([
        // NeoAlliance
        ("armour", textured("hull", Color::linear_rgb(0.80, 0.88, 0.98))),
        ("azure", textured("hull", Color::linear_rgb(0.05, 0.30, 0.82))),
        ("facade", textured("facade", Color::linear_rgb(1.5, 1.7, 1.9))),
        ("apron", textured("apron", Color::linear_rgb(3.4, 4.0, 5.0))),
        ("graphite", textured("hull", Color::linear_rgb(0.10, 0.115, 0.135))),
        ("chrome", bare(Color::srgb(0.88, 0.91, 0.94), 0.12)),
        ("fatigue", plain(Color::srgb(0.15, 0.165, 0.19), 0.95)),
        ("glow_blue", glow(Color::srgb(0.15, 0.62, 0.95))),
        ("glass_na", StandardMaterial { reflectance: 0.8, ..plain(Color::srgb(0.045, 0.10, 0.145), 0.07) }),
        // StarFederation
        ("brick", textured("brick", Color::linear_rgb(0.62, 0.52, 0.60))),
        ("ashlar", textured("ashlar", Color::linear_rgb(1.05, 1.2, 1.7))),
        ("rockface", textured("rockface", Color::linear_rgb(1.35, 1.7, 2.6))),
        ("slate", textured("slate", Color::linear_rgb(0.34, 0.39, 0.47))),
        ("oxide", textured("hull", Color::linear_rgb(0.29, 0.095, 0.042))),
        ("orange", textured("hull", Color::linear_rgb(1.05, 0.27, 0.03))),
        ("iron", textured("plate", Color::linear_rgb(1.1, 1.15, 1.25))),
        ("wrought", textured("metal", Color::linear_rgb(0.088, 0.076, 0.072))),
        ("verdigris", StandardMaterial { metallic: 0.25, ..textured("metal", Color::linear_rgb(0.30, 0.62, 0.50)) }),
        ("brass", textured("metal", Color::linear_rgb(1.45, 0.92, 0.36))),
        ("copper", textured("metal", Color::linear_rgb(1.25, 0.50, 0.26))),
        ("timber", textured("timber", Color::WHITE)),
        ("cobble", textured("cobble", Color::linear_rgb(0.80, 0.76, 0.73))),
        ("banner", plain(Color::srgb(0.80, 0.30, 0.06), 0.9)),
        ("leather", plain(Color::srgb(0.25, 0.17, 0.11), 0.7)),
        ("greatcoat", plain(Color::srgb(0.30, 0.255, 0.20), 0.95)),
        ("glow_amber", glow(Color::srgb(0.95, 0.72, 0.38))),
        ("glass_sf", StandardMaterial { reflectance: 0.7, ..plain(Color::srgb(0.20, 0.13, 0.06), 0.1) }),
        // Towns
        ("adobe", textured("concrete", Color::linear_rgb(1.15, 0.95, 0.87))),
        ("plaster", textured("concrete", Color::linear_rgb(1.56, 1.81, 2.44))),
        ("snow", plain(Color::srgb(0.92, 0.94, 0.965), 0.8)),
        ("regolith", plain(Color::srgb(0.5, 0.497, 0.49), 1.0)),
        // Nobody lives behind these any more: they stay dark at night.
        ("pane", StandardMaterial { base_color: Color::srgb(0.10, 0.14, 0.17), perceptual_roughness: 0.07, reflectance: 0.75, ..default() }),
        // Shared, and scenery
        ("soot", plain(Color::srgb(0.07, 0.068, 0.065), 0.92)),
        ("concrete", textured("concrete", Color::linear_rgb(0.92, 1.12, 1.68))),
        ("corrugated", textured("corrugated", Color::linear_rgb(1.6, 1.7, 2.0))),
        ("tread", textured("tread", Color::linear_rgb(1.5, 2.0, 5.0))),
        ("worn", textured("worn", Color::WHITE)),
        ("paint", textured("paint", Color::srgb(0.20, 0.33, 0.47))),
        ("hull", textured("paint", Color::srgb(0.71, 0.70, 0.64))),
        ("hazard", textured("paint", Color::srgb(0.88, 0.59, 0.10))),
        ("hazard_red", textured("paint", Color::srgb(0.66, 0.15, 0.11))),
        ("marking", textured("paint", Color::srgb(0.88, 0.87, 0.82))),
        ("camo", textured("paint", Color::srgb(0.37, 0.39, 0.27))),
        ("navy", textured("paint", Color::srgb(0.46, 0.51, 0.55))),
        ("cloth", StandardMaterial { base_color: Color::srgb(0.36, 0.34, 0.25), perceptual_roughness: 0.95, ..default() }),
        ("canvas", plain(Color::srgb(0.47, 0.32, 0.21), 0.95)),
        ("black_cloth", plain(Color::srgb(0.115, 0.11, 0.12), 0.9)),
        ("red_cloth", plain(Color::srgb(0.555, 0.135, 0.10), 0.9)),
        ("net", plain(Color::srgb(0.235, 0.26, 0.225), 1.0)),
        ("glow_violet", glow(Color::srgb(0.81, 0.35, 0.98))),
        ("glow_green", glow(Color::srgb(0.25, 0.88, 0.48))),
        ("skin", StandardMaterial { base_color: Color::srgb(0.62, 0.44, 0.34), perceptual_roughness: 0.6, ..default() }),
        ("sandbag", StandardMaterial { base_color: Color::srgb(0.56, 0.48, 0.35), perceptual_roughness: 0.95, ..default() }),
        ("metal", textured("metal", Color::WHITE)),
        ("dark", textured("metal", Color::srgb(0.36, 0.37, 0.39))),
        ("rust", textured("rust", Color::linear_rgb(1.55, 1.05, 0.8))),
        ("solar", StandardMaterial { reflectance: 0.6, ..textured("solar", Color::WHITE) }),
        ("bark", textured("bark", Color::WHITE)),
        ("ore", textured("ore", Color::WHITE)),
        ("rock", textured("rock", Color::WHITE)),
        // Animals, whose vertices have the colours
        ("fur", textured("fur", Color::WHITE)),
        ("hide", StandardMaterial { reflectance: 0.6, ..textured("hide", Color::WHITE) }),
        ("tusk", plain(Color::srgb(0.85, 0.79, 0.68), 0.4)),
        ("eye", StandardMaterial { reflectance: 0.7, ..plain(Color::srgb(0.11, 0.075, 0.05), 0.08) }),
        ("eye_kraken", glow(Color::srgb(0.95, 0.66, 0.14))),
        ("rubber", StandardMaterial { base_color: Color::srgb(0.09, 0.09, 0.095), perceptual_roughness: 0.85, ..default() }),
        ("glass", StandardMaterial { base_color: Color::srgb(0.10, 0.14, 0.17), perceptual_roughness: 0.07, reflectance: 0.75, ..default() }),
        ("light", glow(Color::srgb(0.9, 0.9, 0.86))),
        ("beacon", glow(Color::srgb(0.6, 0.06, 0.04))),
        ("beacon_ok", glow(Color::srgb(0.08, 0.5, 0.16))),
        ("relay", glow(Color::srgb(0.6, 0.03, 0.02))),
        // What lamps and windows look like without power.
        ("unlit", StandardMaterial { base_color: Color::srgb(0.035, 0.04, 0.05), perceptual_roughness: 0.25, ..default() }),
        ("furnace", glow(Color::srgb(0.5, 0.2, 0.08))),
    ]);
    for (name, (size, chain)) in ["needles", "needles_snow", "leaves"].into_iter().zip(foliage) {
        set.insert(name, StandardMaterial {
            base_color_texture: Some(images.add(texture(size, &[chain], Kind::Cutout))),
            alpha_mode: AlphaMode::Mask(0.5),
            perceptual_roughness: 0.75,
            reflectance: 0.25,
            // Thin leaves let light through; both faces are visible.
            diffuse_transmission: 0.3,
            double_sided: false,
            cull_mode: None,
            ..default()
        });
    }
    commands.insert_resource(Surfaces(set.into_iter().map(|(k, m)| (k, materials.add(m))).collect()));
}

/// Once every glTF is in, work out which surface each primitive wears.
#[allow(clippy::too_many_arguments)]
pub fn finish_loading(
    mut commands: Commands,
    loading: Res<Loading>,
    server: Res<AssetServer>,
    surfaces: Res<Surfaces>,
    gltfs: Res<Assets<Gltf>>,
    gltf_meshes: Res<Assets<GltfMesh>>,
    (nodes, skins, moves): (Res<Assets<GltfNode>>, Res<Assets<GltfSkin>>, Res<crate::men::Moves>),
    mut binds: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !loading.0.iter().all(|(_, h)| server.is_loaded_with_dependencies(h)) {
        return;
    }
    let mut models = HashMap::new();
    for (which, handle) in &loading.0 {
        let gltf = gltfs.get(handle).unwrap();
        let (mut parts, mut height) = (vec![], 0.0f32);
        for prim in gltf.meshes.iter().flat_map(|m| &gltf_meshes.get(m).unwrap().primitives) {
            let surface = gltf
                .named_materials
                .iter()
                .find(|(_, h)| Some(*h) == prim.material.as_ref())
                .map_or("metal", |(n, _)| n)
                .to_string();
            let points = meshes.get(&prim.mesh).and_then(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3());
            let top = points.into_iter().flatten().fold(0.0f32, |h, p| h.max(p[1]));
            height = height.max(top);
            parts.push(Part { mesh: prim.mesh.clone(), material: surfaces.get(&surface), surface });
        }
        let mut rig = None;
        let skin = gltf.skins.first().and_then(|s| skins.get(s)).map(|s| {
            let name = |j: &Handle<GltfNode>| nodes.get(j).unwrap().name.clone();
            if crate::beasts::is_beast(which.split_once('_').map_or("", |n| n.1)) {
                let rest: Vec<Vec3> = binds.get(&s.inverse_bind_matrices).unwrap().iter().map(|m| m.inverse().w_axis.truncate()).collect();
                let above = |j: &Handle<GltfNode>| s.joints.iter().position(|p| nodes.get(p).unwrap().children.contains(j));
                rig = Some(std::sync::Arc::new(crate::beasts::Rig::new(s.joints.iter().zip(&rest).map(|(j, at)| (name(j), *at, above(j))).collect())));
                let undo: Vec<Mat4> = rest.iter().map(|at| Mat4::from_translation(-*at)).collect();
                return (binds.add(SkinnedMeshInverseBindposes::from(undo)), (0..rest.len()).collect());
            }
            let order: Vec<usize> = s.joints.iter().map(|j| crate::men::NAMES.iter().position(|n| *n == name(j)).expect("a joint of men")).collect();
            let undo: Vec<Mat4> = order.iter().map(|j| Mat4::from_translation(-moves.rest[*j])).collect();
            (binds.add(SkinnedMeshInverseBindposes::from(undo)), order)
        });
        models.insert(which.clone(), Model { parts, height, skin, rig });
    }
    let colours = || 0..PLAYERS.len() as u8;
    let lens = colours().map(|c| materials.add(StandardMaterial { base_color: shine(c, 0.35).into(), emissive: shine(c, 6.0), perceptual_roughness: 0.4, ..default() })).collect();
    let charred = materials.add(StandardMaterial {
        base_color: Color::linear_rgb(0.014, 0.011, 0.01),
        perceptual_roughness: 0.92,
        ..default()
    });
    let mut overlay = |c: Color| {
        materials.add(StandardMaterial { base_color: c, alpha_mode: AlphaMode::Blend, unlit: true, ..default() })
    };
    commands.insert_resource(Models {
        beam_glow: colours().map(|c| overlay(shine(c, 0.95).with_alpha(0.42).into())).collect(),
        lens,
        models,
        ghost_ok: overlay(Color::srgba(0.35, 1.0, 0.55, 0.35)),
        ghost_bad: overlay(Color::srgba(1.0, 0.25, 0.2, 0.35)),
        ghost_offline: overlay(Color::srgba(1.0, 0.68, 0.15, 0.35)),
        hologram: overlay(Color::srgba(0.35, 0.7, 1.0, 0.14)),
        charred,
        beam: meshes.add(Cylinder::new(1.0, 1.0).mesh().resolution(10).without_caps()),
        pulse: meshes.add(Sphere::new(1.0).mesh().uv(12, 8)),
        // Brighter than white, so bloom makes it glow.
        beam_core: colours().map(|c| overlay(shine(c, 2.4).into())).collect(),
        ring_material: overlay(Color::srgba(0.6, 1.0, 0.7, 0.7)),
        owners: crate::play::band_colors().map(overlay).collect(),
        band: [0.92, 0.962, 0.98].map(|inner| meshes.add(Annulus::new(inner, 1.0).mesh().resolution(72))),
        ring: [1.09, 1.045, 1.03].map(|outer| meshes.add(Annulus::new(1.0, outer).mesh().resolution(72))),
    });
    commands.remove_resource::<Loading>();
}
