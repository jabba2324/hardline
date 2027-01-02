//! The headless interface: takes commands in words and answers in words. What
//! can be done in a match is up to the session it shares with the graphical
//! client; here are only the ways to look at it.

use crate::{data, report};
use hardline_client::{Action, Form, Seat, Session, State, browse, find_match, index, look_up, nearby, parse_hex};
use hardline_sim::hex::Hex;
use hardline_sim::landmark::Mode;
use hardline_sim::Id;
use hardline_sim::proto::ServerInfo;
use serde_json::{Value, json};
use hardline_sim::map::{Biome, MOST_PLAYERS};
use hardline_sim::proto::SPEEDS;
use hardline_sim::tech::EMBEDDED;
use hardline_sim::view::{Event, Notice};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// How often to be told how things are. Nobody watches it move.
const HZ: f32 = 4.0;
const NAME: &str = "Headless";
/// Longest that `wait` waits, in seconds.
const LONGEST: f32 = 300.0;

const WAIT: &str = "Usage: wait [SECONDS] [RESOURCE AMOUNT], such as `wait 60 steel 200`";

pub struct Desk {
    session: Option<Session>,
    /// What happened and has not been told yet, with the time of play.
    news: VecDeque<(f32, Notice, String)>,
    last: Instant,
    /// When the last command came.
    asked: Instant,
    pub quit: bool,
    /// Where to note the seat, to get back to it after a crash.
    pub keep: Option<PathBuf>,
    /// Somebody types these commands, and no AI.
    human: bool,
}

/// How to write the commands that only look, or get into a match.
const USAGE: &[(&str, &str)] = &[
    ("servers", "servers"),
    ("create", "create [--players N] [--speed X] [--biome NAME] [--seed TEXT] [--unwatched] [--humans]"),
    ("join", "join CODE"),
    ("watch", "watch CODE"),
    ("rejoin", "rejoin"),
    ("practice", "practice [--seed TEXT] [--biome NAME]"),
    ("status", "status"),
    ("news", "news"),
    ("look", "look Q,R"),
    ("sites", "sites BUILDING"),
    ("menu", "menu"),
    ("tree", "tree [alliance|federation]"),
];

type Result<T = String> = std::result::Result<T, String>;

/// `--name value` anywhere in a command.
fn option<'a>(words: &mut Vec<&'a str>, name: &str) -> Option<&'a str> {
    let i = words.iter().position(|w| w.strip_prefix("--") == Some(name))?;
    (i + 1 < words.len()).then(|| {
        words.remove(i);
        words.remove(i)
    })
}

/// `--name` and all the words up to the next option.
fn text_option(words: &mut Vec<&str>, name: &str) -> Option<String> {
    let i = words.iter().position(|w| w.strip_prefix("--") == Some(name))?;
    let end = words[i + 1..].iter().position(|w| w.starts_with("--")).map_or(words.len(), |n| i + 1 + n);
    let text: Vec<&str> = words.drain(i..end).skip(1).collect();
    (!text.is_empty()).then(|| text.join(" "))
}

impl Desk {
    pub fn new() -> Desk {
        Desk { session: None, news: VecDeque::new(), last: Instant::now(), asked: Instant::now(), quit: false, keep: None, human: std::env::var("HARDLINE_HUMAN").is_ok_and(|v| v == "1") }
    }

    /// Is there a match to keep up with?
    pub fn busy(&self) -> bool {
        self.session.as_ref().is_some_and(|s| !matches!(s.state, State::Closed(_)))
    }

    /// How long nobody has asked for anything.
    pub fn quiet(&self) -> Duration {
        self.asked.elapsed()
    }

    /// Keep up with the match for a moment.
    pub fn idle(&mut self) {
        self.pass(Duration::from_millis(50));
    }

    fn pass(&mut self, time: Duration) {
        let Some(s) = &mut self.session else { return };
        if s.online() {
            s.wait(time);
        } else {
            std::thread::sleep(time);
            // Commands may have come in between; count all the time gone by.
            s.update(self.last.elapsed().as_secs_f32().min(1.0));
        }
        self.last = Instant::now();
        for e in s.events() {
            if let Event::Notice { kind, text } = e {
                self.news.push_back((s.view.time, kind, text));
            }
        }
        while self.news.len() > 200 {
            self.news.pop_front();
        }
    }

    fn session(&self) -> Result<&Session> {
        self.session.as_ref().ok_or("You are not in a match. Use `servers`, then `join` or `create`, or `practice`".into())
    }

    /// Carry out a command. With `--json` among its words, the answer is JSON,
    /// whether it worked or not.
    pub fn run(&mut self, words: &[&str]) -> Result {
        self.asked = Instant::now();
        self.pass(Duration::from_millis(1));
        let mut words = words.to_vec();
        let all = words.len();
        words.retain(|w| *w != "--json");
        if words.len() == all {
            return self.say(words);
        }
        self.data(words).map(|v| v.to_string()).map_err(|e| json!({ "error": e }).to_string())
    }

    fn data(&mut self, words: Vec<&str>) -> Result<Value> {
        let wait = words.first() == Some(&"wait");
        match words[..] {
            ["servers", ..] => {
                let mut words = words.to_vec();
                Ok(data::servers(&servers(&mut words)?.0))
            }
            ["menu"] => Ok(data::menu(self.session()?)),
            ["tree", ref side @ ..] => Ok(json!({ "text": crate::book::tree(side.first().copied())? })),
            ["sites", what] => data::sites(self.session()?, what),
            ["look", at] => data::look(self.session()?, parse_hex(at).ok_or("Write a place as Q,R")?),
            ["map", ref rest @ ..] => {
                let s = self.session()?;
                let (centre, radius) = region(s, rest)?;
                Ok(data::map(s, centre, radius))
            }
            ["status"] | ["wait", ..] | ["create" | "join" | "watch" | "rejoin" | "practice" | "ready" | "unready" | "choose" | "generate" | "landscape" | "reveal" | "unreveal", ..] => {
                // The news come along below, rather than in the words.
                let kept = std::mem::take(&mut self.news);
                let why = if words == ["status"] { String::new() } else if wait { self.wait(&words[1..])?.0 } else { self.say(words).map(|_| String::new())? };
                let news: Vec<Value> = kept.into_iter().chain(self.news.drain(..)).map(|(t, kind, text)| json!({ "time": t, "kind": kind, "text": text })).collect();
                let mut v = data::status(self.session()?);
                v["news"] = json!(news);
                if wait {
                    v["waited"] = json!(why);
                }
                Ok(v)
            }
            _ if self.session.is_some() && !USAGE.iter().any(|u| words.first() == Some(&u.0)) && words != ["quit"] && words != ["help"] => {
                let (text, id) = self.act(&words)?;
                Ok(json!({ "text": text, "id": id }))
            }
            _ => self.say(words).map(|text| json!({ "text": text })),
        }
    }

    fn say(&mut self, mut words: Vec<&str>) -> Result {
        // Others are told that an AI plays, unless it is a person who types.
        if let Some(i) = words.iter().position(|w| *w == "--human") {
            words.remove(i);
            self.human = true;
        }
        if words.first() == Some(&"servers") {
            let (all, note) = servers(&mut words)?;
            if words != ["servers"] {
                return Err("Usage: servers".into());
            }
            return Ok(report::servers(&all) + &note);
        }
        let list = option(&mut words, "index").map_or_else(index::default, Into::into);
        let server = option(&mut words, "server").map(String::from).or_else(|| std::env::var("HARDLINE_SERVER").ok());
        let name = option(&mut words, "name").map(String::from).or_else(|| std::env::var("HARDLINE_PLAYER").ok());
        let name = name.unwrap_or_else(|| NAME.into());
        let seed = text_option(&mut words, "seed");
        let biome = option(&mut words, "biome")
            .map(|s| Biome::parse(s).ok_or("Biomes are alpine, desert, tundra, moon and city"))
            .transpose()?;
        let speed = option(&mut words, "speed").map(|s| s.trim_end_matches('x').parse().map_err(|_| "A speed is a number")).transpose()?;
        if speed.is_some_and(|x: f32| !SPEEDS.contains(&x)) {
            return Err(format!("A speed is between {} and {}", SPEEDS.start(), SPEEDS.end()));
        }
        let mode = option(&mut words, "mode").map(|s| Mode::parse(s).ok_or("A match is for conquest or for territory")).transpose()?.unwrap_or_default();
        let seats = option(&mut words, "players").map(|s| s.parse().ok().filter(|n| (2..=MOST_PLAYERS).contains(n)).ok_or(format!("A match is for 2 to {MOST_PLAYERS} players"))).transpose()?;

        match words[..] {
            [] | [""] | ["help"] => Ok(report::HELP.trim().into()),
            ["create", ref rest @ ..] if rest.iter().all(|w| ["--unwatched", "--humans"].contains(w)) => {
                let (watchable, humans) = (!rest.contains(&"--unwatched"), rest.contains(&"--humans"));
                let address = match server {
                    Some(at) => at,
                    None => browse(&list)?.first().ok_or("There are no servers on the list. Name one with --server")?.url.clone(),
                };
                self.enter(Seat::Create { address, seed, biome, speed: speed.unwrap_or(1.0), watchable, seats: seats.unwrap_or(2), mode, humans }, &name)
            }
            ["join", code] => {
                let address = server.map_or_else(|| find_match(&list, code), Ok)?;
                self.enter(Seat::Join { address, code: code.into() }, &name)
            }
            ["watch", code] => {
                let address = server.map_or_else(|| find_match(&list, code), Ok)?;
                self.enter(Seat::Watch { address, code: code.into() }, &name)
            }
            ["rejoin"] => {
                let noted = self.keep.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).ok_or("There is no match to go back to")?;
                let [address, code, token, name] = noted.lines().collect::<Vec<_>>()[..] else { return Err("The note is damaged".into()) };
                let (address, code) = (address.to_string(), code.to_string());
                let seat = if token.is_empty() { Seat::Watch { address, code } } else { Seat::Rejoin { address, code, token: token.into() } };
                self.enter(seat, name)
            }
            ["practice"] => {
                let text = self.enter(Seat::Practice { seed, biome, tech: EMBEDDED.into() }, &name)?;
                if let Some(x) = speed {
                    self.session.as_mut().unwrap().act(Action::Speed(x));
                }
                Ok(text)
            }
            ["status"] => {
                let text = report::status(self.session()?);
                Ok(format!("{text}{}", self.told()))
            }
            ["news"] => {
                self.session()?;
                let news = self.told();
                Ok(if news.is_empty() { "Nothing new".into() } else { news.trim().into() })
            }
            ["map", ref rest @ ..] => {
                let s = self.session()?;
                let (centre, radius) = region(s, rest)?;
                Ok(report::map(s, centre, radius))
            }
            ["look", at] => Ok(report::tile(self.session()?, parse_hex(at).ok_or("Write a place as Q,R")?)),
            ["sites", what] => report::sites(self.session()?, what),
            ["menu"] => Ok(report::menu(self.session()?)),
            ["tree", ref side @ ..] => crate::book::tree(side.first().copied()),
            ["wait", ref rest @ ..] => {
                let (why, waited) = self.wait(rest)?;
                Ok(format!("{why} after {waited:.0}s\n{}{}", report::status(self.session()?), self.told()))
            }
            ["quit"] => {
                self.quit = true;
                if let Some(s) = &mut self.session {
                    s.act(Action::Leave);
                    s.update(0.0);
                }
                self.session = None;
                Ok("Bye".into())
            }
            [verb, ..] if USAGE.iter().any(|u| u.0 == verb) => Err(format!("Usage: {}", USAGE.iter().find(|u| u.0 == verb).unwrap().1)),
            _ => self.act(&words).map(|(text, id)| id.map_or(text.clone(), |id| format!("{text} (#{id})"))),
        }
    }

    fn enter(&mut self, seat: Seat, name: &str) -> Result {
        if self.busy() {
            return Err("You are in a match already. `leave` it first".into());
        }
        let s = Session::open_as(seat, name, !self.human, HZ, Form::Json)?;
        if let (Some(path), Some(at)) = (&self.keep, s.address()) {
            let _ = std::fs::write(path, [at, &s.code, &s.token, name].join("\n"));
        }
        self.news.clear();
        self.last = Instant::now();
        self.session = Some(s);
        Ok(report::status(self.session.as_ref().unwrap()))
    }

    /// An order, or something in the lobby. Waits to hear what came of it.
    fn act(&mut self, words: &[&str]) -> Result<(String, Option<Id>)> {
        self.session()?;
        let s = self.session.as_mut().unwrap();
        let action = s.interpret(words)?;
        let gone = match words {
            ["move" | "reverse" | "attack" | "stop" | "stance" | "fly" | "land" | "board" | "unload" | "mine" | "salvage", units, ..] => s.gone(units),
            _ => vec![],
        };
        let before = s.updates;
        let seq = s.act(action.clone());
        if action == Action::Leave {
            // Give the message time to go out.
            self.pass(Duration::from_millis(100));
            self.session = None;
            return Ok(("You left the match".into(), None));
        }
        let ordered = matches!(action, Action::Order(_));
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end {
            let s = self.session.as_mut().unwrap();
            if let Some(a) = s.answers().into_iter().find(|a| a.seq == seq) {
                // So that whatever is asked next takes the order into account.
                let (seen, soon) = (s.updates, Instant::now() + Duration::from_secs(1));
                while a.ok && ordered && s.online() && s.updates == seen && s.state == State::Playing && Instant::now() < soon {
                    s.wait(Duration::from_millis(20));
                }
                if !a.ok {
                    return Err(a.text);
                }
                let text = if a.text.is_empty() { report::status(s) } else { a.text + &without(&gone) };
                return Ok((text, a.id));
            }
            let refused = self.news.iter().position(|n| n.1 == Notice::Refused);
            if let Some(i) = refused.filter(|_| !ordered) {
                return Err(self.news.remove(i).unwrap().2);
            }
            // In the lobby the answer is how it looks afterwards.
            if !ordered && self.session()?.updates > before {
                let news = self.told();
                return Ok((format!("{}{news}", report::status(self.session()?)), None));
            }
            self.pass(Duration::from_millis(20));
        }
        Err("The server doesn't answer".into())
    }

    /// What happened since the last time.
    fn told(&mut self) -> String {
        if self.news.is_empty() {
            return String::new();
        }
        let lines: Vec<String> = self.news.drain(..).map(|(t, _, text)| format!("  {} {text}", report::clock(t))).collect();
        format!("\nNews:\n{}", lines.join("\n"))
    }

    /// Let the match go on until something happens that matters, or there is
    /// enough of something, or the time is up. Returns why it ended, and after
    /// how many seconds.
    fn wait(&mut self, words: &[&str]) -> Result<(String, f32)> {
        let (mut seconds, mut goal) = (10.0f32, None);
        match words {
            [] => {}
            [t] => seconds = t.trim_end_matches('s').parse().map_err(|_| WAIT)?,
            [.., last] if last.parse::<f32>().is_err() => return Err(WAIT.into()),
            [rest @ .., what, amount] if rest.len() < 2 => {
                let i = hardline_sim::economy::Stock::NAMES.iter().position(|n| n == what).ok_or("Resources are steel, ore, water and energy")?;
                goal = Some((i, amount.parse::<f32>().map_err(|_| "How much?")?));
                seconds = rest.first().map_or(Ok(60.0), |t| t.parse()).map_err(|_| "How many seconds?")?;
            }
            _ => return Err(WAIT.into()),
        }
        if !seconds.is_finite() {
            return Err(WAIT.into());
        }
        self.session()?;
        let have = |s: &Session, i: usize| s.view.economy.stock.array()[i] as i32;
        let start = Instant::now();
        let time = Duration::from_secs_f32(seconds.clamp(0.0, LONGEST));
        let in_lobby = self.session()?.lobby.clone();
        let why = loop {
            let s = self.session()?;
            if let State::Closed(why) = &s.state {
                break format!("The connection is gone: {why}");
            }
            if s.lobby != in_lobby {
                break if s.lobby.is_none() { "The match has begun".into() } else { "Something changed in the lobby".into() };
            }
            if let Some((i, amount)) = goal {
                if s.view.economy.stock.array()[i] >= amount {
                    break format!("You have {amount} {}", hardline_sim::economy::Stock::NAMES[i]);
                }
            }
            let matters = |n: &(f32, Notice, String)| match n.1 {
                Notice::Info => false,
                // Saving up: only trouble is worth breaking off for.
                Notice::Built | Notice::Ready | Notice::Research if goal.is_some() => false,
                _ => true,
            };
            if s.view.outcome.is_some() {
                break "The match is over".into();
            }
            if self.news.iter().any(matters) {
                break match goal {
                    Some((i, amount)) => format!("Not there yet, but something happened: {} of {amount} {}", have(s, i), hardline_sim::economy::Stock::NAMES[i]),
                    None => "Something happened".into(),
                };
            }
            if start.elapsed() >= time {
                break "Time is up".into();
            }
            self.pass(Duration::from_millis(50));
        };
        Ok((why, start.elapsed().as_secs_f32()))
    }
}

/// Servers on the list and hosts on the local network, or only the one asked for,
/// and what to say besides. Uses up the options.
fn servers(words: &mut Vec<&str>) -> Result<(Vec<ServerInfo>, String)> {
    let list = option(words, "index").map_or_else(index::default, Into::into);
    let server = option(words, "server").map(String::from).or_else(|| std::env::var("HARDLINE_SERVER").ok());
    if let Some(at) = server {
        return Ok((vec![look_up(&at, NAME)?], String::new()));
    }
    let near = std::thread::spawn(nearby);
    let listed = browse(&list);
    let mut all = near.join().ok().and_then(|n| n.ok()).unwrap_or_default();
    match listed {
        Ok(l) => {
            all.extend(l);
            Ok((all, String::new()))
        }
        Err(e) if all.is_empty() => Err(e),
        Err(e) => Ok((all, format!("\nOnly from your own network. {e}"))),
    }
}

/// What part of the map `map` is to show.
fn region(s: &Session, words: &[&str]) -> Result<(Option<Hex>, i32)> {
    let (centre, radius) = match words[..] {
        // All of it, for those with no base to look at.
        [] if s.watching() => (None, Ok(36)),
        [] => (None, Ok(10)),
        [at] if at.contains(',') => (Some(at), Ok(10)),
        [radius] => (None, radius.parse::<i32>()),
        [at, radius] => (Some(at), radius.parse()),
        _ => return Err("Usage: map [Q,R] [RADIUS]".into()),
    };
    let radius = radius.ok().filter(|r| (2..=40).contains(r)).ok_or("A radius is a number from 2 to 40")?;
    let centre = match centre {
        Some(at) => Some(parse_hex(at).ok_or("Write a place as Q,R")?),
        None => report::home(s),
    };
    if centre.is_some_and(|h| !s.map.contains(h)) {
        return Err("That is outside the map".into());
    }
    Ok((centre, radius))
}

/// Says which units an order no longer reached.
fn without(gone: &[u32]) -> String {
    let ids: Vec<String> = gone.iter().map(|id| format!("#{id}")).collect();
    if gone.is_empty() { String::new() } else { format!(" (without {}, gone)", ids.join(", ")) }
}
