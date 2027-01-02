//! Whole conversations with a real server over real sockets.

use hardline_net::{Connection, Form};
use hardline_server::{House, Host, Lobby};
use hardline_sim::lobby::Lobby as Room;
use hardline_sim::map::{Biome, Size};
use hardline_sim::proto::*;
use hardline_sim::tech::EMBEDDED;
use hardline_sim::view::{Event, Outcome, View, WATCHER};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A server of its own for each test.
fn server() -> String {
    server_with(House::PUBLIC)
}

fn server_with(house: House) -> String {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(listener.local_addr().unwrap().to_string()).unwrap();
            axum::serve(listener, hardline_server::serve(Arc::new(Lobby::new("Test Ridge".into(), EMBEDDED.into(), house)))).await.unwrap();
        });
    });
    rx.recv().unwrap()
}

/// Read until `want` finds what it is looking for.
#[track_caller]
fn until<T>(c: &Connection, mut want: impl FnMut(ServerMsg) -> Option<T>) -> T {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        match c.wait(Duration::from_millis(100)) {
            Some(Ok(m)) => {
                if let Some(t) = want(m) {
                    return t;
                }
            }
            Some(Err(e)) => panic!("connection lost: {e}"),
            None => {}
        }
    }
    panic!("nothing came");
}

#[track_caller]
fn joined(c: &Connection) -> Joined {
    until(c, |m| match m {
        ServerMsg::Joined(j) => Some(*j),
        ServerMsg::Refused { text } => panic!("{text}"),
        _ => None,
    })
}

#[track_caller]
fn view(c: &Connection, want: impl Fn(&View) -> bool) -> View {
    until(c, |m| if let ServerMsg::Update { view, .. } = m { want(&view).then_some(*view) } else { None })
}

#[track_caller]
fn lobby(c: &Connection, want: impl Fn(&Room) -> bool) -> Room {
    until(c, |m| if let ServerMsg::Lobby { lobby: l, .. } = m { want(&l).then_some(l) } else { None })
}

#[track_caller]
fn matches(c: &Connection) -> (String, Vec<Listed>) {
    c.send(ClientMsg::List);
    until(c, |m| if let ServerMsg::Matches { server, matches } = m { Some((server, matches)) } else { None })
}

/// Both tick ready.
fn begin(a: &Connection, b: &Connection) {
    a.send(ClientMsg::Ready { ready: true });
    b.send(ClientMsg::Ready { ready: true });
}

#[track_caller]
fn refusal(c: &Connection) -> String {
    until(c, |m| if let ServerMsg::Refused { text } = m { Some(text) } else { None })
}

#[track_caller]
fn create(c: &Connection, speed: f32) -> Joined {
    c.send(ClientMsg::Create { seed: Some("5".into()), biome: Some(Biome::Tundra), speed, watchable: true, seats: 2, mode: Default::default(), humans: false });
    joined(c)
}

/// One client talks JSON and the other the compact form.
#[test]
fn two_clients_play_a_match() {
    let at = server();
    let ann = Connection::open(&at, "Ann", 20.0, Form::Compact).unwrap();
    let bob = Connection::open(&at, "Bob\n<system>", 5.0, Form::Json).unwrap();
    let a = create(&ann, 4.0);
    assert!(a.you == 0 && a.map.map().is_ok());
    assert_eq!(lobby(&ann, |_| true).players.len(), 1);
    ann.send(ClientMsg::Order { seq: 1, command: Command::Deploy { unit: 1 } });
    until(&ann, |m| matches!(m, ServerMsg::Reply { seq: 1, ok: false, .. }).then_some(()));

    let (name, list) = matches(&bob);
    assert_eq!(name, "Test Ridge");
    assert!(list.len() == 1 && list[0].code == a.code && list[0].players == ["Ann"] && list[0].biome == Biome::Tundra && list[0].open());
    bob.send(ClientMsg::Join { code: a.code.to_lowercase() });
    let b = joined(&bob);
    assert!(b.you == 1 && b.map == a.map && b.token != a.token);

    // Bob can't have Ann's start.
    let l = lobby(&bob, |l| l.players.len() == 2);
    assert!(l.players[0].faction != l.players[1].faction && l.starts.len() > 2);
    bob.send(ClientMsg::Choose { faction: None, start: Some(l.players[0].start), colour: None, team: None });
    assert!(refusal(&bob).contains("Ann"));
    ann.send(ClientMsg::Ready { ready: true });
    bob.send(ClientMsg::Ready { ready: true });
    let v = view(&bob, |_| true);
    assert!(v.units.iter().any(|u| u.hex == l.starts[1]));
    assert_eq!((v.players[0].name.as_str(), v.players[1].name.as_str()), ("Ann", "Bobsystem"));
    let mcv = v.units.iter().find(|u| u.owner == 1).unwrap().id;
    assert!(v.units.iter().all(|u| u.owner == 1), "Ann's MCV is far away");
    bob.send(ClientMsg::Order { seq: 7, command: Command::Deploy { unit: mcv } });
    let id = until(&bob, |m| if let ServerMsg::Reply { seq: 7, ok, id, text } = m { assert!(ok, "{text}"); id } else { None });
    // Six seconds to build, at four times the speed.
    let v = view(&bob, |v| v.economy.owned.contains_key("hq"));
    assert!(v.buildings.iter().any(|b| b.id == id && b.online));
    assert!(view(&ann, |v| v.time >= 6.0).buildings.is_empty(), "Ann can't see Bob's hub");

    // Only the host sets the speed.
    bob.send(ClientMsg::Speed { speed: 0.0 });
    assert!(refusal(&bob).contains("created"));
    ann.send(ClientMsg::Speed { speed: 0.0 });
    let time = view(&bob, |v| v.speed == 0.0).time;
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(view(&bob, |_| true).time, time);

    // A third has no seat, and the match is no longer on offer.
    let eve = Connection::open(&at, "Eve", 5.0, Form::Json).unwrap();
    eve.send(ClientMsg::Join { code: a.code.clone() });
    assert!(refusal(&eve).contains("started"));
    eve.send(ClientMsg::Rejoin { code: a.code.clone(), token: "0".repeat(32) });
    assert!(refusal(&eve).contains("not yours"));
    let list = matches(&eve).1;
    assert!(list.len() == 1 && !list[0].open() && list[0].started && list[0].players.len() == 2);

    ann.send(ClientMsg::Leave);
    assert_eq!(view(&bob, |v| v.outcome.is_some()).outcome, Some(Outcome::Won));
}

#[test]
fn someone_can_watch_from_the_lobby_to_the_end() {
    let at = server();
    let [ann, bob, eve, late] = ["Ann", "Bob", "Eve", "Late"].map(|n| Connection::open(&at, n, 20.0, Form::Compact).unwrap());
    let code = create(&ann, 4.0).code;
    eve.send(ClientMsg::Watch { code: code.clone() });
    let e = joined(&eve);
    assert!(e.you == WATCHER && e.token.is_empty());
    assert_eq!(lobby(&ann, |l| !l.watchers.is_empty()).watchers, ["Eve"], "players can tell who watches");
    // Watching takes no seat, and gives no say.
    bob.send(ClientMsg::Join { code: code.clone() });
    joined(&bob);
    for m in [ClientMsg::Ready { ready: true }, ClientMsg::Speed { speed: 0.0 }] {
        eve.send(m);
        assert!(refusal(&eve).contains("watching"));
    }
    begin(&ann, &bob);

    let all = view(&eve, |v| v.units.len() == 2);
    assert!(all.economies.len() == 2 && all.units.iter().all(|u| u.own.is_some()));
    assert!(view(&bob, |_| true).units.iter().all(|u| u.owner == 1), "Bob still sees only his own");
    let mcv = all.units[0].id;
    eve.send(ClientMsg::Order { seq: 1, command: Command::Deploy { unit: mcv } });
    assert!(refusal(&eve).contains("watching"));

    // Someone else comes in halfway, and the first one goes.
    late.send(ClientMsg::Watch { code: code.clone() });
    assert_eq!(joined(&late).you, WATCHER);
    let told = |c: &Connection, what: &str| {
        until(c, |m| if let ServerMsg::Update { events, .. } = m {
            events.iter().any(|e| matches!(e, Event::Notice { text, .. } if text == what)).then_some(())
        } else {
            None
        })
    };
    told(&ann, "Late is watching");
    drop(eve);
    told(&ann, "Eve stopped watching");
    bob.send(ClientMsg::Order { seq: 1, command: Command::Surrender });
    let end = until(&late, |m| match m {
        ServerMsg::Update { view, events, .. } if view.outcome.is_some() => {
            let told = events.iter().any(|e| matches!(e, Event::Notice { text, .. } if text == "Ann won the match"));
            Some((view.outcome, told))
        }
        _ => None,
    });
    assert_eq!(end, (Some(Outcome::WonBy(0)), true), "those who watched hear who won");
    assert!(matches(&bob).1.is_empty(), "what is over is not on offer");
}

#[test]
fn the_host_can_generate_another_map() {
    let at = server();
    let [ann, bob] = ["Ann", "Bob"].map(|n| Connection::open(&at, n, 20.0, Form::Compact).unwrap());
    let a = create(&ann, 1.0);
    bob.send(ClientMsg::Join { code: a.code.clone() });
    joined(&bob);
    bob.send(ClientMsg::Ready { ready: true });
    lobby(&ann, |l| l.players.len() == 2 && l.players[1].ready);
    bob.send(ClientMsg::Map { seed: Some("mine".into()), biome: None });
    assert!(refusal(&bob).contains("created"));

    ann.send(ClientMsg::Map { seed: Some(" Rusty Canyon".into()), biome: None });
    let l = lobby(&bob, |l| l.map != a.map);
    assert!(l.map.seed == "Rusty Canyon" && !l.players[1].ready, "Bob hasn't seen this one yet");
    let map = l.map.map().expect("Bob can make the same map");
    assert_eq!(map.starts, l.starts);
    begin(&ann, &bob);
    let v = view(&bob, |_| true);
    assert!(v.units.iter().any(|u| u.hex == map.starts[l.players[1].start as usize]), "it is played on that map");
    ann.send(ClientMsg::Map { seed: None, biome: None });
    assert!(refusal(&ann).contains("started"));
}

#[test]
fn a_match_can_be_closed_to_watchers() {
    let at = server();
    let ann = Connection::open(&at, "Ann", 20.0, Form::Compact).unwrap();
    let eve = Connection::open(&at, "Eve", 20.0, Form::Compact).unwrap();
    ann.send(ClientMsg::Create { seed: Some("5".into()), biome: None, speed: 1.0, watchable: false, seats: 2, mode: Default::default(), humans: false });
    let code = joined(&ann).code;
    lobby(&ann, |_| true);
    assert!(!matches(&eve).1[0].watchable);
    eve.send(ClientMsg::Watch { code });
    assert!(refusal(&eve).contains("watched"));
}

#[test]
fn a_lost_connection_can_be_taken_up_again() {
    let at = server();
    let ann = Connection::open(&at, "Ann", 20.0, Form::Compact).unwrap();
    let bob = Connection::open(&at, "Bob", 20.0, Form::Compact).unwrap();
    let code = create(&ann, 1.0).code;
    bob.send(ClientMsg::Join { code: code.clone() });
    let b = joined(&bob);
    begin(&ann, &bob);
    view(&bob, |_| true);
    drop(bob);
    let time = view(&ann, |v| !v.players[1].connected).time;
    view(&ann, |v| v.time > time); // it goes on
    let bob = Connection::open(&at, "Bob", 20.0, Form::Json).unwrap();
    bob.send(ClientMsg::Rejoin { code, token: b.token });
    assert_eq!(joined(&bob).you, 1);
    let v = view(&bob, |_| true);
    assert!(v.players[1].connected && v.units.iter().any(|u| u.owner == 1 && u.own.is_some()));
    until(&ann, |m| match m {
        ServerMsg::Update { events, .. } => events.iter().any(|e| matches!(e, Event::Notice { text, .. } if text == "Bob is back")).then_some(()),
        _ => None,
    });
}

#[test]
fn leaving_before_anyone_joins_closes_the_match() {
    let at = server();
    let ann = Connection::open(&at, "Ann", 5.0, Form::Json).unwrap();
    let code = create(&ann, 1.0).code;
    ann.send(ClientMsg::Leave);
    std::thread::sleep(Duration::from_millis(200));
    ann.send(ClientMsg::Join { code });
    assert!(refusal(&ann).contains("no such match"));
    // The same connection can go on to another.
    assert_eq!(create(&ann, 1.0).you, 0);
}

#[test]
fn players_choose_in_the_lobby_and_start_when_both_are_ready() {
    let at = server();
    let ann = Connection::open(&at, "Ann", 20.0, Form::Compact).unwrap();
    let bob = Connection::open(&at, "Bob", 20.0, Form::Json).unwrap();
    let code = create(&ann, 1.0).code;
    ann.send(ClientMsg::Ready { ready: true });
    // Two connections, so what one of them says may overtake the other.
    lobby(&ann, |l| l.players[0].ready);
    bob.send(ClientMsg::Join { code: code.clone() });
    joined(&bob);
    let l = lobby(&bob, |l| l.players.len() == 2);
    // Leaving frees the seat, and Ann has to agree to whoever comes next.
    bob.send(ClientMsg::Leave);
    assert!(!lobby(&ann, |l| l.players.len() == 1 && !l.players[0].ready).full());
    bob.send(ClientMsg::Join { code });
    joined(&bob);

    let last = l.starts.len() as u8 - 1;
    bob.send(ClientMsg::Ready { ready: true });
    bob.send(ClientMsg::Choose { faction: Some(l.players[0].faction), start: Some(last), colour: Some(5), team: None });
    let l = lobby(&ann, |l| l.players.len() == 2 && l.players[1].start == last);
    assert!(l.players[0].faction == l.players[1].faction && !l.players[1].ready, "a change of mind takes back being ready");
    ann.send(ClientMsg::Speed { speed: 2.0 });
    begin(&ann, &bob);
    let v = view(&bob, |_| true);
    assert!(v.speed == 2.0 && v.units.len() == 1 && v.units[0].hex == l.starts[last as usize]);
    assert_eq!(v.players[0].faction, v.players[1].faction);
}

/// Servers for everyone are for matches, whatever client asks.
#[test]
fn nobody_plays_alone_on_a_public_server() {
    let ann = Connection::open(&server(), "Ann", 20.0, Form::Compact).unwrap();
    create(&ann, 1.0);
    ann.send(ClientMsg::Reveal { on: true });
    assert!(refusal(&ann).contains("alone"));
    ann.send(ClientMsg::Ready { ready: true });
    let l = lobby(&ann, |l| l.players[0].ready);
    assert!(!l.solo && !l.reveal);
    ann.send(ClientMsg::Order { seq: 1, command: Command::Surrender });
    let text = until(&ann, |m| if let ServerMsg::Reply { text, .. } = m { Some(text) } else { None });
    assert!(text.contains("not started"), "{text}");
}

#[test]
fn a_public_server_waits_only_so_long() {
    let house = House { unstarted: Some(Duration::from_secs(1)), paused: Some(Duration::from_secs(1)), ..House::PUBLIC };
    let at = server_with(house);
    let ann = Connection::open(&at, "Ann", 20.0, Form::Compact).unwrap();
    let bob = Connection::open(&at, "Bob", 20.0, Form::Compact).unwrap();
    let a = create(&ann, 2.0);
    bob.send(ClientMsg::Join { code: a.code });
    joined(&bob);
    begin(&ann, &bob);
    view(&ann, |v| v.speed == 2.0);
    ann.send(ClientMsg::Speed { speed: 0.0 });
    view(&bob, |v| v.speed == 0.0);
    view(&bob, |v| v.speed == 2.0);
    // The match is older than a lobby may get by now, and goes on.
    std::thread::sleep(Duration::from_millis(300));
    let time = view(&bob, |_| true).time;
    view(&bob, |v| v.time > time);

    let eve = Connection::open(&at, "Eve", 20.0, Form::Compact).unwrap();
    create(&eve, 1.0);
    assert_eq!(lobby(&eve, |l| l.closing.is_some()).closing, Some(1));
    assert_eq!(refusal(&eve), hardline_sim::texts::text("server.too_late"));
}

/// A match hosted from the graphical client: alone, then with company.
#[test]
fn a_host_plays_alone_or_not() {
    let host = Host::start("Ann's game".into(), EMBEDDED.into()).unwrap();
    let ann = Connection::open(&host.address(), "Ann", 20.0, Form::Compact).unwrap();
    create(&ann, 1.0);
    ann.send(ClientMsg::Reveal { on: true });
    lobby(&ann, |l| l.solo && l.reveal);
    let bob = Connection::open(&host.address(), "Bob", 20.0, Form::Compact).unwrap();
    bob.send(ClientMsg::Create { seed: None, biome: None, speed: 1.0, watchable: true, seats: 2, mode: Default::default(), humans: false });
    assert!(refusal(&bob).contains("full"), "it is Ann's server");
    ann.send(ClientMsg::Ready { ready: true });
    let v = view(&ann, |_| true);
    assert!(v.revealed && v.players.len() == 1 && v.outcome.is_none());
    ann.send(ClientMsg::Leave);
    while !matches(&bob).1.is_empty() {}

    let a = create(&ann, 1.0);
    bob.send(ClientMsg::Join { code: a.code });
    joined(&bob);
    begin(&ann, &bob);
    assert!(!view(&bob, |_| true).revealed);
    // The host goes, and Bob hears how it ended.
    let gone = Instant::now();
    drop(host);
    assert!(gone.elapsed() < Duration::from_secs(2));
    assert_eq!(view(&bob, |v| v.outcome.is_some()).outcome, Some(Outcome::Won));
    assert_eq!(refusal(&bob), hardline_sim::texts::text("server.closed_match"));
}

/// An AI can't sit down where only people play, but may look on.
#[test]
fn humans_only() {
    let at = server();
    let ann = Connection::open(&at, "Ann", 20.0, Form::Compact).unwrap();
    let bot = Connection::open_as(&at, "Claude", true, 20.0, Form::Json).unwrap();
    let a = create(&ann, 4.0);
    ann.send(ClientMsg::Humans { on: true });
    lobby(&ann, |l| l.humans);
    assert!(matches(&bot).1[0].humans);
    bot.send(ClientMsg::Join { code: a.code.clone() });
    assert!(refusal(&bot).contains("humans only"));
    bot.send(ClientMsg::Watch { code: a.code.clone() });
    joined(&bot);
    bot.send(ClientMsg::Leave);
    ann.send(ClientMsg::Humans { on: false });
    lobby(&ann, |l| !l.humans && l.watchers.is_empty());
    bot.send(ClientMsg::Join { code: a.code });
    joined(&bot);
    assert!(lobby(&ann, |l| l.players.len() == 2).players[1].ai);
    ann.send(ClientMsg::Humans { on: true });
    assert!(refusal(&ann).contains("Claude"));
}

/// Four seats, two teams, somebody in the middle who goes, and somebody who watches
/// after having lost.
#[test]
fn teams_of_two_on_a_larger_map() {
    let at = server();
    let [ann, bob, cid, dot] = ["Ann", "Bob", "Cid", "Dot"].map(|n| Connection::open(&at, n, 20.0, Form::Compact).unwrap());
    let a = create(&ann, 4.0);
    bob.send(ClientMsg::Join { code: a.code.clone() });
    joined(&bob);
    cid.send(ClientMsg::Join { code: a.code.clone() });
    assert!(refusal(&cid).contains("full"));
    bob.send(ClientMsg::Seats { seats: 4 });
    assert!(refusal(&bob).contains("created"));
    ann.send(ClientMsg::Seats { seats: 9 });
    assert!(refusal(&ann).contains("2 to 8"));
    ann.send(ClientMsg::Seats { seats: 4 });
    let l = lobby(&bob, |l| l.seats == 4);
    assert!(l.map.size == Size::Medium && l.map.seed == a.map.seed && l.starts.len() == 4);
    cid.send(ClientMsg::Join { code: a.code.clone() });
    assert_eq!(joined(&cid).you, 2);

    // Bob goes, so Cid moves up, and what Cid asks for is still for Cid.
    bob.send(ClientMsg::Leave);
    until(&cid, |m| matches!(m, ServerMsg::Lobby { you: 1, .. }).then_some(()));
    dot.send(ClientMsg::Join { code: a.code.clone() });
    joined(&dot);
    cid.send(ClientMsg::Choose { faction: None, start: None, colour: None, team: Some(0) });
    let l = lobby(&dot, |l| l.players.len() == 3 && l.players[1].team == 0);
    assert!(l.players[1].name == "Cid" && l.players[0].team == 0 && l.players[2].team != 0);
    assert!(matches(&bob).1[0].teams && matches(&bob).1[0].seats == 4);
    ann.send(ClientMsg::Seats { seats: 2 });
    assert!(refusal(&ann).contains("3 players"));

    // One seat stays empty.
    begin(&ann, &cid);
    dot.send(ClientMsg::Ready { ready: true });
    let v = view(&cid, |v| v.buildings.is_empty() && !v.units.is_empty());
    assert!(v.you == 1 && v.units.iter().any(|u| u.owner == 0) && v.units.iter().all(|u| u.owner != 2), "allies see each other");
    ann.send(ClientMsg::Order { seq: 1, command: Command::Surrender });
    let v = view(&ann, |v| v.players[0].out);
    assert!(v.outcome.is_none() && v.units.iter().any(|u| u.owner == 1));
    dot.send(ClientMsg::Leave);
    assert_eq!(view(&ann, |v| v.outcome.is_some()).outcome, Some(Outcome::Won), "the team has won, also for who was out");
    assert_eq!(view(&cid, |v| v.outcome.is_some()).outcome, Some(Outcome::Won));
}
