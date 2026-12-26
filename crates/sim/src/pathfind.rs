//! A* over the hex grid for units on land and water.

use crate::hex::Hex;
use crate::map::GameMap;
use crate::units::Kind;
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

#[derive(Copy, Clone, PartialEq)]
struct Node {
    f: f32,
    g: f32,
    hex: Hex,
}

impl Eq for Node {}

impl Ord for Node {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f
            .total_cmp(&self.f)
            .then_with(|| self.g.total_cmp(&other.g))
            .then_with(|| self.hex.cmp(&other.hex))
    }
}

impl PartialOrd for Node {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Path from `start` to `goal` (excluding `start`, including `goal`).
///
/// If the goal itself cannot be reached (water, a cliff top, a building),
/// the path leads to the reachable tile closest to it instead. Returns
/// `None` only when no progress at all is possible.
pub fn find_path(map: &GameMap, kind: Kind, blocked: &HashSet<Hex>, start: Hex, goal: Hex) -> Option<Vec<Hex>> {
    if start == goal {
        return Some(Vec::new());
    }
    const MAX_EXPANDED: usize = 20_000;

    let mut open = BinaryHeap::new();
    let mut came_from: HashMap<Hex, Hex> = HashMap::new();
    let mut g_score: HashMap<Hex, f32> = HashMap::from([(start, 0.0)]);
    let h0 = start.distance(goal) as f32;
    open.push(Node { f: h0, g: 0.0, hex: start });

    // Track the closest tile seen, for unreachable goals.
    let mut best = (start.distance(goal), 0.0f32, start);
    let mut expanded = 0;

    while let Some(Node { g, hex, .. }) = open.pop() {
        if hex == goal {
            return Some(rebuild(&came_from, start, goal));
        }
        if g > *g_score.get(&hex).unwrap_or(&f32::INFINITY) {
            continue;
        }
        expanded += 1;
        if expanded > MAX_EXPANDED {
            break;
        }
        let d = hex.distance(goal);
        if d < best.0 || (d == best.0 && g < best.1) {
            best = (d, g, hex);
        }
        for n in hex.neighbors() {
            if blocked.contains(&n) || !map.can_step(kind, hex, n) {
                continue;
            }
            let tile = map.get(n).unwrap();
            let climb = (tile.level as i32 - map.get(hex).unwrap().level as i32).max(0) as f32;
            let cost = kind.cost(tile.terrain).unwrap() + climb * 0.5;
            let ng = g + cost;
            if ng < *g_score.get(&n).unwrap_or(&f32::INFINITY) {
                g_score.insert(n, ng);
                came_from.insert(n, hex);
                open.push(Node { f: ng + n.distance(goal) as f32, g: ng, hex: n });
            }
        }
    }

    if best.2 == start {
        None
    } else {
        Some(rebuild(&came_from, start, best.2))
    }
}

fn rebuild(came_from: &HashMap<Hex, Hex>, start: Hex, end: Hex) -> Vec<Hex> {
    let mut path = vec![end];
    let mut cur = end;
    while let Some(prev) = came_from.get(&cur) {
        if *prev == start {
            break;
        }
        path.push(*prev);
        cur = *prev;
    }
    path.reverse();
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::MapSettings;

    #[test]
    fn paths_are_contiguous_and_passable() {
        let map = GameMap::generate(MapSettings::new(3));
        let reach = map.reachable(map.start());
        let goal = *reach.last().unwrap();
        let path = find_path(&map, Kind::Vehicle, &HashSet::new(), map.start(), goal).expect("path");
        assert_eq!(*path.last().unwrap(), goal);
        let mut prev = map.start();
        for h in &path {
            assert_eq!(prev.distance(*h), 1);
            assert!(map.can_step(Kind::Vehicle, prev, *h));
            prev = *h;
        }
    }

    #[test]
    fn unreachable_goal_gets_close() {
        let map = GameMap::generate(MapSettings::new(3));
        // a deep-water tile far away
        let water = map
            .iter()
            .find(|(_, t)| t.terrain == crate::map::Terrain::DeepWater)
            .map(|(h, _)| h)
            .unwrap();
        let path = find_path(&map, Kind::Vehicle, &HashSet::new(), map.start(), water).expect("partial path");
        let end = *path.last().unwrap();
        assert!(map.get(end).unwrap().terrain.ground_cost().is_some());
        assert!(end.distance(water) < map.start().distance(water));
    }

    #[test]
    fn respects_blocked_tiles() {
        let map = GameMap::generate(MapSettings::new(5));
        let start = map.start();
        let goal = start + crate::hex::DIRECTIONS[0] * 2;
        let blocked: HashSet<Hex> = [start + crate::hex::DIRECTIONS[0]].into();
        let path = find_path(&map, Kind::Vehicle, &blocked, start, goal).unwrap();
        assert!(!path.iter().any(|h| blocked.contains(h)));
        assert_eq!(*path.last().unwrap(), goal);
    }

    #[test]
    fn boats_stay_on_the_water() {
        let map = GameMap::generate(MapSettings::new(3));
        let wet = |h: &Hex| map.get(*h).is_some_and(|t| t.terrain.is_water());
        let start = map.iter().map(|(h, _)| h).find(wet).unwrap();
        let goal = map.iter().map(|(h, _)| h).filter(wet).last().unwrap();
        let path = find_path(&map, Kind::Boat, &HashSet::new(), start, goal).unwrap();
        assert!(path.len() > 20 && path.iter().all(wet));
        // Sent inland, they stop at the shore.
        let end = find_path(&map, Kind::Boat, &HashSet::new(), start, map.start()).unwrap();
        assert!(end.iter().all(wet));
    }
}
