//! A real index with real servers registering at it.

use hardline_index::Settings;
use hardline_net::{Connection, Form, index};
use hardline_server::{House, Lobby};
use hardline_sim::proto::{ClientMsg, Registration, VERSION};
use hardline_sim::tech::EMBEDDED;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

fn start(app: axum::Router) -> SocketAddr {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        tokio::runtime::Runtime::new().unwrap().block_on(async {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            tx.send(listener.local_addr().unwrap()).unwrap();
            axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
        });
    });
    rx.recv().unwrap()
}

fn settings() -> Settings {
    Settings { allow_private: true, patience: Duration::from_secs(2), ..Default::default() }
}

fn card(port: u16, key: &str) -> Registration {
    Registration { key: key.repeat(16), name: "Test <server>".into(), url: None, port, version: VERSION, matches: vec![] }
}

#[test]
fn a_running_server_shows_up_with_its_matches_and_goes_again() {
    let list = format!("http://{}", start(hardline_index::app(settings())));
    let lobby = Arc::new(Lobby::new("Test Ridge".into(), EMBEDDED.into(), House::PUBLIC));
    let at = start(hardline_server::serve(lobby.clone()));
    let stop = tokio::runtime::Runtime::new().unwrap();
    let listing = hardline_server::Listing { index: list.clone(), url: None, port: at.port(), every: Duration::from_millis(200) };
    let task = stop.spawn(listing.keep(lobby));
    std::thread::sleep(Duration::from_millis(800));
    let found = index::list(&list).unwrap();
    assert_eq!((found.len(), found[0].name.as_str()), (1, "Test Ridge"));

    // The address in the list is one a client can use.
    let ann = Connection::open(&found[0].url, "Ann", 5.0, Form::Json).unwrap();
    ann.send(ClientMsg::Create { seed: Some("1".into()), biome: None, speed: 1.0, watchable: true, seats: 2, mode: Default::default(), humans: false });
    std::thread::sleep(Duration::from_millis(2000));
    let found = index::list(&list).unwrap();
    assert!(found[0].matches.len() == 1 && found[0].matches[0].players == ["Ann"], "{found:?}");

    task.abort();
    std::thread::sleep(Duration::from_millis(2200));
    assert!(index::list(&list).unwrap().is_empty(), "servers that went quiet should be dropped");
}

#[test]
fn only_real_servers_get_listed_and_only_their_owner_can_change_them() {
    let list = format!("http://{}", start(hardline_index::app(settings())));
    let at = start(hardline_server::app("Test Ridge".into(), EMBEDDED.into()));
    assert!(index::register(&list, &card(1, "a")).unwrap_err().contains("No server answers"));
    // The index itself is not a game server.
    let own: u16 = list.rsplit(':').next().unwrap().parse().unwrap();
    assert!(index::register(&list, &card(own, "a")).is_err());
    assert_eq!(index::register(&list, &card(at.port(), "a")).unwrap(), format!("ws://127.0.0.1:{}/ws", at.port()));
    assert!(index::register(&list, &card(at.port(), "b")).unwrap_err().contains("already"));
    index::withdraw(&list, &"b".repeat(16)).unwrap();
    assert_eq!(index::list(&list).unwrap().len(), 1);
    index::withdraw(&list, &"a".repeat(16)).unwrap();
    assert!(index::list(&list).unwrap().is_empty());

    let strict = format!("http://{}", start(hardline_index::app(Settings::default())));
    assert!(index::register(&strict, &card(at.port(), "a")).unwrap_err().contains("public"));
}
