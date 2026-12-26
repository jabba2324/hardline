//! hexfront-server: runs matches. Settings come from the environment:
//!
//! HEXFRONT_PORT   what to listen on (default 7777)
//! HEXFRONT_TECH   a tech.ron to use instead of the built-in one
//! HEXFRONT_INDEX  an index to register at, so that clients find this server
//! HEXFRONT_NAME   what to call it there
//! HEXFRONT_URL    where clients can reach it, such as wss://play.example.com
//!                 (default: the address the index sees, and the port above)

use hexfront_server::{Listing, Lobby};
use hexfront_sim::proto::PORT;
use hexfront_sim::tech::{EMBEDDED, TechTree};
use std::sync::Arc;
use std::time::Duration;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let port: u16 = std::env::var("HEXFRONT_PORT").ok().map_or(Ok(PORT), |p| p.parse())?;
    // For the health check in the container, which has no other tools.
    if args.first().is_some_and(|a| a == "--check") {
        tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        return Ok(());
    }
    let tech = match std::env::var("HEXFRONT_TECH") {
        Ok(path) => std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?,
        Err(_) => EMBEDDED.to_string(),
    };
    TechTree::parse(&tech)?;
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    println!("hexfront-server {} listening on port {port}", env!("CARGO_PKG_VERSION"));
    let lobby = Arc::new(Lobby::new(tech));
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    let listing = set("HEXFRONT_INDEX").map(|index| Listing {
        index,
        name: set("HEXFRONT_NAME").unwrap_or("Hexfront server".into()),
        url: set("HEXFRONT_URL"),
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
        r = axum::serve(listener, hexfront_server::serve(lobby)) => r?,
        _ = listed => {}
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
    println!("stopped");
    Ok(())
}
