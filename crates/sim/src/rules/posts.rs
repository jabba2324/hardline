//! Objectives and tech buildings: who captures them, and what they bring.

use crate::{say, texts::text};
use super::*;
use crate::landmark::{Landmark, Mode, PostView};
use crate::tech::StrikeDef;

pub(super) struct Post {
    pub id: Id,
    pub what: Landmark,
    pub at: Hex,
    pub owner: Option<u8>,
    taker: Option<u8>,
    progress: f32,
    contested: bool,
    /// Seconds the bomber has been reloading for.
    pub loaded: f32,
    /// Seconds for which an EMP has stopped it.
    pub stun: f32,
}

impl Match {
    /// Another way to win than that of the start. Before anything happens.
    pub fn play_for(&mut self, mode: Mode) {
        self.mode = mode;
        if mode == Mode::Territory {
            self.map.mark_objectives();
            for (i, at) in self.map.objectives.clone().into_iter().enumerate() {
                self.add_post(Landmark::Objective(i as u8), at);
            }
        }
    }

    pub(super) fn add_post(&mut self, what: Landmark, at: Hex) {
        let id = self.name();
        self.posts.push(Post { id, what, at, owner: None, taker: None, progress: 0.0, contested: false, loaded: 0.0, stun: 0.0 });
    }

    /// Somebody of its team holds the communications centre.
    pub(super) fn surveyed(&self, who: u8) -> bool {
        (0..self.players.len() as u8).any(|o| self.allied(o, who) && self.holds(o, Landmark::Comms))
    }

    /// Hand one to a player, for tests and for trying things out.
    pub fn grant(&mut self, who: u8, id: Id) {
        let Some(i) = self.posts.iter().position(|p| p.id == id) else { return };
        self.take(i, who);
    }

    /// Have every bomber ready, and a team at so many points: for trying things out.
    pub fn hurry(&mut self, points: [f32; 2]) {
        self.posts.iter_mut().for_each(|p| p.loaded = self.base.landmarks.airfield.charge);
        self.points[..2].copy_from_slice(&points);
    }

    /// Does this player hold one of those?
    pub(super) fn holds(&self, who: u8, what: Landmark) -> bool {
        self.posts.iter().any(|p| p.what == what && p.owner == Some(who) && p.stun <= 0.0)
    }

    /// Infantry near them works on capturing them.
    pub(super) fn capture(&mut self) {
        let dt = self.time - std::mem::replace(&mut self.minded, self.time);
        let time = self.base.landmarks.capture;
        for i in 0..self.posts.len() {
            let (at, reach, owner) = (self.posts[i].at, self.posts[i].what.reach(), self.posts[i].owner);
            let there = |u: &&Unit| u.vitals.health > 0.0 && u.hex.distance(at) <= reach && !matches!(u.kind, Kind::Flying | Kind::Mine) && !self.players[u.owner as usize].out;
            // How many of each player's infantry, and whose side else is there.
            let mut men: BTreeMap<u8, u32> = BTreeMap::new();
            let mut sides: Vec<u8> = vec![];
            for u in self.units.values().filter(there) {
                if u.kind.on_foot() && !u.stunned() && !self.base.unit(&u.def).is_some_and(|d| d.beast) {
                    *men.entry(u.owner).or_default() += 1;
                }
                if !sides.contains(&u.team) {
                    sides.push(u.team);
                }
            }
            let held = owner.map(|o| self.players[o as usize].team);
            let most = men.iter().filter(|(who, _)| Some(self.players[**who as usize].team) != held).max_by_key(|(who, n)| (**n, std::cmp::Reverse(**who))).map(|(who, _)| *who);
            let p = &mut self.posts[i];
            p.contested = sides.len() > 1;
            if p.contested {
                continue;
            }
            let Some(who) = most else {
                // Nobody is at it, so what was done comes undone.
                p.progress = (p.progress - dt / time).max(0.0);
                if p.progress == 0.0 {
                    p.taker = None;
                }
                continue;
            };
            let same = p.taker.is_some_and(|t| self.players[t as usize].team == self.players[who as usize].team);
            if !same {
                (p.taker, p.progress) = (Some(who), 0.0);
                if let Some(o) = owner {
                    let text = say!("news.capturing_at", who = self.players[who as usize].name, what = p.what.name(), q = at.q, r = at.r);
                    self.players[o as usize].tell(Notice::Attack, text);
                }
            } else if !p.taker.is_some_and(|t| men.contains_key(&t)) {
                // Somebody of the same team goes on with it.
                p.taker = Some(who);
            }
            p.progress += dt / time;
            if p.progress >= 1.0 {
                let who = p.taker.unwrap();
                self.take(i, who);
            }
        }
    }

    fn take(&mut self, i: usize, who: u8) {
        let p = &mut self.posts[i];
        let before = p.owner;
        (p.owner, p.taker, p.progress, p.loaded) = (Some(who), None, 0.0, 0.0);
        let (id, what, at) = (p.id, p.what, p.at);
        let name = self.players[who as usize].name.clone();
        for o in 0..self.players.len() as u8 {
            let (kind, text) = if o == who {
                (Notice::Captured, say!("news.captured", what = what.name(), about = what.about()))
            } else if before == Some(o) {
                (Notice::Lost, say!("news.has_taken", name = name, what = what.name()))
            } else {
                (if self.allied(o, who) { Notice::Captured } else { Notice::Info }, say!("news.has_captured", name = name, what = what.name()))
            };
            self.players[o as usize].tell(kind, text);
            self.players[o as usize].events.push(Event::Captured { id, by: who });
        }
        self.note(Event::Captured { id, by: who });
        self.note(Event::Notice { kind: Notice::Captured, text: say!("news.has_captured_at", name = name, what = what.name(), q = at.q, r = at.r) });
        self.share_out();
    }

    /// What those who hold a tech building pay.
    fn share_out(&mut self) {
        for who in 0..self.players.len() as u8 {
            let held = self.posts.iter().any(|p| p.what == Landmark::ScrapYard && p.owner == Some(who));
            self.players[who as usize].tech.cheapen(held);
        }
    }

    /// Whoever is out holds nothing any more.
    pub(super) fn let_go(&mut self, who: u8) {
        for p in self.posts.iter_mut().filter(|p| p.owner == Some(who) || p.taker == Some(who)) {
            if p.owner == Some(who) {
                p.owner = None;
            }
            (p.taker, p.progress) = (None, 0.0);
        }
        self.share_out();
    }

    /// Objectives bring their team points; the airfield's bomber gets ready.
    pub(super) fn score(&mut self, dt: f32) {
        let rules = self.base.landmarks.clone();
        for p in &mut self.posts {
            match (p.what, p.owner) {
                (Landmark::Objective(_), Some(o)) => {
                    let points = &mut self.points[self.players[o as usize].team as usize];
                    let before = *points;
                    *points += rules.points * dt;
                    for mark in [0.5, 0.9] {
                        let mark = rules.goal * mark;
                        if before < mark && *points >= mark {
                            let team = self.players[o as usize].team;
                            let names: Vec<&str> = self.players.iter().filter(|p| p.team == team).map(|p| p.name.as_str()).collect();
                            let text = say!("news.victory_points", names = names.join(text("words.and")), have = if names.len() > 1 { text("words.have") } else { text("words.has") }, points: ".0" = mark, goal: ".0" = rules.goal);
                            self.players.iter_mut().for_each(|p| p.tell(if p.team == team { Notice::Info } else { Notice::Attack }, text.clone()));
                        }
                    }
                }
                (Landmark::Airfield, Some(o)) if p.stun <= 0.0 && p.loaded < rules.airfield.charge => {
                    p.loaded += dt;
                    if p.loaded >= rules.airfield.charge {
                        self.players[o as usize].tell(Notice::Ready, text("news.stealth_bomber_ready_choose"));
                    }
                }
                _ => {}
            }
        }
    }

    /// The team that has enough points, or the one with the most of several.
    pub(super) fn scored(&self) -> Option<u8> {
        let goal = self.base.landmarks.goal;
        let most = (0..self.points.len()).max_by(|a, b| self.points[*a].total_cmp(&self.points[*b]))?;
        (self.mode == Mode::Territory && self.points[most] >= goal).then_some(most as u8)
    }

    pub(super) fn order_bomber(&mut self, who: u8, id: Id, to: Hex) -> Result<Done, String> {
        let how = self.base.landmarks.airfield;
        let Some(p) = self.posts.iter_mut().find(|p| p.id == id && p.what == Landmark::Airfield) else { return Err(text("answers.no_airfield").into()) };
        if p.owner != Some(who) {
            return Err(text("answers.airfield_not_yours").into());
        }
        if !self.map.contains(to) {
            return Err(text("building.outside_map").into());
        }
        if p.stun > 0.0 {
            return Err(say!("answers.an_emp_has_stopped_airfield", stun: ".0" = p.stun.ceil()));
        }
        if p.loaded < how.charge {
            return Err(say!("answers.bomber_needs_more_seconds", loaded: ".0" = (how.charge - p.loaded).ceil()));
        }
        p.loaded = 0.0;
        let from = p.at.to_plane();
        self.launch_strike(who, id, from, to, how);
        Ok(say!("answers.stealth_bomber_its_way", q = to.q, r = to.r, delay: ".0" = how.delay).into())
    }

    /// An EMP stops all that runs on electricity, whoever it belongs to, and what
    /// flies falls down.
    pub(super) fn stun(&mut self, at: Vec2, how: &StrikeDef) {
        let (wide, time) = (how.wide * HEX_WIDTH, how.stun);
        let mut fall = vec![];
        for u in self.units.values_mut().filter(|u| u.at.distance(at) <= wide && u.kind != Kind::Mine) {
            let soldier = self.base.unit(&u.def).is_some_and(|d| d.kind.hides() || d.beast);
            if soldier {
                continue;
            }
            if u.kind == Kind::Flying {
                fall.push((u.id, u.at));
                continue;
            }
            u.stun = time;
            (u.aim, u.run, u.mending, u.fleeing) = (None, None, None, None);
            if let Some(g) = &mut u.gunner {
                (g.target, g.aim) = (None, None);
            }
        }
        for b in self.buildings.values_mut().filter(|b| (b.linked || b.gun.is_some()) && b.tiles.iter().any(|h| h.to_plane().distance(at) <= wide)) {
            b.stun = time;
            b.wave = None;
            if let Some(g) = &mut b.gun {
                (g.target, g.aim) = (None, None);
            }
        }
        for p in self.posts.iter_mut().filter(|p| !p.what.objective() && p.at.to_plane().distance(at) <= wide + HEX_WIDTH) {
            p.stun = time;
        }
        // What a stopped building did for the others, it does no more.
        self.rewire = true;
        for (id, at) in fall {
            let t = Target::Unit(id);
            let owner = self.units[&id].owner;
            self.hurt(&Shot { left: 0.0, owner, by: t, from: Hex::from_plane(at), target: t, damage: ALL, round: Round::Emp, spot: at, splash: None });
        }
    }

    /// The effect of an EMP wears off.
    pub(super) fn wake(&mut self, dt: f32) {
        self.units.values_mut().for_each(|u| u.stun = (u.stun - dt).max(0.0));
        self.posts.iter_mut().for_each(|p| p.stun = (p.stun - dt).max(0.0));
        for b in self.buildings.values_mut().filter(|b| b.stun > 0.0) {
            b.stun = (b.stun - dt).max(0.0);
            self.rewire |= b.stun == 0.0;
        }
    }

    pub(super) fn post_views(&self) -> Vec<PostView> {
        let charge = self.base.landmarks.airfield.charge;
        let one = |p: &Post| PostView {
            id: p.id,
            what: p.what,
            at: p.at,
            owner: p.owner,
            taker: p.taker,
            progress: p.progress,
            contested: p.contested,
            reload: (p.what == Landmark::Airfield).then(|| (charge - p.loaded).max(0.0)),
            stunned: p.stun > 0.0,
        };
        self.posts.iter().map(one).collect()
    }

    /// Victory points by team, for those teams that exist.
    pub(super) fn score_views(&self) -> Vec<(u8, f32)> {
        if self.mode != Mode::Territory {
            return vec![];
        }
        let mut teams: Vec<u8> = self.players.iter().map(|p| p.team).collect();
        teams.sort();
        teams.dedup();
        teams.into_iter().map(|t| (t, self.points[t as usize])).collect()
    }
}
