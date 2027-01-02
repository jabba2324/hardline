//! Wrecks, and those who take them apart for the steel in them.

use crate::texts::text;
use super::*;

/// The part of its damage that a shot at a wreck takes out of it in steel.
const BATTERED: f32 = 0.25;

/// What is left of a vehicle, an aircraft or a building.
pub struct Wreck {
    pub id: Id,
    owner: u8,
    def: String,
    building: bool,
    pub hex: Hex,
    at: Vec2,
    heading: f32,
    /// How many hexes around `hex` it covers.
    radius: i32,
    pub steel: f32,
    whole: f32,
    until: f32,
}

impl Match {
    /// So much steel is left of a unit, if anything is.
    pub(super) fn wreck_unit(&mut self, u: &Unit) {
        let Some(def) = self.base.unit(&u.def) else { return };
        // What goes down over water is gone, and soldiers leave nothing of use.
        let dry = self.map.get(u.hex).is_some_and(|t| !t.terrain.is_water());
        if u.home.is_none() && dry && matches!(def.kind, Kind::Vehicle | Kind::Flying) {
            let steel = def.cost.steel;
            self.wreck(u.id, u.owner, &u.def, None, u.hex, u.at, u.heading, steel);
        }
    }

    pub(super) fn wreck_building(&mut self, b: &Building) {
        let Some(def) = self.base.building(&b.def) else { return };
        // Hubs cost nothing, but the MCV they were did.
        let mcv = || self.base.units.iter().find(|u| u.deploys_into.as_ref() == Some(&b.def)).map_or(0.0, |u| u.cost.steel);
        let cost = if def.hub { mcv() } else { def.cost.steel };
        let done = b.site.map_or(1.0, |s| s.progress / s.total);
        self.wreck(b.id, b.owner, &b.def, Some(def.footprint.radius()), b.at, b.at.to_plane(), 0.0, cost * done);
    }

    #[allow(clippy::too_many_arguments)]
    fn wreck(&mut self, id: Id, owner: u8, def: &str, building: Option<i32>, hex: Hex, at: Vec2, heading: f32, cost: f32) {
        let rules = self.base.wrecks;
        let steel = cost * rules.share;
        if steel < 1.0 {
            return;
        }
        let until = self.time + rules.lasts;
        self.wrecks.insert(id, Wreck { id, owner, def: def.into(), building: building.is_some(), hex, at, heading, radius: building.unwrap_or(0), steel, whole: steel, until });
    }

    /// Shots at the ground where a wreck lies destroy it bit by bit.
    pub(super) fn batter(&mut self, at: Hex, damage: f32) {
        for w in self.wrecks.values_mut().filter(|w| w.hex.distance(at) <= w.radius) {
            w.steel -= damage * BATTERED;
        }
    }

    /// A house takes what a shot does, and comes down on those inside when that is too
    /// much for it.
    pub(super) fn shell_house(&mut self, at: Hex, s: &Shot) {
        let Some(whole) = self.map.house_kind(at).filter(|_| self.map.is_house(at)).map(|k| k.health) else { return };
        let taken = self.shelled.entry(at).or_default();
        *taken += s.damage;
        if *taken < whole {
            return;
        }
        self.shelled.remove(&at);
        self.map.collapse(at);
        self.ruined.insert(at);
        let event = Event::Collapsed { at };
        for p in self.players.iter_mut().filter(|p| p.sight.sees(at)) {
            p.events.push(event.clone());
            p.ruined.insert(at);
        }
        self.note(event);
        // There is nothing left to shoot at.
        let done = Target::Ground(at);
        self.units.values_mut().filter(|u| u.attack.is_some_and(|a| a.target == done)).for_each(Unit::give_up);
        for g in self.buildings.values_mut().filter_map(|b| b.gun.as_mut()) {
            g.order = g.order.filter(|t| *t != done);
        }
        let inside: Vec<(Id, f32)> = self.units.values().filter(|u| u.hex == at && u.kind != Kind::Flying).map(|u| (u.id, u.vitals.health)).collect();
        for (id, _) in inside {
            let u = &self.units[&id];
            let full = self.players[u.owner as usize].tech.unit(&u.def).map_or(u.vitals.health, |d| d.health);
            // Cover is no help against the roof.
            let damage = full * self.base.collapse / (1.0 - self.cover(u));
            self.hurt(&Shot { target: Target::Unit(id), damage, splash: None, ..*s });
        }
    }

    /// The same for every house that near to where something went off.
    pub(super) fn shell_around(&mut self, spot: Vec2, wide: f32, s: &Shot) {
        let hex = Hex::from_plane(spot);
        for h in hex.spiral((wide / HEX_WIDTH).ceil() as i32) {
            let far = if h == hex { 0.0 } else { h.to_plane().distance(spot) };
            if far <= wide && self.map.is_house(h) {
                self.shell_house(h, &Shot { damage: s.damage * (1.0 - 0.6 * far / wide.max(0.1)), splash: None, ..*s });
            }
        }
    }

    /// Houses that have been hit, and how much of them is left, in percent.
    pub(super) fn battered(&self, sees: impl Fn(Hex) -> bool) -> Vec<(Hex, u8)> {
        let left = |h: &Hex, taken: &f32| self.map.house_kind(*h).map_or(100.0, |k| (100.0 * (1.0 - taken / k.health)).ceil());
        self.shelled.iter().filter(|(h, _)| sees(**h)).map(|(h, t)| (*h, left(h, t) as u8)).collect()
    }

    pub(super) fn wreck_views(&self, sees: impl Fn(Hex) -> bool) -> Vec<WreckView> {
        let seen = self.wrecks.values().filter(|w| sees(w.hex));
        seen.map(|w| WreckView { id: w.id, def: w.def.clone(), owner: w.owner, building: w.building, hex: w.hex, at: w.at.into(), heading: w.heading, steel: w.steel, whole: w.whole }).collect()
    }

    /// Wrecks that a player knows of and nobody of theirs is at yet, nearest first.
    fn scrap_near(&self, who: u8, from: Hex, far: i32) -> Vec<Id> {
        let sight = &self.players[who as usize].sight;
        let taken: HashSet<Id> = self.units.values().filter(|u| u.owner == who).filter_map(|u| u.scrap).collect();
        let mut near: Vec<(i32, Id)> = self.wrecks.values().filter(|w| !taken.contains(&w.id) && sight.sees(w.hex)).map(|w| (w.hex.distance(from), w.id)).filter(|w| w.0 <= far).collect();
        near.sort_unstable();
        near.into_iter().map(|w| w.1).collect()
    }

    /// Go and stand where it can reach the wreck.
    fn go_scrapping(&mut self, id: Id, wreck: Id, range: i32) -> bool {
        let (u, w) = (&self.units[&id], &self.wrecks[&wreck]);
        let close = |h: Hex| h.distance(w.hex) <= range + w.radius;
        if !close(u.hex) {
            let Some(mut way) = find_path(&self.map, u.kind, &self.blocked(u.owner, u.kind), u.hex, w.hex) else { return false };
            let Some(end) = way.iter().position(|h| close(*h)) else { return false };
            way.truncate(end + 1);
            self.units.get_mut(&id).unwrap().go(way);
        }
        self.units.get_mut(&id).unwrap().scrap = Some(wreck);
        true
    }

    pub(super) fn order_salvage(&mut self, who: u8, ids: &[Id], wreck: Id) -> Result<Done, String> {
        let tech = &self.players[who as usize].tech;
        let mut able: Vec<(Id, i32)> = ids.iter().filter_map(|id| Some((*id, tech.unit(&self.units[id].def)?.salvages?.range))).collect();
        if able.is_empty() {
            return Err(text("answers.nothing_selected_can_take_wrecks").into());
        }
        let w = self.wrecks.get(&wreck).filter(|w| self.players[who as usize].sight.sees(w.hex)).ok_or(text("answers.see_no_such_wreck"))?;
        let hex = w.hex;
        if self.units.values().any(|u| u.owner == who && u.scrap == Some(wreck) && !ids.contains(&u.id)) {
            return Err(text("answers.another_yours_at_wreck").into());
        }
        able.sort_by_key(|(id, _)| (self.units[id].hex.distance(hex), *id));
        for (id, _) in &able {
            let u = self.units.get_mut(id).unwrap();
            u.halt();
            (u.scrap, u.resting, u.wary) = (None, false, 0.0);
        }
        if !self.go_scrapping(able[0].0, wreck, able[0].1) {
            return Err(text("answers.there_no_way_wreck").into());
        }
        for (id, range) in &able[1..] {
            if !self.scrap_near(who, hex, SCATTER).into_iter().any(|w| self.go_scrapping(*id, w, *range)) {
                // Nothing for it yet, but it will be there if more comes down.
                let _ = self.order_move(who, &[*id], hex);
            }
        }
        Ok(text("answers.taking_apart").to_string().into())
    }

    /// Those who take wrecks apart do so, and look for the next one by themselves.
    pub(super) fn salvage(&mut self, dt: f32) {
        let now = self.time;
        self.wrecks.retain(|_, w| w.until > now && w.steel > 0.01);
        let able: Vec<(Id, crate::tech::Salvages)> = self.units.values().filter(|u| !u.stunned()).filter_map(|u| Some((u.id, self.base.unit(&u.def)?.salvages?))).collect();
        for (id, how) in able {
            let u = self.units.get_mut(&id).unwrap();
            u.mending = None;
            u.scrap = u.scrap.filter(|w| self.wrecks.contains_key(w));
            if !u.path.is_empty() {
                continue;
            }
            let (owner, hex) = (u.owner, u.hex);
            match u.scrap {
                Some(w) if hex.distance(self.wrecks[&w].hex) <= how.range + self.wrecks[&w].radius => {
                    let w = self.wrecks.get_mut(&w).unwrap();
                    let e = &mut self.players[owner as usize].economy;
                    let given = (how.rate * dt).min(w.steel).min((e.room.steel - e.stock.steel).max(0.0));
                    // Nobody clears it away meanwhile, even if there is no room for the steel.
                    w.until = w.until.max(now + 1.0);
                    if given > 0.0 {
                        w.steel -= given;
                        e.stock.steel += given;
                        e.net.steel += given / dt;
                        u.mending = Some(Target::Ground(w.hex));
                        if !self.base.unit(&u.def).is_some_and(|d| d.turret) && w.at.distance(u.at) > 0.3 {
                            u.heading = turn(u.heading, yaw(w.at - u.at), dt * 3.0);
                        }
                    }
                }
                _ if now < u.wary || u.resting => {}
                // Somebody pushed it away.
                Some(w) => {
                    if !self.go_scrapping(id, w, how.range) {
                        let u = self.units.get_mut(&id).unwrap();
                        (u.scrap, u.wary) = (None, now + WARY);
                    }
                }
                None => {
                    self.units.get_mut(&id).unwrap().wary = now + LOOK * 2.0;
                    let near = self.scrap_near(owner, hex, how.seeks);
                    if !near.is_empty() && !near.into_iter().take(3).any(|w| self.go_scrapping(id, w, how.range)) {
                        self.units.get_mut(&id).unwrap().wary = now + WARY;
                    }
                }
            }
        }
    }
}

/// How far around the wreck they were sent to the others look for one, in hexes.
const SCATTER: i32 = 10;
