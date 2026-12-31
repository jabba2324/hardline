//! How the two sides and the players look: HUD colours by faction, and a colour
//! for each player, as both may have the same faction.

use bevy::prelude::*;
pub use hardline_sim::faction::Faction;
use hardline_sim::lobby::COLOURS;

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

pub trait Themed {
    fn theme(self) -> Theme;
}

impl Themed for Faction {
    fn theme(self) -> Theme {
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

/// What players choose from, in the order of `hardline_sim::lobby::COLOURS`.
pub const PLAYERS: [Color; COLOURS.len()] = [
    Color::srgb(0.16, 0.85, 0.30),
    Color::srgb(0.95, 0.10, 0.20),
    Color::srgb(0.98, 0.88, 0.15),
    Color::srgb(0.75, 0.30, 0.95),
    Color::srgb(0.16, 0.42, 1.0),
    Color::srgb(1.0, 0.50, 0.08),
    Color::srgb(0.10, 0.88, 0.95),
    Color::srgb(0.94, 0.95, 0.98),
];

/// One of them, by its number.
pub fn paint(colour: u8) -> Color {
    PLAYERS[colour as usize % PLAYERS.len()]
}

/// The same as light: pure, and as bright to the eye whichever it is.
pub fn shine(colour: u8, strength: f32) -> LinearRgba {
    let c = Vec3::from(paint(colour).to_linear().to_f32_array_no_alpha());
    let pure = (c / c.max_element()).powf(1.25);
    // Green is far brighter than red or blue is.
    let c = pure * strength * (0.21 / pure.dot(Vec3::new(0.2126, 0.7152, 0.0722)).max(0.21)).powf(0.45);
    LinearRgba::rgb(c.x, c.y, c.z)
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
        for f in Faction::ALL {
            let own = tech.units.iter().filter(|u| u.side.is_none_or(|s| s == f));
            let models: Vec<&str> = tech.buildings.iter().filter(|b| b.side.is_none_or(|s| s == f)).map(|b| &*b.model).chain(own.map(|u| &*u.model)).collect();
            let p = f.prefix();
            for m in &models {
                assert!(dir.join(format!("models/{p}_{m}.glb")).exists(), "{} has no model for {m}", f.name());
                assert!(dir.join(format!("icons/{p}_{m}.png")).exists(), "{} has no icon for {m}", f.name());
                for a in attachments(f, m) {
                    assert!(dir.join(format!("models/{p}_{}.glb", a.model)).exists(), "{} has no {}", f.name(), a.model);
                }
            }
            for extra in ["icons/{}_emblem.png", "icons/{}_card.png"] {
                assert!(dir.join(extra.replace("{}", p)).exists(), "no {extra} for {}", f.name());
            }
            assert_eq!(Faction::parse(f.name()), Some(f));
        }
    }
}
