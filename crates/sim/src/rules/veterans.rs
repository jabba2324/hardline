//! Units that have destroyed enough get better at it.

use crate::say;
use super::*;
use crate::tech::Veterans;

/// Who doesn't count as a kill, and can't get any better itself.
fn minor(u: &Unit) -> bool {
    u.home.is_some() || u.kind == Kind::Mine
}

impl Unit {
    /// As fast as it can go, as it is now.
    pub(super) fn top(&self, v: &Veterans) -> f32 {
        self.speed * self.vitals.pace() * if self.level >= 1 { v.speed } else { 1.0 }
    }
}

impl Match {
    /// The unit that has to be dealt with if this one fired: whatever carries it.
    pub(super) fn carrier(&self, by: Target) -> Target {
        match by {
            Target::Unit(id) if !self.units.contains_key(&id) => {
                let ship = self.units.values().find(|s| s.cargo.iter().any(|c| c.id == id));
                ship.map_or(by, |s| Target::Unit(s.id))
            }
            _ => by,
        }
    }

    /// What a weapon does in the hands of this unit.
    pub(super) fn drilled(&self, by: Target, arms: &WeaponDef) -> WeaponDef {
        let mut arms = arms.clone();
        if matches!(by, Target::Unit(id) if self.fighter(id).is_some_and(|u| u.level >= 2)) {
            let more = self.base.veterans.damage;
            arms.damage *= more;
            if let Some(b) = &mut arms.burns {
                b.damage *= more;
            }
        }
        arms
    }

    fn fighter(&self, id: Id) -> Option<&Unit> {
        self.units.get(&id).or_else(|| self.units.values().flat_map(|s| &s.cargo).find(|c| c.id == id))
    }

    /// A unit that is gone counts, unless it is one of a ship's drones, or a mine.
    pub(super) fn counts(u: &Unit) -> bool {
        !minor(u)
    }

    /// Somebody has destroyed something of an enemy's. What a ship sends out scores
    /// for the ship, and infantry on board for itself.
    pub(super) fn credit(&mut self, by: Target) {
        let Target::Unit(id) = by else { return };
        let id = self.units.get(&id).and_then(|u| u.home).unwrap_or(id);
        let Veterans { kills, .. } = self.base.veterans;
        let mut risen = None;
        everybody(&mut self.units, |u, _| {
            if u.id != id || !u.armed || minor(u) {
                return;
            }
            u.kills += 1;
            let level = (u.kills / kills).min(3) as u8;
            if level > u.level {
                u.level = level;
                risen = Some((u.owner, u.def.clone(), level));
            }
        });
        let Some((owner, def, level)) = risen else { return };
        let name = self.base.unit(&def).map_or(def, |d| d.name.clone());
        let text = say!("rules.now_veteran_level", name = name, level = level, gains = self.base.veterans.gains(level));
        self.players[owner as usize].tell(Notice::Promoted, text);
    }

    /// The best patch themselves up when nobody has hit them for a while.
    pub(super) fn recover(&mut self, dt: f32) {
        let (v, now) = (self.base.veterans, self.time);
        everybody(&mut self.units, |u, _| {
            if u.level < 3 || u.vitals.health <= 0.0 || now - u.hit < v.rest {
                return;
            }
            let full = self.players[u.owner as usize].tech.unit(&u.def).map_or(0.0, |d| d.health);
            if u.vitals.health < full * v.heals {
                u.vitals.health = (u.vitals.health + full * v.rate * dt).min(full * v.heals);
            }
        });
    }
}
