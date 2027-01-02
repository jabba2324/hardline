//! What a match looks like in words.

use hardline_client::{Item, Offer, Session, State};
use hardline_sim::economy::Stock;
use hardline_sim::economy::{RESERVE, sun_height};
use hardline_sim::hex::Hex;
use hardline_sim::landmark::{Landmark, Mode};
use hardline_sim::lobby::COLOURS;
use hardline_sim::map::Terrain;
use hardline_sim::economy::Economy;
use hardline_sim::proto::{ServerInfo, VERSION};
use hardline_sim::sites::ore_near;
use hardline_sim::tech::{BuildingDef, Footprint, a};
use hardline_sim::units::{Kind, Stance};
use hardline_sim::view::{BuildingView, Outcome, Target, UnitView, WreckView};
use std::fmt::Write;

pub const HELP: &str = r#"
Hardline: a real-time strategy game on a hex map, played in words.

Getting into a match
  servers                 list servers and games on your network, and their matches
  join CODE               enter a match's lobby
  watch CODE              look on, seeing all sides and touching nothing
  create [--unwatched] [--humans] [--players N] [--mode conquest|territory]
                          open a lobby for others to join, 2 to 8 in all, 2 if you don't say;
                          nobody can watch if unwatched. What the modes are is under `mode`;
                          `--humans` keeps AI players out
  practice                a match alone, without a server
  rejoin                  back into the last match, after a crash
    options: --server ADDRESS (else the server list is used)  --index URL
             --name NAME  --seed TEXT  --biome alpine|desert|tundra|moon|city  --speed X
    `--human` if you are a person: whoever plays through this program is shown as an AI
    otherwise, and can't join matches for humans only. HARDLINE_HUMAN=1 does the same
    `--json` after any command answers in JSON, for scripts; see PLAYING.md
In the lobby
  choose alliance|federation    choose NUMBER (a start position)    ready    unready
  choose COLOUR           green, red, yellow, purple, blue, orange, cyan or white
  choose team N           whoever has the same team as you is your ally: you see what they see,
                          and don't shoot at each other. Everybody is on their own at first
  seats N                 host only: room for 2 to 8 players; the map grows with it
  generate [SEED]         host only: a new map from any text, always the same one for
                          the same text, or a random one
  landscape BIOME         host only: the same seed as alpine, desert, tundra, moon or city
  mode conquest|territory host only: win by destroying every Command Hub, or in territory also
                          by holding three objectives until you have 500 victory points
  humans on|off           host only: no AI players; they can still watch
  reveal                  alone in a game hosted on your network: no fog of war
Looking
  status                  everything you have, enemies in sight, and news
  menu                    what you can build, make and research, and what it costs
  tree [alliance|federation]
                          tables of all buildings, research and units, the enemy's too
  sites BUILDING          the best places for a building
  map [Q,R] [RADIUS]      the land around a place (your base if you leave it out)
  look Q,R                one tile
  news                    what happened since you last asked
  wait [SECONDS]          until something happens; `wait 60 steel 200` until you have 200 steel,
                          or there is trouble
Orders
  move UNITS Q,R          attack UNITS TARGET     stop UNITS
  reverse UNITS Q,R
  stance UNITS cease|return|pursue|attack    what they do about enemies by themselves
  fly UNITS, land UNITS   jet troopers take off and come down
  board UNITS CARRIER     infantry gets into an APC, flak truck, frigate, flak boat, helix or chinnuk
  unload CARRIERS [Q,R]   and out again, near that place or where it is
  mine UNITS [Q,R]        a mine drone lays a mine there
  salvage UNITS WRECK     Scrap Collectors take that wreck apart for its steel; they also
                          look for wrecks near them by themselves
  strike BUILDING Q,R     fire a charged super weapon at any place of the map
  bomb Q,R                send the stealth bomber of an Airfield you hold: its EMP stops all
                          vehicles and buildings within 5 hexes for 30 s, yours as well
  build BUILDING Q,R      make ITEM [BUILDING]    cancel BUILDING    deploy [UNIT]
  rally BUILDING Q,R      where it sends the units it makes; `rally BUILDING off` keeps them there
    `cancel` takes the last thing off a queue, or gives up a building that is still
    going up, or takes down a mine that has no ore left
  shutdown BUILDING, startup BUILDING    stop its running costs and its work, and start it again
  speed X (host only; 0 pauses)    surrender    leave
    UNITS: numbers or kinds, separated by commas (4,7 or tank), all, army or idle
    TARGET: the number of an enemy unit or building, or a place Q,R
    Turrets take `attack` and `stop` too, by their numbers

How to play
  The match runs in real time and does not wait for you. Places are hexes Q,R.
  1. `deploy` your MCV: it becomes a Command Hub. Without it nothing works.
  2. `make drone`. Builder Drones put up everything else. A hub guides three of
     them, and each can have three building sites to do; walls don't count.
  3. Build power (windmill as NeoAlliance, tesla as StarFederation), pump (by
     water), mine (on ore) and steelworks. Steel pays for everything. `sites mine`
     finds places. A hub only has room for so much of everything: spend it.
     Ore runs out: look for the next patch before a mine is empty.
  4. Every building needs a relay link: at most 8 hexes to the next linked one,
     back to the hub. A relay post bridges gaps. Offline buildings do nothing.
  5. barracks and factory make units; an academy researches more, and what it
     takes to build an aircraft_factory (aviation) and a shipyard (naval). A depot
     near units reloads their ammo, for steel; an aircraft_factory does so for
     aircraft. Units charge their energy near any of your relay posts.
  6. Units shoot back when hit and follow the attacker; `stance` changes that.
     To start a fight, `attack`. Turrets fire at enemies by themselves, and walls
     keep them out but let your own units through; research defences for better ones.
     Infantry takes less damage in a forest, a nest or a house of a town. An academy
     unlocks better infantry in two steps: veterans, then elites.
  7. You only see enemies near your own units and buildings. Now and then a
     lightning storm gives more power, but units see and shoot less far.
  8. Vehicles, aircraft and buildings leave wrecks, which a StarFederation Scrap
     Collector turns into steel.
  9. Late in a match an academy unlocks a super weapon, one for each player. It
     charges for minutes, and everybody is told when there is one: go and find it.
  10. Tech buildings belong to whoever captures them: put infantry beside one for 15
     seconds, with no enemy near it. Each gives its owner something; see `status`.
  11. Destroy the enemy's Command Hub to win. In a match for territory holding
     objectives wins as well: infantry captures one by standing right on it.
"#;

pub fn clock(t: f32) -> String {
    format!("{}:{:02}", t as i32 / 60, t as i32 % 60)
}

fn place(h: Hex) -> String {
    format!("{},{}", h.q, h.r)
}

pub fn servers(all: &[ServerInfo]) -> String {
    if all.is_empty() {
        return "No servers are on the list".into();
    }
    let mut s = String::new();
    for info in all {
        if info.version != VERSION {
            let _ = writeln!(s, "{} ({}): another version of Hardline", info.name, info.url);
            continue;
        }
        let _ = writeln!(s, "{} ({}){}", info.name, info.url, if info.matches.is_empty() { ": no matches. `create` one" } else { "" });
        for m in &info.matches {
            let who = m.players.join(if m.teams { ", " } else { " against " }) + if m.teams { " (teams)" } else { "" } + if m.mode == Mode::Territory { ", for territory," } else { "" } + if m.humans { ", humans only," } else { "" };
            let how = match (m.open(), m.started) {
                (true, _) => format!("{who} waiting, {} of {} seats free: `join {}`", m.seats as usize - m.players.len().min(m.seats as usize), m.seats, m.code),
                (_, true) => format!("{who}, being played"),
                _ => format!("{who}, about to start"),
            };
            let watch = if m.watchable && !m.open() { format!(": `watch {}`", m.code) } else { String::new() };
            let _ = writeln!(s, "  {}  {how}{watch}. {} map, speed {}x", m.code, m.biome.name(), m.speed);
        }
    }
    s.trim_end().into()
}

/// The middle of what the player has.
pub fn home(s: &Session) -> Option<Hex> {
    let hub = s.view.buildings.iter().find(|b| b.owner == s.you && s.tech.building(&b.def).is_some_and(|d| d.hub));
    hub.map(|b| b.at).or_else(|| s.mine().next().map(|u| u.hex))
}

fn lobby(s: &Session) -> String {
    let l = s.lobby.as_ref().unwrap();
    let mut out = format!("In the lobby{}. {} map with seed \"{}\", speed {}x\n", if s.online() { format!(" of match {}", s.code) } else { String::new() }, s.map.biome.name(), s.info.seed, l.speed);
    for (i, p) in l.players.iter().enumerate() {
        let ready = if p.ready { "ready" } else { "not ready" };
        let you = if i as u8 == s.you { " (you)" } else { "" };
        let gone = if p.connected { "" } else { ", connection lost" };
        let _ = writeln!(out, "  {}{you}{}: {}, start {}, {}, team {}, {ready}{gone}", p.name, if p.ai { " (AI)" } else { "" }, p.faction.name(), p.start + 1, COLOURS[p.colour as usize % COLOURS.len()], p.team + 1);
    }
    let _ = writeln!(out, "  {} of {} seats taken, on a map of {} by {}", l.players.len(), l.seats, s.map.width, s.map.height);
    let _ = writeln!(out, "  Mode: {}. {}", l.mode.name().to_lowercase(), l.mode.about());
    if l.humans {
        out += "  For humans only: no AI can take a seat\n";
    }
    if l.reveal {
        out += "  The map will be revealed\n";
    }
    if l.alone() {
        out += "  Nobody else is here. `ready` starts the match alone\n";
    } else if !l.full() {
        out += if l.players.len() > 1 { "  Others can still join\n" } else { "  Waiting for another player\n" };
    }
    if l.one_side() {
        out += "  You are all on one team: somebody has to be against you\n";
    }
    if let Some(minutes) = l.closing {
        let _ = writeln!(out, "  THE SERVER CLOSES THIS LOBBY in {minutes} min unless the match starts");
    }
    if !l.watchers.is_empty() {
        let _ = writeln!(out, "  Watching: {}", l.watchers.join(", "));
    }
    let far = |h: Hex| l.starts.iter().enumerate().map(|(i, s)| format!("{} from {}", s.distance(h), i + 1)).collect::<Vec<_>>().join(", ");
    if l.mode == Mode::Territory {
        out += "Objectives:\n";
        for (i, h) in s.map.objectives.iter().enumerate() {
            let _ = writeln!(out, "  {} at {}: hexes {}", Landmark::Objective(i as u8).name(), place(*h), far(*h));
        }
    }
    out += "Tech buildings:\n";
    for (what, h) in &s.map.landmarks {
        let _ = writeln!(out, "  {} at {}: hexes {}. {}", what.name(), place(*h), far(*h), what.about());
    }
    out += "Start positions:\n";
    for (i, h) in l.starts.iter().enumerate() {
        let away = |b: &Hex| h.distance(*b);
        let others: Vec<String> =
            l.starts.iter().enumerate().filter(|(k, _)| *k != i).map(|(k, b)| format!("{} hexes to start {}", away(b), k + 1)).collect();
        let ore = h.spiral(8).into_iter().filter(|t| s.map.is_ore_site(*t)).count();
        let _ = writeln!(out, "  {} at {}: {ore} ore tiles near, {}", i + 1, place(*h), others.join(", "));
    }
    if s.watching() {
        return out + "You are watching. The match begins when all players are ready";
    }
    out + "Use `choose` and then `ready`. The match begins when everybody is ready"
}

fn amounts(e: &Economy) -> String {
    let (stock, net, room) = (e.stock.array(), e.net.array(), e.room.array());
    let one = |i: usize| {
        let cap = if room[i] > 0.0 { format!("/{:.0}", room[i]) } else { String::new() };
        // More is made than fits: the rate alone would look as if there were none to spare.
        let full = if e.full(i) && net[i] < 0.05 {
            ", full".into()
        } else if i == 0 && net[0] < -0.05 && stock[0] > RESERVE {
            format!(", {:.0}s left", (stock[0] - RESERVE) / -net[0])
        } else {
            String::new()
        };
        format!("{} {}{cap} ({:+.1}/s{full})", Stock::NAMES[i], stock[i] as i32, (net[i] * 10.0).round() / 10.0 + 0.0)
    };
    let mut out = [3, 2, 1, 0].map(one).join(" | ");
    if e.power < 0.995 {
        let _ = write!(out, "\nENERGY SHORT: everything runs at {:.0}%. {}", e.power * 100.0, kept(net[0]));
    }
    if e.flow < 0.995 {
        let _ = write!(out, "\nWATER SHORT: what needs it runs at {:.0}%. {}", e.flow * 100.0, kept(net[1]));
    }
    out
}

fn unit(s: &Session, u: &UnitView) -> String {
    let Some(d) = s.tech.unit(&u.def) else { return String::new() };
    let mut out = format!("  #{} {} at {}: health {:.0}/{:.0}", u.id, d.name, place(u.hex), u.health, u.whole);
    if u.level > 0 {
        let _ = write!(out, ", VETERAN level {}", u.level);
    }
    if u.kind != d.kind {
        out += ", in the air";
    }
    if u.under {
        out += ", under water";
    }
    if u.low {
        out += ", down to let infantry on or off";
    }
    if u.cover {
        out += ", in cover";
    }
    if u.kind != Kind::Flying && s.map.get(u.hex).is_some_and(|t| t.high) {
        out += ", on high ground";
    }
    if u.pinned {
        out += if u.kind == Kind::Vehicle { ", SUPPRESSED (slow, shoots worse)" } else { ", SUPPRESSED (crawls, shoots worse)" };
    }
    if u.stunned {
        out += ", STOPPED BY AN EMP";
    }
    let Some(o) = &u.own else { return out + if u.moving { ", moving" } else { "" } };
    let _ = write!(out, ", energy {:.0}/{:.0}", o.energy, d.energy);
    if let (Some(have), Some(max)) = (o.ammo, d.ammo) {
        let _ = write!(out, ", ammo {have}/{max}");
    }
    if o.kills > 0 {
        let _ = write!(out, ", {} kills", o.kills);
    }
    if o.fleeing {
        let _ = write!(out, ", FLEEING, takes no orders");
    } else if let Some(t) = o.attack {
        let what = match t {
            Target::Unit(id) | Target::Building(id) => format!("#{id}"),
            Target::Ground(h) => place(h),
        };
        let _ = write!(out, ", attacking {what}{}", if u.aim.is_some() { "" } else { " (closing in)" });
    } else if let Some(w) = o.scrap {
        let _ = write!(out, ", {} wreck #{w}", if u.mending.is_some() { "taking apart" } else if u.moving { "on its way to" } else { "at" });
    } else if let Some(j) = o.job {
        let _ = write!(out, ", {} #{j}", if u.building.is_some() { "building" } else { "on its way to build" });
    } else if u.mending.is_some() {
        out += if d.defuses.is_some() { ", defusing a mine" } else if d.mends.as_ref().is_some_and(|m| m.steel == 0.0) { ", healing" } else { ", repairing" };
    } else if let Some(ship) = o.boarding {
        let _ = write!(out, ", boarding #{ship}");
    } else if let Some(h) = o.laying.first() {
        let _ = write!(out, ", laying a mine at {}{}", place(*h), if o.laying.len() > 1 { format!(" and {} more", o.laying.len() - 1) } else { String::new() });
    } else if let Some(h) = o.path.last() {
        let _ = write!(out, ", moving to {}", place(*h));
    } else {
        out += ", idle";
    }
    if d.carries > 0 {
        let mut who: std::collections::BTreeMap<&str, u32> = Default::default();
        o.cargo.iter().for_each(|c| *who.entry(&c.def).or_default() += 1);
        let list: Vec<String> = who.iter().map(|(k, n)| format!("{n} {k}")).collect();
        let _ = write!(out, ", {}", if list.is_empty() { "empty".into() } else { format!("carrying {}", list.join(", ")) });
    }
    if (d.weapon.is_some() || d.by_riders() && !o.cargo.is_empty()) && o.stance != Stance::default() {
        let _ = write!(out, ", stance {}", o.stance.word());
    }
    if o.jammed {
        out += ", JAMMED (shoots less far)";
    }
    out + if o.loading { ", reloading" } else { "" } + if o.charging { ", charging" } else { "" }
}

fn building(s: &Session, b: &BuildingView) -> String {
    let Some(d) = s.tech.building(&b.def) else { return String::new() };
    let mut out = format!("  #{} {} at {}: health {:.0}/{:.0}", b.id, d.name, place(b.at), b.health, d.health);
    if let Some(c) = &b.site {
        let _ = write!(out, ", {:.0}% built", c.progress / c.total * 100.0);
        if b.owner == s.you && !c.unaided && c.builders == 0 {
            out += ", waiting for a drone";
        }
    } else if b.stunned {
        out += ", STOPPED BY AN EMP";
    } else if !b.online {
        out += ", OFFLINE (no relay link)";
    } else if b.off {
        out += ", SHUT DOWN";
    }
    if let (Some(done), Some(how)) = (b.charge, d.strike) {
        let left = (how.charge - done).ceil();
        out += &if left > 0.0 { format!(", charging: {left:.0}s left at full power") } else { format!(", CHARGED: `strike {} Q,R`", b.id) };
    }
    if let Some(lasts) = s.lasts(d, b.at).filter(|_| b.owner == s.you || s.watching()) {
        out += &if lasts <= 0.0 { format!(", NO ORE LEFT: `cancel {}` takes it down", b.id) } else { format!(", {:.0} ore left for {lasts:.0}s", s.ore_around(b.at).0) };
    }
    if let Some(front) = b.work.as_ref().and_then(|w| w.queue.first()) {
        let w = b.work.as_ref().unwrap();
        let (name, _, total) = s.tech.item(front).unwrap_or(("?", Stock::default(), 1.0));
        let _ = write!(out, ", making {name} {:.0}%", w.progress / total * 100.0);
        if w.queue.len() > 1 {
            let _ = write!(out, ", then {}", w.queue[1..].join(", "));
        }
    }
    if let Some(to) = b.work.as_ref().and_then(|w| w.rally) {
        let _ = write!(out, ", new units go to {}", place(to));
    }
    if b.seen { out } else { out + ", as last seen" }
}

pub fn status(s: &Session) -> String {
    match &s.state {
        State::Closed(why) if s.view.outcome.is_none() => return format!("The match is gone: {why}"),
        State::Reconnecting(why) => return format!("Lost the connection ({why}). Trying to get it back"),
        State::Playing | State::Closed(_) => {}
    }
    if s.lobby.is_some() {
        return lobby(s);
    }
    let v = &s.view;
    let mut out = String::new();
    match v.outcome {
        Some(Outcome::Won) => out += "YOU WON. ",
        Some(Outcome::Lost) => out += "YOU LOST. ",
        Some(Outcome::Draw) => out += "A DRAW. ",
        Some(Outcome::WonBy(team)) => {
            let _ = write!(out, "OVER: {} won. ", v.names(team));
        }
        None => {}
    }
    let sun = if sun_height(v.day) > 0.0 {
        format!("day {}", v.days)
    } else {
        format!("night {}", v.days)
    };
    let speed = if v.speed == 0.0 { "PAUSED".into() } else { format!("speed {}x", v.speed) };
    let rules = &s.tech.storm;
    let storm = if v.weather.storm {
        format!(", LIGHTNING STORM ({}x power, {:.0}% less sight, and range of units)", rules.energy, (1.0 - rules.range) * 100.0)
    } else {
        String::new()
    };
    let _ = writeln!(out, "{} played, {sun}{storm}, {speed}", clock(v.time));
    out += &posts(s);
    if s.watching() {
        for (i, (p, e)) in v.players.iter().zip(&v.economies).enumerate() {
            let gone = if p.out { ", out" } else if p.connected { "" } else { ", not connected" };
            let team = if v.teams() { format!(", team {}", p.team + 1) } else { String::new() };
            let _ = write!(out, "\n{} ({}{team}{}){gone}\n{}", p.name, p.faction.name(), if p.ai { ", AI" } else { "" }, amounts(e));
            for b in v.buildings.iter().filter(|b| b.owner == i as u8) {
                let _ = write!(out, "\n{}", building(s, b));
            }
            for u in v.units.iter().filter(|u| u.owner == i as u8 && u.kind != Kind::Mine) {
                let _ = write!(out, "\n{}", unit(s, u));
            }
            let mines = v.units.iter().filter(|u| u.owner == i as u8 && u.kind == Kind::Mine).count();
            if mines > 0 {
                let _ = write!(out, "\n  {mines} mines");
            }
        }
        return out;
    }
    if v.outcome.is_none() && v.players.get(v.you as usize).is_some_and(|p| p.out) {
        out += "YOU ARE OUT of the match. You can keep watching, or `leave`\n";
    }
    for (i, p) in v.players.iter().enumerate() {
        let who = if i as u8 == v.you { "You" } else if v.ours(i as u8) { "Ally" } else { "Enemy" };
        let _ = write!(out, "{who}: {} ({}{}){}  ", p.name, p.faction.name(), if p.ai { ", AI" } else { "" }, if p.out { ", OUT" } else if p.connected { "" } else { ", not connected" });
    }
    let _ = write!(out, "\n{}", amounts(&v.economy));
    if v.outcome.is_none() && !v.economy.owned.is_empty() {
        let scene = s.scene();
        let _ = write!(out, "\nBuilder Drones {}/{} | building sites {}/{}", scene.drones + scene.hatching, scene.most_drones(), scene.backlog, scene.most_sites());
    }
    let mut group = |title: &str, lines: Vec<String>| {
        if !lines.is_empty() {
            let _ = write!(out, "\n{title}:\n{}", lines.join("\n"));
        }
    };
    group("Your buildings", v.buildings.iter().filter(|b| b.owner == v.you).map(|b| building(s, b)).collect());
    let mines = |yours: bool| -> Vec<String> {
        let all = v.units.iter().filter(|u| u.kind == Kind::Mine && if yours { u.owner == v.you } else { !v.ours(u.owner) });
        let all: Vec<String> = all.map(|u| if yours { place(u.hex) } else { format!("#{} at {}", u.id, place(u.hex)) }).collect();
        if all.is_empty() { vec![] } else { vec![format!("  {}", all.join("  "))] }
    };
    group("Your units", v.units.iter().filter(|u| u.owner == v.you && u.kind != Kind::Mine).map(|u| unit(s, u)).collect());
    group("Your mines", mines(true));
    group("Enemy mines found (your units go round them; infantry can shoot them)", mines(false));
    let ally = |o: u8| o != v.you && v.ours(o);
    let named = |o: u8, line: String| format!("{line} ({})", v.players[o as usize].name);
    group("Your allies' units", v.units.iter().filter(|u| ally(u.owner) && u.kind != Kind::Mine).map(|u| named(u.owner, unit(s, u))).collect());
    group("Your allies' buildings", v.buildings.iter().filter(|b| ally(b.owner)).map(|b| named(b.owner, building(s, b))).collect());
    let many = v.players.len() > 2;
    let foe = |o: u8, line: String| if many { named(o, line) } else { line };
    group("Enemy units in sight", v.units.iter().filter(|u| !v.ours(u.owner) && u.kind != Kind::Mine).map(|u| foe(u.owner, unit(s, u))).collect());
    group("Enemy buildings known", v.buildings.iter().filter(|b| !v.ours(b.owner)).map(|b| foe(b.owner, building(s, b))).collect());
    group("Wrecks in sight", v.wrecks.iter().map(|w| format!("  #{} {} at {}: {:.0} steel", w.id, wreck_name(s, w), place(w.hex), w.steel)).collect());
    group("Radiation", v.fallout.iter().map(|f| format!("  {:.0} hexes around {}, for {:.0}s", f.wide.ceil(), place(Hex::from_plane(f.at.into())), f.left)).collect());
    out
}

/// Victory points, and who holds what.
fn posts(s: &Session) -> String {
    let (v, mut out) = (&s.view, String::new());
    if v.territory() {
        let one = |(team, points): &(u8, f32)| {
            let held = v.posts.iter().filter(|p| p.what.objective() && p.owner.is_some_and(|o| v.players[o as usize].team == *team)).count();
            format!("{} {points:.0} (+{held}/s)", v.names(*team))
        };
        let _ = writeln!(out, "Victory points, {:.0} win: {}", s.tech.landmarks.goal, v.points.iter().map(one).collect::<Vec<_>>().join(", "));
    }
    let name = |o: u8| if o == s.you { "you".into() } else { v.players.get(o as usize).map_or(String::new(), |p| p.name.clone()) };
    for p in &v.posts {
        let _ = write!(out, "  #{} {} at {}: {}", p.id, p.what.name(), place(p.at), p.owner.map_or("nobody's".into(), |o| format!("held by {}", name(o))));
        if let Some(t) = p.taker {
            let _ = write!(out, ", {} capturing it, {:.0}%", if t == s.you { "you are".into() } else { format!("{} is", name(t)) }, p.progress * 100.0);
        }
        if p.contested {
            out += ", CONTESTED: nobody gets on with it";
        }
        if p.stunned {
            out += ", stopped by an EMP";
        }
        if let Some(left) = p.reload.filter(|_| p.owner.is_some()) {
            out += &if left > 0.0 { format!(", bomber ready in {left:.0}s") } else if p.owner == Some(s.you) { ", BOMBER READY: `bomb Q,R`".into() } else { ", bomber ready".into() };
        }
        if !p.what.objective() {
            let _ = write!(out, ". {}", p.what.about());
        }
        out.push('\n');
    }
    out
}

fn wreck_name(s: &Session, w: &WreckView) -> String {
    let name = if w.building { s.tech.building(&w.def).map(|d| &d.name) } else { s.tech.unit(&w.def).map(|d| &d.name) };
    name.unwrap_or(&w.def).clone()
}

/// What a building makes, uses and holds.
fn rates(b: &BuildingDef) -> String {
    let mut out = String::from(if b.footprint == Footprint::Large { " Takes 7 flat tiles." } else { "" });
    let made = b.makes.describe();
    if !made.is_empty() {
        let _ = write!(out, " Makes {made} per second{}", if b.stormy { " (more in a storm)" } else { "" });
        if b.per_ore > 0.0 {
            let _ = write!(out, ", and {} more per ore tile", b.per_ore);
        }
        out += ".";
    }
    let used = b.uses.describe();
    if !used.is_empty() {
        let _ = write!(out, " Uses {used} per second.");
    }
    if b.storage != Stock::default() {
        let _ = write!(out, " Room for {}.", b.storage.describe());
    }
    if let Some(s) = &b.strike {
        let _ = write!(out, " {}.", s.describe());
    }
    if let Some(w) = &b.weapon {
        let _ = write!(out, " Range {}, damage {:.0} every {}s.", w.range, w.damage, w.every);
        w.bonuses().for_each(|b| out += &format!(" {b}."));
    }
    if b.shelters > 0 {
        let _ = write!(out, " Room for {}.", b.shelters);
    }
    if b.heals > 0.0 {
        let _ = write!(out, " Heals those inside, {} health a second.", b.heals);
    }
    if b.suppresses > 0 {
        let _ = write!(out, " Within {} hexes enemy infantry can only crawl, enemy vehicles are slow, and both shoot worse.", b.suppresses);
    }
    if b.sonar > 0 {
        let _ = write!(out, " Notices what is under water within {} hexes.", b.sonar);
    }
    if !b.linked {
        out += " Needs no relay link.";
    }
    out
}

fn offer(id: &str, o: &Offer) -> String {
    let note = if o.done {
        "done".into()
    } else if !o.note.is_empty() {
        o.note.clone()
    } else if o.enabled {
        "available".into()
    } else {
        "too expensive now".into()
    };
    let cost = o.cost.describe();
    format!("  {id}: {} [{}] {note}. {}", o.name, if cost.is_empty() { "free" } else { &cost }, o.about)
}

const WATCHING: &str = "You are only watching. `status` shows what both players have";

pub fn menu(s: &Session) -> String {
    if s.lobby.is_some() {
        return lobby(s);
    }
    if s.watching() {
        return WATCHING.into();
    }
    let mut out = format!("You have {}\nbuild:", amounts(&s.view.economy));
    for b in &s.tech.buildings {
        if let Some(o) = s.offer(Item::Building(&b.id), None) {
            let _ = write!(out, "\n{}{}", offer(&b.id, &o), rates(b));
        }
    }
    for b in s.tech.buildings.iter().filter(|b| !b.produces.is_empty()) {
        let have = s.view.buildings.iter().any(|v| v.owner == s.you && v.def == b.id && v.site.is_none());
        let _ = write!(out, "\nmake, at {}{}:", a(&b.name), if have { "" } else { " (you have none)" });
        for u in &b.produces {
            if let Some(o) = s.offer(Item::Unit(u), None) {
                let _ = write!(out, "\n{}", offer(u, &o));
                for w in s.tech.unit(u).into_iter().flat_map(|d| d.weapons()) {
                    let _ = write!(out, " {}: range {}, damage {:.0} every {}s", w.round.name(), w.range, w.damage, w.every);
                    if !w.melee {
                        let _ = write!(out, ", {:.0} with all its ammo", w.damage * (s.tech.unit(u).and_then(|d| d.ammo).unwrap_or(0) / w.rounds) as f32);
                    }
                    out.push('.');
                    w.bonuses().for_each(|b| out += &format!(" {b}."));
                }
                if let Some(d) = s.tech.unit(u) {
                    d.gifts().for_each(|g| out += &format!(" {g}."));
                }
            }
        }
    }
    let academy = s.view.buildings.iter().any(|v| v.owner == s.you && v.site.is_none() && s.tech.building(&v.def).is_some_and(|d| d.researches));
    let _ = write!(out, "\nmake, at an Academy{}:", if academy { "" } else { " (you have none)" });
    for r in &s.tech.research {
        if let Some(o) = s.offer(Item::Research(&r.id), None) {
            let _ = write!(out, "\n{}", offer(&r.id, &o));
        }
    }
    out
}

pub fn sites(s: &Session, what: &str) -> Result<String, String> {
    if s.watching() {
        return Err(WATCHING.into());
    }
    let def = s.tech.buildings.iter().find(|b| b.id.eq_ignore_ascii_case(what)).ok_or_else(|| format!("There is no building called '{what}'"))?;
    let found = s.sites(&def.id, 8)?;
    if found.is_empty() {
        return Err(format!("There is no place for {} near your base. Build Relay Posts further out", a(&def.name)));
    }
    let scene = s.scene();
    let mut out = format!("Places for {}, best first:", a(&def.name));
    for h in found {
        let link = if scene.works_at(def, h) { "" } else { ", OUT OF RELAY RANGE: needs a relay post in between" };
        let ore = if def.per_ore > 0.0 { format!(", {} ore tiles with {:.0} ore", ore_near(&s.map, h), s.ore_around(h).0) } else { String::new() };
        let away = home(s).map_or(0, |b| b.distance(h));
        let way = if scene.blocks_way(def, h).is_some() { ", closes a way through" } else { "" };
        let _ = write!(out, "\n  {}  {away} hexes from the hub{ore}{link}{way}", place(h));
    }
    if let Err(e) = scene.can_start(def) {
        let _ = write!(out, "\n{e}");
    }
    Ok(out)
}

/// About the reserve, for when something is short.
fn kept(net: f32) -> &'static str {
    if net > 0.05 { "The 30 kept for your orders fill up first" } else { "Buildings leave the last 30 for your orders" }
}

fn letter(t: Terrain) -> char {
    match t {
        Terrain::DeepWater | Terrain::Water => '~',
        Terrain::Beach | Terrain::Plains => '.',
        Terrain::Forest => 'f',
        Terrain::House => '#',
        Terrain::Ruin => '%',
        Terrain::Landmark => 'T',
        Terrain::Objective => '*',
        Terrain::Hills => 'h',
        Terrain::Mountain | Terrain::Peak => '^',
    }
}

pub fn map(s: &Session, centre: Option<Hex>, radius: i32) -> String {
    let middle = Hex::from_offset(s.map.width / 2, s.map.height / 2);
    let centre = centre.unwrap_or_else(|| s.lobby.as_ref().map_or(middle, |l| l.starts[l.players.get(s.you as usize).map_or(0, |p| p.start as usize)]));
    let (col, row) = centre.to_offset();
    let mut out = format!(
        "Around {}. Each row is one R; the first tile's Q is given, and Q goes up by 1 to the right. Odd rows sit half a tile further right.\n",
        place(centre)
    );
    for r in (row - radius).max(0)..=(row + radius).min(s.map.height - 1) {
        let first = (col - radius).max(0);
        let _ = write!(out, "R{r:>3} Q{:>4} {}", Hex::from_offset(first, r).q, if r & 1 == 1 { " " } else { "" });
        for c in first..=(col + radius).min(s.map.width - 1) {
            let h = Hex::from_offset(c, r);
            let t = s.map.get(h).unwrap();
            // Those who watch see the first team as theirs.
            let first = s.view.players.first().map(|p| p.team);
            let who = |owner: u8, mine: char, ally: char, theirs: char| {
                if owner == s.you || s.watching() && s.view.players.get(owner as usize).map(|p| p.team) == first {
                    mine
                } else if s.view.ours(owner) {
                    ally
                } else {
                    theirs
                }
            };
            let mine = |u: &UnitView| u.kind == Kind::Mine;
            let there = |mines: bool| s.view.units.iter().find(|u| u.hex == h && mine(u) == mines);
            let unit = there(false).or(there(true)).map(|u| if mine(u) { who(u.owner, 'm', '+', '!') } else { who(u.owner, 'u', 'v', 'e') });
            let building = s.occupied.get(&h).and_then(|id| s.view.buildings.iter().find(|b| b.id == *id));
            let building = building.map(|b| if b.at == h { who(b.owner, 'B', 'A', 'E') } else { who(b.owner, 'b', 'a', 'x') });
            let start = s.lobby.as_ref().and_then(|l| l.starts.iter().position(|x| *x == h)).map(|i| char::from(b'1' + i as u8));
            let goal = s.lobby.as_ref().is_some_and(|l| l.mode == Mode::Territory) && s.map.objectives.contains(&h);
            let ground = if t.ore { 'o' } else if goal { '*' } else if s.map.is_street(h) { ':' } else { letter(t.terrain) };
            // Up there the same in capitals.
            let ground = match ground {
                '.' | 'h' if t.ramp => '/',
                '.' if t.high => '=',
                'o' | 'f' | 'h' if t.high => ground.to_ascii_uppercase(),
                other => other,
            };
            out.push(start.or(unit).or(building).unwrap_or(ground));
            out.push(' ');
        }
        out.truncate(out.trim_end().len());
        out.push('\n');
    }
    let v = &s.view;
    let (yours, enemy) = match v.players.first().filter(|_| s.watching()) {
        Some(p) => {
            let others: Vec<&str> = v.players.iter().filter(|o| o.team != p.team).map(|o| o.name.as_str()).collect();
            (v.names(p.team), others.join(", "))
        }
        None => ("yours".into(), "enemy".into()),
    };
    let allies = if v.players.iter().enumerate().any(|(i, _)| i as u8 != s.you && v.ours(i as u8)) { " | allies: A, a, v, +" } else { "" };
    out + &format!(". clear  o ore  f forest  # house  % ruin  : street  T tech building  * objective  h hills  ^ mountain  = clear high ground (O, F and H: ore, forest and hills up there), behind cliffs  / ramp up to it  ~ water | {yours}: B building, b its other tiles, u unit, m mine{allies} | {enemy}: E, x, e, !")
}

fn whose(s: &Session, owner: u8) -> String {
    match s.view.players.get(owner as usize) {
        Some(p) if s.watching() => format!("  {}:", p.name),
        _ if owner == s.you => String::new(),
        Some(p) if s.view.ours(owner) => format!("  your ally {}:", p.name),
        Some(p) if s.view.players.len() > 2 => format!("  ENEMY {}:", p.name),
        _ => "  ENEMY".into(),
    }
}

pub fn tile(s: &Session, h: Hex) -> String {
    let Some(t) = s.map.get(h) else { return "That is outside the map".into() };
    let kind = s.map.house_kind(h);
    let what = match (kind, t.terrain) {
        (Some(k), Terrain::Ruin) => format!("Ruin of {}", a(k.name).to_lowercase()),
        (Some(k), _) => k.name.into(),
        _ if s.map.is_street(h) => "Street".into(),
        _ => t.terrain.name().to_string(),
    };
    let mut out = format!("{}: {what}, level {}", place(h), t.level);
    if let Some(b) = home(s) {
        let _ = write!(out, ", {} hexes from your base", b.distance(h));
    }
    if t.ore {
        let _ = write!(out, ", iron ore ({:.0} left)", s.ore(h).map_or(0.0, |o| o.0));
    }
    if s.map.is_shore(h) {
        out += ", next to water";
    }
    if t.high {
        out += ", high ground: 1 hex more range and sight against what is below";
    }
    if t.ramp {
        out += ", on a ramp to high ground";
    }
    let cliffs: Vec<String> = s.map.cliffs(h).into_iter().map(|d| h.neighbor(d)).map(place).collect();
    if !cliffs.is_empty() {
        let _ = write!(out, ", with a cliff between it and {}", cliffs.join(" "));
    }
    if t.terrain == Terrain::Forest {
        out += ", cover for infantry";
    }
    if s.view.felled.contains(&h) {
        out += ", where a forest has been flattened";
    }
    if t.terrain == Terrain::Ruin {
        out += ", cover for infantry; vehicles can't cross it";
    }
    if t.terrain == Terrain::House {
        out += ", cover for infantry, who can go in while no enemy is inside";
        let whole = kind.map_or(0.0, |k| k.health);
        let left = s.view.battered.iter().find(|b| b.0 == h).map_or(100, |b| b.1);
        let _ = write!(out, ". It takes {:.0} more damage to bring it down on them (attack {})", whole * left as f32 / 100.0, place(h));
    }
    if let Some(p) = s.view.posts.iter().find(|p| h.distance(p.at) <= if p.what.objective() { 0 } else { 1 }) {
        let _ = write!(out, ", {}{}", p.what.name(), p.owner.and_then(|o| s.view.players.get(o as usize)).map_or(", nobody's".into(), |p| format!(", held by {}", p.name)));
    }
    if s.lobby.is_none() && !s.sight.sees(h) {
        out += ", out of your sight";
    }
    if let Some(b) = s.occupied.get(&h).and_then(|id| s.view.buildings.iter().find(|b| b.id == *id)) {
        let _ = write!(out, "\n{}{}", whose(s, b.owner), building(s, b));
    }
    for w in s.view.wrecks.iter().filter(|w| w.hex == h) {
        let _ = write!(out, "\n  wreck #{} of {}: {:.0} steel", w.id, a(&wreck_name(s, w)), w.steel);
    }
    for u in s.view.units.iter().filter(|u| u.hex == h) {
        let _ = write!(out, "\n{}{}", whose(s, u.owner), unit(s, u));
    }
    out
}
