//! Dogs, bears, stingrays and krakens.

use super::*;

/// The arena with so much of its middle under water.
fn lake(r: i32) -> (Match, Hex) {
    let (mut m, at) = arena();
    for h in at.spiral(r) {
        m.map.flood(h);
    }
    (m, at)
}

fn alive(m: &Match, id: Id) -> bool {
    m.units.contains_key(&id)
}

#[test]
fn a_dog_runs_down_a_soldier_and_kills_with_one_bite() {
    let (mut m, at) = arena();
    let dog = m.spawn_unit(0, "dog", at);
    let man = m.spawn_unit(1, "conscript", east(at, 4));
    stance(&mut m, 1, man, Stance::CeaseFire);
    run(&mut m, 0.3);
    attack(&mut m, 0, dog, Target::Unit(man));
    run(&mut m, 4.0);
    assert!(!alive(&m, man) && alive(&m, dog));
    let u = &m.units[&dog];
    assert!(u.vitals.ammo.is_none() && u.vitals.energy < 90.0 && u.kills == 1);
}

#[test]
fn a_dog_goes_for_infantry_near_it_and_leaves_tanks_alone() {
    let (mut m, at) = arena();
    let dog = m.spawn_unit(0, "dog", at);
    let tank = m.spawn_unit(1, "tank", east(at, 2));
    let man = m.spawn_unit(1, "conscript", east(at, -5));
    for id in [tank, man] {
        stance(&mut m, 1, id, Stance::CeaseFire);
    }
    stance(&mut m, 0, dog, Stance::Attack);
    let full = m.units[&tank].vitals.health;
    run(&mut m, 6.0);
    assert!(!alive(&m, man), "it smells him from there");
    assert_eq!(m.units[&tank].vitals.health, full);
    assert!(m.order(0, &Command::Attack { units: vec![dog], target: Target::Unit(tank) }).is_err());
}

#[test]
fn heavy_infantry_takes_more_than_one_bite() {
    let (mut m, at) = arena();
    let dog = m.spawn_unit(0, "dog", at);
    let cyborg = m.spawn_unit(1, "cyborg", east(at, 1));
    stance(&mut m, 1, cyborg, Stance::CeaseFire);
    run(&mut m, 0.3);
    attack(&mut m, 0, dog, Target::Unit(cyborg));
    let full = m.units[&cyborg].vitals.health;
    run(&mut m, 2.0);
    let left = m.units[&cyborg].vitals.health;
    assert!(left < full && left > full * 0.5, "{left} of {full}");
}

#[test]
fn a_bear_tears_a_tank_apart() {
    let (mut m, at) = arena();
    let bear = m.spawn_unit(0, "bear", at);
    let tank = m.spawn_unit(1, "tank", east(at, 3));
    stance(&mut m, 1, tank, Stance::CeaseFire);
    run(&mut m, 0.3);
    attack(&mut m, 0, bear, Target::Unit(tank));
    run(&mut m, 30.0);
    assert!(!alive(&m, tank) && alive(&m, bear));
}

#[test]
fn animals_capture_nothing_and_mind_no_emp() {
    let (mut m, at) = arena();
    let bear = m.spawn_unit(0, "bear", at);
    let dog = m.spawn_unit(0, "dog", east(at, 1));
    let tank = m.spawn_unit(0, "tank", east(at, 2));
    let how = m.base.landmarks.airfield;
    m.stun(at.to_plane(), &how);
    assert!(m.units[&tank].stunned() && !m.units[&bear].stunned() && !m.units[&dog].stunned());
}

#[test]
fn a_stingray_finds_submarines_and_stings_swimmers() {
    let (mut m, at) = lake(14);
    let ray = m.spawn_unit(0, "stingray", at);
    let sub = m.spawn_unit(1, "submarine", east(at, 11));
    let man = m.spawn_unit(1, "scuba", east(at, 4));
    for id in [sub, man] {
        stance(&mut m, 1, id, Stance::CeaseFire);
    }
    run(&mut m, 0.6);
    assert!(m.view(0).units.iter().any(|u| u.id == sub), "heard from far away");
    assert!(!m.view(1).units.iter().any(|u| u.id == ray), "and nobody knows that it is there");
    assert!(m.order(0, &Command::Attack { units: vec![ray], target: Target::Unit(sub) }).is_err());
    attack(&mut m, 0, ray, Target::Unit(man));
    run(&mut m, 5.0);
    assert!(!alive(&m, man));
}

#[test]
fn a_kraken_crushes_ships_and_submarines() {
    for def in ["frigate", "submarine"] {
        let (mut m, at) = lake(9);
        let kraken = m.spawn_unit(0, "kraken", at);
        let ship = m.spawn_unit(1, def, east(at, 4));
        stance(&mut m, 1, ship, Stance::CeaseFire);
        run(&mut m, 0.6);
        attack(&mut m, 0, kraken, Target::Unit(ship));
        run(&mut m, 20.0);
        assert!(!alive(&m, ship), "{def}");
    }
}
