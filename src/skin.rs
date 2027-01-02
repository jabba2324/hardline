//! What the HUD and the menus are made of: riveted iron and brass for one side, cut and
//! worn alloy for the other. The pictures come from tools/blender/make_skin.py and are
//! drawn as nine slices, so their rims are as wide on a small button as on a large one.

use crate::faction::Faction;
use crate::ui::Hovered;
use bevy::prelude::*;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// The side panel, and boxes in the menus.
    Panel,
    /// The same for what is small: the tooltip, the list of players.
    Plate,
    /// Across the top.
    Bar,
    /// Round the minimap.
    Frame,
    Button,
    /// A button with a picture, darker behind that.
    Cell,
    /// To type in.
    Field,
}

impl Part {
    /// File name, width of the rim in the picture, and whether the middle is repeated.
    fn file(self) -> (&'static str, f32, bool) {
        match self {
            Part::Panel => ("panel", 24.0, true),
            Part::Plate => ("plate", 16.0, false),
            Part::Bar => ("bar", 16.0, true),
            Part::Frame => ("frame", 48.0, false),
            Part::Button => ("button", 16.0, false),
            Part::Cell => ("cell", 20.0, false),
            Part::Field => ("field", 12.0, false),
        }
    }

    fn changes(self) -> bool {
        matches!(self, Part::Button | Part::Cell)
    }

    const ALL: [Part; 7] = [Part::Panel, Part::Plate, Part::Bar, Part::Frame, Part::Button, Part::Cell, Part::Field];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Look {
    #[default]
    Normal,
    Hover,
    /// Held down, or switched on.
    Pressed,
    Off,
}

impl Look {
    const ALL: [Look; 4] = [Look::Normal, Look::Hover, Look::Pressed, Look::Off];

    fn suffix(self) -> &'static str {
        ["", "_hover", "_pressed", "_off"][self as usize]
    }
}

/// What a node looks like.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub side: Faction,
    pub part: Part,
    pub look: Look,
    pub alpha: f32,
}

/// Two pixels of a picture to a point, for sharp displays.
const SCALE: f32 = 0.5;

pub fn skin(side: Faction, part: Part, alpha: f32) -> impl Bundle {
    let (_, rim, repeats) = part.file();
    let middle = if repeats { SliceScaleMode::Tile { stretch_value: SCALE } } else { SliceScaleMode::Stretch };
    let slicer = TextureSlicer { border: BorderRect::all(rim), center_scale_mode: middle, sides_scale_mode: middle, max_corner_scale: SCALE };
    (Skin { side, part, look: Look::Normal, alpha }, ImageNode { color: Color::NONE, image_mode: NodeImageMode::Sliced(slicer), visual_box: VisualBox::BorderBox, ..default() })
}

#[derive(Resource)]
pub struct Skins(HashMap<(Faction, Part, Look), Handle<Image>>);

fn files() -> impl Iterator<Item = ((Faction, Part, Look), String)> {
    Faction::ALL.into_iter().flat_map(|side| {
        Part::ALL.into_iter().flat_map(move |part| {
            let looks = Look::ALL.into_iter().filter(move |l| part.changes() || *l == Look::Normal);
            looks.map(move |look| ((side, part, look), format!("{}_{}{}.png", side.prefix(), part.file().0, look.suffix())))
        })
    })
}

/// The chevrons of a veteran, by level.
#[derive(Resource)]
pub struct Ranks(pub [Handle<Image>; 3]);

pub fn load(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Ranks([1, 2, 3].map(|l| server.load(format!("skin/rank_{l}.png")))));
    commands.insert_resource(Skins(files().map(|(k, f)| (k, server.load(format!("skin/{f}")))).collect()));
}

/// Put on the picture that belongs to the state of each.
pub fn dress(skins: Res<Skins>, mouse: Res<ButtonInput<MouseButton>>, mut nodes: Query<(&Skin, Has<Hovered>, &mut ImageNode)>) {
    for (s, hovered, mut image) in &mut nodes {
        let look = match s.look {
            _ if !s.part.changes() => Look::Normal,
            Look::Hover | Look::Normal if hovered && mouse.pressed(MouseButton::Left) => Look::Pressed,
            look => look,
        };
        let Some(want) = skins.0.get(&(s.side, s.part, look)) else { continue };
        let color = Color::WHITE.with_alpha(s.alpha);
        if image.image != *want || image.color != color {
            (image.image, image.color) = (want.clone(), color);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn everything_has_a_picture() {
        for (_, f) in super::files() {
            let file = crate::assets::assets_dir().join("skin").join(&f);
            assert!(file.is_file(), "{f} is missing");
        }
    }
}
