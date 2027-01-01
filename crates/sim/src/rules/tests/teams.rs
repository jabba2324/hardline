//! Allies, and what becomes of those who are out.

use super::*;
use crate::map::Size;

/// Four players, the first two against the others, each with a hub.
pub(super) fn four() -> Match {
    let map = GameMap::generate(MapSettings::sized(5, Size::Medium));
    let starts = map.starts.clone();
    let side = [Faction::NeoAlliance, Faction::StarFederation];
    let players = (0..4).map(|i| (["Ann", "Bob", "Cid", "Dot"][i].to_string(), side[i % 2], starts[i])).collect();
    let mut m = Match::new(map, TechTree::embedded(), players);
    m.team_up(&[0, 0, 1, 1]);
    for who in 0..4 {
        let unit = unit(&m, who, "mcv");
        m.order(who, &Command::Deploy { unit }).unwrap();
    }
    m.advance(8.0);
    m
}

fn hub(m: &Match, who: u8) -> Hex {
    m.buildings.values().find(|b| b.owner == who && b.node.hub).unwrap().at
}

/// Somewhere free near there, away from buildings.
fn beside(m: &Match, at: Hex, far: i32) -> Hex {
    let free = |h: &Hex| m.map.get(*h).is_some_and(|t| t.terrain.buildable()) && !m.occupied.contains_key(h) && m.units.values().all(|u| u.hex != *h);
    (far..30).flat_map(|r| at.ring(r)).find(free).unwrap()
}

#[test]
fn allies_see_for_each_other_and_share_nothing_else() {
    let mut m = four();
    let at = hub(&m, 2);
    assert!(m.view(0).buildings.iter().all(|b| b.owner < 2), "nothing of the enemy's in sight yet");
    let scout = m.spawn_unit(1, "biker", beside(&m, at, 4));
    m.look_around();
    for who in [0, 1] {
        assert!(m.view(who).buildings.iter().any(|b| b.owner == 2), "player {who} sees what the scout sees");
    }
    let v = m.view(0);
    let theirs = v.units.iter().find(|u| u.id == scout).unwrap();
    assert!(theirs.own.is_none(), "what an ally's units are told is their business");
    assert!(v.sight(&m.map, &m.players[0].tech).sees(at), "clients work out the same");
    assert!(m.order(0, &Command::Move { units: vec![scout], to: at }).is_err());
    let hub = v.buildings.iter().find(|b| b.owner == 1).unwrap();
    assert!(hub.work.is_none());
    assert!(v.allied(0, 1) && !v.allied(1, 2) && v.teams() && v.names(0) == "Ann and Bob");
    assert!(!m.players[0].events.iter().any(|e| matches!(e, Event::Notice { kind: Notice::Spotted, text } if text.contains("36") && text.contains("Bob"))));
}

#[test]
fn nobody_shoots_at_allies() {
    let mut m = four();
    let at = beside(&m, hub(&m, 0), 6);
    let tank = m.spawn_unit(0, "tank", at);
    let friend = m.spawn_unit(1, "heavy_tank", beside(&m, at, 2));
    m.look_around();
    let (a, b) = (m.units[&tank].vitals.health, m.units[&friend].vitals.health);
    assert!(m.order(0, &Command::Attack { units: vec![tank], target: Target::Unit(friend) }).unwrap_err().contains("your side"));
    m.advance(10.0);
    assert_eq!((m.units[&tank].vitals.health, m.units[&friend].vitals.health), (a, b));
    assert!(m.players[0].events.iter().all(|e| !matches!(e, Event::Notice { kind: Notice::Spotted, .. })), "allies are no news");
    // An enemy there is another matter.
    let foe = m.spawn_unit(2, "tank", beside(&m, at, 3));
    m.look_around();
    for (who, id) in [(0, tank), (1, friend)] {
        m.order(who, &Command::Attack { units: vec![id], target: Target::Unit(foe) }).unwrap();
    }
    run(&mut m, 30.0);
    assert!(!m.units.contains_key(&foe), "two against one");
}

#[test]
fn walls_open_for_allies() {
    let mut m = four();
    m.map.flatten_all();
    let at = hub(&m, 0) + Hex::new(8, 0);
    let wall = m.put_up(0, "wall", at).unwrap();
    m.buildings.get_mut(&wall).unwrap().site = None;
    for (who, open) in [(0, true), (1, true), (2, false)] {
        assert_eq!(!m.blocked(who, Kind::Vehicle).contains(&at), open, "player {who}");
    }
}

#[test]
fn who_loses_the_last_hub_loses_everything_and_the_team_plays_on() {
    let mut m = four();
    m.watched = true;
    let at = beside(&m, hub(&m, 0), 6);
    for def in ["marine", "tank"] {
        m.spawn_unit(0, def, beside(&m, at, 1));
    }
    let hub = m.buildings.values().find(|b| b.owner == 0 && b.node.hub).unwrap().id;
    m.hurt(&Shot { left: 0.0, owner: 2, by: Target::Unit(0), from: at, target: Target::Building(hub), damage: ALL, round: Round::Shell, spot: at.to_plane(), splash: None });
    m.advance(1.0);
    assert!(m.players[0].out && m.over.is_none());
    assert!(m.units.values().any(|u| u.owner == 0), "not all at once");
    m.advance(6.0);
    assert!(m.units.values().all(|u| u.owner != 0) && m.buildings.values().all(|b| b.owner != 0), "everything has blown up");
    assert!(m.view(0).buildings.iter().any(|b| b.owner == 1) && m.view(0).buildings.iter().all(|b| b.owner < 2), "sees what the ally sees, and no more");
    assert!(m.order(0, &Command::Surrender).is_err());

    // The other one gives up as well: that is the whole team.
    m.order(1, &Command::Surrender).unwrap();
    assert_eq!(m.over, Some(Some(1)));
    assert_eq!([0, 1, 2, 3].map(|w| m.view(w).outcome.unwrap()), [Outcome::Lost, Outcome::Lost, Outcome::Won, Outcome::Won]);
    assert!(m.take_record().iter().any(|e| matches!(e, Event::Notice { text, .. } if text == "Cid and Dot won the match")));
    m.advance(4.0);
    assert!(m.buildings.values().all(|b| b.owner > 1), "that still blows up when it is over");
}

#[test]
fn everybody_for_themselves_goes_on_until_one_is_left() {
    let mut m = four();
    m.team_up(&[0, 1, 2, 3]);
    m.order(1, &Command::Surrender).unwrap();
    m.advance(6.0);
    assert!(m.over.is_none() && m.view(1).revealed, "who is out sees everything");
    m.order(3, &Command::Surrender).unwrap();
    assert!(m.over.is_none());
    m.order(0, &Command::Surrender).unwrap();
    assert_eq!(m.over, Some(Some(2)));
}
