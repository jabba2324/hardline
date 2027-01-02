//! hardline-server: runs matches. Settings come from the environment:
//!
//! HARDLINE_PORT   what to listen on (default 7777)
//! HARDLINE_TECH   a tech.ron to use instead of the built-in one
//! HARDLINE_INDEX  an index to register at, so that clients find this server
//! HARDLINE_NAME   what players see it as in their list of servers (default: a
//!                 made-up name)
//! HARDLINE_URL    where clients can reach it, such as wss://play.example.com
//!                 (default: the address the index sees, and the port above)

use hardline_server::{House, Listing, Lobby};
use hardline_sim::proto::{PORT, clean};
use hardline_sim::tech::{EMBEDDED, TechTree};
use std::sync::Arc;
use std::time::Duration;

/// Something to tell servers apart by whose owners didn't name them.
fn made_up() -> String {
    const HOW: [&str; 12] = ["Amber", "Broken", "Cobalt", "Distant", "Frozen", "Golden", "Hollow", "Iron", "Quiet", "Rusty", "Silent", "Windy"];
    const WHAT: [&str; 12] = ["Bastion", "Canyon", "Delta", "Foundry", "Harbour", "Outpost", "Plateau", "Quarry", "Relay", "Ridge", "Shore", "Summit"];
    let pick = |words: [&'static str; 12]| words[rand::random_range(0..words.len())];
    format!("{} {}", pick(HOW), pick(WHAT))
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let port: u16 = std::env::var("HARDLINE_PORT").ok().map_or(Ok(PORT), |p| p.parse())?;
    // For the health check in the container, which has no other tools.
    if args.first().is_some_and(|a| a == "--check") {
        tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        return Ok(());
    }
    if let Ok(path) = std::env::var("HARDLINE_TEXTS") {
        let file = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
        hardline_sim::texts::load(&file).iter().for_each(|wrong| eprintln!("{wrong}"));
    }
    let tech = match std::env::var("HARDLINE_TECH") {
        Ok(path) => std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?,
        Err(_) => EMBEDDED.to_string(),
    };
    TechTree::parse(&tech)?;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    println!("hardline-server {} listening on port {port}", env!("CARGO_PKG_VERSION"));
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let name = set("HARDLINE_NAME").map(|n| clean(&n, 32)).filter(|n| !n.is_empty()).unwrap_or_else(made_up);
    println!("called \"{name}\"");
    let lobby = Arc::new(Lobby::new(name, tech, House::PUBLIC));
    let listing = set("HARDLINE_INDEX").map(|index| Listing {
        index,
        url: set("HARDLINE_URL"),
        port,
        every: Duration::from_secs(10),
    });
    let listed = {
        let lobby = lobby.clone();
        async move {
            match listing {
                Some(l) => l.keep(lobby).await,
                None => std::future::pending().await,
            }
        }
    };
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        r = axum::serve(listener, hardline_server::serve(lobby)) => r?,
        _ = listed => {}
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
    println!("stopped");
    Ok(())
}
