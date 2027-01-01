//! Objectives, tech buildings and the EMP.

use super::*;
use crate::landmark::PostView;

/// The arena with one of each in the middle of it, far enough apart.
fn fair(mode: Mode) -> (Match, Hex) {
    let (mut m, at) = arena();
    m.map.objectives = vec![at, at + Hex::new(0, -12), at + Hex::new(0, 12)];
    m.play_for(mode);
    for (i, what) in Landmark::TECH.into_iter().enumerate() {
        m.add_post(what, east(at, 8 * (i as i32 + 1) - 20));
    }
    (m, at)
}

fn post(m: &Match, what: Landmark) -> PostView {
    m.post_views().into_iter().find(|p| p.what == what).unwrap()
}

fn hand_over(m: &mut Match, who: u8, what: Landmark) -> PostView {
    m.grant(who, post(m, what).id);
    post(m, what)
}

const FIRST: Landmark = Landmark::Objective(0);

#[test]
fn infantry_captures_in_fifteen_seconds_and_it_stays_captured() {
    let (mut m, at) = fair(Mode::Territory);
    let tank = m.spawn_unit(0, "tank", at);
    run(&mut m, 5.0);
    assert!(post(&m, FIRST).taker.is_none(), "a tank can't");
    m.units.remove(&tank);
    let man = m.spawn_unit(0, "marine", at);
    run(&mut m, 13.5);
    let p = post(&m, FIRST);
    assert!(p.owner.is_none() && p.taker == Some(0) && p.progress > 0.8, "{p:?}");
    run(&mut m, 2.5);
    assert_eq!(post(&m, FIRST).owner, Some(0));
    assert!(m.view(1).posts.iter().any(|p| p.owner == Some(0)), "everybody knows");
    assert!(notices(&mut m, 1).iter().any(|n| n.1.contains("captured the Objective Anvil")));
    m.units.remove(&man);
    let before = m.points[0];
    run(&mut m, 10.0);
    assert!((m.points[0] - before - 10.0).abs() < 0.3 && m.points[1] == 0.0, "{:?}", m.points);

    // Somebody who leaves too early has to begin again.
    let man = m.spawn_unit(1, "marine", at);
    run(&mut m, 8.0);
    assert!(post(&m, FIRST).progress > 0.4);
    assert!(notices(&mut m, 0).iter().any(|n| n.0 == Notice::Attack && n.1.contains("is capturing your")));
    m.units.remove(&man);
    run(&mut m, 9.0);
    let p = post(&m, FIRST);
    assert!(p.progress == 0.0 && p.taker.is_none() && p.owner == Some(0));
}

#[test]
fn a_capture_waits_while_there_are_enemies() {
    let (mut m, at) = fair(Mode::Territory);
    let (a, b) = (m.spawn_unit(0, "marine", at), m.spawn_unit(1, "tank", at));
    for (who, u) in [(0, a), (1, b)] {
        stance(&mut m, who, u, Stance::CeaseFire);
    }
    run(&mut m, 4.0);
    let p = post(&m, FIRST);
    assert!(p.contested && p.progress == 0.0);
    m.units.remove(&b);
    run(&mut m, 8.0);
    let half = post(&m, FIRST).progress;
    let b = m.spawn_unit(1, "tank", at);
    stance(&mut m, 1, b, Stance::CeaseFire);
    run(&mut m, 4.0);
    assert!((post(&m, FIRST).progress - half).abs() < 0.03, "it neither goes on nor comes undone");
}

#[test]
fn jet_troopers_have_to_land_first() {
    let (mut m, at) = fair(Mode::Territory);
    let man = m.spawn_unit(0, "jet", at);
    m.order(0, &Command::Fly { units: vec![man], on: true }).unwrap();
    run(&mut m, 3.0);
    assert!(m.units[&man].kind == Kind::Flying && post(&m, FIRST).taker.is_none());
    m.order(0, &Command::Fly { units: vec![man], on: false }).unwrap();
    run(&mut m, 3.0);
    assert_eq!(post(&m, FIRST).taker, Some(0));
}

#[test]
fn enough_points_win_and_allies_count_together() {
    let (mut m, _) = fair(Mode::Territory);
    for who in 0..2 {
        hand_over(&mut m, who, Landmark::Objective(who));
    }
    hand_over(&mut m, 1, Landmark::Objective(2));
    m.points = [480.0, 470.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    run(&mut m, 14.0);
    assert!(m.over.is_none());
    run(&mut m, 2.5);
    assert_eq!(m.over, Some(Some(1)), "{:?}", m.points);
    assert_eq!(m.view(1).outcome, Some(Outcome::Won));

    let mut m = teams::four();
    m.play_for(Mode::Territory);
    hand_over(&mut m, 0, Landmark::Objective(0));
    hand_over(&mut m, 1, Landmark::Objective(1));
    run(&mut m, 5.0);
    assert!((m.points[0] - 10.0).abs() < 0.3);
    // Nobody can take it from an ally.
    let at = post(&m, FIRST).at;
    m.spawn_unit(1, "marine", at);
    run(&mut m, 3.0);
    assert!(post(&m, FIRST).taker.is_none());
    assert!(fair(Mode::Conquest).0.view(0).points.is_empty());
}

#[test]
fn tech_buildings_are_captured_from_beside_them() {
    let (mut m, _) = fair(Mode::Conquest);
    let yard = post(&m, Landmark::ScrapYard);
    let price = |m: &Match, who: usize| m.players[who].tech.unit("tank").unwrap().cost.steel;
    let before = price(&m, 0);
    let boat = |m: &Match| m.players[0].tech.units.iter().find(|u| u.kind == Kind::Boat).unwrap().cost.steel;
    let sea = boat(&m);
    let man = m.spawn_unit(0, "marine", east(yard.at, 2));
    run(&mut m, 16.0);
    assert_eq!(post(&m, Landmark::ScrapYard).owner, Some(0));
    assert!(price(&m, 0) == (before * 0.9).round() && price(&m, 1) == before && boat(&m) == sea);
    m.units.remove(&man);
    m.spawn_unit(1, "marine", east(yard.at, 2));
    run(&mut m, 16.0);
    assert!(price(&m, 0) == before && price(&m, 1) < before);
    // Whoever is out holds nothing.
    m.give_up(1);
    run(&mut m, 0.5);
    assert!(post(&m, Landmark::ScrapYard).owner.is_none());
}

#[test]
fn the_comms_centre_shows_everything_but_what_is_jammed() {
    let (mut m, at) = fair(Mode::Conquest);
    let far = at + Hex::new(0, 15);
    let (tank, jammer) = (m.spawn_unit(1, "tank", at + Hex::new(0, -15)), m.spawn_unit(1, "jammer", far));
    let hidden = m.spawn_unit(1, "tank", far);
    let sees = |m: &Match, id: Id| m.view(0).units.iter().any(|u| u.id == id);
    run(&mut m, 0.5);
    assert!(!sees(&m, tank));
    hand_over(&mut m, 0, Landmark::Comms);
    run(&mut m, 0.5);
    let v = m.view(0);
    assert!(sees(&m, tank) && !sees(&m, hidden) && v.surveyed);
    let sight = v.sight(&m.map, &m.players[0].tech);
    assert!(sight.sees(Hex::from_offset(1, 1)) && !sight.sees(far), "clients work out the same");
    m.units.remove(&jammer);
    run(&mut m, 0.5);
    assert!(sees(&m, hidden));
    hand_over(&mut m, 1, Landmark::Comms);
    run(&mut m, 0.5);
    assert!(!sees(&m, tank));
}

#[test]
fn the_propaganda_centre_halves_the_chance_of_fleeing() {
    let ran = |held: bool| {
        (0..12).map(|luck| {
            let (mut m, at) = fair(Mode::Conquest);
            m.base.morale.chance = 0.6;
            m.luck = ChaCha12Rng::seed_from_u64(luck);
            if held {
                hand_over(&mut m, 0, Landmark::Propaganda);
            }
            let men: Vec<Id> = (0..9).map(|i| m.spawn_unit(0, "marine", east(at, i % 3))).collect();
            for id in &men[..4] {
                let at = m.units[id].hex;
                m.units.remove(id);
                m.shake(0, at, east(at, 9));
            }
            m.units.values().filter(|u| u.fleeing.is_some()).count()
        })
        .sum::<usize>()
    };
    let (without, with) = (ran(false), ran(true));
    assert!(with * 10 < without * 9 && with > 0, "{without} ran, {with} with it");
}

#[test]
fn an_emp_stops_everything_but_soldiers() {
    let (mut m, at) = fair(Mode::Conquest);
    let field = hand_over(&mut m, 0, Landmark::Airfield);
    let bomb = |to: Hex| Command::Strike { at: field.id, to };
    assert!(m.order(0, &bomb(at)).unwrap_err().contains("150 more seconds"), "it has to reload first");
    assert!(m.order(1, &bomb(at)).is_err());
    run(&mut m, 151.0);
    assert!(notices(&mut m, 0).iter().any(|n| n.1.contains("stealth bomber is ready")));

    let to = at + Hex::new(0, 8);
    let put = |m: &mut Match, who: u8, def: &str, i: i32| m.spawn_unit(who, def, east(to, i));
    let (tank, own, plane) = (put(&mut m, 1, "tank", 0), put(&mut m, 0, "tank", 2), put(&mut m, 1, "drone", 1));
    let (man, mech, far) = (put(&mut m, 1, "marine", -1), put(&mut m, 1, "mech", -2), put(&mut m, 1, "tank", 9));
    let all = [(1, tank), (0, own), (1, man), (1, mech), (1, far)];
    for (who, u) in all {
        stance(&mut m, who, u, Stance::CeaseFire);
    }
    let said = m.order(0, &bomb(to)).unwrap();
    assert!(said.text.contains("on its way"), "{said:?}");
    assert!(notices(&mut m, 1).iter().any(|n| n.0 == Notice::Attack && n.1.contains("stealth bomber")));
    assert!(m.order(0, &bomb(to)).is_err(), "it has gone");
    run(&mut m, 6.5);
    assert!(!m.units.contains_key(&plane), "aircraft crash");
    for (who, u) in all {
        m.order(who, &Command::Move { units: vec![u], to: m.units[&u].hex + Hex::new(0, 4) }).unwrap();
    }
    let was: BTreeMap<Id, Vec2> = m.units.iter().map(|(id, u)| (*id, u.at)).collect();
    run(&mut m, 6.0);
    let moved = |m: &Match, u: Id| m.units[&u].at.distance(was[&u]) > 1.0;
    assert!(!moved(&m, tank) && !moved(&m, own) && !moved(&m, mech));
    assert!(moved(&m, man) && moved(&m, far));
    assert!(m.view(1).units.iter().find(|u| u.id == tank).unwrap().stunned);
    run(&mut m, 26.0);
    assert!(moved(&m, tank) && moved(&m, mech), "after thirty seconds they go on");
}

#[test]
fn an_emp_stops_a_base() {
    let (mut m, _) = fair(Mode::Conquest);
    let hub = m.buildings.values().find(|b| b.owner == 1 && b.node.hub).unwrap();
    let (id, at, health) = (hub.id, hub.at, hub.health);
    let free = (4..).flat_map(|r| at.ring(r)).find(|h| !m.occupied.contains_key(h) && m.map.get(*h).is_some_and(|t| t.terrain.buildable())).unwrap();
    let turret = m.put_up(1, "gatling", free).unwrap();
    for _ in 0..90 {
        run(&mut m, 1.0);
        if m.buildings[&turret].online {
            break;
        }
    }
    m.order(1, &Command::Make { at: id, item: "drone".into() }).unwrap();
    run(&mut m, 0.5);
    assert!(m.buildings[&turret].online);
    let how = m.base.landmarks.airfield;
    m.stun(at.to_plane(), &how);
    run(&mut m, 1.0);
    let done = m.buildings[&id].progress;
    let energy = m.players[1].economy.stock.energy;
    run(&mut m, 20.0);
    let b = &m.buildings[&id];
    assert!(b.progress == done && b.health == health && b.stun > 0.0, "{} {done}", b.progress);
    assert!(m.players[1].economy.stock.energy <= energy && !m.buildings[&turret].online);
    run(&mut m, 12.0);
    assert!(m.buildings[&turret].online && m.buildings[&id].online);
    assert!(m.buildings[&id].progress > done || m.buildings[&id].queue.is_empty());
}

#[test]
fn every_map_has_room_for_them() {
    use crate::map::Size;
    let check = |seed: u64, size: Size| {
        let map = GameMap::generate(MapSettings::sized(seed, size));
        let want = if size == Size::Small { 2 } else { 4 };
        assert!(map.objectives.len() == 3 && map.landmarks.len() == want, "seed {seed} {size:?}: {:?} {:?}", map.objectives, map.landmarks);
        let open: HashSet<Hex> = map.reachable(map.start()).into_iter().collect();
        for h in map.objectives.iter().chain(&map.starts) {
            assert!(open.contains(h), "seed {seed} {size:?}: no way to {h:?}");
        }
        for (what, at) in &map.landmarks {
            assert!(at.ring(2).iter().filter(|h| open.contains(h)).count() >= 5, "seed {seed} {size:?}: no way to {what:?}");
            assert!(at.spiral(1).iter().all(|h| map.get(*h).unwrap().terrain == Terrain::Landmark));
        }
        // How much shorter the ways to all of them are from one start than from another.
        let sum = |s: &Hex| map.objectives.iter().map(|h| s.distance(*h)).sum::<i32>() / 3;
        let sums: Vec<i32> = map.starts[..2].iter().map(sum).collect();
        sums.iter().max().unwrap() - sums.iter().min().unwrap()
    };
    let worst: Vec<i32> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..4).map(|part| s.spawn(move || (0..15).map(|i| {
            if i % 5 == 0 { check(i * 4 + part, Size::Medium); check(i * 4 + part, Size::Large); }
            check(i * 4 + part, Size::Small)
        }).collect::<Vec<_>>())).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    let fair = worst.iter().filter(|w| **w <= 9).count();
    println!("{worst:?}");
    assert!(fair * 10 >= worst.len() * 8, "{worst:?}");
}

#[test]
#[ignore]
fn show_places() {
    for seed in 0..14 {
        let t = std::time::Instant::now();
        let map = GameMap::generate(MapSettings::new(seed));
        let t = t.elapsed().as_millis();
        let far = |h: &Hex| map.starts.iter().map(|s| s.distance(*h)).collect::<Vec<_>>();
        println!("{seed}: {t} ms, {} starts, {:?}, tech {:?}", map.starts.len(), map.objectives.iter().map(far).collect::<Vec<_>>(), map.landmarks.iter().map(|l| far(&l.1)).collect::<Vec<_>>());
    }
}
