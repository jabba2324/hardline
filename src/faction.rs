//! The two sides. They play by the same rules (tech.ron) and differ in looks:
//! each has its own models, icons and HUD colours.

use crate::NewGame;
use bevy::prelude::*;

/// Which side a unit or building belongs to.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Faction {
    #[default]
    NeoAlliance,
    StarFederation,
}

/// HUD colours and shapes.
pub struct Theme {
    pub panel: Color,
    pub edge: Color,
    pub button: Color,
    pub hover: Color,
    pub off: Color,
    pub active: Color,
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    pub corner: f32,
}

impl Faction {
    pub const ALL: [Faction; 2] = [Faction::NeoAlliance, Faction::StarFederation];

    pub fn name(self) -> &'static str {
        match self {
            Faction::NeoAlliance => "NeoAlliance",
            Faction::StarFederation => "StarFederation",
        }
    }

    pub fn motto(self) -> &'static str {
        match self {
            Faction::NeoAlliance => "Chrome, glass and clean light. The future, already polished.",
            Faction::StarFederation => "Rivets, brass and steam. If it still turns, it still fights.",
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

    pub fn theme(self) -> Theme {
        match self {
            Faction::NeoAlliance => Theme {
                panel: Color::srgba(0.055, 0.085, 0.12, 0.93),
                edge: Color::srgb(0.42, 0.72, 0.92),
                button: Color::srgb(0.13, 0.21, 0.29),
                hover: Color::srgb(0.20, 0.36, 0.49),
                off: Color::srgb(0.09, 0.115, 0.14),
                active: Color::srgb(0.16, 0.48, 0.68),
                text: Color::srgb(0.90, 0.95, 0.99),
                dim: Color::srgb(0.50, 0.58, 0.65),
                accent: Color::srgb(0.47, 0.82, 1.0),
                corner: 7.0,
            },
            Faction::StarFederation => Theme {
                panel: Color::srgba(0.105, 0.075, 0.055, 0.94),
                edge: Color::srgb(0.72, 0.42, 0.18),
                button: Color::srgb(0.24, 0.16, 0.105),
                hover: Color::srgb(0.40, 0.235, 0.12),
                off: Color::srgb(0.145, 0.115, 0.095),
                active: Color::srgb(0.62, 0.31, 0.09),
                text: Color::srgb(0.98, 0.92, 0.83),
                dim: Color::srgb(0.62, 0.54, 0.46),
                accent: Color::srgb(1.0, 0.60, 0.24),
                corner: 1.0,
            },
        }
    }
}

/// The person at the keyboard.
#[derive(Resource, Default)]
pub struct Player {
    pub faction: Faction,
}

/// The screen for choosing a side, while it is up. The game waits.
#[derive(Component)]
pub struct Picker;

pub fn choosing(picker: Query<(), With<Picker>>) -> bool {
    !picker.is_empty()
}

/// Start over on the same map as `faction`.
pub fn join(commands: &mut Commands, faction: Faction) {
    commands.queue(move |world: &mut World| {
        world.resource_mut::<Player>().faction = faction;
        let seed = world.resource::<crate::GameMapRes>().0.seed;
        world.write_message(NewGame { seed });
    });
    close_picker(commands);
}

pub fn close_picker(commands: &mut Commands) {
    commands.queue(|world: &mut World| {
        let open: Vec<Entity> = world.query_filtered::<Entity, With<Picker>>().iter(world).collect();
        for e in open {
            world.despawn(e);
        }
        world.resource_mut::<Time<Virtual>>().unpause();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::assets_dir;
    use crate::tech::TechTree;
    use crate::units::attachments;

    /// Both sides need a model and an icon for everything in the tech tree.
    #[test]
    fn both_factions_are_fully_drawn() {
        let tech = TechTree::embedded();
        let dir = assets_dir();
        let models: Vec<&str> = tech.buildings.iter().map(|b| &*b.model).chain(tech.units.iter().map(|u| &*u.model)).collect();
        for f in Faction::ALL {
            let p = f.prefix();
            for m in &models {
                assert!(dir.join(format!("models/{p}_{m}.glb")).exists(), "{} has no model for {m}", f.name());
                assert!(dir.join(format!("icons/{p}_{m}.png")).exists(), "{} has no icon for {m}", f.name());
                for a in attachments(m) {
                    assert!(dir.join(format!("models/{p}_{}.glb", a.model)).exists(), "{} has no {}", f.name(), a.model);
                }
            }
            for extra in ["models/{}_relay_post.glb", "icons/{}_emblem.png", "icons/{}_card.png"] {
                assert!(dir.join(extra.replace("{}", p)).exists(), "no {extra} for {}", f.name());
            }
            assert_eq!(Faction::parse(f.name()), Some(f));
        }
    }
}
