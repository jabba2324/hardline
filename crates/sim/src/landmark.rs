//! What belongs to nobody at first and can be captured: the tech buildings, and the
//! objectives of a match for territory.

use crate::Id;
use crate::hex::Hex;
use serde::{Deserialize, Serialize};

/// What it takes to win.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Destroy every Command Hub of the others.
    #[default]
    Conquest,
    /// Or hold objectives until there are enough victory points.
    Territory,
}

impl Mode {
    pub const ALL: [Mode; 2] = [Mode::Conquest, Mode::Territory];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Conquest => "Conquest",
            Mode::Territory => "Territory",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Mode::Conquest => "Destroy every Command Hub of the others",
            Mode::Territory => "Hold objectives with infantry: 500 victory points win",
        }
    }

    pub fn parse(word: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.name().eq_ignore_ascii_case(word))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Landmark {
    Propaganda,
    ScrapYard,
    Comms,
    Airfield,
    /// The first, second or third of them.
    Objective(u8),
}

impl Landmark {
    /// Those that are buildings.
    pub const TECH: [Landmark; 4] = [Landmark::Propaganda, Landmark::ScrapYard, Landmark::Comms, Landmark::Airfield];

    pub fn name(self) -> &'static str {
        match self {
            Landmark::Propaganda => "Propaganda Centre",
            Landmark::ScrapYard => "Scrap Yard",
            Landmark::Comms => "Communications Centre",
            Landmark::Airfield => "Airfield",
            Landmark::Objective(0) => "Objective Anvil",
            Landmark::Objective(1) => "Objective Bastion",
            Landmark::Objective(_) => "Objective Crown",
        }
    }

    /// What it does for whoever holds it.
    pub fn about(self) -> &'static str {
        match self {
            Landmark::Propaganda => "Your infantry is half as likely to lose its nerve.",
            Landmark::ScrapYard => "Your vehicles cost 10% less steel.",
            Landmark::Comms => "Reveals the whole map, except near enemy jammers.",
            Landmark::Airfield => "A stealth bomber drops an EMP bomb anywhere on the map, and then takes 2:30 to reload.",
            Landmark::Objective(_) => "One victory point a second.",
        }
    }

    /// Names its model, its icon and, in commands, itself.
    pub fn id(self) -> &'static str {
        match self {
            Landmark::Propaganda => "propaganda",
            Landmark::ScrapYard => "scrap_yard",
            Landmark::Comms => "comms",
            Landmark::Airfield => "airfield",
            Landmark::Objective(_) => "objective",
        }
    }

    pub fn objective(self) -> bool {
        matches!(self, Landmark::Objective(_))
    }

    /// Infantry captures it from this many hexes away: on an objective, or beside a
    /// building.
    pub fn reach(self) -> i32 {
        if self.objective() { 0 } else { 2 }
    }
}

/// One of them, as everybody sees it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PostView {
    /// For orders to an airfield.
    pub id: Id,
    pub what: Landmark,
    pub at: Hex,
    pub owner: Option<u8>,
    /// Who is capturing it, and how much of that is done, from 0 to 1.
    pub taker: Option<u8>,
    pub progress: f32,
    /// Nothing moves, as there are enemies of each other.
    pub contested: bool,
    /// Seconds until the airfield's bomber is ready; 0 when it is.
    pub reload: Option<f32>,
    /// Stopped by an EMP.
    pub stunned: bool,
}
