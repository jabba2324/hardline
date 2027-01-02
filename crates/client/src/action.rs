//! Everything a player can do, and how to say it in words.

use crate::session::Session;
use hardline_sim::Id;
use hardline_sim::faction::Faction;
use hardline_sim::hex::Hex;
use hardline_sim::landmark::{Landmark, Mode};
use hardline_sim::lobby::{COLOURS, parse_colour};
use hardline_sim::map::Biome;
use hardline_sim::proto::{Command, SPEEDS};
use hardline_sim::units::{Kind, Stance};
use hardline_sim::view::{Target, UnitView};

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Order(Command),
    /// In the lobby: change faction, start, colour or team, or several of them.
    /// All but the faction count from 0.
    Choose { faction: Option<Faction>, start: Option<u8>, colour: Option<u8>, team: Option<u8> },
    /// In the lobby, for whoever created the match: generate a map. The same
    /// seed always gives the same one; without a seed it is a random one. The
    /// seed decides the biome as well, unless one is asked for.
    Map { seed: Option<String>, biome: Option<Biome> },
    /// In the lobby, for whoever created the match: how many can play. The map
    /// changes its size if it has to.
    Seats(u8),
    /// In the lobby, for whoever created the match: what it takes to win.
    Mode(Mode),
    /// In the lobby, for whoever created the match: whether only people can play.
    Humans(bool),
    /// In the lobby, for someone alone where that is allowed: no fog of war.
    Reveal(bool),
    /// In the lobby; the match begins once everybody is.
    Ready(bool),
    /// 0 pauses. Only for whoever created the match.
    Speed(f32),
    /// Give up the seat.
    Leave,
}

/// How to write each action, for help texts.
pub const WORDS: &[(&str, &str)] = &[
    ("choose FACTION|START|COLOUR|team N", "in the lobby: alliance or federation, the number of a start position on the map, green, red, yellow, purple, blue, orange, cyan or white, or a team; whoever has the same team is an ally; several at once will do"),
    ("generate [SEED]", "in the lobby, for whoever created the match: make a new map from any text; the same text always gives the same map, none a random one"),
    ("landscape BIOME", "the same seed as alpine, desert, tundra or moon; only for whoever created the match"),
    ("seats N", "in the lobby: for how many players there is room, 2 to 8; more than 2 or 4 take a larger map; only for whoever created the match"),
    ("mode conquest|territory", "in the lobby: win by destroying every Command Hub, or also by holding objectives until there are 500 victory points; only for whoever created the match"),
    ("humans on|off", "in the lobby: only people can take a seat, no AI players; only for whoever created the match"),
    ("reveal", "in a lobby where you can start alone: play without fog of war; `unreveal` takes it back"),
    ("ready", "in the lobby: ready to begin; `unready` takes it back"),
    ("reverse UNITS Q,R", "the same, but vehicles and boats go backwards, a third slower, and keep facing the enemy; they do so by themselves for up to 3 hexes"),
    ("move UNITS Q,R", "send units somewhere; drones sent to a building site help to build it, and more drones build faster"),
    ("attack UNITS TARGET", "attack a unit or building by its number, or the ground at Q,R; turrets do so too, by their numbers, if it is in range"),
    ("stop UNITS", "drop what they are doing"),
    ("fly UNITS", "jet troopers take off: they cross anything and shoot from up there, but use energy and count as aircraft"),
    ("land UNITS", "jet troopers come down, where they are or on the nearest land"),
    ("board UNITS SHIP", "infantry goes on board a vehicle, ship or aircraft that carries some, by its number; ships come to the shore for them, the others to where they are"),
    ("unload UNITS [Q,R]", "ships put everybody ashore, near that place or else at the shore nearest to them; vehicles and aircraft let them out there, or right where they are"),
    ("mine UNITS [Q,R]", "a mine drone lays a mine there, after those it was told to lay before, or right where it is"),
    ("salvage UNITS WRECK", "Scrap Collectors take that wreck apart for its steel, by its number; left alone they look for wrecks near them, and after `stop` they don't"),
    ("strike BUILDING Q,R", "fire a charged super weapon at any place of the map, whether you see it or not; by the building's number"),
    ("bomb Q,R", "send the stealth bomber of an Airfield that you hold: its EMP bomb stops all vehicles, ships and buildings within 5 hexes for 30 seconds, yours as well, and brings down aircraft"),
    ("stance UNITS STANCE", "what they do about enemies by themselves: cease (never shoot), return (shoot back but stay), pursue (shoot back and follow until it is dead; the default) or attack (go for any enemy in range)"),
    ("build BUILDING Q,R", "place a building; a free drone goes and builds it"),
    ("make ITEM [BUILDING]", "queue a unit or research, at the building with that number or the best one"),
    ("cancel BUILDING", "take the last thing off a building's queue and get its price back; one that is still going up is given up, for the part of its price that is not built yet"),
    ("rally BUILDING Q,R|off", "where a barracks, factory or shipyard sends the units it makes from now on; by its number"),
    ("shutdown BUILDING", "stop a building, by its number: it uses nothing and does nothing until `startup BUILDING`, but still passes the relay link on"),
    ("deploy [UNIT]", "turn an MCV into a Command Hub where it stands"),
    ("speed X", "how fast the match runs: 1 is normal, 0 pauses; only for whoever created it"),
    ("surrender", "give up"),
];

pub fn parse_hex(s: &str) -> Option<Hex> {
    let (q, r) = s.trim_matches(['(', ')', '[', ']']).split_once(',')?;
    Some(Hex::new(q.trim().parse().ok()?, r.trim().parse().ok()?))
}

impl Session {
    /// Understand a command given in words. UNITS are numbers or kinds of units,
    /// separated by commas, or `all`, `army` (all that can fight) or `idle`.
    pub fn interpret(&self, words: &[&str]) -> Result<Action, String> {
        let usage = |verb: &str| {
            let (how, _) = WORDS.iter().find(|w| w.0.split(' ').next() == Some(verb)).unwrap();
            format!("Usage: {how}")
        };
        let place = |s: &str| parse_hex(s).ok_or_else(|| format!("'{s}' is not a place. Write it as Q,R, such as 12,-3"));
        let number = |s: &str| s.trim_start_matches('#').parse::<Id>().map_err(|_| format!("'{s}' is not a number"));
        let order = |c| Ok(Action::Order(c));
        let early = ["choose", "generate", "landscape", "seats", "mode", "humans", "reveal", "unreveal", "ready", "unready", "speed", "leave"];
        if self.watching() && words.first().is_some_and(|w| *w != "leave" && WORDS.iter().any(|k| k.0.split(' ').next() == Some(*w))) {
            return Err("You are only watching".into());
        }
        if self.lobby.is_some() && words.first().is_some_and(|w| !early.contains(w) && WORDS.iter().any(|k| k.0.split(' ').next() == Some(*w))) {
            return Err("The match has not started yet".into());
        }
        match words {
            ["choose", rest @ ..] if !rest.is_empty() => {
                let (mut faction, mut start, mut colour, mut team) = (None, None, None, None);
                let mut rest = rest.iter();
                while let Some(w) = rest.next() {
                    if let Some(n) = w.strip_prefix("team") {
                        // `team 2` as well as `team2`.
                        let n = if n.is_empty() { rest.next().copied().unwrap_or_default() } else { n };
                        team = Some(n.parse::<u8>().ok().and_then(|n| n.checked_sub(1)).ok_or("Which team? Write it as `team 2`")?);
                        continue;
                    }
                    match (Faction::parse(w), w.parse::<u8>()) {
                        (Some(f), _) => faction = Some(f),
                        (_, Ok(n)) if n > 0 => start = Some(n - 1),
                        _ => colour = Some(parse_colour(w).ok_or_else(|| format!("'{w}' is neither a faction, the number of a start, a colour nor a team. Colours are {}", COLOURS.join(", ")))?),
                    }
                }
                Ok(Action::Choose { faction, start, colour, team })
            }
            ["generate", seed @ ..] => Ok(Action::Map { seed: (!seed.is_empty()).then(|| seed.join(" ")), biome: None }),
            ["landscape", biome] => {
                let biome = Biome::parse(biome).ok_or("Landscapes are alpine, desert, tundra, moon and city")?;
                Ok(Action::Map { seed: Some(self.info.seed.clone()), biome: Some(biome) })
            }
            ["seats", n] => Ok(Action::Seats(n.parse().map_err(|_| usage("seats"))?)),
            ["mode", mode] => Ok(Action::Mode(Mode::parse(mode).ok_or("A match is for conquest or for territory")?)),
            ["humans", on @ ("on" | "off")] => Ok(Action::Humans(*on == "on")),
            ["reveal"] => Ok(Action::Reveal(true)),
            ["unreveal"] => Ok(Action::Reveal(false)),
            ["ready"] => Ok(Action::Ready(true)),
            ["unready"] => Ok(Action::Ready(false)),
            ["move", units, to] => order(Command::Move { units: self.units(units)?, to: place(to)? }),
            ["reverse", units, to] => order(Command::Reverse { units: self.units(units)?, to: place(to)? }),
            ["attack", units, target] => {
                let target = match parse_hex(target) {
                    Some(h) => Target::Ground(h),
                    None => {
                        let id = number(target)?;
                        self.target(id).ok_or_else(|| format!("You can't see anything with number {id}"))?
                    }
                };
                order(Command::Attack { units: self.units(units)?, target })
            }
            ["stop", units] => order(Command::Stop { units: self.units(units)? }),
            ["fly", units] => order(Command::Fly { units: self.units(units)?, on: true }),
            ["land", units] => order(Command::Fly { units: self.units(units)?, on: false }),
            ["board", units, ship] => {
                let ship = match number(ship) {
                    Ok(id) => id,
                    // The only one of its kind will do.
                    Err(_) => *self.units(ship)?.first().ok_or("Which ship or aircraft?")?,
                };
                order(Command::Board { units: self.units(units)?, ship })
            }
            ["unload", units] => order(Command::Unload { units: self.units(units)?, to: None }),
            ["unload", units, to] => order(Command::Unload { units: self.units(units)?, to: Some(place(to)?) }),
            ["mine", units] => order(Command::Lay { units: self.units(units)?, to: None }),
            ["mine", units, to] => order(Command::Lay { units: self.units(units)?, to: Some(place(to)?) }),
            ["salvage", units, wreck] => order(Command::Salvage { units: self.units(units)?, wreck: number(wreck)? }),
            ["strike", b, to] => {
                let at = match number(b) {
                    Ok(id) => id,
                    // There is only one of a kind.
                    Err(_) => self.maker_of(b)?,
                };
                order(Command::Strike { at, to: place(to)? })
            }
            ["bomb", to] => {
                let field = self.view.holding(self.you, Landmark::Airfield).ok_or("You hold no Airfield. Infantry captures one by standing beside it")?;
                order(Command::Strike { at: field.id, to: place(to)? })
            }
            ["stance", units, stance @ ..] if !stance.is_empty() => {
                let stance = Stance::parse(&stance.join(" ")).ok_or("Stances are cease, return, pursue and attack")?;
                order(Command::Stance { units: self.units(units)?, stance })
            }
            ["build", what, at] => {
                let b = self.tech.buildings.iter().find(|b| same(what, &b.id, &b.name));
                let b = b.ok_or_else(|| format!("There is no building called '{what}'"))?;
                order(Command::Build { building: b.id.clone(), at: place(at)?, drones: vec![] })
            }
            ["make", what, rest @ ..] if rest.len() < 2 => {
                let units = self.tech.units.iter().map(|u| (&u.id, &u.name));
                let research = self.tech.research.iter().map(|r| (&r.id, &r.name));
                let found = units.chain(research).find(|(id, name)| same(what, id, name));
                let item = found.ok_or_else(|| format!("There is no unit or research called '{what}'"))?.0.clone();
                let at = match rest.first() {
                    Some(b) => number(b)?,
                    None => self.maker(&item)?,
                };
                order(Command::Make { at, item })
            }
            ["cancel", b] => order(Command::Cancel { at: number(b)? }),
            ["rally", b, "off"] => order(Command::Rally { at: number(b)?, to: None }),
            ["rally", b, to] => order(Command::Rally { at: number(b)?, to: Some(place(to)?) }),
            ["shutdown", b] => order(Command::Power { at: number(b)?, on: false }),
            ["startup", b] => order(Command::Power { at: number(b)?, on: true }),
            ["deploy"] => {
                let mcv = self.mine().find(|u| self.tech.unit(&u.def).is_some_and(|d| d.deploys_into.is_some()));
                order(Command::Deploy { unit: mcv.ok_or("You have no MCV")?.id })
            }
            ["deploy", unit] => order(Command::Deploy { unit: number(unit)? }),
            ["speed", x] => {
                let x: f32 = x.trim_end_matches('x').parse().map_err(|_| usage("speed"))?;
                if x != 0.0 && !SPEEDS.contains(&x) {
                    return Err(format!("A speed is between {} and {}, or 0 to pause", SPEEDS.start(), SPEEDS.end()));
                }
                Ok(Action::Speed(x))
            }
            ["surrender"] => order(Command::Surrender),
            ["leave"] => Ok(Action::Leave),
            [verb, ..] if WORDS.iter().any(|w| w.0.split(' ').next() == Some(*verb)) => Err(usage(verb)),
            [verb, ..] => Err(format!("Unknown command '{verb}'")),
            [] => Err("Nothing to do".into()),
        }
    }

    /// The player's units.
    pub fn mine(&self) -> impl Iterator<Item = &UnitView> {
        self.view.units.iter().filter(|u| u.owner == self.view.you)
    }

    /// The player's turrets, which can be told what to fire at.
    fn guns(&self) -> impl Iterator<Item = Id> {
        self.view.buildings.iter().filter(|b| b.owner == self.view.you && self.tech.building(&b.def).is_some_and(|d| d.weapon.is_some())).map(|b| b.id)
    }

    /// Units asked for by number that are no more.
    pub fn gone(&self, which: &str) -> Vec<Id> {
        let ids = which.split(',').filter_map(|w| w.trim_start_matches('#').parse::<Id>().ok());
        ids.filter(|id| !self.mine().any(|u| u.id == *id) && !self.guns().any(|b| b == *id)).collect()
    }

    /// Some of a group may have died since the player last looked: the others
    /// still get their orders.
    fn units(&self, which: &str) -> Result<Vec<Id>, String> {
        let mut out = vec![];
        let gone = self.gone(which);
        let launched = |def: &str| self.tech.is_launched(def);
        for word in which.split(',').filter(|w| !w.is_empty()) {
            if let Ok(id) = word.trim_start_matches('#').parse::<Id>() {
                if !gone.contains(&id) {
                    out.push(id);
                }
                continue;
            }
            let mut found: Vec<Id> = self
                .mine()
                .filter(|u| {
                    let Some(d) = self.tech.unit(&u.def).filter(|d| !launched(&u.def) && d.kind != Kind::Mine) else { return false };
                    let fights = d.weapon.is_some() || d.by_riders() && u.own.as_ref().is_some_and(|o| !o.cargo.is_empty());
                    match word {
                        "all" => true,
                        "army" => fights,
                        "idle" => fights && !u.moving && u.own.as_ref().is_some_and(|o| o.attack.is_none()),
                        _ => same(word, &d.id, &d.name) || same(word.trim_end_matches('s'), &d.id, &d.name),
                    }
                })
                .map(|u| u.id)
                .collect();
            if found.is_empty() {
                return Err(format!("You have no units matching '{word}'"));
            }
            out.append(&mut found);
        }
        match gone.first() {
            _ if !out.is_empty() => Ok(out),
            // Who is on board is known by kind only.
            Some(id) if self.mine().any(|u| u.own.as_ref().is_some_and(|o| !o.cargo.is_empty())) => {
                Err(format!("You have no unit {id}, or it is on board another and has to get out first"))
            }
            Some(id) => Err(format!("You have no unit {id}")),
            None => Err("Which units?".into()),
        }
    }

    /// Tell a unit's number from a building's.
    pub fn target(&self, id: Id) -> Option<Target> {
        if self.view.units.iter().any(|u| u.id == id) {
            Some(Target::Unit(id))
        } else {
            self.view.buildings.iter().any(|b| b.id == id).then_some(Target::Building(id))
        }
    }

    /// The only building of the player's with that name.
    fn maker_of(&self, what: &str) -> Result<Id, String> {
        let def = self.tech.buildings.iter().find(|b| same(what, &b.id, &b.name)).ok_or_else(|| format!("There is no building called '{what}'"))?;
        let b = self.view.buildings.iter().find(|b| b.owner == self.view.you && b.def == def.id);
        b.map(|b| b.id).ok_or_else(|| format!("You have no {}", def.name))
    }

    /// The building to make something at: the one with the least to do.
    pub fn maker(&self, item: &str) -> Result<Id, String> {
        let research = self.tech.research(item).is_some();
        let makes = |b: &&hardline_sim::view::BuildingView| {
            let fits = |d: &hardline_sim::tech::BuildingDef| if research { d.researches } else { d.produces.iter().any(|p| p == item) };
            b.owner == self.view.you && b.site.is_none() && self.tech.building(&b.def).is_some_and(fits)
        };
        let queue = |b: &hardline_sim::view::BuildingView| b.work.as_ref().map_or(0, |w| w.queue.len());
        let best = self.view.buildings.iter().filter(makes).min_by_key(|b| (!b.online, b.off, queue(b), b.id));
        best.map(|b| b.id).ok_or_else(|| {
            let who = self.tech.buildings.iter().find(|d| if research { d.researches } else { d.produces.iter().any(|p| p == item) });
            who.map_or("Nothing makes that".into(), |d| format!("You need a finished {} for that", d.name))
        })
    }
}

/// Does a word name this? "battle_tank", "battle-tank" and "tank" all do.
fn same(word: &str, id: &str, name: &str) -> bool {
    let plain = |s: &str| s.to_lowercase().replace([' ', '-', '_'], "");
    plain(word) == plain(id) || plain(word) == plain(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever a player can order with the mouse can be said in words. A new
    /// command doesn't compile until it has a word here.
    #[test]
    fn every_order_has_a_word() {
        let word = |c: &Command| match c {
            Command::Move { .. } => "move",
            Command::Reverse { .. } => "reverse",
            Command::Attack { .. } => "attack",
            Command::Stop { .. } => "stop",
            Command::Fly { on: true, .. } => "fly",
            Command::Fly { on: false, .. } => "land",
            Command::Board { .. } => "board",
            Command::Unload { .. } => "unload",
            Command::Lay { .. } => "mine",
            Command::Salvage { .. } => "salvage",
            Command::Strike { .. } => "strike",
            Command::Stance { .. } => "stance",
            Command::Build { .. } => "build",
            Command::Make { .. } => "make",
            Command::Cancel { .. } => "cancel",
            Command::Rally { .. } => "rally",
            Command::Power { on: false, .. } => "shutdown",
            Command::Power { on: true, .. } => "startup",
            Command::Deploy { .. } => "deploy",
            Command::Surrender => "surrender",
        };
        assert_eq!(word(&Command::Surrender), "surrender");
        for w in ["move", "reverse", "attack", "stop", "fly", "land", "board", "unload", "mine", "salvage", "strike", "stance", "build", "make", "cancel", "rally", "shutdown", "deploy", "surrender"] {
            assert!(WORDS.iter().any(|(how, _)| how.split(' ').next() == Some(w)), "no help for '{w}'");
        }
    }
}
