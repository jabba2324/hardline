//! What high ground is worth, and what cliffs keep out.

use super::*;

/// The arena with a piece of high ground that nobody can get up to, and a tile in
/// the middle of it.
fn mesa() -> (Match, Hex) {
    let (mut m, at) = arena();
    let top = east(at, 4);
    m.map.lift(top.spiral(3));
    (m, top)
}

#[test]
fn one_sees_further_from_high_ground_and_nothing_up_there() {
    let (mut m, top) = mesa();
    let far = m.base.unit("marine").unwrap().sight;
    let man = m.spawn_unit(0, "marine", top);
    run(&mut m, 0.5);
    let sight = m.view(0).sight(&m.map, &m.players[0].tech);
    assert_eq!(sight.tiles(), m.players[0].sight.tiles(), "clients work out the same");
    assert!(sight.sees(east(top, -far - 1)) && !sight.sees(east(top, -far - 2)), "one hex further");
    assert!(!sight.shows(east(top, -far - 1), true), "but not for what flies");

    // From below, only what is down here, and what is in the air.
    m.units.remove(&man);
    m.spawn_unit(0, "marine", east(top, -5));
    let up = m.spawn_unit(1, "marine", east(top, -3));
    let plane = m.spawn_unit(1, "gatling_drone", east(top, -3));
    run(&mut m, 0.5);
    let view = m.view(0);
    assert!(!view.units.iter().any(|u| u.id == up), "hidden behind the edge");
    assert!(view.units.iter().any(|u| u.id == plane), "nothing hides an aircraft");
    // Somebody who flies sees what is up there, and no further than usual.
    let drone = m.spawn_unit(0, "recon_drone", east(top, -6));
    run(&mut m, 0.3);
    assert!(m.view(0).units.iter().any(|u| u.id == up));
    let far = m.base.unit("recon_drone").unwrap().sight;
    m.units.remove(&drone);
    m.spawn_unit(0, "recon_drone", top);
    run(&mut m, 0.3);
    assert!(!m.players[0].sight.sees(east(top, -far - 1)) || far < 5);
}

#[test]
fn guns_reach_further_from_high_ground() {
    let (mut m, top) = mesa();
    let edge = east(top, -3);
    let reach = m.base.unit("tank").unwrap().weapon.as_ref().unwrap().range;
    let low = east(edge, -(reach as i32) - 1);
    let (up, down) = (m.spawn_unit(0, "tank", edge), m.spawn_unit(1, "tank", low));
    // Somebody to see them both.
    m.spawn_unit(0, "recon_drone", east(low, 2));
    m.spawn_unit(1, "recon_drone", east(low, 2));
    for (who, u) in [(0, up), (1, down)] {
        stance(&mut m, who, u, Stance::ReturnFire);
    }
    run(&mut m, 0.5);
    let within = |m: &Match, a: Id, b: Id| {
        let u = &m.units[&a];
        m.within(u.owner, u.at, Target::Unit(b), m.range(u, m.weapons(a).next().unwrap()), u.footing())
    };
    assert!(within(&m, up, down) && !within(&m, down, up));
    attack(&mut m, 0, up, Target::Unit(down));
    let before = m.units[&down].vitals.health;
    let place = m.units[&up].hex;
    run(&mut m, 6.0);
    assert!(m.units.get(&down).is_none_or(|u| u.vitals.health < before), "it fires from where it is");
    assert_eq!(m.units[&up].hex, place);

    // A turret has the same.
    let def = m.base.building("gatling").unwrap().clone();
    let reach = def.weapon.as_ref().unwrap().range;
    m.units.clear();
    let at = east(edge, 1);
    let tiles = check_site(&m.map, &m.occupied, &def, at).unwrap();
    m.spawn_building(0, &def, at, tiles, true);
    let far = m.spawn_unit(1, "atv", east(at, -(reach as i32) - 1));
    m.spawn_unit(0, "recon_drone", east(at, -3));
    run(&mut m, 0.3);
    assert!(m.within(0, at.to_plane(), Target::Unit(far), reach, Some(at)) && !m.within(0, at.to_plane(), Target::Unit(far), reach, None));
}

#[test]
fn only_what_flies_crosses_a_cliff() {
    let (mut m, top) = mesa();
    let from = east(top, -5);
    let (man, jet, drone) = (m.spawn_unit(0, "marine", from), m.spawn_unit(0, "jet", east(from, -1)), m.spawn_unit(0, "gatling_drone", from));
    m.order(0, &Command::Fly { units: vec![jet], on: true }).unwrap();
    run(&mut m, 2.0);
    for u in [man, jet, drone] {
        let _ = m.order(0, &Command::Move { units: vec![u], to: top });
    }
    run(&mut m, 25.0);
    let high = |u: Id| m.map.get(m.units[&u].hex).unwrap().high;
    assert!(high(jet) && high(drone) && !high(man), "{:?}", m.units[&man].hex);
}
