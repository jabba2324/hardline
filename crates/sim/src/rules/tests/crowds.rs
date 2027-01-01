//! What a full match costs. Run with `--ignored --nocapture`, on a machine that does
//! nothing else.

use super::*;
use crate::map::Size;
use crate::proto::{ServerMsg, pack};
use std::time::Instant;

#[test]
#[ignore = "measures, and proves nothing"]
fn eight_players_and_what_they_cost() {
    for (size, each) in [(Size::Small, 60), (Size::Large, 60)] {
        let start = Instant::now();
        let map = GameMap::generate(MapSettings::sized(5, size));
        println!("{size:?}: map in {:.2}s", start.elapsed().as_secs_f32());
        let starts = map.starts.clone();
        let many = size.players() as usize;
        let players = (0..many).map(|i| (format!("P{i}"), Faction::ALL[i % 2], starts[i])).collect();
        let mut m = Match::new(map, TechTree::embedded(), players);
        for who in 0..many as u8 {
            settled(&mut m, who);
            let hub = m.buildings.values().find(|b| b.owner == who).unwrap().at;
            let free: Vec<Hex> = hub.spiral(14).into_iter().filter(|h| m.map.get(*h).is_some_and(|t| t.terrain.buildable()) && !m.occupied.contains_key(h)).collect();
            let kinds = if who % 2 == 0 { ["marine", "tank", "rocketeer"] } else { ["conscript", "heavy_tank", "grenadier"] };
            let ids: Vec<Id> = (0..each).map(|i| m.spawn_unit(who, kinds[i % 3], free[i * 3 % free.len()])).collect();
            let to = starts[(who as usize + 1) % many];
            let _ = m.order(who, &Command::Move { units: ids, to });
        }
        let (mut worst, mut all, mut views, mut bytes, mut n) = (0.0f32, 0.0, 0.0, 0, 0);
        for _ in 0..1200 {
            let t = Instant::now();
            m.advance(STEP);
            let took = t.elapsed().as_secs_f32() * 1000.0;
            (worst, all, n) = (worst.max(took), all + took, n + 1);
            if n % 10 == 0 {
                for who in 0..many as u8 {
                    let t = Instant::now();
                    let msg = pack(&ServerMsg::Update { view: Box::new(m.view(who)), events: m.take_events(who) });
                    views += t.elapsed().as_secs_f32() * 1000.0;
                    bytes += msg.len();
                }
            }
        }
        let told = (n / 10 * many) as f32;
        println!("{size:?}: {} units left, step {:.2} ms, worst {worst:.1} ms, view {:.2} ms and {:.1} kB", m.units.len(), all / n as f32, views / told, bytes as f32 / told / 1000.0);
    }
}
