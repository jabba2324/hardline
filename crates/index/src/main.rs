//! hexfront-index: the list of servers. Settings come from the environment:
//!
//! HEXFRONT_INDEX_PORT     what to listen on (default 7770)
//! HEXFRONT_BEHIND_PROXY   1 to believe the X-Forwarded-For of a reverse proxy
//! HEXFRONT_ALLOW_PRIVATE  1 to list servers with private addresses, for a LAN

use hexfront_sim::proto::INDEX_PORT;
use std::net::SocketAddr;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let on = |name: &str| std::env::var(name).is_ok_and(|v| v == "1");
    let port: u16 = std::env::var("HEXFRONT_INDEX_PORT").ok().map_or(Ok(INDEX_PORT), |p| p.parse())?;
    if std::env::args().nth(1).is_some_and(|a| a == "--check") {
        tokio::net::TcpStream::connect(("127.0.0.1", port)).await?;
        return Ok(());
    }
    let settings = hexfront_index::Settings {
        behind_proxy: on("HEXFRONT_BEHIND_PROXY"),
        allow_private: on("HEXFRONT_ALLOW_PRIVATE"),
        ..Default::default()
    };
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    println!("hexfront-index {} listening on port {port}", env!("CARGO_PKG_VERSION"));
    let app = hexfront_index::app(settings).into_make_service_with_connect_info::<SocketAddr>();
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! {
        r = axum::serve(listener, app) => r?,
        _ = tokio::signal::ctrl_c() => {}
        _ = term.recv() => {}
    }
    println!("stopped");
    Ok(())
}
