//! The same session code against a practice match and a real server.

use hardline_client::{Action, Form, Item, Seat, Session, State};
use hardline_sim::faction::Faction;
use hardline_sim::proto::Command;
use hardline_sim::tech::EMBEDDED;
use hardline_sim::view::Outcome;
use std::time::{Duration, Instant};

fn practice(seed: u32) -> Session {
    let seat = Seat::Practice { seed: Some(seed.to_string()), biome: None, tech: EMBEDDED.into() };
    let mut s = Session::open(seat, "Ann", 10.0, Form::Compact).unwrap();
    assert!(say(&mut s, "deploy").unwrap_err().contains("not started"));
    say(&mut s, "choose federation 2").unwrap();
    assert!(s.faction() == Faction::StarFederation && s.lobby.as_ref().unwrap().players[0].start == 1);
    say(&mut s, "ready").unwrap();
    assert!(s.lobby.is_none() && s.faction() == Faction::StarFederation && s.view.units[0].hex == s.map.starts[1]);
    s
}

fn say(s: &mut Session, words: &str) -> Result<String, String> {
    let words: Vec<&str> = words.split(' ').collect();
    let action = s.interpret(&words)?;
    let seq = s.act(action);
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if let Some(a) = s.answers().into_iter().find(|a| a.seq == seq) {
            return if a.ok { Ok(a.text) } else { Err(a.text) };
        }
        s.wait(Duration::from_millis(20));
    }
    panic!("no answer to {words:?}")
}

fn server() -> String {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(listener.local_addr().unwrap().to_string()).unwrap();
            axum::serve(listener, hardline_server::app("Test Ridge".into(), EMBEDDED.into())).await.unwrap();
        });
    });
    rx.recv().unwrap()
}

/// The opening of a game, given in words.
#[test]
fn a_base_can_be_built_with_words() {
    let mut s = practice(3);
    assert!(say(&mut s, "build windmill 0,0").unwrap_err().contains("Only the NeoAlliance can build a Windmill"));
    assert!(say(&mut s, "build tesla 0,0").unwrap_err().contains("Requires Command Hub"));
    assert!(s.sites("tesla", 5).is_err());
    assert!(say(&mut s, "deploy").unwrap().contains("Deploying"));
    for _ in 0..80 {
        s.update(0.1);
    }
    assert!(s.offer(Item::Building("tesla"), None).unwrap().note.contains("Drone"));
    say(&mut s, "make builder-drone").unwrap();
    let hub = s.view.buildings[0].id;
    let o = s.offer(Item::Unit("drone"), Some(hub)).unwrap();
    assert!(o.queued == 1 && o.progress.is_some());
    for _ in 0..110 {
        s.update(0.1);
    }
    let at = s.sites("mine", 3).unwrap()[0];
    say(&mut s, &format!("build mine {},{}", at.q, at.r)).unwrap();
    assert!(!s.levelled.is_empty() && s.occupied.contains_key(&at));
    let before = s.view.units[0].hex;
    say(&mut s, "move drones 0,0").unwrap();
    s.update(3.0);
    assert_ne!(s.view.units[0].hex, before);
    for (bad, why) in [("move tanks 1,1", "no units"), ("attack all 999", "can't see"), ("make heavy_tank", "Heavy Weapons Factory"), ("make tank", "Nothing makes"), ("dance", "Unknown"), ("move all", "Usage")] {
        assert!(say(&mut s, bad).unwrap_err().contains(why), "{bad}: {:?}", say(&mut s, bad));
    }
}

#[test]
fn two_sessions_meet_on_a_server() {
    let address = server();
    let seat = Seat::Create { address: address.clone(), seed: Some("2".into()), biome: None, speed: 4.0, watchable: true, seats: 2, mode: Default::default(), humans: false };
    let mut ann = Session::open(seat, "Ann", 20.0, Form::Compact).unwrap();
    assert!(ann.lobby.is_some() && ann.online());
    let open = hardline_client::look_up(&address, "Bob").unwrap().matches;
    let seat = Seat::Join { address: address.clone(), code: open[0].code.clone() };
    let mut bob = Session::open(seat, "Bob", 5.0, Form::Json).unwrap();
    assert_eq!(ann.map.checksum(), bob.map.checksum());
    ann.act(Action::Ready(true));
    bob.act(Action::Ready(true));
    let end = Instant::now() + Duration::from_secs(5);
    while (ann.lobby.is_some() || bob.lobby.is_some()) && Instant::now() < end {
        ann.wait(Duration::from_millis(20));
        bob.wait(Duration::from_millis(20));
    }
    say(&mut ann, "deploy").unwrap();
    say(&mut bob, "deploy").unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while bob.mine().count() > 0 && Instant::now() < end {
        bob.wait(Duration::from_millis(50));
    }
    assert_eq!(bob.mine().count(), 0);

    // Taking the seat from elsewhere pushes nobody out, but the token has to fit.
    let again = |token: &str| Seat::Rejoin { address: address.clone(), code: bob.code.clone(), token: token.into() };
    assert!(Session::open(again("nonsense"), "Bob", 5.0, Form::Json).is_err());
    let back = Session::open(again(&bob.token), "Bob", 5.0, Form::Json).unwrap();
    assert!(back.view.you == 1 && back.view.buildings.len() == 1);
    drop(bob);

    ann.order(Command::Surrender);
    let end = Instant::now() + Duration::from_secs(5);
    while ann.view.outcome.is_none() && Instant::now() < end {
        ann.wait(Duration::from_millis(50));
    }
    assert_eq!(ann.view.outcome, Some(Outcome::Lost));
    ann.act(Action::Leave);
    assert!(matches!(ann.state, State::Closed(_)));
}
