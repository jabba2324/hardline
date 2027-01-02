//! Before a match: who plays, as which faction, from where, and whether they
//! are ready. It starts once everybody is.

use crate::{say, texts::text};
use crate::Match;
use crate::faction::Faction;
use crate::hex::Hex;
use crate::landmark::Mode;
use crate::map::{GameMap, MOST_PLAYERS, MapInfo, Size};
use crate::tech::TechTree;
use serde::{Deserialize, Serialize};

/// What players can choose from. They tell units, buildings and relay beams apart.
pub const COLOURS: [&str; 8] = ["green", "red", "yellow", "purple", "blue", "orange", "cyan", "white"];

/// The number of a colour given by name.
pub fn parse_colour(word: &str) -> Option<u8> {
    COLOURS.iter().position(|c| c.eq_ignore_ascii_case(word)).map(|i| i as u8)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lobby {
    pub players: Vec<Slot>,
    /// The host can change it until the match begins.
    pub map: MapInfo,
    /// How many players it has room for. It can begin with fewer, but not with one.
    pub seats: u8,
    /// Where on the map a player can start.
    pub starts: Vec<Hex>,
    /// How fast the match will run.
    pub speed: f32,
    /// Whether others may watch, and who does.
    pub watchable: bool,
    pub watchers: Vec<String>,
    /// Whether whoever opened it can start without anybody else, to explore.
    /// Servers for everyone don't allow it, so that they are free for matches.
    pub solo: bool,
    /// Play without the fog of war. Only for someone alone.
    pub reveal: bool,
    /// What it takes to win.
    pub mode: Mode,
    /// Only people can take a seat. It goes by what programs say they are.
    pub humans: bool,
    /// Minutes until the server closes the lobby, once there are few left.
    pub closing: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub name: String,
    /// Not a person.
    pub ai: bool,
    pub faction: Faction,
    /// Index into the lobby's `starts`. No two players share one.
    pub start: u8,
    /// Index into [`COLOURS`]. No two players share one either.
    pub colour: u8,
    /// Those with the same one are allies. Each is on their own at first.
    pub team: u8,
    pub ready: bool,
    pub connected: bool,
}

impl Lobby {
    pub fn new(info: MapInfo, map: &GameMap, seats: u8, speed: f32) -> Lobby {
        Lobby { players: vec![], map: info, seats, starts: map.starts.clone(), speed, watchable: true, watchers: vec![], solo: false, reveal: false, mode: Mode::default(), humans: false, closing: None }
    }

    /// Play on another map. Everybody has to look at it and get ready again.
    pub fn change_map(&mut self, info: MapInfo, map: &GameMap) {
        self.map = info;
        self.starts = map.starts.clone();
        for i in 0..self.players.len() {
            if self.players[i].start as usize >= self.starts.len() {
                let free = |s: &u8| self.players.iter().all(|p| p.start != *s);
                self.players[i].start = (0..self.starts.len() as u8).find(free).unwrap_or(0);
            }
            self.players[i].ready = false;
        }
    }

    /// Win by something else. Everybody has to agree to it again.
    pub fn change_mode(&mut self, mode: Mode) {
        if self.mode != mode {
            self.mode = mode;
            self.players.iter_mut().for_each(|p| p.ready = false);
        }
    }

    /// Keep AI players out, or let them in. Nobody is thrown out for it.
    pub fn for_humans(&mut self, on: bool) -> Result<(), String> {
        if let Some(p) = self.players.iter().find(|p| on && p.ai) {
            return Err(say!("server.an_ai_player_here", name = p.name));
        }
        self.humans = on;
        Ok(())
    }

    /// The size of map it takes for another number of seats, if there can be so many.
    pub fn room_for(&self, seats: u8) -> Result<Size, String> {
        if !(2..=MOST_PLAYERS).contains(&seats) {
            return Err(say!("server.match_for_2_players", MOST_PLAYERS = MOST_PLAYERS));
        }
        if (seats as usize) < self.players.len() {
            return Err(say!("server.there_are_players_here", players = self.players.len()));
        }
        Ok(Size::with_room(seats))
    }

    /// Teams that somebody is on.
    fn sides(&self) -> usize {
        let mut teams: Vec<u8> = self.players.iter().map(|p| p.team).collect();
        teams.sort();
        teams.dedup();
        teams.len()
    }

    /// Several players, but nobody to fight.
    pub fn one_side(&self) -> bool {
        self.players.len() > 1 && self.sides() < 2
    }

    /// Are there any teams of more than one?
    pub fn teams(&self) -> bool {
        self.sides() < self.players.len()
    }

    pub fn full(&self) -> bool {
        self.players.len() >= self.seats as usize
    }

    /// Take a seat, at first with a free start and a faction nobody has yet.
    pub fn sit(&mut self, name: String, ai: bool) -> Result<u8, String> {
        if ai && self.humans {
            return Err(text("server.match_for_humans_only").into());
        }
        if self.full() {
            return Err(text("server.match_full").into());
        }
        let faction = Faction::ALL.into_iter().find(|f| self.players.iter().all(|p| p.faction != *f)).unwrap_or_default();
        let start = (0..self.starts.len() as u8).find(|s| self.players.iter().all(|p| p.start != *s)).ok_or(text("server.no_start_free"))?;
        let colour = (0..COLOURS.len() as u8).find(|c| self.players.iter().all(|p| p.colour != *c)).ok_or(text("server.no_colour_free"))?;
        let team = (0..MOST_PLAYERS).find(|t| self.players.iter().all(|p| p.team != *t)).unwrap_or(0);
        self.players.push(Slot { name, ai, faction, start, colour, team, ready: false, connected: true });
        self.reveal &= self.alone();
        Ok(self.players.len() as u8 - 1)
    }

    /// Changing one's mind takes back being ready.
    pub fn choose(&mut self, who: u8, faction: Option<Faction>, start: Option<u8>, colour: Option<u8>, team: Option<u8>) -> Result<(), String> {
        if let Some(s) = start {
            if s as usize >= self.starts.len() {
                return Err(say!("server.there_are_only_starts", starts = self.starts.len()));
            }
            if let Some(p) = self.players.iter().enumerate().find(|(i, p)| *i != who as usize && p.start == s) {
                return Err(say!("server.has_start", name = p.1.name));
            }
        }
        if team.is_some_and(|t| t >= MOST_PLAYERS) {
            return Err(say!("server.teams_are_1", MOST_PLAYERS = MOST_PLAYERS));
        }
        if let Some(c) = colour {
            let name = COLOURS.get(c as usize).ok_or_else(|| say!("server.colours_are", colours = COLOURS.join(", ")))?;
            if let Some(p) = self.players.iter().enumerate().find(|(i, p)| *i != who as usize && p.colour == c) {
                return Err(say!("server.already", name = p.1.name, colour = name));
            }
            // How it looks changes nothing about being ready.
            self.players[who as usize].colour = c;
        }
        let me = &mut self.players[who as usize];
        let new = (faction.unwrap_or(me.faction), start.unwrap_or(me.start));
        if new != (me.faction, me.start) {
            (me.faction, me.start) = new;
            me.ready = false;
        }
        if let Some(t) = team.filter(|t| *t != me.team) {
            me.team = t;
            // Who is against whom concerns everybody.
            self.players.iter_mut().for_each(|p| p.ready = false);
        }
        Ok(())
    }

    pub fn ready(&mut self, who: u8, ready: bool) {
        self.players[who as usize].ready = ready;
    }

    /// Somebody is by themselves in a lobby where that is enough.
    pub fn alone(&self) -> bool {
        self.solo && self.players.len() == 1
    }

    pub fn set_reveal(&mut self, on: bool) -> Result<(), String> {
        if on && !self.alone() {
            return Err(text("server.map_can_only_be").into());
        }
        self.reveal = on;
        Ok(())
    }

    pub fn can_start(&self) -> bool {
        (self.sides() > 1 || self.alone()) && self.players.iter().all(|p| p.ready && p.connected)
    }

    pub fn begin(&self, map: GameMap, tech: TechTree) -> Match {
        let players = self.players.iter().map(|p| (p.name.clone(), p.faction, self.starts[p.start as usize])).collect();
        let mut game = Match::new(map, tech, players);
        game.speed = self.speed;
        game.play_for(self.mode);
        for (p, slot) in game.players.iter_mut().zip(&self.players) {
            (p.colour, p.ai) = (slot.colour, slot.ai);
        }
        game.team_up(&self.players.iter().map(|p| p.team).collect::<Vec<_>>());
        if self.reveal && self.alone() {
            game.reveal();
        }
        game
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_map_takes_everybody_back_to_choosing() {
        let with = |n: usize| (0..).map(|i| MapInfo::generate(Some(&format!("{i}")), None, Size::Small)).find(|m| m.1.starts.len() == n).unwrap();
        let ((many, a), (few, mut b)) = (with(4), with(3));
        b.starts.truncate(2);
        let mut l = Lobby::new(many, &a, 2, 1.0);
        for name in ["Ann", "Bob"] {
            l.sit(name.into(), false).unwrap();
        }
        l.choose(0, None, Some(3), None, None).unwrap();
        (0..2).for_each(|i| l.ready(i, true));
        l.change_map(few.clone(), &b);
        assert!(l.map == few && l.starts == b.starts && !l.can_start());
        assert_eq!((l.players[0].start, l.players[1].start), (0, 1), "start 4 is gone");
    }

    #[test]
    fn alone_is_enough_only_where_allowed() {
        let (info, map) = MapInfo::generate(Some("1"), None, Size::Small);
        let mut l = Lobby::new(info, &map, 2, 1.0);
        l.sit("Ann".into(), false).unwrap();
        l.ready(0, true);
        assert!(!l.can_start() && l.set_reveal(true).is_err());
        l.solo = true;
        assert!(l.can_start());
        l.set_reveal(true).unwrap();
        let m = l.begin(map.clone(), TechTree::embedded());
        assert!(m.view(0).sight(&map, &m.players[0].tech).tiles().iter().all(|t| *t));

        // Company ends that.
        l.sit("Bob".into(), false).unwrap();
        assert!(!l.can_start() && !l.reveal && l.set_reveal(true).is_err());
        l.ready(1, true);
        let m = l.begin(map.clone(), TechTree::embedded());
        assert!(!m.view(0).sight(&map, &m.players[0].tech).tiles().iter().all(|t| *t));
    }

    #[test]
    fn some_lobbies_are_for_people() {
        let (info, map) = MapInfo::generate(Some("1"), None, Size::Small);
        let mut l = Lobby::new(info, &map, 3, 1.0);
        l.sit("Ann".into(), false).unwrap();
        l.for_humans(true).unwrap();
        assert!(l.sit("Claude".into(), true).unwrap_err().contains("humans only"));
        l.for_humans(false).unwrap();
        l.sit("Claude".into(), true).unwrap();
        assert!(l.for_humans(true).unwrap_err().contains("Claude") && !l.humans, "who is in stays in");
        let m = l.begin(map, TechTree::embedded());
        assert_eq!(m.view(0).players.iter().map(|p| p.ai).collect::<Vec<_>>(), [false, true]);
    }

    #[test]
    fn a_match_starts_when_everybody_is_ready() {
        let (info, map) = MapInfo::generate(Some("1"), None, Size::Small);
        let mut l = Lobby::new(info, &map, 2, 2.0);
        assert_eq!(l.sit("Ann".into(), false), Ok(0));
        l.ready(0, true);
        assert!(!l.can_start(), "nobody to play against");
        assert_eq!(l.sit("Bob".into(), false), Ok(1));
        assert!(l.sit("Eve".into(), false).is_err());
        assert!(l.players[0].faction != l.players[1].faction && l.players[0].start != l.players[1].start);

        // Same faction, yes; same start, no.
        l.choose(1, Some(l.players[0].faction), None, None, None).unwrap();
        assert!(l.choose(1, None, Some(0), None, None).unwrap_err().contains("Ann"));
        assert!(l.choose(1, None, Some(9), None, None).is_err());
        l.ready(1, true);
        assert!(l.can_start());

        // A colour of one's own.
        assert!(l.choose(1, None, None, Some(l.players[0].colour), None).unwrap_err().contains("Ann"));
        assert!(l.choose(1, None, None, Some(99), None).is_err());
        l.choose(1, None, None, parse_colour("Cyan"), None).unwrap();
        assert!(l.can_start(), "still ready");
        assert_eq!(l.begin(map.clone(), TechTree::embedded()).view(0).players[1].colour, 6);

        // Second thoughts.
        l.choose(0, None, Some(l.starts.len() as u8 - 1), None, None).ok();
        let moved = l.players[0].start != 0;
        assert_eq!(l.can_start(), !moved);
        l.ready(0, true);
        l.players[1].connected = false;
        assert!(!l.can_start());
        l.players[1].connected = true;
        let m = l.begin(map, TechTree::embedded());
        assert_eq!(m.speed, 2.0);
        for (who, p) in l.players.iter().enumerate() {
            assert!(m.units.values().any(|u| u.owner == who as u8 && u.hex == l.starts[p.start as usize]));
        }
    }
}
