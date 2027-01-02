//! Talking to an index: the list of servers there are.

use hardline_sim::say;
use hardline_sim::proto::{Registration, ServerInfo};
use std::time::Duration;

/// What a server answers when asked for `/health`.
pub const HEALTHY: &str = "hardline server";

/// The index that everyone uses.
pub const PUBLIC: &str = "https://gsi.23242526.click";

/// Where to look for servers, unless HARDLINE_INDEX says otherwise.
pub fn default() -> String {
    std::env::var("HARDLINE_INDEX").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| PUBLIC.into())
}

fn agent(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(seconds)))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into()
}

fn at(index: &str) -> String {
    let index = index.trim_end_matches('/');
    let scheme = if index.contains("://") { "" } else { "http://" };
    format!("{scheme}{index}/servers")
}

/// The body of a good answer, or what was wrong.
fn read(answer: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<String, String> {
    let mut answer = answer.map_err(|e| e.to_string())?;
    let text = answer.body_mut().with_config().limit(1 << 20).read_to_string().map_err(|e| e.to_string())?;
    if answer.status().is_success() { Ok(text) } else { Err(format!("{}: {}", answer.status(), text.chars().take(200).collect::<String>())) }
}

/// Servers that can be played on right now.
pub fn list(index: &str) -> Result<Vec<ServerInfo>, String> {
    let text = read(agent(8).get(at(index)).call()).map_err(|e| say!("server.cant_get_list_servers", e = e))?;
    let all: Vec<serde_json::Value> = serde_json::from_str(&text).map_err(|e| say!("server.index_sent_something_else", e = e))?;
    // Servers of another version may describe themselves differently.
    Ok(all.into_iter().filter_map(|s| serde_json::from_value(s).ok()).collect())
}

/// Put a server on the list, or keep it there. Returns the address it is listed under.
pub fn register(index: &str, server: &Registration) -> Result<String, String> {
    read(agent(15).post(at(index)).send_json(server))
}

/// Take a server off the list.
pub fn withdraw(index: &str, key: &str) -> Result<(), String> {
    read(agent(3).delete(format!("{}/{key}", at(index))).call()).map(drop)
}

/// Is there a server at this address?
pub fn healthy(url: &str) -> bool {
    let http = crate::url(url).replacen("ws", "http", 1);
    let base = http.strip_suffix("/ws").unwrap_or(&http);
    read(agent(5).get(format!("{base}/health")).call()).is_ok_and(|t| t == HEALTHY)
}
