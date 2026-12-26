//! Keeps this server on an index's list, so that clients find it.

use crate::Lobby;
use hexfront_net::index;
use hexfront_sim::proto::{Registration, VERSION};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub struct Listing {
    pub index: String,
    pub name: String,
    /// Where clients can reach this server; see `Registration`.
    pub url: Option<String>,
    pub port: u16,
    pub every: Duration,
}

impl Listing {
    /// Register, and go on doing so. The index may come and go. Takes the
    /// server off the list again when dropped.
    pub async fn keep(self, lobby: Arc<Lobby>) {
        let leave = Leave { index: self.index.clone(), key: format!("{:032x}", rand::random::<u128>()) };
        let mut last = None;
        loop {
            let (open, playing) = lobby.census();
            let (last_open, last_playing) = (open.clone(), playing);
            let card = Registration {
                key: leave.key.clone(),
                name: self.name.clone(),
                url: self.url.clone(),
                port: self.port,
                version: VERSION,
                open,
                playing,
            };
            let index = self.index.clone();
            let result = tokio::task::spawn_blocking(move || index::register(&index, &card)).await;
            let news = match result {
                Ok(Ok(url)) => format!("listed at {} as {url}", self.index),
                Ok(Err(e)) => format!("not listed at {}: {e}", self.index),
                Err(e) => e.to_string(),
            };
            // Only say so when it changes.
            if last.as_ref() != Some(&news) {
                println!("{news}");
                last = Some(news);
            }
            // Sooner if there is news: players look for matches just opened.
            let next = Instant::now() + self.every;
            while Instant::now() < next && lobby.census() == (last_open.clone(), last_playing) {
                tokio::time::sleep(self.every.min(Duration::from_secs(1))).await;
            }
        }
    }
}

struct Leave {
    index: String,
    key: String,
}

impl Drop for Leave {
    fn drop(&mut self) {
        let (index, key) = (self.index.clone(), self.key.clone());
        let done = std::thread::spawn(move || index::withdraw(&index, &key));
        let _ = done.join();
    }
}
