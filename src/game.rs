//! Units, buildings, the economy, deploying and construction.

use crate::GameMapRes;
use crate::MapEntity;
use crate::assets::{Models, Surfaces};
use crate::camera::CameraRig;
use crate::combat::Weapon;
use crate::drone::{Drone, Flyer, WorkBeam};
use crate::economy::{Economy, Plant, Stock};
use crate::hex::{HEX_WIDTH, Hex};
use crate::lighting::{Clock, current_sunlight};
use crate::map::{GameMap, WATER_Y};
use crate::pathfind::find_path;
use crate::relay::{self, Node as RelayNode};
use crate::tech::{BuildingDef, Footprint, Site, TechTree};
use crate::terrain::{Levelled, Props, clear_props};
use crate::faction::{Faction, Player};
use crate::units::{Kind, Leg, Motion, Rotor, Turret, Vitals, attachments, reach};
use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use std::collections::{HashMap, HashSet, VecDeque};

// --- components ---------------------------------------------------------------

#[derive(Component)]
pub struct Unit {
    pub def: String,
    pub kind: Kind,
    pub speed: f32,
}

/// The hex a unit counts as standing on.
#[derive(Component)]
pub struct GridPos(pub Hex);

/// Which way a unit points on flat ground; slopes tilt it on top of this.
#[derive(Component)]
pub struct Heading(pub Quat);

#[derive(Component, Default)]
pub struct Path {
    pub steps: VecDeque<Hex>,
    pub goal: Option<Hex>,
}

#[derive(Component)]
pub struct Selected;

#[derive(Component)]
pub struct SelectionRing;

#[derive(Component)]
pub struct Building {
    pub def: String,
    pub origin: Hex,
    pub tiles: Vec<Hex>,
    /// Ore tiles under or next to the building (for extractors).
    pub ore_tiles: u32,
    /// Ground height, and how tall it stands above that.
    pub ground: f32,
    pub height: f32,
    pub node: RelayNode,
    /// Finished and linked to a hub; see relay.rs.
    pub online: bool,
}

/// What a building can still take.
#[derive(Component)]
pub struct Hull {
    pub health: f32,
    pub max: f32,
}

/// A site starts out with this much of its health and gains the rest as it goes up.
const FRAME: f32 = 0.1;

/// A part that glows, with its lit material, so it can go dark when offline.
#[derive(Component)]
pub struct Lamp(pub Handle<StandardMaterial>);

const LAMPS: [&str; 10] = ["glass", "glass_na", "glass_sf", "glow_blue", "glow_amber", "light", "beacon", "beacon_ok", "furnace", "relay"];

/// Present while a building is going up.
#[derive(Component)]
pub struct Construction {
    pub progress: f32,
    pub total: f32,
    /// When it was placed; drones take the oldest site first.
    pub placed: f32,
    /// Needs no drone (a deploying MCV).
    pub unaided: bool,
    /// Drones at work on it right now.
    pub builders: u32,
}

/// A part of a building going up: it rises out of the ground during its own
/// stretch of the construction, from `start` to `end` of it.
#[derive(Component)]
pub struct Rise {
    start: f32,
    end: f32,
    height: f32,
    /// Where it belongs in the end.
    y: f32,
}

/// Foundations first, then the frame, the cladding and the fittings.
fn build_stage(surface: &str) -> (f32, f32) {
    match surface {
        "concrete" | "cobble" => (0.0, 0.32),
        "white" | "panel" | "brick" | "graphite" | "iron" | "patina" => (0.05, 0.6),
        "metal" | "dark" | "rust" | "rubber" | "bark" | "timber" => (0.2, 0.7),
        "silver" | "copper" | "azure" | "orange" | "hull" | "camo" | "navy" | "paint" | "solar" | "hazard" | "hazard_red" | "marking" => (0.45, 0.85),
        _ => (0.75, 1.0),
    }
}

/// See-through preview of the finished building, until it is finished.
#[derive(Component)]
pub struct Hologram(pub Entity);

#[derive(Component, Default)]
pub struct Production {
    pub queue: VecDeque<String>,
    pub progress: f32,
}

/// Placement preview of the building with this id.
#[derive(Component)]
pub struct Ghost(pub String);

/// The relay post of a placement preview.
#[derive(Component)]
pub struct GhostPost;

/// A caution about the site under the cursor.
#[derive(Resource, Default)]
pub struct PlacementHint(pub &'static str);

// --- resources ----------------------------------------------------------------

/// Which building covers each tile.
#[derive(Resource, Default)]
pub struct Occupancy(pub HashMap<Hex, Entity>);

#[derive(Resource, Default, Clone, PartialEq)]
pub enum Mode {
    #[default]
    Normal,
    Placing(String),
}

#[derive(Resource, Default)]
pub struct Toast {
    pub text: String,
    pub timer: f32,
}

impl Toast {
    pub fn show(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.timer = 4.0;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    Build(String),
    Produce(String),
    Research(String),
    Deploy,
    /// Start over as this side.
    Join(Faction),
    FocusHome,
    CancelProduction,
}

#[derive(Resource, Default)]
pub struct UiActions(pub Vec<UiAction>);

// --- site checks (pure, testable) ------------------------------------------------

/// Tiles this building would cover at `centre`, or why it can't stand there.
pub fn check_site(
    map: &GameMap,
    occupied: &HashMap<Hex, Entity>,
    def: &BuildingDef,
    centre: Hex,
) -> Result<Vec<Hex>, String> {
    let mut tiles = centre.spiral(def.footprint.radius());
    let Some(level) = map.get(centre).map(|t| t.level) else {
        return Err("Outside the map".into());
    };
    let yard = def.site == Site::Shore && def.footprint == Footprint::Large;
    for h in &tiles {
        let Some(t) = map.get(*h) else {
            return Err("Too close to the map edge".into());
        };
        if occupied.contains_key(h) {
            return Err("Blocked by a building".into());
        }
        if !t.terrain.buildable() {
            return Err(format!("Can't build on {}", t.terrain.name().to_lowercase()));
        }
        // Digging out a slipway evens out a step in the ground as well.
        let uneven = if yard { 1 } else { 0 };
        if (t.level as i32 - level as i32).abs() > uneven {
            return Err("Ground isn't flat".into());
        }
    }
    match def.site {
        Site::Ore if !map.is_ore_site(centre) => Err("Must stand on an iron ore deposit".into()),
        Site::Shore if yard => {
            if map.on_ground(centre).y > WATER_Y + 0.75 {
                return Err("Too high above the water".into());
            }
            // The slipway takes up a tile of water as well.
            let slip = map.slipway(centre).filter(|h| !occupied.contains_key(h));
            tiles.push(slip.ok_or("Must stand beside open water")?);
            Ok(tiles)
        }
        Site::Shore if !map.is_shore(centre) => Err("Must stand next to water".into()),
        _ => Ok(tiles),
    }
}

/// Which way a building turns: those on the shore face the water, the rest face south.
pub fn facing(map: &GameMap, def: &BuildingDef, centre: Hex) -> Quat {
    let mut to = Vec2::Y;
    if def.site == Site::Shore && def.footprint == Footprint::Large {
        if let Some(h) = map.slipway(centre) {
            to = h.to_plane() - centre.to_plane();
        }
    } else if def.site == Site::Shore {
        let wet = |h: &Hex| map.get(*h).is_some_and(|t| t.terrain.is_water());
        let depth = |h: &Hex| map.height_at(h.to_plane());
        if let Some(h) = centre.neighbors().filter(wet).min_by(|a, b| depth(a).total_cmp(&depth(b))) {
            to = h.to_plane() - centre.to_plane();
        }
    }
    Quat::from_rotation_y((-to.x).atan2(-to.y))
}

/// The relay post, relative to its building.
fn post_transform(map: &GameMap, def: &BuildingDef, centre: Hex) -> Transform {
    let turn = facing(map, def, centre);
    let offset = relay::post_position(map, def, centre, turn) - map.on_ground(centre);
    Transform::from_translation(turn.inverse() * offset)
}

pub fn ore_near(map: &GameMap, centre: Hex) -> u32 {
    centre.spiral(1).iter().filter(|h| map.get(**h).is_some_and(|t| t.ore)).count() as u32
}

// --- world access shared by input, UI actions and the playtest ------------------------

#[derive(SystemParam)]
pub struct WorldCtx<'w, 's> {
    pub map: ResMut<'w, GameMapRes>,
    pub levelled: ResMut<'w, Levelled>,
    pub occupancy: ResMut<'w, Occupancy>,
    pub tech: Res<'w, TechTree>,
    pub economy: ResMut<'w, Economy>,
    pub player: Res<'w, Player>,
    pub models: Res<'w, Models>,
    pub surfaces: Res<'w, Surfaces>,
    pub props: ResMut<'w, Props>,
    pub toast: ResMut<'w, Toast>,
    pub time: Res<'w, Time>,
    pub units: Query<'w, 's, (Entity, &'static GridPos, &'static mut Path, Option<&'static mut Drone>, &'static Unit)>,
    pub buildings: Query<'w, 's, (&'static Building, Has<Construction>)>,
}

impl WorldCtx<'_, '_> {
    pub fn blocked(&self) -> HashSet<Hex> {
        self.occupancy.0.keys().copied().collect()
    }

    /// Whether `def` may go at `centre`: unlocked, affordable, valid ground,
    /// in range of the base and clear of units.
    pub fn placement(&self, def: &BuildingDef, centre: Hex, ignore_unit: Option<Entity>) -> Result<Vec<Hex>, String> {
        let tiles = check_site(&self.map.0, &self.occupancy.0, def, centre)?;
        if self.units.iter().any(|(e, pos, _, _, unit)| unit.kind != Kind::Flying && Some(e) != ignore_unit && tiles.contains(&pos.0)) {
            return Err("Units in the way".into());
        }
        Ok(tiles)
    }

    pub fn in_build_range(&self, centre: Hex) -> bool {
        let r = self.tech.build_radius;
        self.buildings
            .iter()
            .any(|(b, _)| b.online && b.origin.distance(centre) <= r + i32::from(b.tiles.len() > 1))
    }

    /// The relay post a building here would connect to, if one is in range.
    pub fn link_at(&self, def: &BuildingDef, centre: Hex) -> Option<Vec3> {
        let map = &self.map.0;
        let new = relay::node(map, def, centre, facing(map, def, centre));
        relay::link_for(&new, self.buildings.iter().filter(|(b, _)| b.online).map(|(b, _)| &b.node), self.tech.relay_range)
    }

    pub fn can_start(&self, def: &BuildingDef) -> Result<(), String> {
        let missing = self.tech.missing(def, &self.economy.owned);
        if !missing.is_empty() {
            return Err(format!("Requires {}", missing.join(", ")));
        }
        if !self.units.iter().any(|u| u.3.is_some()) {
            return Err("Needs a Builder Drone. Select the Command Hub to build one".into());
        }
        self.can_afford(def.cost)
    }

    pub fn can_afford(&self, cost: Stock) -> Result<(), String> {
        if !self.economy.stock.covers(cost) {
            return Err(format!("Need {} more", self.economy.stock.shortfall(cost).describe()));
        }
        Ok(())
    }

    /// Full check for placing from the build menu.
    pub fn placement_from_menu(&self, id: &str, centre: Hex) -> Result<Vec<Hex>, String> {
        let def = self.tech.building(id).ok_or("Unknown building")?;
        self.can_start(def)?;
        let tiles = self.placement(def, centre, None)?;
        if !self.in_build_range(centre) {
            return Err("Too far from your base".into());
        }
        Ok(tiles)
    }

    pub fn try_place(&mut self, commands: &mut Commands, id: &str, centre: Hex) -> Option<Entity> {
        match self.placement_from_menu(id, centre) {
            Ok(tiles) => {
                let def = self.tech.building(id).unwrap().clone();
                self.economy.stock = self.economy.stock.minus(def.cost);
                let site = self.spawn_building(commands, &def, centre, tiles, false);
                let free = self.units.iter().any(|u| u.3.is_some_and(|d| d.job.is_none()));
                self.toast.show(if free {
                    format!("Drone on its way to build {}", def.name)
                } else {
                    format!("{} placed. It will be built when a drone is free", def.name)
                });
                Some(site)
            }
            Err(e) => {
                self.toast.show(e);
                None
            }
        }
    }

    pub fn spawn_building(
        &mut self,
        commands: &mut Commands,
        def: &BuildingDef,
        centre: Hex,
        tiles: Vec<Hex>,
        unaided: bool,
    ) -> Entity {
        clear_props(commands, &mut self.props, &tiles);
        let faction = self.player.faction;
        let model = self.models.of(faction, &def.model);
        let ground = self.map.0.on_ground(centre);
        let pad = match def.footprint {
            Footprint::Small => 0.95,
            Footprint::Large => 2.45,
        };
        self.map.0.ground.flatten(centre.to_plane(), pad, ground.y);
        self.levelled.0.push((centre.to_plane(), pad + 1.0));
        let turn = facing(&self.map.0, def, centre);
        let post = post_transform(&self.map.0, def, centre);
        let unlit = self.surfaces.get("unlit");
        let mut e = commands.spawn((
            Building {
                def: def.id.clone(),
                origin: centre,
                tiles: tiles.clone(),
                ore_tiles: ore_near(&self.map.0, centre),
                ground: ground.y,
                height: model.height,
                node: relay::node(&self.map.0, def, centre, turn),
                online: false,
            },
            faction,
            Transform::from_translation(ground).with_rotation(turn),
            Visibility::default(),
            MapEntity,
        ));
        e.with_children(|c| {
            let post_parts = self.models.of(faction, "relay_post").parts.iter().filter(|_| def.own_post.is_none()).map(|p| (p, post));
            for (part, tf) in model.parts.iter().map(|p| (p, Transform::IDENTITY)).chain(post_parts) {
                let (start, end) = build_stage(&part.surface);
                let rise = Rise { start, end, height: part.height, y: tf.translation.y };
                let tf = tf.with_translation(tf.translation - Vec3::Y * (part.height + 0.1));
                // Lights stay off until the building is linked up.
                if LAMPS.contains(&part.surface.as_str()) {
                    c.spawn((rise, Mesh3d(part.mesh.clone()), MeshMaterial3d(unlit.clone()), tf, Lamp(part.material.clone())));
                } else {
                    c.spawn((rise, Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()), tf));
                }
            }
        });
        e.insert(Hull { health: def.health * FRAME, max: def.health });
        e.insert(Construction {
            progress: 0.0,
            total: def.build_time,
            placed: self.time.elapsed_secs(),
            unaided,
            builders: 0,
        });
        if !def.produces.is_empty() || def.researches {
            e.insert(Production::default());
        }
        let id = e.id();
        if !unaided {
            let at = Transform::from_translation(ground).with_rotation(turn);
            commands.spawn((Hologram(id), at, Visibility::default(), MapEntity)).with_children(|c| {
                for part in &model.parts {
                    let material = MeshMaterial3d(self.models.hologram.clone());
                    c.spawn((Mesh3d(part.mesh.clone()), material, NotShadowCaster));
                }
            });
        }
        for t in tiles {
            self.occupancy.0.insert(t, id);
        }
        id
    }

    /// Send units towards `goal`, spreading them over nearby free tiles. Drones
    /// sent to a building site help to build it.
    pub fn order_move(&mut self, units: &[Entity], goal: Hex) {
        let blocked = self.blocked();
        let map = &self.map.0;
        let site = self.occupancy.0.get(&goal).copied();
        let site = site.filter(|s| self.buildings.get(*s).is_ok_and(|(_, unfinished)| unfinished));
        let mut any = false;
        for (i, e) in units.iter().enumerate() {
            let Ok((_, pos, mut path, drone, unit)) = self.units.get_mut(*e) else { continue };
            if unit.kind == Kind::Flying {
                any = true;
                path.steps.clear();
                path.goal = None;
                let builds = drone.is_some();
                if let Some(mut drone) = drone {
                    drone.job = site;
                }
                if site.is_none() || !builds {
                    let spots = goal.spiral(3);
                    let to = spots.iter().filter(|h| map.contains(**h)).nth(i).copied().unwrap_or(goal);
                    path.steps.push_back(to);
                    path.goal = Some(to);
                }
                continue;
            }
            let spots: Vec<Hex> = goal
                .spiral(3)
                .into_iter()
                .filter(|h| map.get(*h).is_some_and(|t| unit.kind.cost(t.terrain).is_some()) && !blocked.contains(h))
                .collect();
            let target = if spots.is_empty() { goal } else { spots[i % spots.len()] };
            match find_path(map, unit.kind, &blocked, pos.0, target) {
                Some(steps) => {
                    path.steps = steps.into();
                    path.goal = Some(target);
                    any = true;
                }
                None => {
                    path.steps.clear();
                    path.goal = None;
                }
            }
        }
        if !any && !units.is_empty() {
            self.toast.show("Can't get there");
        }
    }
}

// --- spawning ----------------------------------------------------------------------

pub fn spawn_unit(
    commands: &mut Commands,
    models: &Models,
    map: &GameMap,
    tech: &TechTree,
    faction: Faction,
    id: &str,
    at: Hex,
) -> Entity {
    let def = tech.unit(id).expect("unit def");
    let ground = map.on_ground(at);
    let (size, low) = match def.kind {
        Kind::Flying if def.builds => (0.68, -0.22),
        Kind::Flying => (1.0, -0.3),
        Kind::Boat => (1.45, 0.07),
        Kind::Infantry => (0.36, 0.05),
        Kind::Vehicle => (1.0, 0.07),
    };
    let ring = Transform::from_xyz(0.0, low, 0.0)
        .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2))
        .with_scale(Vec3::splat(size));
    let id = commands
        .spawn((
            Unit { def: def.id.clone(), kind: def.kind, speed: def.speed },
            faction,
            Vitals::full(def),
            GridPos(at),
            Path::default(),
            Heading(Quat::from_rotation_y(2.6)),
            Transform::from_translation(ground.with_y(ground.y.max(WATER_Y))).with_scale(Vec3::splat(def.kind.scale())),
            Visibility::default(),
            MapEntity,
        ))
        .with_children(|p| {
            for part in &models.of(faction, &def.model).parts {
                p.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone())));
            }
            p.spawn((
                SelectionRing,
                Mesh3d(models.ring.clone()),
                MeshMaterial3d(models.ring_material.clone()),
                ring,
                NotShadowCaster,
                Visibility::Hidden,
            ));
            for a in attachments(&def.model) {
                let mut piece = p.spawn((Transform::from_translation(a.at), Visibility::default()));
                match a.motion {
                    Motion::Spin(rate) => piece.insert(Rotor(rate)),
                    Motion::Turret => piece.insert(Turret),
                    Motion::Leg(phase) => piece.insert(Leg(phase)),
                };
                piece.with_children(|r| {
                    for part in &models.of(faction, a.model).parts {
                        r.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone())));
                    }
                });
            }
        })
        .id();
    if def.weapon.is_some() {
        commands.entity(id).insert(Weapon::default());
    }
    if def.kind == Kind::Flying {
        commands.entity(id).insert(Flyer::new(def.hover, if def.builds { 0.48 } else { 0.95 }));
    }
    if def.builds {
        commands.entity(id).insert(Drone::default());
        commands.spawn((
            WorkBeam(id),
            Mesh3d(models.beam.clone()),
            MeshMaterial3d(models.weld.clone()),
            Transform::default(),
            Visibility::Hidden,
            NotShadowCaster,
            MapEntity,
        ));
    }
    id
}

// --- systems -------------------------------------------------------------------------

pub fn move_units(
    time: Res<Time>,
    map: Res<GameMapRes>,
    occupancy: Res<Occupancy>,
    mut q: Query<(&Unit, &mut Vitals, &mut GridPos, &mut Path, &mut Heading, &mut Transform), Without<Flyer>>,
) {
    let dt = time.delta_secs();
    for (unit, mut vitals, mut pos, mut path, mut heading, mut tf) in &mut q {
        // Sit on the ground, tilted with the slope; boats float level.
        let up = if unit.kind == Kind::Boat { Vec3::Y } else { map.0.ground.normal(tf.translation.xz()) };
        let tilt = Quat::from_rotation_arc(Vec3::Y, up);
        let rotation = tf.rotation.slerp(tilt * heading.0, (dt * 9.0).min(1.0));
        if tf.rotation != rotation {
            tf.rotation = rotation;
        }
        let Some(&next) = path.steps.front() else { continue };
        // Something got built on our route: re-plan.
        if occupancy.0.contains_key(&next) {
            let blocked: HashSet<Hex> = occupancy.0.keys().copied().collect();
            let goal = path.goal.unwrap_or(next);
            path.steps = find_path(&map.0, unit.kind, &blocked, pos.0, goal).unwrap_or_default().into();
            continue;
        }
        let Some(tile) = map.0.get(next) else {
            path.steps.clear();
            continue;
        };
        let target = next.to_plane();
        let here = Vec2::new(tf.translation.x, tf.translation.z);
        let to = target - here;
        let dist = to.length();
        let cost = unit.kind.cost(tile.terrain).unwrap_or(1.0);
        let step = unit.speed * vitals.pace() * HEX_WIDTH / cost * dt;
        vitals.travel(step.min(dist) / HEX_WIDTH);

        let new = if dist <= step { target } else { here + to / dist * step };
        let ground = map.0.height_at(new);
        tf.translation = Vec3::new(new.x, if unit.kind == Kind::Boat { WATER_Y } else { ground }, new.y);
        if dist > 1e-3 {
            let want = Quat::from_rotation_y((-to.x).atan2(-to.y));
            heading.0 = heading.0.slerp(want, (dt * 5.0).min(1.0));
        }
        if (target - new).length() < HEX_WIDTH * 0.5 {
            pos.0 = next;
        }
        if dist <= step {
            path.steps.pop_front();
            if path.steps.is_empty() {
                path.goal = None;
            }
        }
    }
}

fn smooth(k: f32) -> f32 {
    k * k * (3.0 - 2.0 * k)
}

pub fn sync_selection_rings(
    units: Query<(Has<Selected>, &Children), With<Unit>>,
    mut rings: Query<&mut Visibility, With<SelectionRing>>,
) {
    for (sel, children) in &units {
        for c in children.iter() {
            if let Ok(mut v) = rings.get_mut(c) {
                *v = if sel { Visibility::Visible } else { Visibility::Hidden };
            }
        }
    }
}

pub fn update_economy(
    time: Res<Time>,
    tech: Res<TechTree>,
    clock: Res<Clock>,
    mut economy: ResMut<Economy>,
    buildings: Query<&Building, Without<Construction>>,
) {
    let mut owned: HashMap<String, u32> = HashMap::new();
    let mut plants = vec![];
    for b in &buildings {
        let Some(def) = tech.building(&b.def).filter(|_| b.online) else { continue };
        plants.push(Plant { def, ore_tiles: b.ore_tiles });
        *owned.entry(b.def.clone()).or_default() += 1;
    }
    economy.owned = owned;
    economy.tick(&plants, current_sunlight(&clock), time.delta_secs());
}

pub fn advance_construction(
    mut commands: Commands,
    time: Res<Time>,
    tech: Res<TechTree>,
    economy: Res<Economy>,
    mut toast: ResMut<Toast>,
    drones: Query<&Drone>,
    holograms: Query<(Entity, &Hologram)>,
    mut parts: Query<(&Rise, &mut Transform)>,
    mut q: Query<(Entity, &Building, &mut Construction, &mut Hull, &Children)>,
) {
    for (e, b, mut c, mut hull, children) in &mut q {
        c.builders = drones.iter().filter(|d| d.working && d.job == Some(e)).count() as u32;
        let speed = if c.unaided { 1.0 } else { c.builders as f32 };
        let step = (time.delta_secs() * speed).min(c.total - c.progress);
        c.progress += step;
        hull.health = (hull.health + hull.max * (1.0 - FRAME) * step / c.total).min(hull.max);
        let k = (c.progress / c.total).clamp(0.0, 1.0);
        for child in children.iter() {
            if let Ok((r, mut tf)) = parts.get_mut(child) {
                let up = smooth(((k - r.start) / (r.end - r.start)).clamp(0.0, 1.0));
                tf.translation.y = r.y - (r.height + 0.1) * (1.0 - up);
            }
        }
        if c.progress >= c.total {
            commands.entity(e).remove::<Construction>();
            for (h, _) in holograms.iter().filter(|(_, h)| h.0 == e) {
                commands.entity(h).despawn();
            }
            let name = tech.building(&b.def).map_or(b.def.clone(), |d| d.name.clone());
            // Announce what this unlocks.
            let mut owned = economy.owned.clone();
            *owned.entry(b.def.clone()).or_default() += 1;
            let unlocked: Vec<&str> = tech
                .buildings
                .iter()
                .filter(|d| d.placeable && d.requires.contains(&b.def))
                .filter(|d| !tech.missing(d, &economy.owned).is_empty() && tech.missing(d, &owned).is_empty())
                .map(|d| d.name.as_str())
                .collect();
            if drones.is_empty() {
                toast.show(format!("{name} ready. Build a Builder Drone to start constructing."));
            } else if unlocked.is_empty() {
                toast.show(format!("{name} complete"));
            } else {
                toast.show(format!("{name} complete. Unlocked: {}", unlocked.join(", ")));
            }
        }
    }
}

/// Where a new unit goes after leaving its factory: the nearest free tile in
/// front that it can carry on from.
fn rollout_spot(map: &GameMap, kind: Kind, b: &Building, front: Vec2, free: impl Fn(Hex) -> bool) -> Option<Hex> {
    if kind == Kind::Boat {
        // The same water as the slipway, clear of the piers.
        let slip = map.slipway(b.origin)?;
        return map.water_from(slip, 80).into_iter().find(|h| h.distance(b.origin) >= 4 && free(*h));
    }
    let level = |h: Hex| map.get(h).map_or(0, |t| t.level as i32);
    let edge = b.node.footprint.radius() + 1;
    (edge..edge + 5)
        .flat_map(|r| b.origin.ring(r))
        .filter(|h| map.get(*h).is_some_and(|t| kind.cost(t.terrain).is_some()) && free(*h))
        .filter(|h| kind == Kind::Flying || (level(*h) - level(b.origin)).abs() <= 1 && h.neighbors().any(|n| map.can_step(kind, *h, n) && free(n)))
        .min_by(|a, b| a.to_plane().distance(front).total_cmp(&b.to_plane().distance(front)))
}

pub fn advance_production(
    mut commands: Commands,
    time: Res<Time>,
    tech: Res<TechTree>,
    economy: Res<Economy>,
    models: Res<Models>,
    map: Res<GameMapRes>,
    occupancy: Res<Occupancy>,
    mut toast: ResMut<Toast>,
    mut q: Query<(&Building, &Faction, &Transform, &mut Production), Without<Construction>>,
    units: Query<&GridPos, With<Unit>>,
) {
    for (b, faction, tf, mut prod) in &mut q {
        if tech.building(&b.def).is_some_and(|d| d.researches) {
            continue; // see research.rs
        }
        let Some(id) = prod.queue.front().cloned().filter(|_| b.online) else { continue };
        let Some(def) = tech.unit(&id) else {
            prod.queue.pop_front();
            continue;
        };
        prod.progress += time.delta_secs() * economy.power;
        if prod.progress < def.build_time {
            continue;
        }
        let taken: HashSet<Hex> = units.iter().map(|p| p.0).collect();
        let reach = if b.node.footprint == Footprint::Large { 3.4 } else { 1.8 };
        let front = tf.transform_point(Vec3::NEG_Z * reach).xz();
        let free = |h: Hex| !occupancy.0.contains_key(&h) && !taken.contains(&h);
        match rollout_spot(&map.0, def.kind, b, front, free) {
            Some(h) => {
                let unit = spawn_unit(&mut commands, &models, &map.0, &tech, *faction, &id, h);
                // Out of the door, down the slipway or off the pad.
                let exit = tech.building(&b.def).map_or(Vec3::ZERO, |d| d.exit.into());
                let mut at = tf.transform_point(exit);
                if def.kind == Kind::Boat {
                    at.y = WATER_Y;
                }
                let out = h.to_plane() - at.xz();
                let turn = Quat::from_rotation_y((-out.x).atan2(-out.y));
                let route = Path { steps: [h].into(), goal: Some(h) };
                let start = Transform { translation: at, rotation: turn, scale: Vec3::splat(def.kind.scale()) };
                commands.entity(unit).insert((start, Heading(turn), route));
                toast.show(format!("{} ready", def.name));
                prod.queue.pop_front();
                prod.progress = 0.0;
            }
            None => prod.progress = def.build_time, // wait for room
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn handle_ui_actions(
    mut commands: Commands,
    mut actions: ResMut<UiActions>,
    mut mode: ResMut<Mode>,
    mut rig: ResMut<CameraRig>,
    mut world: WorldCtx,
    selected_units: Query<(Entity, &Unit), With<Selected>>,
    mut production: Query<(&mut Production, Has<Selected>), Without<Construction>>,
    buildings: Query<(&Building, &Transform)>,
) {
    for action in std::mem::take(&mut actions.0) {
        match action {
            UiAction::Build(id) => {
                let Some(def) = world.tech.building(&id) else { continue };
                match world.can_start(def) {
                    Ok(()) => {
                        *mode = Mode::Placing(id.clone());
                        let name = def.name.clone();
                        world.toast.show(format!("Place {name}: left-click to build, right-click to cancel"));
                    }
                    Err(e) => world.toast.show(e),
                }
            }
            UiAction::Produce(id) | UiAction::Research(id) => {
                let Some((name, cost, _)) = world.tech.item(&id) else { continue };
                let name = name.to_string();
                let refusal = if let Some(r) = world.tech.research(&id) {
                    let first = world.tech.research_first(r);
                    if world.tech.done.contains(&id) || production.iter().any(|(p, _)| p.queue.contains(&id)) {
                        Some(format!("{name} is already researched or on its way"))
                    } else {
                        (!first.is_empty()).then(|| format!("Requires {}", first.join(", ")))
                    }
                } else {
                    world.tech.locked_by(&id).map(|r| format!("Research {} at an Academy first", r.name))
                };
                let Some((mut prod, _)) = production.iter_mut().find(|p| p.1) else { continue };
                match refusal.map_or_else(|| world.can_afford(cost), Err) {
                    Ok(()) => {
                        world.economy.stock = world.economy.stock.minus(cost);
                        prod.queue.push_back(id);
                        world.toast.show(format!("{name} queued"));
                    }
                    Err(e) => world.toast.show(e),
                }
            }
            UiAction::CancelProduction => {
                if let Some((mut prod, _)) = production.iter_mut().find(|p| p.1)
                    && let Some(id) = prod.queue.pop_back()
                {
                    if prod.queue.is_empty() {
                        prod.progress = 0.0;
                    }
                    let refund = world.tech.item(&id).map_or(Stock::default(), |i| i.1);
                    world.economy.stock = world.economy.stock.plus(refund);
                }
            }
            UiAction::Deploy => {
                let mut tried = false;
                for (e, unit) in &selected_units {
                    let Some(def_id) = world.tech.unit(&unit.def).and_then(|u| u.deploys_into.clone()) else {
                        continue;
                    };
                    tried = true;
                    deploy(&mut commands, &mut world, e, &def_id);
                }
                if !tried {
                    world.toast.show("Select an MCV to deploy");
                }
            }
            UiAction::Join(faction) => crate::faction::join(&mut commands, faction),
            UiAction::FocusHome => {
                if let Some((_, tf)) = buildings.iter().find(|(b, _)| b.def == "hq") {
                    rig.focus = tf.translation;
                }
            }
        }
    }
}

pub fn deploy(commands: &mut Commands, world: &mut WorldCtx, unit: Entity, building_id: &str) -> bool {
    let Ok((_, pos, path, ..)) = world.units.get(unit) else { return false };
    if !path.steps.is_empty() {
        world.toast.show("Can't deploy while moving");
        return false;
    }
    let at = pos.0;
    let def = world.tech.building(building_id).unwrap().clone();
    match world.placement(&def, at, Some(unit)) {
        Ok(tiles) => {
            commands.entity(unit).despawn();
            let hub = world.spawn_building(commands, &def, at, tiles, true);
            commands.entity(hub).insert(Selected);
            world.toast.show(format!("Deploying {}", def.name));
            true
        }
        Err(e) => {
            world.toast.show(format!("Can't deploy here: {e}"));
            false
        }
    }
}

pub fn tick_toast(time: Res<Time<Real>>, mut toast: ResMut<Toast>) {
    toast.timer -= time.delta_secs();
}

/// Placement ghost follows the cursor while choosing a site.
pub fn update_ghost(
    mut commands: Commands,
    mode: Res<Mode>,
    hover: Res<crate::input::HoverHex>,
    world: WorldCtx,
    mut ghosts: Query<(Entity, &Ghost, &Children, &mut Transform)>,
    mut parts: Query<(&mut MeshMaterial3d<StandardMaterial>, &mut Transform, Has<GhostPost>), (With<ChildOf>, Without<Ghost>)>,
    mut hint: ResMut<PlacementHint>,
    mut gizmos: Gizmos,
) {
    hint.0 = "";
    let target = match (&*mode, hover.0) {
        (Mode::Placing(id), Some(h)) => world.tech.building(id).map(|d| (d, h)),
        _ => None,
    };
    // One ghost, for the current building only.
    let mut kept = false;
    for (e, ghost, ..) in &ghosts {
        if target.is_some_and(|(d, _)| d.id == ghost.0) {
            kept = true;
        } else {
            commands.entity(e).despawn();
        }
    }
    let Some((def, hex)) = target else { return };
    let ok = world.placement_from_menu(&def.id, hex).is_ok();
    // Legal, but too far from a connected post to work.
    let link = world.link_at(def, hex);
    let material = match (ok, link) {
        (true, Some(_)) => &world.models.ghost_ok,
        (true, None) => &world.models.ghost_offline,
        _ => &world.models.ghost_bad,
    };
    let map = &world.map.0;
    let at = Transform::from_translation(map.on_ground(hex) + Vec3::Y * 0.02).with_rotation(facing(map, def, hex));
    if kept {
        for (_, _, children, mut tf) in ghosts.iter_mut().filter(|g| g.1.0 == def.id) {
            *tf = at;
            for c in children.iter() {
                if let Ok((mut m, mut tf, post)) = parts.get_mut(c) {
                    if m.0 != *material {
                        m.0 = material.clone();
                    }
                    if post {
                        *tf = post_transform(map, def, hex);
                    }
                }
            }
        }
    } else {
        commands.spawn((Ghost(def.id.clone()), at, Visibility::default(), MapEntity)).with_children(|c| {
            for part in &world.models.of(world.player.faction, &def.model).parts {
                c.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(material.clone()), NotShadowCaster));
            }
            for part in world.models.of(world.player.faction, "relay_post").parts.iter().filter(|_| def.own_post.is_none()) {
                let tf = post_transform(map, def, hex);
                c.spawn((Mesh3d(part.mesh.clone()), MeshMaterial3d(material.clone()), tf, NotShadowCaster, GhostPost));
            }
        });
    }
    let color = match (ok, link) {
        (true, Some(to)) => {
            gizmos.line(relay::node(map, def, hex, facing(map, def, hex)).lens, to, Color::srgb(1.0, 0.12, 0.08));
            Color::srgb(0.3, 1.0, 0.4)
        }
        (true, None) => {
            hint.0 = "Out of relay range here: it would be offline until a Relay Post bridges the gap.";
            Color::srgb(1.0, 0.7, 0.2)
        }
        _ => Color::srgb(1.0, 0.3, 0.25),
    };
    for h in hex.spiral(def.footprint.radius()) {
        draw_hex(&mut gizmos, map, h, 0.95, color);
    }
    if let Some(s) = &def.supply {
        draw_reach(&mut gizmos, map, hex, s.range);
    }
    // Show where the special sites are.
    if def.site != Site::Any {
        for h in hex.spiral(world.tech.build_radius) {
            if check_site(map, &world.occupancy.0, def, h).is_ok() && world.in_build_range(h) {
                draw_hex(&mut gizmos, map, h, 0.8, Color::srgba(1.0, 0.8, 0.3, 0.9));
            }
        }
    }
}

/// How far a depot reaches, draped over the ground.
fn draw_reach(gizmos: &mut Gizmos, map: &GameMap, centre: Hex, range: i32) {
    let pts = (0..=96).map(|i| {
        let p = centre.to_plane() + Vec2::from_angle(i as f32 / 96.0 * std::f32::consts::TAU) * reach(range);
        Vec3::new(p.x, map.height_at(p).max(WATER_Y) + 0.08, p.y)
    });
    gizmos.linestrip(pts, Color::srgb(1.0, 0.72, 0.2));
}

/// Outline a hex, draped over the ground.
pub fn draw_hex(gizmos: &mut Gizmos, map: &GameMap, hex: Hex, size: f32, color: Color) {
    const STEPS: usize = 4;
    let c = hex.to_plane();
    let pts = (0..=6 * STEPS).map(|i| {
        let (side, k) = ((i / STEPS) % 6, (i % STEPS) as f32 / STEPS as f32);
        let p = c + Hex::corner_offset(side, size).lerp(Hex::corner_offset((side + 1) % 6, size), k);
        Vec3::new(p.x, map.height_at(p).max(WATER_Y) + 0.05, p.y)
    });
    gizmos.linestrip(pts, color);
}

/// Hover outline, deploy footprint preview, selected buildings and paths.
#[allow(clippy::too_many_arguments)]
pub fn draw_overlays(
    mut gizmos: Gizmos,
    mode: Res<Mode>,
    hover: Res<crate::input::HoverHex>,
    map: Res<GameMapRes>,
    tech: Res<TechTree>,
    occupancy: Res<Occupancy>,
    units: Query<(&Unit, &GridPos, &Path, &Transform), With<Selected>>,
    all_units: Query<&GridPos, (With<Unit>, Without<Flyer>)>,
    buildings: Query<&Building, With<Selected>>,
) {
    let map = &map.0;
    if *mode == Mode::Normal
        && let Some(h) = hover.0
    {
        draw_hex(&mut gizmos, map, h, 0.92, Color::srgba(1.0, 1.0, 1.0, 0.45));
    }
    for (unit, pos, path, tf) in &units {
        if unit.kind == Kind::Flying {
            if let Some(h) = path.goal {
                let end = map.on_ground(h);
                gizmos.line(tf.translation, end.with_y(end.y.max(WATER_Y)), Color::srgb(1.0, 0.85, 0.2));
            }
        } else if !path.steps.is_empty() {
            // Drape the route over the ground.
            let mut pts = vec![tf.translation + Vec3::Y * 0.1];
            for h in &path.steps {
                let (from, to) = (*pts.last().unwrap(), h.to_plane());
                for k in 1..=4 {
                    let p = Vec2::new(from.x, from.z).lerp(to, k as f32 / 4.0);
                    pts.push(Vec3::new(p.x, map.height_at(p).max(WATER_Y) + 0.1, p.y));
                }
            }
            gizmos.linestrip(pts, Color::srgb(1.0, 0.85, 0.2));
        } else if let Some(def) = tech.unit(&unit.def).and_then(|u| tech.building(u.deploys_into.as_ref()?)) {
            // Deploy preview.
            let reach = def.footprint.radius();
            let ok = check_site(map, &occupancy.0, def, pos.0).is_ok()
                && !all_units.iter().any(|p| p.0 != pos.0 && pos.0.distance(p.0) <= reach);
            let color = if ok { Color::srgba(0.3, 1.0, 0.4, 0.6) } else { Color::srgba(1.0, 0.3, 0.25, 0.6) };
            for h in pos.0.spiral(reach) {
                draw_hex(&mut gizmos, map, h, 0.9, color);
            }
        }
    }
    for b in &buildings {
        if let Some(s) = tech.building(&b.def).and_then(|d| d.supply.as_ref()) {
            draw_reach(&mut gizmos, map, b.origin, s.range);
        }
        for h in &b.tiles {
            draw_hex(&mut gizmos, map, *h, 0.96, Color::srgb(0.35, 1.0, 0.45));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapSettings;

    fn site(map: &GameMap, id: &str, at: Hex) -> Result<Vec<Hex>, String> {
        check_site(map, &HashMap::new(), TechTree::embedded().building(id).unwrap(), at)
    }

    #[test]
    fn start_site_accepts_the_command_hub() {
        for seed in 0..12 {
            let map = GameMap::generate(MapSettings::new(seed));
            assert_eq!(site(&map, "hq", map.start).unwrap().len(), 7, "seed {seed}");
        }
    }

    #[test]
    fn site_rejects_water_and_buildings() {
        let map = GameMap::generate(MapSettings::new(1));
        let water = map.iter().find(|(_, t)| t.terrain.is_water()).unwrap().0;
        assert!(site(&map, "solar", water).is_err());

        let occ = HashMap::from([(map.start, Entity::PLACEHOLDER)]);
        let near = map.start + crate::hex::DIRECTIONS[0];
        assert!(check_site(&map, &occ, TechTree::embedded().building("hq").unwrap(), near).is_err());
    }

    /// From the first hub there is always a legal spot for a pump and a mine.
    #[test]
    fn pump_and_mine_sites_are_in_range_of_the_start() {
        let radius = TechTree::embedded().build_radius;
        for seed in 0..24 {
            let map = GameMap::generate(MapSettings::new(seed));
            for id in ["pump", "mine"] {
                let ok = (2..=radius).flat_map(|r| map.start.ring(r)).any(|h| site(&map, id, h).is_ok());
                assert!(ok, "seed {seed}: nowhere for a {id}");
                assert!(site(&map, id, map.start).is_err(), "{id} should need its own kind of site");
            }
        }
    }

    /// Shipyards get a slipway into open water, and boats a place to go.
    #[test]
    fn shipyards_launch_into_open_water() {
        let tech = TechTree::embedded();
        let yard = tech.building("shipyard").unwrap();
        let mut near = 0;
        for seed in 0..16 {
            let map = GameMap::generate(MapSettings::new(seed));
            let at = map.iter().map(|(h, _)| h).filter(|h| check_site(&map, &HashMap::new(), yard, *h).is_ok()).min_by_key(|h| h.distance(map.start));
            let at = at.unwrap_or_else(|| panic!("seed {seed}: nowhere for a shipyard"));
            near += i32::from(at.distance(map.start) <= tech.build_radius);
            let tiles = site(&map, "shipyard", at).unwrap();
            let slip = *tiles.last().unwrap();
            assert!(tiles.len() == 8 && map.get(slip).unwrap().terrain.is_water());
            let front = facing(&map, yard, at) * Vec3::NEG_Z * 3.0;
            assert_eq!(Hex::from_plane(at.to_plane() + front.xz()), slip);
        }
        assert_eq!(near, 16, "every start should have a shipyard site in range");
    }

    #[test]
    fn pumps_face_water() {
        let map = GameMap::generate(MapSettings::new(4));
        let tech = TechTree::embedded();
        let at = map.iter().map(|(h, _)| h).find(|h| map.is_shore(*h)).unwrap();
        let front = facing(&map, tech.building("pump").unwrap(), at) * Vec3::NEG_Z * HEX_WIDTH;
        let ahead = Hex::from_plane(at.to_plane() + Vec2::new(front.x, front.z));
        assert!(map.get(ahead).unwrap().terrain.is_water());
    }
}
