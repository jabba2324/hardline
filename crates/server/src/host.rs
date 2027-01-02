//! A server inside another program: how the graphical client hosts matches for
//! its own player and others on the local network.

use hardline_sim::{say, texts::text};
use crate::{House, Lobby, serve};
use hardline_net::lan;
use hardline_sim::proto::{PORT, VERSION};
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread::JoinHandle;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

/// Ports to try, from the usual one on.
const PORTS: u16 = 10;
/// How long those connected get to hear that it is over.
const FAREWELL: Duration = Duration::from_millis(400);

/// Runs until it is dropped, which takes a moment.
pub struct Host {
    pub port: u16,
    stop: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Host {
    /// `name` is what others on the network see. `tech` is the text of a tech.ron.
    pub fn start(name: String, tech: String) -> Result<Host, String> {
        let (tell, started) = channel();
        let (stop, stopped) = oneshot::channel();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build();
            let runtime = match runtime {
                Ok(r) => r,
                Err(e) => return drop(tell.send(Err(e.to_string()))),
            };
            runtime.block_on(async move {
                let (listener, port) = match listen().await {
                    Ok(l) => l,
                    Err(e) => return drop(tell.send(Err(e))),
                };
                let lobby = Arc::new(Lobby::new(name.clone(), tech, House::HOME));
                let shown = lobby.clone();
                // Others may still be told the address if it can't be found by itself.
                let _beacon = lan::Beacon::start(port, VERSION, move || (name.clone(), shown.matches()))
                    .inspect_err(|e| println!("others on the network won't see this match by themselves: {e}"));
                let _ = tell.send(Ok(port));
                tokio::select! {
                    _ = axum::serve(listener, serve(lobby.clone())) => {}
                    _ = stopped => {}
                }
                lobby.close().await;
                tokio::time::sleep(FAREWELL).await;
            });
            runtime.shutdown_timeout(Duration::from_millis(100));
        });
        let port = started.recv().map_err(|_| text("server.server_didnt_start"))??;
        Ok(Host { port, stop: Some(stop), thread: Some(thread) })
    }

    /// Where this machine reaches it.
    pub fn address(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

async fn listen() -> Result<(TcpListener, u16), String> {
    let mut why = String::new();
    for port in PORT..PORT + PORTS {
        match TcpListener::bind(("0.0.0.0", port)).await {
            Ok(l) => return Ok((l, port)),
            Err(e) => why = e.to_string(),
        }
    }
    Err(say!("server.cant_host_match", why = why))
}
