//! Where buildings can go. The server decides with this, and clients use it to
//! show the player beforehand.

use crate::{say, texts::text};
use crate::Id;
use crate::economy::Stock;
use crate::hex::Hex;
use crate::map::{GameMap, WATER_Y};
use crate::relay::{self, Node};
use crate::tech::{BuildingDef, Footprint, Site, TechTree};
use crate::units::Kind;
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Tiles this building would cover at `centre`, or why it can't stand there.
pub fn check_site(
    map: &GameMap,
    occupied: &HashMap<Hex, Id>,
    def: &BuildingDef,
    centre: Hex,
) -> Result<Vec<Hex>, String> {
    let mut tiles = centre.spiral(def.footprint.radius());
    let Some(level) = map.get(centre).map(|t| t.level) else {
        return Err(text("building.outside_map").into());
    };
    let yard = def.site == Site::Shore && def.footprint == Footprint::Large;
    for h in &tiles {
        let Some(t) = map.get(*h) else {
            return Err(text("building.too_close_map_edge").into());
        };
        if occupied.contains_key(h) {
            return Err(text("building.blocked_by_building").into());
        }
        if !t.terrain.buildable() {
            return Err(say!("building.cant_build", ground = t.terrain.name().to_lowercase()));
        }
        // Digging out a slipway evens out a step in the ground as well.
        let uneven = if yard { 1 } else { 0 };
        if (t.level as i32 - level as i32).abs() > uneven {
            return Err(text("building.ground_isnt_flat").into());
        }
    }
    match def.site {
        Site::Ore if !map.is_ore_site(centre) => Err(text("building.must_stand_an_iron").into()),
        Site::Shore if yard => {
            if map.on_ground(centre).y > WATER_Y + 0.75 {
                return Err(text("building.too_high_above_water").into());
            }
            // The slipway takes up a tile of water as well.
            let slip = map.slipway(centre).filter(|h| !occupied.contains_key(h));
            tiles.push(slip.ok_or(text("building.must_stand_beside_open"))?);
            Ok(tiles)
        }
        Site::Shore if !map.is_shore(centre) => Err(text("building.must_stand_next_water").into()),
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

pub fn ore_near(map: &GameMap, centre: Hex) -> u32 {
    centre.spiral(1).iter().filter(|h| map.get(**h).is_some_and(|t| t.ore)).count() as u32
}

/// One player's buildings and means, as far as placing buildings goes.
pub struct Scene<'a> {
    pub map: &'a GameMap,
    pub tech: &'a TechTree,
    pub stock: Stock,
    pub owned: &'a BTreeMap<String, u32>,
    pub drones: usize,
    /// Drones that a hub is making, and finished hubs.
    pub hatching: usize,
    pub hubs: usize,
    /// Building sites that the drones have to do, without walls.
    pub backlog: usize,
    /// Which building covers each tile, whoever owns it.
    pub occupied: &'a HashMap<Hex, Id>,
    /// Tiles with a wall of the player's, which lets their units through.
    pub gates: HashSet<Hex>,
    /// Tiles with a unit standing on them. Flying ones are never in the way.
    pub standing: Vec<Hex>,
    /// Posts of the player's linked buildings.
    pub posts: Vec<Node>,
    /// The player's units on land and water.
    pub movers: Vec<(Hex, Kind)>,
    /// All of the player's buildings, finished or not.
    pub makers: Vec<(Hex, &'a BuildingDef)>,
}

/// Units that can get to this many tiles are free to go.
const ROOM: usize = 150;

/// Where a new unit goes after leaving its factory: the nearest free tile in
/// front that it can carry on from, and not only into a gap between buildings if
/// there is anything better.
pub fn rollout_spot(map: &GameMap, kind: Kind, def: &BuildingDef, centre: Hex, free: impl Fn(Hex) -> bool) -> Option<Hex> {
    if def.site == Site::Shore && def.footprint == Footprint::Large && kind != Kind::Flying {
        // The same water as the slipway, clear of the piers.
        let slip = map.slipway(centre)?;
        return map.water_from(slip, 80).into_iter().find(|h| h.distance(centre) >= 4 && free(*h));
    }
    let far = if def.footprint == Footprint::Large { 3.4 } else { 1.8 };
    let front = centre.to_plane() + (facing(map, def, centre) * Vec3::NEG_Z * far).xz();
    let level = |h: Hex| map.get(h).map_or(0, |t| t.level as i32);
    let edge = def.footprint.radius() + 1;
    let mut spots: Vec<Hex> = (edge..edge + 5)
        .flat_map(|r| centre.ring(r))
        .filter(|h| map.get(*h).is_some_and(|t| kind.cost(t.terrain).is_some()) && free(*h))
        .filter(|h| kind == Kind::Flying || (level(*h) - level(centre)).abs() <= 1 && h.neighbors().any(|n| map.can_step(kind, *h, n) && free(n)))
        .collect();
    spots.sort_by(|a, b| a.to_plane().distance(front).total_cmp(&b.to_plane().distance(front)));
    if kind == Kind::Flying {
        return spots.first().copied();
    }
    // Round the building, but not over whatever shuts it in.
    let open = |from: Hex| from.distance(centre) <= edge + 1 && flood(map, kind, from, &free, GAP) == GAP;
    spots.iter().copied().find(|h| open(*h)).or(spots.first().copied())
}

/// Fewer tiles than this are a gap, and nowhere to be.
const GAP: usize = 20;

/// How many tiles a unit gets to from here, counting up to `most`.
fn flood(map: &GameMap, kind: Kind, from: Hex, free: impl Fn(Hex) -> bool, most: usize) -> usize {
    let mut seen = HashSet::from([from]);
    let mut next = vec![from];
    while let Some(h) = next.pop() {
        for n in h.neighbors() {
            if seen.len() < most && free(n) && map.can_step(kind, h, n) && seen.insert(n) {
                next.push(n);
            }
        }
    }
    seen.len()
}

impl Scene<'_> {
    /// Whether `def` may go at `centre`: valid ground, clear of units.
    pub fn placement(&self, def: &BuildingDef, centre: Hex, ignore: Option<Hex>) -> Result<Vec<Hex>, String> {
        let tiles = check_site(self.map, self.occupied, def, centre)?;
        if self.standing.iter().any(|h| Some(*h) != ignore && tiles.contains(h)) {
            return Err(text("building.units_way").into());
        }
        Ok(tiles)
    }

    pub fn in_build_range(&self, centre: Hex) -> bool {
        let r = self.tech.build_radius;
        self.posts.iter().any(|n| n.at.distance(centre) <= r + n.footprint.radius())
    }

    /// The relay post a building here would connect to, if one is in range.
    pub fn link_at(&self, def: &BuildingDef, centre: Hex) -> Option<Vec3> {
        let new = relay::node(self.map, def, centre, facing(self.map, def, centre));
        relay::link_for(&new, self.posts.iter(), self.tech.relay_range)
    }

    /// Would it work here? Some buildings need no link.
    pub fn works_at(&self, def: &BuildingDef, centre: Hex) -> bool {
        !def.linked || self.link_at(def, centre).is_some()
    }

    /// How many tiles a unit gets to from here, counting up to `ROOM`.
    fn room(&self, kind: Kind, from: Hex, free: impl Fn(Hex) -> bool) -> usize {
        flood(self.map, kind, from, free, ROOM)
    }

    /// Whom a building here would cut off from the rest of the map, in words:
    /// the player's units, and buildings whose units could not get away. That
    /// is allowed, but rarely meant.
    pub fn shuts_in(&self, def: &BuildingDef, centre: Hex) -> Option<String> {
        let tiles = check_site(self.map, self.occupied, def, centre).ok()?;
        // A wall is in nobody's way but the enemy's.
        if def.wall {
            return None;
        }
        let before = |h: Hex| !self.occupied.contains_key(&h) || self.gates.contains(&h);
        let after = |h: Hex| before(h) && !tiles.contains(&h);
        let cut = |kind: Kind, was: Option<Hex>, is: Option<Hex>| {
            let is = is.map_or(0, |h| self.room(kind, h, after));
            // Half the room is as good as before; most of the time there is plenty.
            is * 2 < ROOM && was.is_some_and(|h| is * 2 < self.room(kind, h, before))
        };
        let kinds = |d: &BuildingDef| {
            let mut kinds: Vec<Kind> = d.produces.iter().filter_map(|u| self.tech.unit(u)).map(|u| if u.kind.swims() && d.site == Site::Shore { Kind::Boat } else if u.kind.on_foot() { Kind::Infantry } else { u.kind }).filter(|k| *k != Kind::Flying).collect();
            kinds.dedup();
            kinds
        };
        // Its own units, compared with the same land without any buildings.
        let own = |kind| cut_from_empty(self, kind, rollout_spot(self.map, kind, def, centre, after), &after);
        if kinds(def).into_iter().any(own) {
            return Some(text("building.units_made_here_could").into());
        }
        let mut who: Vec<String> = vec![];
        for (at, d) in &self.makers {
            let spot = |kind, free: &dyn Fn(Hex) -> bool| rollout_spot(self.map, kind, d, *at, free);
            if kinds(d).into_iter().any(|k| cut(k, spot(k, &before), spot(k, &after))) && !who.contains(&d.name) {
                who.push(d.name.clone());
            }
        }
        match self.movers.iter().filter(|(h, k)| cut(*k, Some(*h), Some(*h))).count() {
            0 => {}
            1 => who.push(text("words.one_unit").into()),
            n => who.push(say!("building.units", n = n)),
        }
        (!who.is_empty()).then(|| say!("building.this_shuts", who = who.join(text("words.and"))))
    }

    /// Whether a building here would close a way through that is long to walk
    /// round, in words. It leaves everybody somewhere to go, unlike `shuts_in`.
    pub fn blocks_way(&self, def: &BuildingDef, centre: Hex) -> Option<String> {
        if def.wall {
            return None;
        }
        const FAR: i32 = 30;
        const DETOUR: i32 = 8;
        let kind = Kind::Infantry;
        let tiles = check_site(self.map, self.occupied, def, centre).ok()?;
        let before = |h: Hex| (!self.occupied.contains_key(&h) || self.gates.contains(&h)) && self.map.get(h).is_some_and(|t| kind.cost(t.terrain).is_some());
        let after = |h: Hex| before(h) && !tiles.contains(&h);
        let mut edge: Vec<Hex> = tiles.iter().flat_map(|t| t.neighbors()).filter(|h| after(*h)).collect();
        edge.sort();
        edge.dedup();
        // One tile for each stretch along the edge that can be walked.
        let mut sides: Vec<Hex> = vec![];
        let mut seen: HashSet<Hex> = HashSet::new();
        for h in &edge {
            if seen.contains(h) {
                continue;
            }
            sides.push(*h);
            let mut next = vec![*h];
            while let Some(h) = next.pop() {
                if seen.insert(h) {
                    next.extend(h.neighbors().filter(|n| edge.contains(n) && self.map.can_step(kind, h, *n)));
                }
            }
        }
        // Dead ends don't count: nobody passes through those.
        if sides.len() > 1 {
            sides.retain(|h| self.room(kind, *h, after) * 2 >= ROOM);
        }
        let mut worst = 0;
        for (i, a) in sides.iter().enumerate().take(sides.len().saturating_sub(1)) {
            let (was, is) = (self.steps(kind, *a, FAR, before), self.steps(kind, *a, FAR, after));
            for b in &sides[i + 1..] {
                if let Some(old) = was.get(b) {
                    let new = is.get(b).copied().unwrap_or(FAR + 1);
                    if new - old > DETOUR {
                        worst = worst.max(new);
                    }
                }
            }
        }
        match worst {
            0 => None,
            n if n > FAR => Some(say!("building.this_closes_way_through", FAR = FAR)),
            n => Some(say!("building.this_closes_way_through_units", n = n)),
        }
    }

    /// How many steps it is from here to every tile up to `far` steps away.
    fn steps(&self, kind: Kind, from: Hex, far: i32, free: impl Fn(Hex) -> bool) -> HashMap<Hex, i32> {
        let mut steps = HashMap::from([(from, 0)]);
        let mut edge = vec![from];
        for n in 1..=far {
            let mut next = vec![];
            for h in edge {
                for to in h.neighbors() {
                    if free(to) && self.map.can_step(kind, h, to) && !steps.contains_key(&to) {
                        steps.insert(to, n);
                        next.push(to);
                    }
                }
            }
            edge = next;
        }
        steps
    }

    pub fn can_start(&self, def: &BuildingDef) -> Result<(), String> {
        self.has_what_it_takes(def)?;
        can_afford(self.stock, def.cost)
    }

    /// Most drones that the player can have.
    pub fn most_drones(&self) -> usize {
        self.hubs * self.tech.guides
    }

    /// Most building sites that those drones can have to do.
    pub fn most_sites(&self) -> usize {
        self.drones * self.tech.backlog
    }

    /// Is there a hub to guide another drone?
    pub fn can_guide(&self) -> Result<(), String> {
        let most = self.most_drones();
        match self.drones + self.hatching < most {
            true => Ok(()),
            false if self.hubs == 1 => Err(say!("building.builder_drones_are_all", most = most)),
            false => Err(say!("building.builder_drones_are_all_command", most = most)),
        }
    }

    /// Everything but the money.
    pub fn has_what_it_takes(&self, def: &BuildingDef) -> Result<(), String> {
        let missing = self.tech.missing(def, self.owned);
        if !missing.is_empty() {
            return Err(say!("building.requires", missing = missing.join(", ")));
        }
        if let Some(r) = self.tech.building_locked_by(&def.id) {
            return Err(say!("building.research_at_an_academy", r = r.name));
        }
        if self.drones == 0 {
            return Err(text("building.needs_builder_drone_which").into());
        }
        if def.single && self.makers.iter().any(|m| m.1.id == def.id) {
            return Err(say!("building.can_only_have_one", def = def.name));
        }
        if !def.wall && self.backlog >= self.most_sites() {
            let whose = if self.drones == 1 { text("building.drone_has").into() } else { say!("building.drones_have", drones = self.drones) };
            return Err(say!("building.buildings_do_already", whose = whose, backlog = self.backlog));
        }
        Ok(())
    }

    /// Everything that has to be right to place a building from the menu.
    pub fn placement_from_menu(&self, id: &str, centre: Hex) -> Result<Vec<Hex>, String> {
        let def = self.tech.buildable(id)?;
        self.has_what_it_takes(def)?;
        // First the place: nobody should save up for one that will never do.
        let tiles = self.legal(def, centre)?;
        can_afford(self.stock, def.cost)?;
        Ok(tiles)
    }

    /// The same, but for the price.
    pub fn legal(&self, def: &BuildingDef, centre: Hex) -> Result<Vec<Hex>, String> {
        let tiles = self.placement(def, centre, None)?;
        if !self.in_build_range(centre) {
            return Err(text("building.too_far_from_base").into());
        }
        Ok(tiles)
    }
}

fn cut_from_empty(scene: &Scene, kind: Kind, from: Option<Hex>, free: &dyn Fn(Hex) -> bool) -> bool {
    from.is_none_or(|h| {
        let is = scene.room(kind, h, free);
        is * 2 < ROOM && is * 2 < scene.room(kind, h, |_| true)
    })
}

pub fn can_afford(stock: Stock, cost: Stock) -> Result<(), String> {
    if !stock.covers(cost) {
        return Err(say!("building.need_more", cost = stock.shortfall(cost).describe()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex::HEX_WIDTH;
    use crate::map::MapSettings;

    fn site(map: &GameMap, id: &str, at: Hex) -> Result<Vec<Hex>, String> {
        check_site(map, &HashMap::new(), TechTree::embedded().building(id).unwrap(), at)
    }

    #[test]
    fn start_site_accepts_the_command_hub() {
        for seed in 0..12 {
            let map = GameMap::generate(MapSettings::new(seed));
            assert_eq!(site(&map, "hq", map.start()).unwrap().len(), 7, "seed {seed}");
        }
    }

    #[test]
    fn site_rejects_water_and_buildings() {
        let map = GameMap::generate(MapSettings::new(1));
        let water = map.iter().find(|(_, t)| t.terrain.is_water()).unwrap().0;
        assert!(site(&map, "windmill", water).is_err());

        let occ = HashMap::from([(map.start(), 0)]);
        let near = map.start() + crate::hex::DIRECTIONS[0];
        assert!(check_site(&map, &occ, TechTree::embedded().building("hq").unwrap(), near).is_err());
    }

    /// From the first hub there is always a legal spot for a pump and a mine.
    #[test]
    fn pump_and_mine_sites_are_in_range_of_the_start() {
        let radius = TechTree::embedded().build_radius;
        for seed in 0..24 {
            let map = GameMap::generate(MapSettings::new(seed));
            for id in ["pump", "mine"] {
                let ok = (2..=radius).flat_map(|r| map.start().ring(r)).any(|h| site(&map, id, h).is_ok());
                assert!(ok, "seed {seed}: nowhere for a {id}");
                assert!(site(&map, id, map.start()).is_err(), "{id} should need its own kind of site");
            }
        }
    }

    /// Nobody comes out into a gap between buildings, unless there is nothing but gaps.
    #[test]
    fn new_units_do_not_step_into_a_gap() {
        let tech = TechTree::embedded();
        let barracks = tech.building("barracks").unwrap();
        for seed in 0..12 {
            let map = GameMap::generate(MapSettings::new(seed));
            let at = map.start();
            let own = at.spiral(barracks.footprint.radius());
            let out = |shut: &HashSet<Hex>| rollout_spot(&map, Kind::Infantry, barracks, at, |h| !own.contains(&h) && !shut.contains(&h)).unwrap();
            let door = out(&HashSet::new());
            // Two tiles, and buildings all round them.
            let second = door.neighbors().find(|n| !own.contains(n) && map.can_step(Kind::Infantry, door, *n)).unwrap();
            let shut: HashSet<Hex> = door.neighbors().chain(second.neighbors()).filter(|h| *h != door && *h != second).collect();
            let new = out(&shut);
            assert!(new != door && new != second, "seed {seed}: into the gap");
            // With everything else built up it is better than nothing.
            let all: HashSet<Hex> = at.spiral(12).into_iter().filter(|h| *h != door && *h != second).collect();
            assert!([door, second].contains(&out(&all)), "seed {seed}");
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
            let at = map.iter().map(|(h, _)| h).filter(|h| check_site(&map, &HashMap::new(), yard, *h).is_ok()).min_by_key(|h| h.distance(map.start()));
            let at = at.unwrap_or_else(|| panic!("seed {seed}: nowhere for a shipyard"));
            near += i32::from(at.distance(map.start()) <= tech.build_radius);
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
