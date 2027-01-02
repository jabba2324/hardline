//! Super weapons: they charge up, strike anywhere on the map, and may leave
//! radiation behind.

use crate::{say, texts::text};
use super::*;
use crate::tech::{Fallout, StrikeDef};

/// Seconds between two doses of radiation.
const DOSE: f32 = 0.5;
/// The part of the damage in the middle that is left at the edge.
const EDGE: f32 = 0.35;

/// One that has been fired and hasn't hit yet.
pub(super) struct Strike {
    owner: u8,
    by: Id,
    at: Vec2,
    left: f32,
    how: StrikeDef,
}

pub(super) struct Zone {
    owner: u8,
    by: Target,
    at: Vec2,
    wide: f32,
    until: f32,
    how: Fallout,
}

impl Match {
    pub(super) fn order_strike(&mut self, who: u8, at: Id, to: Hex) -> Result<Done, String> {
        let b = self.buildings.get(&at).filter(|b| b.owner == who).ok_or(text("answers.have_no_such_building"))?;
        let def = self.players[who as usize].tech.building(&b.def).unwrap();
        let how = def.strike.ok_or_else(|| say!("answers.no_super_weapon", def = def.name))?;
        if b.site.is_some() {
            return Err(say!("answers.not_finished_yet", def = def.name));
        }
        if !self.map.contains(to) {
            return Err(text("building.outside_map").into());
        }
        if b.stunned() {
            return Err(say!("answers.an_emp_has_stopped_for", def = def.name, stun: ".0" = b.stun.ceil()));
        }
        if !b.online || b.off {
            return Err(say!("answers.weapon_is", def = def.name, off = if b.off { text("answers.shut_down") } else { text("answers.offline_needs_relay_link") }));
        }
        if b.charge < how.charge {
            return Err(say!("answers.needs_more_seconds_charge", def = def.name, charge: ".0" = (how.charge - b.charge).ceil()));
        }
        let (name, from) = (def.name.clone(), b.at.to_plane());
        self.buildings.get_mut(&at).unwrap().charge = 0.0;
        self.launch_strike(who, at, from, to, how);
        Ok(say!("answers.fired_at", name = name, q = to.q, r = to.r, delay: ".0" = how.delay).into())
    }

    /// It is on its way, and everybody gets to know.
    pub(super) fn launch_strike(&mut self, who: u8, at: Id, from: Vec2, to: Hex, how: StrikeDef) {
        let goal = to.to_plane();
        self.strikes.push(Strike { owner: who, by: at, at: goal, left: how.delay, how });
        let event = Event::Strike { by: at, owner: who, from: from.into(), to: goal.into(), round: how.round, delay: how.delay, wide: how.wide };
        let weapon = how.round.name().to_lowercase();
        let owner = self.players[who as usize].name.clone();
        let warning = if how.round == Round::Emp {
            say!("news.has_sent_stealth_bomber", owner = owner, q = to.q, r = to.r, delay: ".0" = how.delay)
        } else {
            say!("news.enemy_fired", owner = owner, weapon = crate::tech::a(&weapon), q = to.q, r = to.r, delay: ".0" = how.delay)
        };
        for (i, p) in self.players.iter_mut().enumerate() {
            p.events.push(event.clone());
            if i as u8 != who {
                p.tell(Notice::Attack, warning.clone());
            }
        }
        self.note(event);
        self.note(Event::Notice { kind: Notice::Attack, text: warning });
    }

    /// One out of nowhere, for show. `weapon` is the building that would fire it.
    pub fn strike_for_show(&mut self, who: u8, weapon: &str, from: Vec2, to: Hex) {
        let how = if weapon == "airfield" { Some(self.base.landmarks.airfield) } else { self.base.building(weapon).and_then(|d| d.strike) };
        let Some(how) = how else { return };
        let at = to.to_plane();
        self.strikes.push(Strike { owner: who, by: Id::MAX, at, left: how.delay, how });
        self.note(Event::Strike { by: Id::MAX, owner: who, from: from.into(), to: at.into(), round: how.round, delay: how.delay, wide: how.wide });
    }

    /// Everybody else gets to know that there is one now.
    pub(super) fn warn_of(&mut self, id: Id) {
        let b = &self.buildings[&id];
        let (who, at) = (b.owner, b.at);
        let name = self.base.building(&b.def).map_or(String::new(), |d| crate::tech::a(&d.name));
        let text = say!("news.has_weapon_at", who = self.players[who as usize].name, name = name, q = at.q, r = at.r);
        for (_, p) in self.players.iter_mut().enumerate().filter(|(i, _)| *i as u8 != who) {
            p.tell(Notice::Spotted, text.clone());
        }
        self.note(Event::Notice { kind: Notice::Spotted, text });
    }

    /// Charging takes energy, and stops without it. The charge itself stays.
    pub(super) fn charge(&mut self, dt: f32) {
        for b in self.buildings.values_mut().filter(|b| b.online && !b.idle() && b.site.is_none()) {
            let p = &mut self.players[b.owner as usize];
            let Some(def) = p.tech.building(&b.def).filter(|d| d.strike.is_some()) else { continue };
            let full = def.strike.unwrap().charge;
            if b.charge < full {
                b.charge = (b.charge + dt * p.economy.power).min(full);
                if b.charge >= full {
                    let text = say!("news.charged_ready_fire", def = def.name);
                    p.tell(Notice::Ready, text);
                }
            }
        }
    }

    pub(super) fn land_strikes(&mut self, dt: f32) {
        self.strikes.iter_mut().for_each(|s| s.left -= dt);
        let landed: Vec<Strike> = self.strikes.extract_if(.., |s| s.left <= 0.0).collect();
        for s in landed {
            if s.how.round == Round::Emp {
                self.stun(s.at, &s.how);
                continue;
            }
            let wide = s.how.wide * HEX_WIDTH;
            let units = self.units.keys().map(|id| Target::Unit(*id));
            let near: Vec<(Target, f32)> = units
                .chain(self.buildings.keys().map(|id| Target::Building(*id)))
                .filter_map(|t| {
                    let far = self.point(t, s.at)?.distance(s.at) / wide;
                    let part = 1.0 - (1.0 - EDGE) * far;
                    let all = match t {
                        Target::Building(id) if self.buildings[&id].node.hub => {
                            let b = &self.buildings[&id];
                            self.players[b.owner as usize].tech.building(&b.def).map_or(b.health, |d| d.health) * s.how.hub
                        }
                        _ => s.how.damage,
                    };
                    (far <= 1.0).then_some((t, all * part))
                })
                .collect();
            let hex = Hex::from_plane(s.at);
            for h in hex.spiral(s.how.wide as i32) {
                self.batter(h, s.how.damage);
            }
            let blast = Shot { left: 0.0, owner: s.owner, by: Target::Building(s.by), from: hex, target: Target::Ground(hex), damage: s.how.damage, round: s.how.round, spot: s.at, splash: None };
            self.shell_around(s.at, wide, &blast);
            for (target, damage) in near {
                self.hurt(&Shot { left: 0.0, owner: s.owner, by: Target::Building(s.by), from: hex, target, damage, round: s.how.round, spot: s.at, splash: None });
            }
            if let Some(how) = s.how.fallout {
                self.contaminate(s.owner, Target::Building(s.by), s.at, Fallout { wide: s.how.wide, ..how });
            }
        }
    }

    /// Leave radiation somewhere. More of the same in the same place only makes it last.
    pub(super) fn contaminate(&mut self, owner: u8, by: Target, at: Vec2, how: Fallout) {
        self.zones.retain(|z| z.how.wide > how.wide || z.at.distance(at) > how.wide * HEX_WIDTH * 0.5);
        self.zones.push(Zone { owner, by, at, wide: how.wide, until: self.time + how.seconds, how });
    }

    /// Radiation makes everybody on the ground ill, whoever they belong to. Where two
    /// clouds meet only the worse one counts.
    pub(super) fn irradiate(&mut self, dt: f32) {
        self.zones.retain(|z| z.until > self.time);
        self.dose -= dt;
        if self.dose > 0.0 || self.zones.is_empty() {
            return;
        }
        self.dose = DOSE;
        let mut hurt: BTreeMap<Id, Shot> = BTreeMap::new();
        for z in &self.zones {
            let left = (z.until - self.time) / z.how.seconds;
            for u in self.units.values().filter(|u| u.at.distance(z.at) <= z.wide * HEX_WIDTH) {
                let much = match u.kind {
                    k if k.on_foot() => z.how.infantry,
                    Kind::Vehicle => z.how.vehicles,
                    _ => continue,
                };
                let damage = much * left * DOSE;
                if hurt.get(&u.id).is_none_or(|s| s.damage < damage) {
                    hurt.insert(u.id, Shot { left: 0.0, owner: z.owner, by: z.by, from: Hex::from_plane(z.at), target: Target::Unit(u.id), damage, round: Round::Radiation, spot: z.at, splash: None });
                }
            }
        }
        for s in hurt.into_values() {
            self.hurt(&s);
        }
    }

    pub(super) fn fallout_views(&self) -> Vec<FalloutView> {
        self.zones.iter().map(|z| FalloutView { at: z.at.into(), wide: z.wide, left: z.until - self.time, seconds: z.how.seconds }).collect()
    }
}
