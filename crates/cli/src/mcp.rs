//! The same commands as tools for AI programs, over the Model Context Protocol:
//! JSON-RPC on standard input and output, a message to a line.

use crate::desk::Desk;
use crate::report::HELP;
use crate::{Request, attend};
use hardline_client::WORDS;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::sync::mpsc::{Sender, channel};

const VERSION: &str = "2025-06-18";

pub fn serve() {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok).filter(|l| !l.trim().is_empty()) {
            let answer = match serde_json::from_str::<Value>(&line) {
                Ok(msg) => answer(&msg, &tx),
                Err(e) => Some(error(Value::Null, -32700, &e.to_string())),
            };
            if let Some(a) = answer {
                println!("{a}");
                let _ = std::io::stdout().flush();
            }
        }
    });
    attend(&mut Desk::new(), rx, |_| false);
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn answer(msg: &Value, desk: &Sender<Request>) -> Option<Value> {
    // Notifications want no answer.
    let id = msg.get("id")?.clone();
    let result = match msg["method"].as_str().unwrap_or_default() {
        "initialize" => {
            let theirs = msg["params"]["protocolVersion"].as_str().unwrap_or(VERSION);
            json!({
                "protocolVersion": theirs,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "hardline", "version": env!("CARGO_PKG_VERSION") },
                "instructions": HELP.trim(),
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => match call(&msg["params"], desk) {
            Ok(text) => json!({ "content": [{ "type": "text", "text": text }] }),
            Err(text) => json!({ "content": [{ "type": "text", "text": text }], "isError": true }),
        },
        _ => return Some(error(id, -32601, "No such method")),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tools() -> Vec<Value> {
    let tool = |name: &str, about: &str, properties: Value, required: &[&str]| {
        json!({ "name": name, "description": about, "inputSchema": { "type": "object", "properties": properties, "required": required } })
    };
    let text = |about: &str| json!({ "type": "string", "description": about });
    let whole = |about: &str| json!({ "type": "integer", "description": about });
    let server = || text("Address of a server. Leave it out to use the server list.");
    let name = || text("What to call you. Other players see it.");
    let orders: Vec<String> = WORDS.iter().map(|(how, what)| format!("{how}: {what}")).collect();
    vec![
        tool("servers", "List servers and their matches.", json!({ "server": server() }), &[]),
        tool("join", "Enter the lobby of a match.", json!({ "code": text("The match's code"), "server": server(), "name": name() }), &["code"]),
        tool("watch", "Look on at a match, seeing all sides and touching nothing. Then use status, map, look and wait.", json!({ "code": text("The match's code"), "server": server(), "name": name() }), &["code"]),
        tool(
            "create",
            "Open a lobby for a new match and wait there for others.",
            json!({ "server": server(), "name": name(), "speed": { "type": "number", "description": "1 is normal; slower gives you more time to think" }, "players": whole("How many can play, 2 to 8; 2 if left out. `choose team N` in the lobby makes allies"), "mode": { "type": "string", "enum": ["conquest", "territory"], "description": "Destroy every Command Hub, or also win by holding objectives" }, "biome": { "type": "string", "enum": ["alpine", "desert", "tundra", "moon", "city"] }, "seed": text("Any text. The same one always gives the same map") }),
            &[],
        ),
        tool("practice", "A match alone, without a server or an opponent.", json!({ "seed": text("Any text. The same one always gives the same map") }), &[]),
        tool("status", "Everything you have, enemies in sight and what happened lately. In the lobby: who is there, and the start positions.", json!({}), &[]),
        tool("menu", "What you can build, make and research, what it costs and why something can't be had.", json!({}), &[]),
        tool("tree", "Tables of all buildings, research and units of both sides, with numbers and what beats what. Needs no match.", json!({ "side": { "type": "string", "enum": ["alliance", "federation"], "description": "Only this one" } }), &[]),
        tool("sites", "The best places for a building.", json!({ "building": text("Such as mine or steelworks") }), &["building"]),
        tool("map", "The land around a place, drawn with letters.", json!({ "at": text("Q,R; your base if left out"), "radius": whole("In hexes, 2 to 40") }), &[]),
        tool("look", "What is on one tile.", json!({ "at": text("Q,R") }), &["at"]),
        tool(
            "orders",
            &format!("Give one or more commands, carried out in turn. The commands are:\n{}", orders.join("\n")),
            json!({ "orders": { "type": "array", "items": { "type": "string" }, "description": "Such as [\"make drone\", \"build mine 12,-3\"]" } }),
            &["orders"],
        ),
        tool(
            "wait",
            "Let the match go on until something happens that matters, or the time is up. It is played in real time and does not wait for you.",
            json!({ "seconds": { "type": "number", "description": "At most this long; 10 if left out" }, "resource": { "type": "string", "enum": ["steel", "ore", "water", "energy"], "description": "Wait until you have `amount` of this" }, "amount": { "type": "number" } }),
            &[],
        ),
        tool("leave", "Leave the match for good. If it is still going on, you lose it.", json!({}), &[]),
    ]
}

fn call(params: &Value, desk: &Sender<Request>) -> Result<String, String> {
    let args = &params["arguments"];
    let get = |key: &str| match &args[key] {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    let need = |key: &str| get(key).ok_or_else(|| format!("'{key}' is missing"));
    let run = |words: Vec<String>| {
        let (reply, answer) = channel();
        desk.send(Request { words, reply }).map_err(|_| "Stopped")?;
        answer.recv().map_err(|_| "Stopped")?
    };
    let name = params["name"].as_str().unwrap_or_default();
    let mut words = vec![name.to_string()];
    match name {
        "servers" | "status" | "menu" | "leave" | "create" | "practice" => {}
        "join" | "watch" => words.push(need("code")?),
        "tree" => words.extend(get("side")),
        "sites" => words.push(need("building")?),
        "look" => words.push(need("at")?),
        "map" => words.extend(get("at").into_iter().chain(get("radius"))),
        "wait" => {
            words.extend(get("seconds"));
            if let Some(what) = get("resource") {
                if words.len() == 1 {
                    words.push("60".into());
                }
                words.extend([what, need("amount")?]);
            }
        }
        "orders" => {
            let orders: Vec<&str> = args["orders"].as_array().ok_or("'orders' is missing")?.iter().filter_map(Value::as_str).collect();
            let mut out = vec![];
            for o in orders {
                let words = o.split_whitespace().map(Into::into).collect();
                let result = run(words);
                out.push(format!("{o}: {}", result.unwrap_or_else(|e| format!("REFUSED. {e}"))));
            }
            return if out.is_empty() { Err("No orders given".into()) } else { Ok(out.join("\n")) };
        }
        _ => return Err(format!("There is no tool called '{name}'")),
    }
    for key in ["server", "name", "speed", "biome", "seed", "players", "mode"] {
        if let Some(v) = get(key) {
            words.extend([format!("--{key}"), v]);
        }
    }
    run(words)
}
