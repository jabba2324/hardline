//! Lets every unit fight every enemy: one on one, as many as a building makes in the
//! same time, and as many as the same steel buys. Not a test of anything: it
//! writes `assets/data/fights.txt`, for the tables that `hardline-cli tree` prints. Run
//! it again after changes to units: `cargo test -p hardline-sim every_fight -- --ignored`.

use super::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const STEEL: f32 = 1800.0;
const SECONDS: f32 = 90.0;

/// So many of each walk towards each other over open ground and fight. What is left of
/// the first ones' health, less what is left of the others', as parts of one.
fn clash(a: &str, b: &str, many: [usize; 2], wet: bool, swap: bool) -> f32 {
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
        let n = many[who];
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
#[ignore = "writes a file, and takes a few minutes"]
fn every_fight() {
    let tech = TechTree::embedded();
    let side = |s: Faction| {
        let t = tech.clone().side(s);
        let made: Vec<String> = t.buildings.iter().flat_map(|b| b.produces.clone()).collect();
        made.into_iter().filter(|u| tech.unit(u).unwrap().weapon.is_some()).collect::<Vec<_>>()
    };
    let (ours, theirs) = (side(Faction::NeoAlliance), side(Faction::StarFederation));
    let pairs: Vec<(&String, &String)> = ours.iter().flat_map(|a| theirs.iter().map(move |b| (a, b))).collect();
    // `FIGHTERS="bear dog"`: only what they are in, and only to look at.
    let only = std::env::var("FIGHTERS").ok();
    let pairs: Vec<_> = pairs.into_iter().filter(|(a, b)| only.as_ref().is_none_or(|o| o.split_whitespace().any(|w| w == *a || w == *b))).collect();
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
                    let def = |u: &str| tech.unit(u).unwrap();
                    let share = |whole: f32, part: f32| (whole / part).round().max(1.0) as usize;
                    let score = |n: [usize; 2]| 50.0 * (clash(a, b, n, wet, false) + clash(a, b, n, wet, true));
                    let one = score([1, 1]);
                    let time = score([a, b].map(|u| share(SECONDS, def(u).build_time)));
                    let steel = score([a, b].map(|u| share(STEEL, def(u).cost.steel)));
                    lines.lock().unwrap().push(format!("{a} {b} {one:.0} {time:.0} {steel:.0}"));
                }
            });
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort();
    if only.is_some() {
        return println!("{}", lines.join("\n"));
    }
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data/fights.txt"), lines.join("\n") + "\n").unwrap();
}
