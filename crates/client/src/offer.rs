//! What is on the menus: every unit, building and piece of research, whether it
//! can be had right now, and if not, why.

use hardline_sim::{say, texts::text};
use crate::session::Session;
use hardline_sim::Id;
use hardline_sim::economy::Stock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item<'a> {
    Building(&'a str),
    Unit(&'a str),
    Research(&'a str),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    pub name: String,
    pub about: String,
    pub cost: Stock,
    /// Why it can't be had, apart from the price.
    pub note: String,
    /// How many of it are in the queue.
    pub queued: usize,
    /// How far the one being made is, 0..1.
    pub progress: Option<f32>,
    /// Research that is finished.
    pub done: bool,
    /// Can be had right now.
    pub enabled: bool,
}

impl Session {
    /// `at` is the building whose queue counts, for units.
    pub fn offer(&self, item: Item, at: Option<Id>) -> Option<Offer> {
        let (tech, economy) = (&self.tech, &self.view.economy);
        let mut o = Offer::default();
        let mine = || self.view.buildings.iter().filter_map(|b| Some((b.id, b.work.as_ref()?)));
        match item {
            Item::Unit(id) => {
                let def = tech.unit(id)?;
                (o.name, o.about, o.cost) = (def.name.clone(), format!("{}. {}", def.kind.name(), def.description), def.cost);
                if let Some(r) = tech.locked_by(id) {
                    o.note = say!("side_panel.research_first", r = r.name);
                } else if def.builds && let Err(e) = self.scene().can_guide() {
                    o.note = e;
                }
                // In one building, or all together.
                for (_, w) in mine().filter(|(b, _)| at.is_none_or(|at| at == *b)) {
                    o.queued += w.queue.iter().filter(|q| *q == id).count();
                    let here = (w.queue.first().is_some_and(|q| q == id)).then(|| w.progress / def.build_time);
                    o.progress = o.progress.into_iter().chain(here).reduce(f32::max);
                }
            }
            Item::Research(id) => {
                let def = tech.research(id)?;
                (o.name, o.about, o.cost) = (def.name.clone(), tech.effect(def), def.cost);
                let first = tech.research_first(def);
                if tech.done.contains(id) {
                    (o.done, o.note) = (true, text("side_panel.researched").into());
                } else if let Some((_, w)) = mine().find(|(_, w)| w.queue.iter().any(|q| q == id)) {
                    (o.queued, o.note) = (1, text("side_panel.in_progress").into());
                    o.progress = (w.queue.first().is_some_and(|q| q == id)).then(|| w.progress / def.time);
                } else if !first.is_empty() {
                    o.note = say!("side_panel.needs", first = first.join(", "));
                }
            }
            Item::Building(id) => {
                let def = tech.building(id).filter(|d| d.placeable)?;
                (o.name, o.about, o.cost) = (def.name.clone(), def.description.clone(), def.cost);
                let missing = tech.missing(def, &economy.owned);
                if let Some(r) = tech.building_locked_by(id) {
                    o.note = say!("side_panel.research_first", r = r.name);
                } else if !missing.is_empty() {
                    o.note = say!("side_panel.needs_more", missing = missing.join(", "));
                } else {
                    let scene = self.scene();
                    if scene.drones == 0 {
                        o.note = text("side_panel.needs_builder_drone").into();
                    } else if let Err(e) = scene.has_what_it_takes(def) {
                        o.note = e;
                    }
                }
            }
        }
        o.enabled = o.note.is_empty() && economy.stock.covers(o.cost);
        Some(o)
    }
}
