//! Research at the academy. What is finished changes the game's copy of the
//! tech tree (`TechTree::complete`), so new units come out improved; units
//! already in the field get the difference here.

use crate::economy::Economy;
use crate::game::{Building, Construction, Production, Toast, Unit};
use crate::tech::TechTree;
use crate::units::Vitals;
use bevy::prelude::*;

/// The tree as loaded; every new game starts from it.
#[derive(Resource)]
pub struct BaseTech(pub TechTree);

pub fn advance_research(
    time: Res<Time>,
    economy: Res<Economy>,
    mut tech: ResMut<TechTree>,
    mut toast: ResMut<Toast>,
    mut labs: Query<(&Building, &mut Production), Without<Construction>>,
    mut units: Query<(&mut Unit, &mut Vitals)>,
) {
    for (b, mut work) in &mut labs {
        if !b.online || !tech.building(&b.def).is_some_and(|d| d.researches) {
            continue;
        }
        let Some(id) = work.queue.front().cloned() else { continue };
        let Some(def) = tech.research(&id).cloned() else {
            work.queue.pop_front();
            continue;
        };
        work.progress += time.delta_secs() * economy.power;
        if work.progress < def.time {
            continue;
        }
        work.queue.pop_front();
        work.progress = 0.0;
        let before = tech.units.clone();
        tech.complete(&id);
        for (mut unit, mut v) in &mut units {
            let old = before.iter().find(|u| u.id == unit.def);
            let (Some(old), Some(new)) = (old, tech.unit(&unit.def)) else { continue };
            v.upgrade(old, new);
            unit.speed = new.speed;
        }
        toast.show(format!("{} researched. {}", def.name, tech.effect(&def)));
    }
}
