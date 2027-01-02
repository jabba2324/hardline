//! Kills, and what they are good for.

use super::*;

/// The arena with a tank in it that has so many kills.
fn with_kills(kills: u32) -> (Match, Id, Hex) {
    let (mut m, at) = arena();
    let tank = m.spawn_unit(0, "tank", at);
    (0..kills).for_each(|_| m.credit(Target::Unit(tank)));
    (m, tank, at)
}

fn finish(m: &mut Match, by: Id, target: Target) {
    m.hurt(&Shot { left: 0.0, owner: 0, by: Target::Unit(by), from: Hex::new(0, 0), target, damage: 1e9, round: Round::Shell, spot: Vec2::ZERO, splash: None });
}

#[test]
fn ten_kills_make_a_veteran() {
    let (mut m, tank, at) = with_kills(9);
    assert_eq!((m.units[&tank].kills, m.units[&tank].level), (9, 0));
    let own = m.spawn_unit(0, "marine", east(at, 3));
    finish(&mut m, tank, Target::Unit(own));
    assert_eq!(m.units[&tank].kills, 9, "one's own don't count");
    let foe = m.spawn_unit(1, "marine", east(at, 3));
    finish(&mut m, tank, Target::Unit(foe));
    assert_eq!((m.units[&tank].kills, m.units[&tank].level), (10, 1));
    let told = m.players[0].events.iter().any(|e| matches!(e, Event::Notice { kind: Notice::Promoted, text } if text.contains("level 1")));
    assert!(told);
    run(&mut m, 0.1);
    let seen = m.view(0).units.iter().find(|u| u.id == tank).map(|u| (u.level, u.own.as_ref().unwrap().kills));
    assert_eq!(seen, Some((1, 10)));
}

#[test]
fn buildings_count_and_walls_do_not() {
    let (mut m, tank, _) = with_kills(0);
    let hub = *m.buildings.iter().find(|(_, b)| b.owner == 1).unwrap().0;
    m.buildings.get_mut(&hub).unwrap().wall = true;
    finish(&mut m, tank, Target::Building(hub));
    assert_eq!(m.units[&tank].kills, 0);
    let (mut m, tank, _) = with_kills(0);
    let hub = *m.buildings.iter().find(|(_, b)| b.owner == 1).unwrap().0;
    finish(&mut m, tank, Target::Building(hub));
    assert_eq!(m.units[&tank].kills, 1);
}

#[test]
fn infantry_on_board_scores_for_itself() {
    let (mut m, at) = arena();
    let apc = m.spawn_unit(0, "apc", at);
    let man = m.spawn_unit(0, "marine", at);
    let man = m.units.remove(&man).unwrap();
    let id = man.id;
    m.units.get_mut(&apc).unwrap().cargo.push(man);
    let foe = m.spawn_unit(1, "marine", east(at, 2));
    finish(&mut m, id, Target::Unit(foe));
    assert_eq!((m.units[&apc].kills, m.units[&apc].cargo[0].kills), (0, 1));
    assert_eq!(m.carrier(Target::Unit(id)), Target::Unit(apc), "whoever shoots back hits the vehicle");
}

#[test]
fn drones_score_for_their_ship_and_builders_for_nobody() {
    let (mut m, at) = arena();
    let ship = m.spawn_unit(0, "carrier", at);
    let drone = m.spawn_unit(0, "drone", at);
    m.credit(Target::Unit(drone));
    assert_eq!(m.units[&drone].kills, 0);
    m.units.get_mut(&drone).unwrap().home = Some(ship);
    m.credit(Target::Unit(drone));
    assert_eq!(m.units[&ship].kills, 1);
}

#[test]
fn each_level_is_good_for_something() {
    let speed = |kills| {
        let (m, tank, _) = with_kills(kills);
        m.units[&tank].top(&m.base.veterans)
    };
    assert!((speed(10) / speed(0) - 1.1).abs() < 1e-4 && speed(30) == speed(10));
    let damage = |kills| {
        let (mut m, tank, at) = with_kills(kills);
        let arms = m.base.unit("tank").unwrap().weapon.clone().unwrap();
        let foe = m.spawn_unit(1, "tank", east(at, 2));
        m.shoot(Target::Unit(tank), 0, at.to_plane(), Target::Unit(foe), east(at, 2).to_plane(), &arms);
        m.shots[0].damage
    };
    assert_eq!(damage(10), damage(0));
    assert!((damage(20) / damage(0) - 1.15).abs() < 1e-4);
}

#[test]
fn the_best_heal_half_of_it_by_themselves() {
    let health = |kills, seconds| {
        let (mut m, tank, _) = with_kills(kills);
        let full = m.units[&tank].vitals.health;
        m.hurt(&Shot { left: 0.0, owner: 1, by: Target::Ground(Hex::new(0, 0)), from: Hex::new(0, 0), target: Target::Unit(tank), damage: full * 0.8, round: Round::Shell, spot: Vec2::ZERO, splash: None });
        run(&mut m, seconds);
        m.units[&tank].vitals.health / full
    };
    assert!((health(29, 60.0) - 0.2).abs() < 1e-3, "not yet");
    assert!((health(30, 9.0) - 0.2).abs() < 1e-3, "not right after a hit");
    assert!((health(30, 60.0) - 0.5).abs() < 1e-3);
}
