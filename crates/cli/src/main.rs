//! hardline-cli: plays Hardline without graphics, from a shell, a script or an AI.
//!
//! Each call is one command. The match goes on in between, held by a process in
//! the background that this starts by itself. `hardline-cli play` reads commands
//! from standard input instead, and `hardline-cli mcp` serves them as tools to
//! AI programs that speak the Model Context Protocol. With `--json`, answers are
//! for programs, each on a line of its own.

mod background;
mod book;
mod data;
mod desk;
mod mcp;
mod report;

use desk::Desk;
use std::io::{BufRead, Write};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// A command, and where the answer goes.
pub struct Request {
    pub words: Vec<String>,
    pub reply: Sender<Result<String, String>>,
}

/// Carry out requests, and keep up with the match in between. Ends when nobody
/// can send any more, or the desk says it is done.
pub fn attend(desk: &mut Desk, requests: Receiver<Request>, done: impl Fn(&Desk) -> bool) {
    loop {
        match requests.recv_timeout(Duration::from_millis(if desk.busy() { 1 } else { 100 })) {
            Ok(r) => {
                let words: Vec<&str> = r.words.iter().map(String::as_str).collect();
                let _ = r.reply.send(desk.run(&words));
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => desk.idle(),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
        }
        if done(desk) {
            return;
        }
    }
}

/// Print, unless nobody is reading any more, as with `| head`.
fn say(text: &str) {
    if writeln!(std::io::stdout(), "{text}").is_err() {
        std::process::exit(0);
    }
}

fn main() {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    // Several can run on one machine, for example to play two sides.
    let mut session = std::env::var("HARDLINE_SESSION").unwrap_or_else(|_| "default".into());
    if let Some(i) = words.iter().position(|w| w == "--session")
        && i + 1 < words.len()
    {
        session = words.remove(i + 1);
        words.remove(i);
    }
    if session.is_empty() || !session.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        eprintln!("A session's name can only have letters, digits, - and _");
        std::process::exit(2);
    }
    // After `play` it goes for every answer.
    let json = words.iter().any(|w| w == "--json");
    let first = words.first().map(String::as_str);
    let result = match first {
        None | Some("help" | "-h" | "--help") => {
            say(report::HELP.trim());
            return;
        }
        // Needs no match, and nobody in the background.
        Some("tree") if !json => book::tree(words.get(1).map(String::as_str)),
        Some("mcp") => return mcp::serve(),
        Some("play") => return play(json),
        Some("--background") => return background::serve(&session),
        _ => background::ask(&session, &words),
    };
    match result {
        Ok(text) => say(&text),
        // Programs read what comes out, whichever way it went.
        Err(text) if json => {
            say(&text);
            std::process::exit(1);
        }
        Err(text) => {
            eprintln!("{text}");
            std::process::exit(1);
        }
    }
}

/// Commands from standard input, a line each.
fn play(json: bool) {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let mut words: Vec<String> = line.split_whitespace().map(Into::into).collect();
            if words.is_empty() {
                continue;
            }
            if json {
                words.push("--json".into());
            }
            let (reply, answer) = channel();
            if tx.send(Request { words, reply }).is_err() {
                return;
            }
            match answer.recv() {
                Ok(Ok(text) | Err(text)) if json => say(&text),
                Ok(Ok(text)) => say(&format!("{text}\n")),
                Ok(Err(text)) => say(&format!("Error: {text}\n")),
                Err(_) => return,
            }
            let _ = std::io::stdout().flush();
        }
    });
    attend(&mut Desk::new(), rx, |_| false);
}
