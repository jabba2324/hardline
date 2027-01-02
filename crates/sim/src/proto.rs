//! Messages between clients and the server. As WebSocket text they are JSON; as
//! binary, the same in postcard's compact form. The server answers in kind.

use crate::Id;
use crate::faction::Faction;
use crate::hex::Hex;
use crate::landmark::Mode;
use crate::lobby::Lobby;
use crate::map::{Biome, MapInfo};
use crate::units::Stance;
use crate::view::{Event, Target, View};
use serde::{Deserialize, Serialize};

/// Clients and servers only talk to their own version.
pub const VERSION: u32 = 26;

/// What those still there are told when a match goes.
pub const CLOSED: &str = "The match was closed";

/// The same, when it was the server that wouldn't wait any longer.
pub const TOO_LATE: &str = "The lobby was closed, as the match didn't start in time";

/// Most who can watch one match.
pub const MOST_WATCHERS: usize = 8;

/// Slowest and fastest a match can be played, apart from pausing it at 0.
pub const SPEEDS: std::ops::RangeInclusive<f32> = 0.1..=4.0;

/// A speed a match can have, or `None` if it isn't a number.
pub fn speed(x: f32) -> Option<f32> {
    x.is_finite().then(|| if x <= 0.0 { 0.0 } else { x.clamp(*SPEEDS.start(), *SPEEDS.end()) })
}

pub const PORT: u16 = 7777;
/// Where an index of servers listens.
pub const INDEX_PORT: u16 = 7770;

/// An order to the player's own units and buildings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    /// Drones sent to a building site help to build it.
    Move { units: Vec<Id>, to: Hex },
    /// The same, but vehicles and boats that can go there backwards.
    Reverse { units: Vec<Id>, to: Hex },
    Attack { units: Vec<Id>, target: Target },
    Stop { units: Vec<Id> },
    /// Take off, or land: for infantry that can.
    Fly { units: Vec<Id>, on: bool },
    /// Infantry goes on board a ship, which comes to the shore for them.
    Board { units: Vec<Id>, ship: Id },
    /// Ships put everybody ashore: at the shore nearest to `to`, or to where
    /// they are.
    Unload { units: Vec<Id>, to: Option<Hex> },
    /// Mines, one for each place, the nearest unit first. Orders add up until something
    /// else is ordered. Without `to`, right where they are.
    Lay { units: Vec<Id>, to: Option<Hex> },
    /// What to do about enemies without being told.
    Stance { units: Vec<Id>, stance: Stance },
    /// Put up a building. `drones`, if idle, take the job; else any will.
    Build { building: String, at: Hex, drones: Vec<Id> },
    /// Queue a unit or research at one of the player's buildings.
    Make { at: Id, item: String },
    /// Take the last thing off a queue and get the price back; or give up a building
    /// that is still going up, for what of the price is not built yet; or take down a
    /// mine that has no ore left.
    Cancel { at: Id },
    /// Where a building sends the units it makes. Without `to` they wait outside.
    Rally { at: Id, to: Option<Hex> },
    /// Take a wreck apart: the nearest of those who can, and the others find
    /// something near it.
    Salvage { units: Vec<Id>, wreck: Id },
    /// Fire a super weapon that is charged, or send the bomber of an airfield.
    Strike { at: Id, to: Hex },
    /// Shut a building down, so that it uses nothing and does nothing, or start
    /// it again.
    Power { at: Id, on: bool },
    /// Turn an MCV into a Command Hub where it stands.
    Deploy { unit: Id },
    Surrender,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientMsg {
    /// Always first. `hz` is how often to send updates. `ai` is for whoever isn't a
    /// person: others get to see it, and some matches are for people only.
    Hello { version: u32, name: String, hz: f32, ai: bool },
    /// Ask for the server's name and its matches.
    List,
    /// Open a lobby for a new match. The seed of its map is any text; see `MapInfo`.
    Create { seed: Option<String>, biome: Option<Biome>, speed: f32, watchable: bool, seats: u8, mode: Mode, humans: bool },
    /// Enter the lobby of a match. Codes are not case sensitive.
    Join { code: String },
    /// In the lobby, for whoever created the match: generate another map. A
    /// random one without a seed; without a biome, the seed decides that too.
    Map { seed: Option<String>, biome: Option<Biome> },
    /// The same, for how many players there is room. That may take a larger or a
    /// smaller map, from the same seed.
    Seats { seats: u8 },
    /// The same, for what it takes to win.
    Mode { mode: Mode },
    /// The same, for whether only people can play. Everybody can still watch.
    Humans { on: bool },
    /// Look on, seeing everything and doing nothing. Possible at any time.
    Watch { code: String },
    /// In the lobby: change faction, start, colour, team or all of them. `start`,
    /// `colour` and `team` count from 0. Who has the same team as somebody else is
    /// their ally.
    Choose { faction: Option<Faction>, start: Option<u8>, colour: Option<u8>, team: Option<u8> },
    /// In the lobby, for someone alone where that is allowed: play without fog of war.
    Reveal { on: bool },
    /// In the lobby. The match begins once everybody is ready, or at once for
    /// someone alone where that is allowed.
    Ready { ready: bool },
    /// Take a seat back after losing the connection.
    Rejoin { code: String, token: String },
    Order { seq: u32, command: Command },
    /// Whoever created the match can change its speed; 0 pauses.
    Speed { speed: f32 },
    /// Give the seat up. This loses the match.
    Leave,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerMsg {
    Matches { server: String, matches: Vec<Listed> },
    Joined(Box<Joined>),
    /// Something changed in the lobby. Which of the players `you` are changes when
    /// somebody before you leaves.
    Lobby { lobby: Lobby, you: u8 },
    /// The match is on. Until then there are none of these.
    Update { view: Box<View>, events: Vec<Event> },
    /// Answer to the order with this `seq`.
    Reply { seq: u32, ok: bool, text: String, id: Option<Id> },
    /// Anything else that didn't work.
    Refused { text: String },
}

/// A match that can be joined or watched.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Listed {
    pub code: String,
    /// The first of them opened it.
    pub players: Vec<String>,
    pub biome: Biome,
    pub speed: f32,
    /// How many can play.
    pub seats: u8,
    /// Somebody has an ally.
    pub teams: bool,
    pub mode: Mode,
    /// Has begun. Until then there is a seat free, unless everybody is choosing.
    pub started: bool,
    pub full: bool,
    pub watchable: bool,
    /// No AI may play.
    pub humans: bool,
}

impl Listed {
    /// Waiting for a player.
    pub fn open(&self) -> bool {
        !self.started && !self.full
    }
}

/// What a server tells the index about itself, every few seconds.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Registration {
    /// Only the server that registered an address can change what it says.
    pub key: String,
    pub name: String,
    /// Where clients can reach it. Without one, the index takes the address the
    /// call came from and `port`.
    pub url: Option<String>,
    pub port: u16,
    pub version: u32,
    pub matches: Vec<Listed>,
}

/// A server in the index's list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ServerInfo {
    pub name: String,
    pub url: String,
    pub version: u32,
    pub matches: Vec<Listed>,
}

/// All a client needs to set up a match.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Joined {
    pub code: String,
    /// Proof of who has this seat, for `Rejoin`. Empty for those who watch.
    pub token: String,
    /// Which player, or `WATCHER`.
    pub you: u8,
    pub map: MapInfo,
    /// The server's tech.ron.
    pub tech: String,
}

/// Names are shown to other players, people and programs alike, so keep them
/// short and plain.
pub fn clean_name(name: &str) -> String {
    let name = clean(name, 20);
    if name.is_empty() { "Commander".into() } else { name }
}

/// Up to `most` harmless characters of some text.
pub fn clean(text: &str, most: usize) -> String {
    let ok = |c: &char| c.is_alphanumeric() || " -_.'".contains(*c);
    text.chars().filter(ok).take(most).collect::<String>().trim().into()
}

/// Send over a binary connection.
pub fn pack<T: Serialize>(msg: &T) -> Vec<u8> {
    postcard::to_allocvec(msg).expect("messages can always be written")
}

pub fn unpack<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, String> {
    postcard::from_bytes(bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_kept_short_and_plain() {
        assert_eq!(clean_name("  Ann-Marie \n\u{1b}[31m<b>"), "Ann-Marie 31mb");
        assert_eq!(clean_name("<>\n"), "Commander");
        assert_eq!(clean_name(&"x".repeat(99)).len(), 20);
    }

    #[test]
    fn messages_read_the_same_in_both_forms() {
        let order = ClientMsg::Order { seq: 3, command: Command::Attack { units: vec![4], target: Target::Ground(Hex::new(2, -5)) } };
        let json = serde_json::to_string(&order).unwrap();
        assert_eq!(json, r#"{"order":{"seq":3,"command":{"attack":{"units":[4],"target":{"ground":[2,-5]}}}}}"#);
        let back: ClientMsg = unpack(&pack(&serde_json::from_str::<ClientMsg>(&json).unwrap())).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), json);
    }
}
