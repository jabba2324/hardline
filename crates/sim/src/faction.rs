//! The two sides. They play by the same rules with the same buildings, and differ
//! in looks and in their infantry.

use crate::texts::text;
use serde::{Deserialize, Serialize};

/// Which side a player, unit or building belongs to.
#[cfg_attr(feature = "bevy", derive(bevy_ecs::prelude::Component))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Faction {
    #[default]
    NeoAlliance,
    StarFederation,
}

impl Faction {
    pub const ALL: [Faction; 2] = [Faction::NeoAlliance, Faction::StarFederation];

    pub fn name(self) -> &'static str {
        match self {
            Faction::NeoAlliance => text("places.neoalliance"),
            Faction::StarFederation => text("places.starfederation"),
        }
    }

    /// Where there is little room.
    pub fn short(self) -> &'static str {
        match self {
            Faction::NeoAlliance => text("places.neoalliance_short"),
            Faction::StarFederation => text("places.starfederation_short"),
        }
    }

    pub fn motto(self) -> &'static str {
        match self {
            Faction::NeoAlliance => text("places.raw_concrete_cold_light"),
            Faction::StarFederation => text("places.iron_steam_furnace_smoke"),
        }
    }

    /// Files belonging to a faction start with this.
    pub fn prefix(self) -> &'static str {
        match self {
            Faction::NeoAlliance => "na",
            Faction::StarFederation => "sf",
        }
    }

    /// Accepts the name, a word from it or the prefix.
    pub fn parse(s: &str) -> Option<Faction> {
        match s.to_ascii_lowercase().as_str() {
            "neoalliance" | "alliance" | "na" => Some(Faction::NeoAlliance),
            "starfederation" | "federation" | "sf" => Some(Faction::StarFederation),
            _ => None,
        }
    }
}
