//! How buildings go up: a foundation, a frame on it, and the cladding, panel by panel.
//! Each model is cut up for that once, when one of its kind is first built. A hub comes
//! out of its MCV, which folds open for it.

use crate::assets::{Model, Models, Surfaces};
use crate::faction::Faction;
use crate::fx::{Bit, Fx, Look, Pic, any};
use crate::game::{Building, Hologram, Part};
use crate::play::{Game, built};
use crate::units::with_attachments;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::{PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::Arc;

#[derive(Clone, Copy)]
struct Vertex {
    at: Vec3,
    normal: Vec3,
    tangent: Vec4,
    uv: Vec2,
    color: Vec4,
}

impl Vertex {
    fn mix(&self, to: &Vertex, t: f32) -> Vertex {
        Vertex {
            at: self.at.lerp(to.at, t),
            normal: self.normal.lerp(to.normal, t).normalize_or(self.normal),
            tangent: self.tangent.lerp(to.tangent, t).truncate().normalize_or(Vec3::X).extend(self.tangent.w),
            uv: self.uv.lerp(to.uv, t),
            color: self.color.lerp(to.color, t),
        }
    }
}

/// Triangles, one after the other.
type Soup = Vec<Vertex>;

/// What belongs together in a mesh: the triangles of each connected piece.
fn pieces(mesh: &Mesh) -> Vec<Soup> {
    let Some(at) = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()) else { return vec![] };
    let normal = mesh.attribute(Mesh::ATTRIBUTE_NORMAL).and_then(|a| a.as_float3());
    let four = |a| match mesh.attribute(a) {
        Some(VertexAttributeValues::Float32x4(v)) => Some(v),
        _ => None,
    };
    let (tangent, color) = (four(Mesh::ATTRIBUTE_TANGENT), four(Mesh::ATTRIBUTE_COLOR));
    let uv = match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
        Some(VertexAttributeValues::Float32x2(v)) => Some(v),
        _ => None,
    };
    let vertex = |i: usize| Vertex {
        at: at[i].into(),
        normal: normal.map_or(Vec3::Y, |v| v[i].into()),
        tangent: tangent.map_or(Vec4::new(1.0, 0.0, 0.0, 1.0), |v| v[i].into()),
        uv: uv.map_or(Vec2::ZERO, |v| v[i].into()),
        color: color.map_or(Vec4::ONE, |v| v[i].into()),
    };
    // Corners in the same place are one, however many vertices there are for them.
    let mut places: HashMap<[i32; 3], usize> = HashMap::default();
    let same: Vec<usize> = at.iter().enumerate().map(|(i, p)| *places.entry(p.map(|x| (x * 4000.0).round() as i32)).or_insert(i)).collect();
    let mut up: Vec<usize> = (0..at.len()).collect();
    fn top(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i {
            up[i] = up[up[i]];
            i = up[i];
        }
        i
    }
    let order: Vec<usize> = mesh.indices().map_or_else(|| (0..at.len()).collect(), |i| i.iter().collect());
    for t in order.chunks_exact(3) {
        let a = top(&mut up, same[t[0]]);
        for i in [t[1], t[2]] {
            let b = top(&mut up, same[i]);
            up[b] = a;
        }
    }
    let mut all: BTreeMap<usize, Soup> = BTreeMap::new();
    for t in order.chunks_exact(3) {
        all.entry(top(&mut up, same[t[0]])).or_default().extend(t.iter().map(|i| vertex(*i)));
    }
    all.into_values().collect()
}

fn bounds(soup: &[Vertex]) -> (Vec3, Vec3) {
    soup.iter().fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(a, b), v| (a.min(v.at), b.max(v.at)))
}

/// The part of a triangle where `side · p <= far` for each of the planes.
fn clip(triangle: &[Vertex], planes: &[(Vec3, f32)]) -> Soup {
    let mut shape = triangle.to_vec();
    for (side, far) in planes {
        let over = |v: &Vertex| side.dot(v.at) - far;
        let mut next = Vec::with_capacity(shape.len() + 1);
        for (i, v) in shape.iter().enumerate() {
            let w = &shape[(i + 1) % shape.len()];
            let (a, b) = (over(v), over(w));
            if a <= 0.0 {
                next.push(*v);
            }
            if (a < 0.0 && b > 0.0) || (a > 0.0 && b < 0.0) {
                next.push(v.mix(w, a / (a - b)));
            }
        }
        shape = next;
        if shape.len() < 3 {
            return vec![];
        }
    }
    (1..shape.len() - 1).flat_map(|i| [shape[0], shape[i], shape[i + 1]]).collect()
}

/// A mesh of it, with `middle` as its origin.
fn mesh_of(soup: &[Vertex], middle: Vec3) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, soup.iter().map(|v| (v.at - middle).to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, soup.iter().map(|v| v.normal.to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, soup.iter().map(|v| v.tangent.to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, soup.iter().map(|v| v.uv.to_array()).collect::<Vec<_>>())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, soup.iter().map(|v| v.color.to_array()).collect::<Vec<_>>())
}

/// A girder from one place to another.
fn girder(out: &mut Soup, from: Vec3, to: Vec3, thick: f32) {
    let along = (to - from).normalize_or(Vec3::Y);
    let u = along.any_orthonormal_vector();
    let v = along.cross(u);
    let long = from.distance(to);
    let mut face = |middle: Vec3, normal: Vec3, a: Vec3, b: Vec3| {
        let corner = |x: f32, y: f32| Vertex {
            at: middle + a * x + b * y,
            normal,
            tangent: a.normalize_or(Vec3::X).extend(1.0),
            uv: Vec2::new(x * a.length(), y * b.length()),
            color: Vec4::ONE,
        };
        let (a1, b1, c, d) = (corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0));
        out.extend(if a.cross(b).dot(normal) > 0.0 { [a1, b1, c, a1, c, d] } else { [a1, c, b1, a1, d, c] });
    };
    let (middle, half) = ((from + to) * 0.5, thick * 0.5);
    for (n, side) in [(u, v), (-u, v), (v, u), (-v, u)] {
        face(middle + n * half, n, side * half, along * long * 0.5);
    }
    for n in [along, -along] {
        face(middle + n * long * 0.5, n, u * half, v * half);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Foundation,
    Frame,
    Panel,
}

struct Piece {
    stage: Stage,
    mesh: Handle<Mesh>,
    /// Which of the model's parts it is of; the frame is of none.
    of: Option<usize>,
    /// Where it goes, and its turn among those of its stage, 0..1.
    middle: Vec3,
    turn: f32,
}

/// A building, cut up.
struct Kit {
    pieces: Vec<Piece>,
}

/// So large are panels, about.
const WIDE: f32 = 0.85;
const HIGH: f32 = 0.55;
/// Between the floors of a frame.
const FLOOR: f32 = 0.42;

fn cut(model: &Model, meshes: &mut Assets<Mesh>) -> Kit {
    let whole: Vec<Vec<Soup>> = model.parts.iter().map(|p| meshes.get(&p.mesh).map_or(vec![], pieces)).collect();
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for (a, b) in whole.iter().flatten().map(|s| bounds(s)) {
        (low, high) = (low.min(a), high.max(b));
    }
    low.y = low.y.min(0.0);
    let count = ((high - low) / Vec3::new(WIDE, HIGH, WIDE)).round().max(Vec3::splat(2.0));
    let cell = (high - low) / count;
    let cell_of = |p: Vec3| ((p - low) / cell).floor().clamp(Vec3::ZERO, count - 1.0).as_ivec3();

    let mut lots: BTreeMap<(usize, [i32; 3]), Soup> = BTreeMap::new();
    for (i, soup) in whole.iter().enumerate().flat_map(|(i, s)| s.iter().map(move |s| (i, s))) {
        let (a, b) = bounds(soup);
        if (b - a).cmple(cell * 0.9).all() {
            lots.entry((i, cell_of((a + b) * 0.5).to_array())).or_default().extend(soup);
            continue;
        }
        for t in soup.chunks_exact(3) {
            let (a, b) = bounds(t);
            let (a, b) = (cell_of(a + 1e-4), cell_of(b - 1e-4));
            for x in a.x..=b.x.max(a.x) {
                for y in a.y..=b.y.max(a.y) {
                    for z in a.z..=b.z.max(a.z) {
                        let c = IVec3::new(x, y, z);
                        let lot = lots.entry((i, c.to_array())).or_default();
                        if a == b {
                            lot.extend(t);
                            continue;
                        }
                        let (from, to) = (low + c.as_vec3() * cell, low + (c + 1).as_vec3() * cell);
                        let planes = [(Vec3::X, to.x), (Vec3::NEG_X, -from.x), (Vec3::Y, to.y), (Vec3::NEG_Y, -from.y), (Vec3::Z, to.z), (Vec3::NEG_Z, -from.z)];
                        lot.extend(clip(t, &planes));
                    }
                }
            }
        }
    }
    lots.retain(|_, s| !s.is_empty());

    let ground = |i: usize, soup: &Soup| {
        let (a, b) = bounds(soup);
        matches!(model.parts[i].surface.as_str(), "concrete" | "apron" | "cobble" | "rockface") && (a.y + b.y) * 0.5 < 0.3
    };
    // The cladding goes round and round, and up.
    let centre = (low + high) * 0.5;
    let mut cells: Vec<[i32; 3]> = lots.iter().filter(|((i, _), s)| !ground(*i, s)).map(|((_, c), _)| *c).collect();
    let round = |c: &[i32; 3]| {
        let p = low + (IVec3::from_array(*c).as_vec3() + 0.5) * cell - centre;
        (p.z.atan2(p.x) + TAU) % TAU
    };
    cells.sort_by(|a, b| a[1].cmp(&b[1]).then(round(a).total_cmp(&round(b))).then(a.cmp(b)));
    cells.dedup();
    let turns: HashMap<[i32; 3], f32> = cells.iter().enumerate().map(|(i, c)| (*c, i as f32 / (cells.len() - 1).max(1) as f32)).collect();

    // How high it is where, leaving out masts and the like: that is for the frame.
    let mut columns: BTreeMap<[i32; 2], (Vec3, f32, Vec<(f32, f32)>)> = BTreeMap::new();
    let mut kit = Kit { pieces: vec![] };
    for ((i, c), soup) in &lots {
        let base = ground(*i, soup);
        let (a, b) = bounds(soup);
        let middle = (a + b) * 0.5;
        if !base {
            let column = columns.entry([c[0], c[2]]).or_default();
            for t in soup.chunks_exact(3) {
                let area = (t[1].at - t[0].at).cross(t[2].at - t[0].at).length() * 0.5;
                column.0 += (t[0].at + t[1].at + t[2].at) / 3.0 * area;
                column.1 += area;
                column.2.push((t.iter().map(|v| v.at.y).fold(f32::MIN, f32::max), area));
            }
        }
        let (stage, turn) = if base { (Stage::Foundation, 0.0) } else { (Stage::Panel, turns[c]) };
        kit.pieces.push(Piece { stage, mesh: meshes.add(mesh_of(soup, middle)), of: Some(*i), middle, turn });
    }
    let posts: BTreeMap<[i32; 2], Vec3> = columns
        .into_iter()
        .filter_map(|(c, (sum, area, mut tops))| {
            tops.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut under = 0.0;
            let top = tops.iter().find(|(_, a)| {
                under += a;
                under >= area * 0.8
            })?.0;
            let at = (sum / area.max(1e-6) - centre) * 0.93 + centre;
            (top > 0.25).then_some((c, Vec3::new(at.x, top * 0.94, at.z)))
        })
        .collect();
    let floors = (high.y / FLOOR).ceil().max(1.0) as i32;
    for n in 0..floors {
        let (base, top) = (n as f32 * FLOOR, (n + 1) as f32 * FLOOR);
        let mut steel = vec![];
        for (c, p) in &posts {
            if p.y <= base + 0.05 {
                continue;
            }
            let up = p.y.min(top);
            girder(&mut steel, p.with_y(base), p.with_y(up), 0.055);
            for next in [[c[0] + 1, c[1]], [c[0], c[1] + 1]] {
                let Some(q) = posts.get(&next).filter(|q| q.y > base + 0.05) else { continue };
                let level = up.min(q.y);
                girder(&mut steel, p.with_y(level), q.with_y(level), 0.042);
                let (a, b) = if (n + c[0] + c[1]) % 2 == 0 { (p, q) } else { (q, p) };
                girder(&mut steel, a.with_y(base), b.with_y(level), 0.022);
            }
        }
        if !steel.is_empty() {
            let middle = Vec3::new(centre.x, base, centre.z);
            kit.pieces.push(Piece { stage: Stage::Frame, mesh: meshes.add(mesh_of(&steel, middle)), of: None, middle, turn: n as f32 / floors as f32 });
        }
    }
    kit
}

/// A side of an MCV that folds open: which one it is, its hinge, and its meshes.
struct Petal {
    /// What it turns about, and how far.
    hinge: Vec3,
    axis: Vec3,
    meshes: Vec<(usize, Handle<Mesh>)>,
}

/// An MCV, cut along its edges. The first of the petals is what stays where it is.
fn unfold(model: &Model, meshes: &mut Assets<Mesh>) -> Vec<Petal> {
    let whole: Vec<Vec<Soup>> = model.parts.iter().map(|p| meshes.get(&p.mesh).map_or(vec![], pieces)).collect();
    let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for (a, b) in whole.iter().flatten().map(|s| bounds(s)) {
        (low, high) = (low.min(a), high.max(b));
    }
    let sill = low.y + (high.y - low.y) * 0.34;
    let (mid, half) = ((low + high) * 0.5, (high - low) * 0.5);
    // Scaled so that it is as long as it is wide, each side is where its axis is the largest.
    let (x, z) = (Vec3::X / half.x, Vec3::Z / half.z);
    let up = (Vec3::NEG_Y, -sill);
    let plane = |n: Vec3| (n, n.dot(mid));
    let sides: [(Vec3, Vec3, Vec<(Vec3, f32)>); 5] = [
        (Vec3::ZERO, Vec3::ZERO, vec![(Vec3::Y, sill)]),
        (Vec3::new(high.x, sill, mid.z), Vec3::NEG_Z, vec![up, plane(z - x), plane(-z - x)]),
        (Vec3::new(low.x, sill, mid.z), Vec3::Z, vec![up, plane(z + x), plane(x - z)]),
        (Vec3::new(mid.x, sill, high.z), Vec3::X, vec![up, plane(x - z), plane(-x - z)]),
        (Vec3::new(mid.x, sill, low.z), Vec3::NEG_X, vec![up, plane(x + z), plane(z - x)]),
    ];
    let fits = |p: Vec3, planes: &[(Vec3, f32)]| planes.iter().all(|(n, far)| n.dot(p) <= *far + 1e-4);
    sides
        .iter()
        .map(|(hinge, axis, planes)| {
            let mut mine = vec![];
            for (i, soups) in whole.iter().enumerate() {
                let mut soup = vec![];
                for s in soups {
                    let (a, b) = bounds(s);
                    if (b - a).max_element() < 0.3 {
                        if sides.iter().position(|o| fits((a + b) * 0.5, &o.2)) == sides.iter().position(|o| std::ptr::eq(&o.2, planes)) {
                            soup.extend(s);
                        }
                    } else {
                        soup.extend(s.chunks_exact(3).flat_map(|t| clip(t, planes)));
                    }
                }
                if !soup.is_empty() {
                    mine.push((i, meshes.add(mesh_of(&soup, *hinge))));
                }
            }
            Petal { hinge: *hinge, axis: *axis, meshes: mine }
        })
        .collect()
}

/// What has been cut up so far, and materials that can be seen from inside too.
#[derive(Default)]
pub struct Workshop {
    kits: HashMap<(Faction, String), Arc<Kit>>,
    petals: HashMap<(Faction, String), Arc<Vec<Petal>>>,
    both: HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>,
}

impl Workshop {
    fn both_sides(&mut self, of: &Handle<StandardMaterial>, materials: &mut Assets<StandardMaterial>) -> Handle<StandardMaterial> {
        self.both
            .entry(of.id())
            .or_insert_with(|| {
                let mut m = materials.get(of).cloned().unwrap_or_default();
                (m.double_sided, m.cull_mode) = (true, None);
                materials.add(m)
            })
            .clone()
    }
}

/// An MCV that became a hub: which one, and which way it looked.
#[derive(Clone)]
pub struct Opened {
    pub model: String,
    pub heading: f32,
    pub scale: f32,
}

/// On a building that is going up.
#[derive(Component)]
pub struct Site {
    faction: Faction,
    model: String,
    from: Option<Opened>,
    /// It unfolds by itself, rather than being put together by a drone.
    folds: bool,
    /// The parts of the finished building, out of sight until then, and those that
    /// are put on top last, with where they belong.
    whole: Vec<Entity>,
    tops: Vec<Entity>,
    kit: Option<Arc<Kit>>,
    pieces: Vec<Entity>,
    /// What is left of the MCV, and the sides that fold open.
    mcv: Option<(Entity, f32)>,
    petals: Vec<(Entity, Vec3, Vec3)>,
    /// How much of it can be seen, 0..1. It follows what the server says smoothly.
    pub shown: f32,
    drawn: f32,
    /// Where the work is being done right now, seen from the building, and how wide.
    pub work: Vec3,
    pub reach: f32,
}

impl Site {
    pub fn new(faction: Faction, model: &str, k: f32, folds: bool, from: Option<Opened>, whole: Vec<Entity>, tops: Vec<Entity>) -> Site {
        Site { faction, model: model.into(), from, folds, whole, tops, kit: None, pieces: vec![], mcv: None, petals: vec![], shown: k, drawn: -1.0, work: Vec3::ZERO, reach: 0.5 }
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// When a piece begins to move, and when it is in place.
fn when(p: &Piece, folds: bool, flight: f32) -> (f32, f32) {
    match (p.stage, folds) {
        (Stage::Foundation, false) => (0.0, 0.16),
        (Stage::Foundation, true) => (0.16, 0.36),
        (Stage::Frame, false) => (0.13 + 0.2 * p.turn, 0.23 + 0.2 * p.turn),
        (Stage::Frame, true) => (0.28 + 0.2 * p.turn, 0.38 + 0.2 * p.turn),
        (Stage::Panel, false) => (0.4 + (0.52 - flight) * p.turn, 0.4 + (0.52 - flight) * p.turn + flight),
        (Stage::Panel, true) => (0.42 + 0.36 * p.turn, 0.58 + 0.36 * p.turn),
    }
}

/// From then on, turrets, sails and the like are put on.
const TOPS: f32 = 0.9;

/// And the frame comes down.
const DOWN: f32 = 0.86;

fn pose(p: &Piece, k: f32, folds: bool, flight: f32) -> Option<Transform> {
    let (start, end) = when(p, folds, flight);
    if k <= start {
        return None;
    }
    let e = smooth((k - start) / (end - start));
    let at = p.middle;
    Some(match (p.stage, folds) {
        (Stage::Foundation, false) => Transform::from_translation(at - Vec3::Y * 0.45 * (1.0 - e)),
        (Stage::Foundation, true) => Transform::from_translation(at * Vec3::new(e, 1.0, e)).with_scale(Vec3::new(e.max(0.02), 1.0, e.max(0.02))),
        // Whatever of it still stands outside is taken down in the end, from the top.
        (Stage::Frame, _) => {
            let left = e * (1.0 - smooth((k - DOWN - 0.07 * (1.0 - p.turn)) / 0.05));
            if left <= 0.0 {
                return None;
            }
            Transform::from_translation(at).with_scale(Vec3::new(1.0, left.max(0.01), 1.0))
        }
        (Stage::Panel, false) => {
            let out = at.with_y(0.0).normalize_or(Vec3::Z);
            let far = 1.0 - e;
            Transform::from_translation(at + (out * 0.8 + Vec3::Y * 0.35) * far)
                .with_rotation(Quat::from_axis_angle(Vec3::Y.cross(out), 0.9 * far))
                .with_scale(Vec3::splat((((k - start) / (end - start)) * 3.0).clamp(0.05, 1.0)))
        }
        // Out of the MCV, opening as it goes.
        (Stage::Panel, true) => {
            let out = at.with_y(0.0).normalize_or(Vec3::Z);
            let far = 1.0 - e;
            Transform::from_translation(Vec3::new(0.0, 0.45, 0.0).lerp(at, e) + Vec3::Y * 0.5 * (e * far * 4.0))
                .with_rotation(Quat::from_axis_angle(Vec3::Y.cross(out), 1.9 * far))
                .with_scale(Vec3::splat(0.12 + 0.88 * e))
        }
    })
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn raise(
    mut commands: Commands,
    time: Res<Time>,
    game: Res<Game>,
    (models, surfaces): (Res<Models>, Res<Surfaces>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shop: Local<Workshop>,
    mut fx: ResMut<Fx>,
    mut sites: Query<(Entity, &Building, &Transform, &mut Site)>,
    parts: Query<&Part>,
    mut moved: Query<(&mut Transform, &mut Visibility), Without<Site>>,
    holograms: Query<(Entity, &Hologram)>,
) {
    let dt = time.delta_secs();
    for (e, b, place, mut site) in &mut sites {
        let folds = site.folds;
        if site.kit.is_none() {
            assemble(&mut commands, &game, &models, &surfaces, &mut meshes, &mut materials, &mut shop, e, b, place, &mut site, &parts);
            // They are there from the next frame on.
            continue;
        }
        let Some(kit) = site.kit.clone() else { continue };
        let done = b.v.site.is_none();
        let want = built(&b.v);
        let step = (want - site.shown) * (1.0 - (-dt * 8.0).exp());
        site.shown = (site.shown + if done { step.max(dt * 1.5) } else { step }).min(want.max(site.shown));
        let k = site.shown;
        if done && k >= 0.999 {
            for e in site.pieces.iter().copied().chain(site.mcv.map(|m| m.0)) {
                commands.entity(e).despawn();
            }
            for e in site.whole.iter().chain(&site.tops) {
                if let Ok((mut tf, mut seen)) = moved.get_mut(*e) {
                    tf.translation.y = 0.0;
                    *seen = Visibility::Inherited;
                }
            }
            for (h, _) in holograms.iter().filter(|h| h.1.0 == e) {
                commands.entity(h).despawn();
            }
            commands.entity(e).remove::<Site>();
            continue;
        }
        if k == site.drawn {
            continue;
        }
        let flight = b.v.site.map_or(0.06, |s| (1.1 / s.total).clamp(0.035, 0.14));
        let (mut work, mut first) = (None, 2.0);
        for (p, e) in kit.pieces.iter().zip(&site.pieces) {
            let (start, end) = when(p, folds, flight);
            if k > start && k < end && end < first {
                let up = if p.stage == Stage::Frame { FLOOR * smooth((k - start) / (end - start)) } else { 0.0 };
                (work, first) = (Some((p.middle + Vec3::Y * up, p.stage)), end);
            }
            // Those that lie still have been put where they belong.
            if (site.drawn >= end && (p.stage != Stage::Frame || k < DOWN)) || (site.drawn >= 0.0 && k <= start) {
                continue;
            }
            let Ok((mut tf, mut seen)) = moved.get_mut(*e) else { continue };
            match pose(p, k, folds, flight) {
                Some(at) => {
                    *tf = at;
                    seen.set_if_neq(Visibility::Inherited);
                }
                None => {
                    seen.set_if_neq(Visibility::Hidden);
                }
            }
            if b.v.seen && p.stage == Stage::Panel && site.drawn >= 0.0 && k >= end && p.turn > 0.0 && rand::random::<f32>() < 0.3 {
                let at = place.transform_point(p.middle);
                fx.noise_like("hit_metal", at, 0.0, 0.4, 0.75);
                for _ in 0..4 {
                    fx.add(Bit::new(Pic::Streak, Look::Hot, at + any(0.2)).going(any(1.0) + Vec3::Y * 0.7).weight(0.9).bounces().size(0.008, 0.003).life(0.45));
                }
            }
        }
        if let Some((at, stage)) = work {
            (site.work, site.reach) = (at, if stage == Stage::Panel { 0.5 } else { 1.0 });
        }
        for e in &site.tops {
            let Ok((mut tf, mut seen)) = moved.get_mut(*e) else { continue };
            tf.translation.y = 0.9 * (1.0 - smooth((k - TOPS) / (1.0 - TOPS)));
            seen.set_if_neq(if k > TOPS { Visibility::Inherited } else { Visibility::Hidden });
        }
        // One side after the other, each falling a little faster at the end.
        for (i, (e, hinge, axis)) in site.petals.iter().enumerate() {
            let Ok((mut tf, _)) = moved.get_mut(*e) else { continue };
            let t = ((k - 0.03 - 0.035 * i as f32) / 0.16).clamp(0.0, 1.0);
            let open = if t < 1.0 { t * t * (1.6 - 0.6 * t) } else { 1.0 };
            *tf = Transform::from_translation(*hinge).with_rotation(Quat::from_axis_angle(*axis, 1.75 * open));
            if b.v.seen && site.drawn >= 0.0 && t > 0.95 && t < 1.0 {
                let at = place.transform_point(Vec3::ZERO) + any(1.0).with_y(0.1);
                fx.add(Bit::new(Pic::Smoke, Look::Dust, at).going(any(0.6).with_y(0.2)).drag(2.0).size(0.1, 0.5).life(1.2).strength(0.5));
            }
        }
        // Empty, it goes down through the floor.
        if let Some((e, ground)) = site.mcv
            && let Ok((mut tf, mut seen)) = moved.get_mut(e)
        {
            let down = smooth((k - 0.52) / 0.36);
            tf.translation.y = ground - 1.9 * down;
            seen.set_if_neq(if down < 1.0 { Visibility::Inherited } else { Visibility::Hidden });
        }
        site.drawn = k;
    }
}

/// Lay out everything that the building will be made of.
#[allow(clippy::too_many_arguments)]
fn assemble(
    commands: &mut Commands,
    game: &Game,
    models: &Models,
    surfaces: &Surfaces,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    shop: &mut Workshop,
    e: Entity,
    b: &Building,
    place: &Transform,
    site: &mut Site,
    parts: &Query<&Part>,
) {
    let model = models.of(site.faction, &site.model);
    let kit = shop.kits.entry((site.faction, site.model.clone())).or_insert_with(|| {
        let began = std::time::Instant::now();
        let kit = cut(model, meshes);
        debug!("{} cut into {} pieces in {:?}", site.model, kit.pieces.len(), began.elapsed());
        Arc::new(kit)
    }).clone();
    let steel = surfaces.get(if site.faction == Faction::NeoAlliance { "metal" } else { "iron" });
    for p in &kit.pieces {
        let mut piece = commands.spawn((Mesh3d(p.mesh.clone()), Transform::from_translation(p.middle), Visibility::Hidden, ChildOf(e)));
        match p.of.and_then(|i| parts.get(*site.whole.get(i)?).ok()) {
            Some(of) => {
                let material = shop.both_sides(&of.material, materials);
                piece.insert((MeshMaterial3d(material.clone()), Part { material, lamp: of.lamp, dark: true, dim: !b.v.seen }));
            }
            None => {
                piece.insert((MeshMaterial3d(steel.clone()), Part { material: steel.clone(), lamp: false, dark: true, dim: !b.v.seen }));
            }
        }
        site.pieces.push(piece.id());
    }
    site.kit = Some(kit);
    let Some(from) = site.from.clone().filter(|_| b.v.site.is_some()) else { return };
    let model = models.of(site.faction, &from.model);
    let petals = shop.petals.entry((site.faction, from.model.clone())).or_insert_with(|| Arc::new(unfold(model, meshes))).clone();
    let ground = place.translation.with_y(game.map.height_at(place.translation.xz())).y - place.translation.y;
    let at = Transform::from_xyz(0.0, ground, 0.0).with_rotation(place.rotation.inverse() * Quat::from_rotation_y(from.heading)).with_scale(Vec3::splat(from.scale));
    let mcv = commands.spawn((at, Visibility::default(), ChildOf(e))).id();
    for petal in petals.iter() {
        let side = commands.spawn((Transform::from_translation(petal.hinge), Visibility::default(), ChildOf(mcv))).id();
        for (i, mesh) in &petal.meshes {
            let material = shop.both_sides(&model.parts[*i].material, materials);
            commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material), Transform::default(), ChildOf(side)));
        }
        if petal.axis != Vec3::ZERO {
            site.petals.push((side, petal.hinge, petal.axis));
        }
    }
    // Its wheels.
    for (part, tf) in with_attachments(models, site.faction, &from.model).into_iter().skip(model.parts.len()) {
        commands.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), tf, ChildOf(mcv)));
    }
    // And what was packed inside.
    let mut packed = vec![];
    for i in 0..5 {
        let z = -0.56 + 0.28 * i as f32;
        girder(&mut packed, Vec3::new(0.0, 0.3, z), Vec3::new(0.0, 0.74 - 0.05 * (i % 2) as f32, z), 0.25);
        for x in [-0.2, 0.2] {
            girder(&mut packed, Vec3::new(x, 0.3, z), Vec3::new(x, 0.62 + 0.06 * (i % 3) as f32, z), 0.14);
        }
    }
    commands.spawn((Mesh3d(meshes.add(mesh_of(&packed, Vec3::ZERO))), MeshMaterial3d(steel), Transform::default(), ChildOf(mcv)));
    site.mcv = Some((mcv, ground));
}
