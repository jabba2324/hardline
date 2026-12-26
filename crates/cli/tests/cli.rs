//! The real program, talked to the way scripts and AIs do it.

use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

fn talk(mode: &str, lines: &[String]) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hexfront-cli"))
        .arg(mode)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for l in lines {
        writeln!(stdin, "{l}").unwrap();
    }
    drop(stdin);
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_practice_match_from_a_script() {
    let lines = ["practice --seed Two words --biome alpine", "menu", "leave", "practice --seed 7", "deploy", "generate Rusty canyon", "landscape tundra", "choose federation 2", "ready", "speed 4", "stop all,999", "stop 999", "deploy", "wait 20", "status", "sites solar", "sites steelworks", "nonsense", "sites", "speed nan", "map abc", "wait nan", "surrender", "make drone", "quit"];
    let out = talk("play", &lines.map(String::from));
    assert!(out.contains("Tundra map with seed \"Rusty canyon (tundra)\""), "{out}");
    assert!(out.contains("not started yet"), "orders have to wait for the match: {out}");
    assert!(out.contains("Command Hub"), "{out}");
    // All found by AI players.
    for (answer, why) in [
        ("Usage: sites BUILDING", "an argument is missing"),
        ("A speed is between", "`nan` used to destroy the match"),
        ("A radius is", "a bad place used to be ignored"),
        ("Usage: wait", "`nan` is not a time"),
        ("You are out", "after giving up"),
        ("Stopping (without #999, gone)", "one dead unit used to cancel an order for all"),
        ("You have no unit 999", "but someone has to be left"),
        ("Two words", "a seed can have spaces"),
        ("Requires Ore Mine", "`sites` used to leave out what has to come first"),
    ] {
        assert!(out.contains(answer), "{why}: {out}");
    }
    assert!(out.contains("nonsense"), "a wrong word should be named: {out}");
}

#[test]
fn an_ai_plays_over_mcp() {
    let call = |id: u32, name: &str, args: Value| {
        json!({ "jsonrpc": "2.0", "id": id, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string()
    };
    let lines = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "test", "version": "1" } } }).to_string(),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string(),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }).to_string(),
        call(3, "practice", json!({ "seed": 7 })),
        call(4, "status", json!({})),
        call(5, "no_such_tool", json!({})),
    ];
    let out = talk("mcp", &lines);
    let answers: Vec<Value> = out.lines().map(|l| serde_json::from_str(l).expect("only JSON on stdout")).collect();
    let of = |id: u32| answers.iter().find(|a| a["id"] == id).unwrap_or_else(|| panic!("no answer to {id}: {out}"));
    assert_eq!(answers.len(), 5, "a notification gets no answer");
    assert!(of(1)["result"]["capabilities"]["tools"].is_object());
    let tools = of(2)["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().all(|t| t["inputSchema"]["type"] == "object") && tools.iter().any(|t| t["name"] == "orders"));
    assert!(of(3)["result"]["content"][0]["text"].is_string() && of(4)["result"]["isError"] != true);
    assert!(of(5)["error"].is_object() || of(5)["result"]["isError"] == true);
}
