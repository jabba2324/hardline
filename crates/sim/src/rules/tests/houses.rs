//! Houses that come down.

use super::*;

/// The arena with a house in it, which takes so much.
fn village() -> (Match, Hex, f32) {
    let (mut m, at) = arena();
    m.map.house(at);
    let health = m.map.house_kind(at).unwrap().health;
    (m, at, health)
}

#[test]
fn tanks_shoot_a_house_down_when_told_to() {
    let (mut m, at, _) = village();
    let tank = m.spawn_unit(0, "tank", east(at, -4));
    stance(&mut m, 0, tank, Stance::Attack);
    run(&mut m, 5.0);
    assert!(m.shelled.is_empty(), "nobody shoots at an empty house unasked");
    attack(&mut m, 0, tank, Target::Ground(at));
    run(&mut m, 8.0);
    let left = m.view(0).battered;
    assert!(left.len() == 1 && left[0].0 == at && (1..100).contains(&left[0].1), "{left:?}");
    m.units.get_mut(&tank).unwrap().vitals.ammo = Some(60);
    run(&mut m, 90.0);
    assert_eq!(m.map.get(at).unwrap().terrain, Terrain::Ruin);
    assert_eq!((m.view(0).ruined, m.view(0).battered), (vec![at], vec![]));
    assert!(m.units[&tank].attack.is_none(), "it stops when there is nothing left of it");
    assert!(m.view(1).ruined.is_empty(), "nobody else has seen it");
    assert!(m.map.can_step(Kind::Infantry, east(at, -1), at) && !m.map.can_step(Kind::Vehicle, east(at, -1), at));
}

#[test]
fn a_house_comes_down_on_those_inside() {
    let (mut m, at, health) = village();
    let man = m.spawn_unit(0, "marine", at);
    let weak = m.spawn_unit(0, "marine", at);
    m.units.get_mut(&weak).unwrap().vitals.health = 20.0;
    run(&mut m, 0.2);
    let full = m.units[&man].vitals.health;
    let by = m.spawn_unit(1, "tank", east(at, 9));
    let hit = |m: &mut Match, damage: f32| m.hurt(&Shot { left: 0.0, owner: 1, by: Target::Unit(by), from: east(at, 9), target: Target::Ground(at), damage, round: Round::Shell, spot: at.to_plane(), splash: None });
    hit(&mut m, health - 1.0);
    assert!(m.map.is_house(at) && m.units[&man].vitals.health == full);
    hit(&mut m, 2.0);
    assert!(!m.map.is_house(at) && !m.units.contains_key(&weak));
    let left = m.units[&man].vitals.health / full;
    assert!((left - (1.0 - m.base.collapse)).abs() < 0.01, "{left}");
    assert!(m.in_cover(&m.units[&man]), "a ruin is cover, too");
    // Now somebody else can come in as well.
    assert!(m.held().is_empty());
}

#[test]
fn shells_meant_for_those_inside_hit_the_house_as_well() {
    let (mut m, at, _) = village();
    m.spawn_unit(0, "marine", at);
    let gun = m.spawn_unit(1, "artillery_tank", east(at, -9));
    m.spawn_unit(1, "recon_drone", east(at, -2));
    run(&mut m, 0.3);
    let man = unit(&m, 0, "marine");
    attack(&mut m, 1, gun, Target::Unit(man));
    run(&mut m, 12.0);
    assert!(!m.shelled.is_empty() || !m.map.is_house(at));
}
