//! Energy relays: every building has a post, posts link by laser to a nearby
//! post, and every chain of links has to lead back to a Command Hub. Without
//! that a building is offline: it makes, uses, stores and unlocks nothing.

use crate::MapEntity;
use crate::assets::{Models, Surfaces};
use crate::camera::MainCamera;
use crate::game::{Building, Construction, Lamp, Toast};
use crate::hex::Hex;
use crate::map::{GameMap, WATER_Y};
use crate::tech::{BuildingDef, Footprint, Site, TechTree};
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::HashSet;

/// Height of the lens on top of a post (see `relay_post` in make_models.py).
const LENS: f32 = 1.2;

/// A post, as the network sees it.
#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub at: Hex,
    pub footprint: Footprint,
    pub lens: Vec3,
    pub hub: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link {
    Offline,
    /// The end of every chain.
    Hub,
    /// Connected through the node with this index.
    To(usize),
}

/// Can two posts see each other? Range counts hexes between the buildings'
/// edges, so large buildings are not at a disadvantage.
fn in_range(a: &Node, b: &Node, range: i32) -> bool {
    a.at.distance(b.at) - a.footprint.radius() - b.footprint.radius() <= range
}

/// Connect everything that can be reached from a hub, each over the shortest
/// beam available (a minimum spanning tree grown from the hubs).
pub fn network(nodes: &[Node], range: i32) -> Vec<Link> {
    let mut links: Vec<Link> = nodes.iter().map(|n| if n.hub { Link::Hub } else { Link::Offline }).collect();
    // Best known way in for each node: (beam length, through whom).
    let mut best: Vec<Option<(f32, usize)>> = vec![None; nodes.len()];
    let mut fresh: Vec<usize> = (0..nodes.len()).filter(|i| nodes[*i].hub).collect();
    loop {
        for from in fresh.drain(..) {
            for (i, n) in nodes.iter().enumerate() {
                let length = n.lens.distance(nodes[from].lens);
                if links[i] == Link::Offline && in_range(n, &nodes[from], range) && best[i].is_none_or(|b| length < b.0) {
                    best[i] = Some((length, from));
                }
            }
        }
        let next = (0..nodes.len())
            .filter(|i| links[*i] == Link::Offline)
            .filter_map(|i| best[i].map(|b| (i, b)))
            .min_by(|a, b| a.1.0.total_cmp(&b.1.0));
        let Some((i, (_, through))) = next else { return links };
        links[i] = Link::To(through);
        fresh.push(i);
    }
}

/// The connected post a new building here would link to.
pub fn link_for<'a>(new: &Node, online: impl Iterator<Item = &'a Node>, range: i32) -> Option<Vec3> {
    online
        .filter(|n| in_range(new, n, range))
        .map(|n| n.lens)
        .min_by(|a, b| a.distance(new.lens).total_cmp(&b.distance(new.lens)))
}

/// Where a building's post stands: on a corner of its footprint, clear of the
/// building itself. Pumps keep it on the landward side.
pub fn post_position(map: &GameMap, def: &BuildingDef, centre: Hex, facing: Quat) -> Vec3 {
    let offset = match def.footprint {
        // Clear of the slipway.
        Footprint::Large if def.site == Site::Shore => (facing * Vec3::new(2.42, 0.0, 0.35)).xz(),
        Footprint::Large => Vec2::new(2.42, -0.46),
        Footprint::Small if def.site == Site::Shore => {
            let front = facing * Vec3::NEG_Z;
            (0..6)
                .map(|i| Vec2::from_angle((30.0 + 60.0 * i as f32).to_radians()) * 0.9)
                .min_by(|a, b| a.dot(front.xz()).total_cmp(&b.dot(front.xz())))
                .unwrap()
        }
        Footprint::Small => Vec2::new(0.78, -0.45),
    };
    let p = centre.to_plane() + offset;
    Vec3::new(p.x, map.height_at(p).max(WATER_Y), p.y)
}

pub fn node(map: &GameMap, def: &BuildingDef, centre: Hex, facing: Quat) -> Node {
    let lens = match def.own_post {
        Some(height) => map.on_ground(centre) + Vec3::Y * height,
        None => post_position(map, def, centre, facing) + Vec3::Y * LENS,
    };
    Node { at: centre, footprint: def.footprint, lens, hub: def.hub }
}

#[derive(Component)]
pub struct Beam;

/// A spot of light running along a beam towards the hub.
#[derive(Component)]
pub struct Pulse {
    from: Vec3,
    to: Vec3,
    phase: f32,
}

/// Work out the network again whenever a building is finished or destroyed.
#[allow(clippy::too_many_arguments)]
pub fn update_network(
    mut commands: Commands,
    tech: Res<TechTree>,
    models: Res<Models>,
    surfaces: Res<Surfaces>,
    (mut finished, mut lost): (RemovedComponents<Construction>, RemovedComponents<Building>),
    mut buildings: Query<(Entity, &mut Building, &Children), Without<Construction>>,
    mut lamps: Query<(&Lamp, &mut MeshMaterial3d<StandardMaterial>)>,
    beams: Query<Entity, Or<(With<Beam>, With<Pulse>)>>,
    mut toast: ResMut<Toast>,
) {
    let finished: HashSet<Entity> = finished.read().collect();
    let lost = lost.read().count() > 0;
    if finished.is_empty() && !lost && !buildings.iter_mut().any(|(_, b, _)| b.is_added()) {
        return;
    }
    let nodes: Vec<Node> = buildings.iter().map(|(_, b, _)| b.node).collect();
    let links = network(&nodes, tech.relay_range);

    for e in &beams {
        commands.entity(e).despawn();
    }
    for ((e, mut b, children), link) in buildings.iter_mut().zip(&links) {
        b.online = *link != Link::Offline;
        for c in children.iter() {
            if let Ok((lamp, mut m)) = lamps.get_mut(c) {
                m.0 = if b.online { lamp.0.clone() } else { surfaces.get("unlit") };
            }
        }
        if !b.online && finished.contains(&e) {
            let name = tech.building(&b.def).map_or("Building", |d| &d.name);
            toast.show(format!("{name} is out of relay range and offline. Bridge the gap with a Relay Post."));
        }
        if let Link::To(i) = link {
            spawn_beam(&mut commands, &models, b.node.lens, nodes[*i].lens);
        }
    }
}

fn spawn_beam(commands: &mut Commands, models: &Models, from: Vec3, to: Vec3) {
    let length = from.distance(to);
    let along = Transform::from_translation((from + to) / 2.0)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, (to - from).normalize_or(Vec3::Y)));
    for (radius, material) in [(0.016, &models.beam_core), (0.055, &models.beam_glow)] {
        commands.spawn((
            Beam,
            Mesh3d(models.beam.clone()),
            MeshMaterial3d(material.clone()),
            along.with_scale(Vec3::new(radius, length, radius)),
            NotShadowCaster,
            MapEntity,
        ));
    }
    let pulses = (length / 3.0).ceil() as u32;
    for i in 0..pulses {
        commands.spawn((
            Pulse { from, to, phase: i as f32 / pulses as f32 },
            Mesh3d(models.pulse.clone()),
            MeshMaterial3d(models.beam_core.clone()),
            along.with_scale(Vec3::new(0.034, 0.11, 0.034)),
            NotShadowCaster,
            MapEntity,
        ));
    }
}

pub fn animate_beams(time: Res<Time>, mut pulses: Query<(&Pulse, &mut Transform)>) {
    for (p, mut tf) in &mut pulses {
        let speed = 1.6 / p.from.distance(p.to).max(0.1);
        tf.translation = p.from.lerp(p.to, (time.elapsed_secs_wrapped() * speed + p.phase).fract());
    }
}

/// Floating note over a building that is cut off.
#[derive(Component)]
pub struct OfflineLabel(Entity);

pub fn label_offline(
    mut commands: Commands,
    buildings: Query<(Entity, &Building), Without<Construction>>,
    mut labels: Query<(Entity, &OfflineLabel, &mut Node2)>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    let Ok((cam, cam_tf)) = camera.single() else { return };
    let mut labelled = HashSet::new();
    for (e, label, mut node) in &mut labels {
        let Some((_, b)) = buildings.get(label.0).ok().filter(|(_, b)| !b.online) else {
            commands.entity(e).despawn();
            continue;
        };
        labelled.insert(label.0);
        let at = cam.world_to_viewport(cam_tf, b.node.lens + Vec3::Y * 0.35).ok();
        match at.filter(|p| p.x < 1e4 && p.y > 40.0) {
            Some(p) => {
                node.display = Display::Flex;
                node.left = Val::Px(p.x - 52.0);
                node.top = Val::Px(p.y - 24.0);
            }
            None => node.display = Display::None,
        }
    }
    for (e, _) in buildings.iter().filter(|(e, b)| !b.online && !labelled.contains(e)) {
        commands
            .spawn((
                OfflineLabel(e),
                Node2 {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    padding: UiRect::axes(Val::Px(7.0), Val::Px(3.0)),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.35, 0.03, 0.02, 0.85)),
                GlobalZIndex(-1),
                Pickable::IGNORE,
            ))
            .with_children(|c| {
                c.spawn((
                    Text::new("NO RELAY LINK"),
                    TextFont { font_size: FontSize::Px(12.0), ..default() },
                    TextColor(Color::srgb(1.0, 0.82, 0.76)),
                    Pickable::IGNORE,
                ));
            });
    }
}

type Node2 = bevy::ui::Node;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{check_site, facing};
    use crate::map::MapSettings;
    use std::collections::HashMap;

    fn at(q: i32, hub: bool) -> Node {
        let at = Hex::new(q, 0);
        let p = at.to_plane();
        Node { at, footprint: Footprint::Small, lens: Vec3::new(p.x, LENS, p.y), hub }
    }

    #[test]
    fn chains_lead_back_to_the_hub() {
        let links = network(&[at(0, true), at(8, false), at(4, false), at(12, false)], 4);
        assert_eq!(links, [Link::Hub, Link::To(2), Link::To(0), Link::To(1)]);
    }

    #[test]
    fn a_gap_cuts_off_everything_beyond_it() {
        // 9 is one hex too far from 4; 9 and 12 see each other but no hub.
        let links = network(&[at(0, true), at(4, false), at(9, false), at(12, false)], 4);
        assert_eq!(links, [Link::Hub, Link::To(0), Link::Offline, Link::Offline]);
        assert!(network(&[at(1, false), at(2, false)], 4).iter().all(|l| *l == Link::Offline));
    }

    #[test]
    fn each_post_takes_the_nearest_connected_one() {
        let links = network(&[at(0, true), at(3, false), at(4, false)], 4);
        assert_eq!(links[2], Link::To(1));
        let hub = [at(0, true)];
        assert_eq!(link_for(&at(4, false), hub.iter(), 4), Some(hub[0].lens));
        assert_eq!(link_for(&at(5, false), hub.iter(), 4), None);
    }

    #[test]
    fn large_buildings_measure_from_their_edge() {
        let hub = Node { footprint: Footprint::Large, ..at(0, true) };
        assert_eq!(network(&[hub, at(5, false)], 4)[1], Link::To(0));
        assert_eq!(network(&[hub, at(6, false)], 4)[1], Link::Offline);
    }

    /// From the first hub a pump and a mine always work without extra posts.
    #[test]
    fn start_can_link_a_pump_and_a_mine() {
        let tech = TechTree::embedded();
        for seed in 0..24 {
            let map = GameMap::generate(MapSettings::new(seed));
            let node_of = |id: &str, h: Hex| {
                let def = tech.building(id).unwrap();
                node(&map, def, h, facing(&map, def, h))
            };
            let hub = node_of("hq", map.start);
            for id in ["pump", "mine"] {
                let ok = (2..=tech.build_radius).flat_map(|r| map.start.ring(r)).any(|h| {
                    check_site(&map, &HashMap::new(), tech.building(id).unwrap(), h).is_ok()
                        && link_for(&node_of(id, h), [&hub].into_iter(), tech.relay_range).is_some()
                });
                assert!(ok, "seed {seed}: no linkable {id} site");
            }
        }
    }

    #[test]
    fn relay_posts_reach_eight_hexes() {
        let tech = TechTree::embedded();
        assert_eq!(tech.relay_range, 8);
        assert!(tech.build_radius > tech.relay_range, "outposts can be built before they are linked");
        assert_eq!(network(&[at(0, true), at(8, false), at(17, false)], 8), [Link::Hub, Link::To(0), Link::Offline]);
    }
}
