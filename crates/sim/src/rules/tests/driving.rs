//! Vehicles and boats: turning, reversing, and making way.

use super::*;

/// Lets time go by, and looks at every step: nobody slides sideways, and nobody
/// drives through another. Returns the smallest gap between two middles.
fn watch(m: &mut Match, seconds: f32) -> f32 {
    let mut least = f32::MAX;
    let mut worst = String::new();
    for _ in 0..(seconds / STEP) as usize {
        let before: Vec<(Id, Vec2, f32)> = m.units.values().filter(|u| u.gear.is_some()).map(|u| (u.id, u.at, u.heading)).collect();
        m.advance(STEP);
        if let Ok(t) = std::env::var("TRACE") {
            for i in t.split(',').filter_map(|i| i.parse::<Id>().ok()) {
                let u = &m.units[&i];
                println!("T {:.2} {i} at {},{} path {:?} goal {:?} {:?}", m.time, u.hex.q, u.hex.r, u.path.iter().map(|h| (h.q, h.r)).collect::<Vec<_>>(), u.goal.map(|h| (h.q, h.r)), u.driving);
            }
        }
        for (id, at, heading) in &before {
            let Some(u) = m.units.get(id) else { continue };
            let moved = u.at - *at;
            if moved.length() > 0.01 {
                let off = wrap(yaw(moved) - heading).abs();
                assert!(off < 0.3 || off > PI - 0.3, "{} slides at {off} from where it points: {:?}", u.def, u.driving);
            }
            let most = u.gear.unwrap().turn * STEP * 1.01;
            assert!(wrap(u.heading - heading).abs() <= most, "{} turns too fast", u.def);
        }
        let now: Vec<Vec2> = m.units.values().filter(|u| u.gear.is_some()).map(|u| u.at).collect();
        for (i, a) in now.iter().enumerate() {
            for b in &now[i + 1..] {
                if a.distance(*b) < least {
                    least = a.distance(*b);
                    let who = |p: &Vec2| m.units.values().find(|u| u.at == *p).map(|u| (u.id, &u.def, u.hex, u.path.front(), &u.driving));
                    worst = format!("{:?} {:?}", who(a), who(b));
                }
            }
        }
    }
    println!("nearest {least}: {worst}");
    least
}

use std::f32::consts::PI;

fn go(m: &mut Match, who: u8, units: &[Id], to: Hex) {
    m.order(who, &Command::Move { units: units.to_vec(), to }).unwrap();
}

/// Points towards the east, or away from it.
fn point(m: &mut Match, u: Id, east: bool) {
    m.units.get_mut(&u).unwrap().heading = if east { -PI / 2.0 } else { PI / 2.0 };
}

/// Nothing but a lane one hexagon wide, going east, with water on both sides.
fn lane(m: &mut Match, at: Hex, long: i32) {
    for h in at.spiral(long + 3) {
        let (r, q) = (h.r - at.r, h.q - at.q);
        let _ = q;
        let along = (-long..=long).any(|i| east(at, i) == h);
        if r.abs() <= 3 && !along && h.to_plane().x > east(at, -long).to_plane().x && h.to_plane().x < east(at, long).to_plane().x {
            m.map.get_mut(h).unwrap().terrain = Terrain::Water;
        }
    }
}

fn there(m: &Match, u: Id, to: Hex, near: i32) -> bool {
    let u = &m.units[&u];
    u.path.is_empty() && u.hex.distance(to) <= near
}

#[test]
fn every_vehicle_turns_round_the_way_it_can() {
    let base = TechTree::embedded();
    for def in base.units.iter().filter(|d| d.kind == Kind::Vehicle) {
        let (mut m, at) = arena();
        let u = m.spawn_unit(0, &def.id, at);
        point(&mut m, u, false);
        go(&mut m, 0, &[u], east(at, 6));
        assert!(!m.units[&u].driving.astern, "too far to reverse");
        let mut swerved = 0.0f32;
        for _ in 0..40 {
            watch(&mut m, 0.25);
            swerved = swerved.max((m.units[&u].at - at.to_plane()).y.abs());
        }
        assert!(there(&m, u, east(at, 6), 0), "{}: {:?} {:?}", def.id, m.units[&u].hex, m.units[&u].driving);
        assert!(m.units[&u].at.distance(east(at, 6).to_plane()) < 0.35, "{}", def.id);
        assert!(swerved < 1.5, "{} swings out {swerved}", def.id);
        assert!((swerved < 0.1) == (def.gear.unwrap().on == crate::tech::On::Tracks), "{}: {swerved}", def.id);
    }
}

#[test]
fn heavy_ones_turn_slower() {
    let took = |def: &str| {
        let (mut m, at) = arena();
        let u = m.spawn_unit(0, def, at);
        point(&mut m, u, false);
        go(&mut m, 0, &[u], east(at, 6));
        let mut t = 0.0;
        while wrap(m.units[&u].heading + PI / 2.0).abs() > 0.3 {
            m.advance(STEP);
            t += STEP;
            assert!(t < 9.0);
        }
        t
    };
    let (light, tank, heavy) = (took("gatling_tank"), took("tank"), took("tank_hunter"));
    assert!(light < tank && tank < heavy && heavy > 1.3, "{light} {tank} {heavy}");
}

#[test]
fn boats_turn_in_curves() {
    for def in ["frigate", "destroyer", "carrier", "flak_boat", "submarine", "missile_sub"] {
        let (mut m, at) = arena();
        at.spiral(14).iter().for_each(|h| m.map.get_mut(*h).unwrap().terrain = Terrain::Water);
        let u = m.spawn_unit(0, def, at);
        point(&mut m, u, false);
        go(&mut m, 0, &[u], east(at, 7));
        watch(&mut m, 14.0);
        assert!(there(&m, u, east(at, 7), 0), "{def}: {:?} {:?}", m.units[&u].hex, m.units[&u].driving);
    }
}

#[test]
fn vehicles_reverse_a_short_way_or_when_told() {
    let (mut m, at) = arena();
    let speed = |m: &mut Match, u: Id, to: Hex, back: bool| {
        m.order(0, &if back { Command::Reverse { units: vec![u], to } } else { Command::Move { units: vec![u], to } }).unwrap();
        watch(m, 1.2);
        m.units[&u].driving.pace
    };
    let tank = m.spawn_unit(0, "tank", at);
    point(&mut m, tank, true);
    let ahead = speed(&mut m, tank, east(at, 8), false);
    watch(&mut m, 6.0);
    // Back a little: without turning round, and slower.
    go(&mut m, 0, &[tank], east(at, 6));
    watch(&mut m, 4.0);
    assert!(there(&m, tank, east(at, 6), 0) && wrap(m.units[&tank].heading + PI / 2.0).abs() < 0.2);
    // Far, but told to.
    let back = speed(&mut m, tank, east(at, -4), true);
    assert!((back / ahead - 2.0 / 3.0).abs() < 0.02, "{back} {ahead}");
    watch(&mut m, 10.0);
    assert!(there(&m, tank, east(at, -4), 0) && wrap(m.units[&tank].heading + PI / 2.0).abs() < 0.2);
    // Bikes can't.
    let bike = m.spawn_unit(0, "biker", east(at, 0));
    assert!(m.order(0, &Command::Reverse { units: vec![bike], to: east(at, 2) }).is_err());
    point(&mut m, bike, true);
    go(&mut m, 0, &[bike], east(at, -2));
    assert!(!m.units[&bike].driving.astern);
}

#[test]
fn a_tank_pulls_back_from_a_fight_facing_the_enemy() {
    let (mut m, at) = arena();
    let tank = m.spawn_unit(0, "tank", at);
    let foe = m.spawn_unit(1, "heavy_tank", east(at, 4));
    for u in [tank, foe] {
        m.units.get_mut(&u).unwrap().vitals.health = 1e6;
    }
    point(&mut m, tank, true);
    run(&mut m, 0.3);
    m.order(0, &Command::Attack { units: vec![tank], target: Target::Unit(foe) }).unwrap();
    watch(&mut m, 1.0);
    assert!(m.units[&tank].aim.is_some());
    go(&mut m, 0, &[tank], east(at, -7));
    assert!(m.units[&tank].driving.astern, "it should not turn its back");
}

#[test]
fn two_who_meet_pass_each_other() {
    for (a, b) in [("tank", "tank"), ("apc", "heavy_tank"), ("biker", "tank_hunter"), ("atv", "atv")] {
        let (mut m, at) = arena();
        let (one, two) = (m.spawn_unit(0, a, east(at, -6)), m.spawn_unit(0, b, east(at, 6)));
        point(&mut m, one, true);
        point(&mut m, two, false);
        go(&mut m, 0, &[one], east(at, 6));
        go(&mut m, 0, &[two], east(at, -6));
        let gap = watch(&mut m, 14.0);
        assert!(there(&m, one, east(at, 6), 1) && there(&m, two, east(at, -6), 0), "{a} {b}: {:?} {:?}", m.units[&one].hex, m.units[&two].hex);
        assert!(gap > 1.1, "{a} and {b} came as near as {gap}");
    }
}

#[test]
fn a_parked_one_lets_others_pass_and_returns() {
    let (mut m, at) = arena();
    lane(&mut m, at, 5);
    let parked = m.spawn_unit(0, "tank", east(at, 3));
    let men: Vec<Id> = (0..3).map(|_| m.spawn_unit(0, "marine", east(at, 1))).collect();
    let stood = m.units[&men[0]].at;
    let apc = m.spawn_unit(0, "apc", east(at, -7));
    go(&mut m, 0, &[apc], east(at, 9));
    let gap = watch(&mut m, 25.0);
    assert!(there(&m, apc, east(at, 9), 0), "{:?} {:?}", m.units[&apc].hex, m.units[&apc].driving);
    assert!(there(&m, parked, east(at, 3), 0), "{:?} {:?}", m.units[&parked].hex, m.units[&parked].driving);
    assert!(gap > 1.0, "{gap}");
    assert!(m.units[&men[0]].at.distance(stood) < 0.01, "the men are back as well");
}

#[test]
fn columns_get_through_a_narrow_lane_from_both_sides() {
    let (mut m, at) = arena();
    lane(&mut m, at, 4);
    let kinds = ["tank", "apc", "heavy_tank", "gatling_tank"];
    let west: Vec<Id> = (0..4).map(|i| m.spawn_unit(0, kinds[i as usize], east(at, -7 - i))).collect();
    let right: Vec<Id> = (0..4).map(|i| m.spawn_unit(0, kinds[i as usize], east(at, 7 + i))).collect();
    go(&mut m, 0, &west, east(at, 9));
    go(&mut m, 0, &right, east(at, -9));
    let gap = watch(&mut m, 60.0);
    let state = |ids: &[Id]| ids.iter().map(|i| (m.units[i].hex.q - at.q, m.units[i].path.len())).collect::<Vec<_>>();
    assert!(west.iter().all(|u| there(&m, *u, east(at, 9), 3)) && right.iter().all(|u| there(&m, *u, east(at, -9), 3)), "{:?} {:?}", state(&west), state(&right));
    assert!(gap > 0.95, "{gap}");
}

#[test]
fn enemies_block_the_road_but_can_be_passed() {
    let (mut m, at) = arena();
    let foe = m.spawn_unit(1, "tank", east(at, 4));
    let mine = m.spawn_unit(0, "apc", at);
    stance(&mut m, 1, foe, Stance::CeaseFire);
    go(&mut m, 0, &[mine], east(at, 8));
    let gap = watch(&mut m, 8.0);
    assert!(there(&m, mine, east(at, 8), 0) && gap > 1.1, "{gap}");
    assert_eq!(m.units[&foe].hex, east(at, 4), "it doesn't make way");
    // In a lane there is no way past it.
    let (mut m, at) = arena();
    lane(&mut m, at, 5);
    let foe = m.spawn_unit(1, "tank", at);
    let mine = m.spawn_unit(0, "apc", east(at, -5));
    stance(&mut m, 1, foe, Stance::CeaseFire);
    go(&mut m, 0, &[mine], east(at, 8));
    m.map.get_mut(east(at, 5)).unwrap();
    let gap = watch(&mut m, 5.0);
    assert!(gap > 1.1, "{gap}");
}

/// Forty of all sorts from two sides, through each other and back.
#[test]
fn crowds_arrive_without_driving_through_each_other() {
    let (mut m, at) = arena();
    let kinds = ["tank", "apc", "heavy_tank", "gatling_tank", "atv", "biker", "tank_hunter", "flak_truck", "artillery_tank", "mcv"];
    let block = |m: &mut Match, to: Hex| -> Vec<Id> { to.spiral(2).into_iter().zip(kinds.iter().cycle()).map(|(h, k)| m.spawn_unit(0, k, h)).collect() };
    let (a, b) = (block(&mut m, east(at, -9)), block(&mut m, east(at, 9)));
    let begun = std::time::Instant::now();
    go(&mut m, 0, &a, east(at, 9));
    go(&mut m, 0, &b, east(at, -9));
    let gap = watch(&mut m, 45.0);
    println!("gap {gap}, {} ms for 45 s", begun.elapsed().as_millis());
    let late: Vec<_> = a.iter().map(|u| (u, east(at, 9))).chain(b.iter().map(|u| (u, east(at, -9)))).filter(|(u, to)| !there(&m, **u, *to, 4)).map(|(u, _)| (&m.units[u].def, m.units[u].hex.q - at.q, &m.units[u].driving)).collect();
    assert!(late.is_empty(), "{} late: {late:?}", late.len());
    assert!(gap > 0.9, "{gap}");
}

/// On real ground, with towns, woods and cliffs: everybody to somewhere else, again and again.
#[test]
fn nobody_gets_stuck_on_real_maps() {
    let seeds: Vec<u64> = std::env::var("SEEDS").map_or(vec![3, 11], |s| s.split(',').map(|n| n.parse().unwrap()).collect());
    for seed in seeds {
        let map = GameMap::generate(MapSettings::new(seed));
        let start = map.starts[0];
        let mut m = Match::new(map, TechTree::embedded(), vec![("Ann".into(), Faction::NeoAlliance, start)]);
        let mut rng = ChaCha12Rng::seed_from_u64(seed);
        let land = m.map.reachable(start);
        let near: Vec<Hex> = land.iter().copied().filter(|h| h.distance(start) < 16 && m.map.get(*h).unwrap().terrain != Terrain::House && m.map.can_step(Kind::Vehicle, *h, *h)).collect();
        let kinds = ["tank", "apc", "heavy_tank", "gatling_tank", "atv", "biker", "tank_hunter", "flak_truck"];
        let mut all = vec![];
        for i in 0..32 {
            let h = near[rng.random_range(0..near.len())];
            if m.units.values().all(|u| u.hex != h) {
                all.push(m.spawn_unit(0, kinds[i % kinds.len()], h));
            }
        }
        let (mut gap, mut late, mut sent, mut hugs) = (f32::MAX, 0, 0, 0);
        for _ in 0..8 {
            for group in all.chunks(4) {
                let to = near[rng.random_range(0..near.len())];
                m.order(0, &Command::Move { units: group.to_vec(), to }).ok();
                sent += group.len();
            }
            all.iter().for_each(|u| m.units.get_mut(u).unwrap().vitals.energy = 1e6);
            let mut g = watch(&mut m, 45.0);
            // The way round a cliff can be a long one.
            if all.iter().any(|u| !m.units[u].path.is_empty()) {
                g = g.min(watch(&mut m, 25.0));
            }
            hugs += (g < 0.8) as u32;
            gap = gap.min(g);
            let stuck: Vec<_> = all.iter().filter(|u| !m.units[u].path.is_empty()).map(|u| (u, &m.units[u].def, m.units[u].hex, m.units[u].path.len(), &m.units[u].driving)).collect();
            late += stuck.len();
            if !stuck.is_empty() {
                println!("{stuck:?}");
            }
        }
        println!("SEED {seed}: gap {gap}, {late} of {sent} late, {hugs} rounds too near");
        assert!(late == 0 && gap > 0.8, "seed {seed}: gap {gap}, {late} of {sent} late");
    }
}

#[test]
fn tracks_flatten_forest_and_wheels_dont() {
    let drive = |def: &str| {
        let (mut m, at) = arena();
        for i in 2..=6 {
            m.map.get_mut(east(at, i)).unwrap().terrain = Terrain::Forest;
        }
        // No way round.
        for h in at.spiral(14).into_iter().filter(|h| h.r != at.r) {
            m.map.get_mut(h).unwrap().terrain = Terrain::Water;
        }
        let u = m.spawn_unit(0, def, at);
        point(&mut m, u, true);
        go(&mut m, 0, &[u], east(at, 9));
        let mut inside = vec![];
        for _ in 0..600 {
            m.advance(STEP);
            if (3..=5).any(|i| m.units[&u].hex == east(at, i)) {
                inside.push(m.units[&u].driving.pace);
            }
        }
        assert!(there(&m, u, east(at, 9), 0), "{def}");
        let wood = (2..=6).filter(|i| m.map.get(east(at, *i)).unwrap().terrain == Terrain::Forest).count();
        let speed = TechTree::embedded().unit(def).unwrap().speed * HEX_WIDTH;
        (m, at, u, wood, inside.iter().sum::<f32>() / inside.len() as f32 / speed)
    };
    let (mut m, at, u, wood, pace) = drive("tank");
    assert!(wood == 0 && (0.42..0.55).contains(&pace), "{wood} {pace}");
    assert_eq!(m.view_all().felled.len(), 5);
    m.advance(1.0);
    assert!(!m.view(0).felled.is_empty() && m.view(1).felled.is_empty(), "nobody else has seen it");
    // The next one has a clear road.
    go(&mut m, 0, &[u], east(at, 1));
    m.advance(2.5);
    assert!(m.units[&u].driving.pace > 1.5);
    let (m, _, _, wood, pace) = drive("atv");
    assert!(wood == 5 && m.felled.is_empty() && (0.5..0.65).contains(&pace), "{wood} {pace}");
}
