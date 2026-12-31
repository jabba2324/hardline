//! Lets every unit fight every enemy, for the same steel. Not a test of anything: it
//! writes `assets/data/fights.txt`, for the tables that `hardline-cli tree` prints. Run
//! it again after changes to units: `cargo test -p hardline-sim every_fight -- --ignored`.

use super::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const STEEL: f32 = 1200.0;

/// Both sides walk towards each other over open ground and fight. What is left of the
/// first one's steel, less what is left of the other's, as parts of one.
fn fight(a: &str, b: &str, wet: bool, swap: bool) -> f32 {
    let (mut m, at) = arena();
    // Luck and nerves count here.
    m.base = TechTree::embedded();
    if wet {
        at.spiral(16).iter().for_each(|h| m.map.get_mut(*h).unwrap().terrain = Terrain::Water);
    }
    let mut start = [0.0; 2];
    let mut armies: [Vec<Id>; 2] = [vec![], vec![]];
    for (who, def) in [a, b].into_iter().enumerate() {
        let d = TechTree::embedded().unit(def).unwrap().clone();
        let n = (STEEL / d.cost.steel).round().max(1.0) as usize;
        // Vehicles have a hex each, and infantry shares one with others.
        let each = if d.kind.on_foot() { 3 } else { 1 };
        let side = if (who == 0) != swap { -6 } else { 6 };
        let spots: Vec<Hex> = east(at, side).spiral(5);
        for i in 0..n {
            armies[who].push(m.spawn_unit(who as u8, def, spots[i / each]));
        }
        start[who] = n as f32;
        m.order(who as u8, &Command::Stance { units: armies[who].clone(), stance: Stance::Attack }).unwrap();
    }
    let left = |m: &Match, who: usize| armies[who].iter().filter_map(|i| m.units.get(i)).map(|u| u.vitals.health / m.players[who].tech.unit(&u.def).unwrap().health).sum::<f32>() / start[who];
    for t in 0..60 {
        for who in 0..2 {
            // Whoever has nothing to do goes for the nearest enemy.
            for i in &armies[who] {
                let Some(u) = m.units.get(i).filter(|u| u.attack.is_none()) else { continue };
                let near = m.units.values().filter(|e| e.owner as usize != who && e.kind != Kind::Mine).min_by(|x, y| x.at.distance(u.at).total_cmp(&y.at.distance(u.at)));
                let Some((e, there)) = near.map(|e| (e.id, e.hex)) else { continue };
                let idle = u.path.is_empty();
                if m.order(who as u8, &Command::Attack { units: vec![*i], target: Target::Unit(e) }).is_err() && idle {
                    let _ = m.order(who as u8, &Command::Move { units: vec![*i], to: there });
                }
            }
        }
        run(&mut m, 1.0);
        if t > 5 && (left(&m, 0) <= 0.0 || left(&m, 1) <= 0.0) {
            break;
        }
    }
    left(&m, 0) - left(&m, 1)
}

#[test]
#[ignore = "writes a file, and takes a minute"]
fn every_fight() {
    let tech = TechTree::embedded();
    let side = |s: Faction| {
        let t = tech.clone().side(s);
        let made: Vec<String> = t.buildings.iter().flat_map(|b| b.produces.clone()).collect();
        made.into_iter().filter(|u| tech.unit(u).unwrap().weapon.is_some()).collect::<Vec<_>>()
    };
    let (ours, theirs) = (side(Faction::NeoAlliance), side(Faction::StarFederation));
    let pairs: Vec<(&String, &String)> = ours.iter().flat_map(|a| theirs.iter().map(move |b| (a, b))).collect();
    let (next, lines) = (AtomicUsize::new(0), Mutex::new(vec![]));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some((a, b)) = pairs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let ship = |u: &str| tech.unit(u).unwrap().kind.is_ship();
                    let flies = |u: &str| tech.unit(u).unwrap().kind == Kind::Flying;
                    // Ships only meet ships, swimmers and aircraft here.
                    let swims = |u: &str| matches!(tech.unit(u).unwrap().kind, Kind::Swimmer | Kind::Diver);
                    let wet = ship(a) || ship(b);
                    if wet && ![a, b].iter().all(|u| ship(u) || flies(u) || swims(u)) {
                        continue;
                    }
                    let score = (fight(a, b, wet, false) + fight(a, b, wet, true)) / 2.0;
                    lines.lock().unwrap().push(format!("{a} {b} {:.0}", score * 100.0));
                }
            });
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort();
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/fights.txt"), lines.join("\n") + "\n").unwrap();
}
