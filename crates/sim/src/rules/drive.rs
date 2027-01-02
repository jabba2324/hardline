//! How vehicles and boats get about: they go where they point, turn as their tracks,
//! wheels or rudder allow, and never through each other. Each books the hexagons
//! ahead of it before it goes there; whoever finds one taken waits, goes round, or
//! asks for room.

use crate::say;
use super::*;
use crate::tech::{Gear, On};

/// Seconds to full speed, and from there to a stop.
const START: f32 = 0.6;
const BRAKE: f32 = 0.4;
/// Backwards they are slower.
const ASTERN: f32 = 2.0 / 3.0;
/// A hexagon is somebody's for as long as they are this near its middle.
const NEAR: f32 = 1.45;
/// Nearer than this they would touch.
const CLOSE: f32 = 1.05;
/// How far ahead of itself it steers.
const LEAD: f32 = 0.95;
/// Tracks stop to turn from this angle on, until they are this close.
const PIVOT: (f32, f32) = (0.62, 0.12);
/// The longest ways backwards: by themselves, and away from an enemy.
const BACK: usize = 3;
const RETREAT: usize = 8;
/// So many hexagons of somebody's way count as theirs when others look for room.
const AHEAD: usize = 8;
/// Tracked vehicles go at this part of their speed while they push trees over: 1 in so many.
const FELLING: f32 = 2.0;

/// What a vehicle is doing to get round.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Turning {
    #[default]
    No,
    /// On the spot.
    Pivot,
    /// In several moves: 1 for ahead and -1 for back, and how far still.
    Shunt(f32, f32),
}

/// Where it was, or was going, before it made way.
#[derive(Clone, Copy, Debug)]
pub(super) struct Back {
    to: Hex,
    marching: bool,
    until: f32,
}

/// What a unit needs to know to drive.
#[derive(Clone, Debug, Default)]
pub(super) struct Driving {
    /// Speed over the ground right now.
    pub pace: f32,
    pub astern: bool,
    turning: Turning,
    /// How much of its path is booked.
    booked: usize,
    /// Whom it waits for, how long already, and when it does something about it.
    waits: Option<Id>,
    waited: f32,
    act: f32,
    /// How long it has held back for somebody who passes close by.
    held: f32,
    back: Option<Back>,
}

impl Driving {
    /// Another way: nothing of it is booked yet.
    pub fn reset(&mut self) {
        (self.booked, self.waits, self.waited, self.act, self.back) = (0, None, 0.0, 0.0, None);
    }
}

type Claims = HashMap<Hex, Vec<Id>>;

fn dir(heading: f32) -> Vec2 {
    Vec2::new(-heading.sin(), -heading.cos())
}

impl Unit {
    pub(super) fn reverses(&self) -> bool {
        self.gear.is_some_and(|g| g.reverses())
    }

    /// Turn while it stands. Vehicles take their time.
    pub(super) fn face(&mut self, want: f32, dt: f32, quick: f32) {
        self.heading = match self.gear {
            Some(g) => wrap(self.heading + wrap(want - self.heading).clamp(-g.turn * dt, g.turn * dt)),
            None => turn(self.heading, want, dt * quick),
        };
    }

    /// Backwards, if that is where it goes and it is not far.
    pub(super) fn choose_gear(&mut self, foe: Option<Vec2>) {
        let was = self.driving.astern;
        self.driving.astern = false;
        if let (true, Some(end)) = (self.reverses(), self.path.back()) {
            let to = end.to_plane() - self.at;
            let behind = |from: f32| wrap(yaw(to) - from).abs() > 2.0;
            let away = foe.is_some_and(|f| behind(yaw(f - self.at)));
            let most = if away { RETREAT } else { BACK };
            self.driving.astern = to.length() > 0.3 && behind(self.heading) && self.path.len() <= most;
        }
        if was != self.driving.astern {
            self.driving.pace = 0.0;
            self.driving.turning = Turning::No;
        }
    }

    /// At an enemy, facing them.
    pub(super) fn go_ahead(&mut self) {
        if self.driving.astern {
            (self.driving.astern, self.driving.pace) = (false, 0.0);
        }
    }

    pub(super) fn go_astern(&mut self) {
        if self.reverses() && !self.driving.astern {
            (self.driving.astern, self.driving.pace) = (true, 0.0);
        }
    }

    /// Has nothing to do that needs it to stay just where it is.
    fn can_yield(&self) -> bool {
        let busy = self.aim.is_some() || self.mending.is_some() || self.working || self.charging || self.loading || self.unloading;
        self.gear.is_some() && !self.stunned() && self.path.is_empty() && !busy && self.attack.is_none() && self.laying.is_empty() && self.scrap.is_none()
    }

    /// Those under water pass below the enemy's ships, and the other way round.
    fn blocks(&self, other: &Unit) -> bool {
        self.id != other.id && (self.team == other.team || (self.kind == Kind::Submarine) == (other.kind == Kind::Submarine))
    }

    /// Does it push trees over?
    fn fells(&self) -> bool {
        self.kind == Kind::Vehicle && self.gear.is_some_and(|g| g.on == On::Tracks)
    }

    /// One step on towards the front of its path. `top` is the speed it could
    /// have, `rem` how far it may go. Boxed in it turns on the spot, whatever it is.
    fn steer(&mut self, gear: Gear, top: f32, rem: f32, boxed: bool, dt: f32) -> f32 {
        let d = &mut self.driving;
        let next = self.path[0].to_plane();
        let far = next.distance(self.at);
        // A point some way ahead on its path, so that it cuts the corners.
        let aim = match self.path.get(1).filter(|_| d.booked > 1 && far < LEAD) {
            Some(after) => next + (after.to_plane() - next).normalize_or_zero() * (LEAD - far),
            None => next,
        };
        let to = aim - self.at;
        let way = self.heading + if d.astern { std::f32::consts::PI } else { 0.0 };
        let off = if to.length() < 0.02 { 0.0 } else { wrap(yaw(to) - way) };
        let top = if d.astern { top * ASTERN } else { top };
        let mut limit = top.min((2.0 * top / BRAKE * rem.max(0.0)).sqrt());
        // How sharp a bend it takes to get there.
        let need = if off.abs() > 1.5 { 9.0 } else { 2.0 * off.sin().abs() / to.length().max(0.05) };
        let tightest = 1.0 / gear.circle.max(0.05);
        d.turning = match (gear.on, d.turning) {
            (On::Tracks, Turning::Pivot) if off.abs() > PIVOT.1 => Turning::Pivot,
            (On::Tracks, _) if off.abs() > PIVOT.0 => Turning::Pivot,
            (On::Wheels, Turning::Shunt(way, left)) if off.abs() > 0.45 => {
                if left <= 0.0 {
                    d.pace = 0.0;
                    Turning::Shunt(-way, gear.circle * 1.1)
                } else {
                    Turning::Shunt(way, left)
                }
            }
            (On::Wheels, Turning::No) if off.abs() > 1.75 || off.abs() > 0.45 && need > tightest * 1.25 => Turning::Shunt(1.0, gear.circle * 1.1),
            _ => Turning::No,
        };
        let boxed = boxed && off.abs() > 0.3;
        if boxed && gear.on != On::Tracks {
            d.turning = Turning::Pivot;
        } else if gear.on != On::Tracks && d.turning == Turning::Pivot {
            d.turning = Turning::No;
        }
        let (mut spin, mut sense) = (0.0, 1.0);
        match d.turning {
            Turning::Pivot => {
                limit = 0.0;
                if boxed {
                    d.pace = 0.0;
                }
                if d.pace < top * 0.25 {
                    spin = (off / dt).clamp(-gear.turn, gear.turn);
                }
            }
            Turning::Shunt(way, _) => {
                limit = (top * 0.5).min(gear.turn * gear.circle);
                sense = way;
            }
            Turning::No if gear.on == On::Tracks => {
                spin = (off * 6.0).clamp(-gear.turn, gear.turn);
                limit = limit.min(top * (1.0 - off.abs() / PIVOT.0 * 0.75));
            }
            Turning::No => {
                // Tighter only if there is no other way to get there.
                let bend = if off.abs() > 1.5 { tightest } else { need };
                limit = limit.min(gear.turn / bend.max(0.01));
            }
        }
        d.pace = if d.pace < limit { (d.pace + top / START * dt).min(limit) } else { (d.pace - top / BRAKE * dt).max(limit) };
        let step = d.pace * dt;
        if let Turning::Shunt(_, left) = &mut d.turning {
            spin = off.signum() * (d.pace / gear.circle).min(gear.turn);
            *left -= step;
        } else if d.turning == Turning::No && gear.on != On::Tracks {
            let bend = if off.abs() > 1.5 { tightest } else { need };
            spin = off.signum() * (d.pace * bend).min(gear.turn).min(off.abs() / dt);
        }
        let turned = spin * dt;
        self.at += dir(way + turned * 0.5) * step * sense;
        self.heading = wrap(self.heading + turned);
        if self.aim.is_some() {
            // The turret stays on its target.
            self.turret = wrap(self.turret - turned);
        }
        step
    }
}

impl Match {
    /// Who is where, or has booked it.
    fn claims(&self) -> Claims {
        let mut out = Claims::new();
        for u in self.units.values().filter(|u| u.gear.is_some()) {
            let mut mine = vec![u.hex];
            let here = Hex::from_plane(u.at);
            mine.extend(here.spiral(1).into_iter().filter(|h| h.to_plane().distance(u.at) < NEAR));
            mine.extend(u.path.iter().take(u.driving.booked));
            mine.sort_unstable();
            mine.dedup();
            for h in mine {
                out.entry(h).or_default().push(u.id);
            }
        }
        out
    }

    /// Somebody else who is in the way there.
    fn in_the_way(&self, claims: &Claims, u: &Unit, h: Hex) -> Option<Id> {
        claims.get(&h)?.iter().copied().find(|o| self.units.get(o).is_some_and(|o| o.blocks(u)))
    }

    pub(super) fn drive(&mut self, dt: f32) {
        let ids: Vec<Id> = self.units.values().filter(|u| u.gear.is_some()).map(|u| u.id).collect();
        if ids.is_empty() {
            return;
        }
        let mut claims = self.claims();
        for id in ids {
            let u = self.units.get_mut(&id).unwrap();
            if u.path.is_empty() || u.stunned() {
                (u.driving.pace, u.driving.turning, u.driving.waits) = (0.0, Turning::No, None);
                continue;
            }
            let was = u.hex;
            self.drive_one(id, &mut claims, dt);
            self.flatten(id, was);
        }
    }

    /// Tracks flatten the forest they have driven through, or come to a stop in. The
    /// moon has boulders instead, which stay.
    fn flatten(&mut self, id: Id, was: Hex) {
        let Some(u) = self.units.get(&id).filter(|u| u.fells()) else { return };
        let h = if u.hex != was {
            was
        } else if u.path.is_empty() {
            u.hex
        } else {
            return;
        };
        if self.map.fell(h) {
            self.felled.insert(h);
        }
    }

    fn drive_one(&mut self, id: Id, claims: &mut Claims, dt: f32) {
        let u = &self.units[&id];
        let (owner, kind, gear, next) = (u.owner, u.kind, u.gear.unwrap(), u.path[0]);
        // Something got built on its way, or there is a mine: another way.
        let shut = bars(&self.occupied, &self.buildings, next, owner, self.players[owner as usize].team, kind);
        if shut || u.hex != next && self.mines_known(owner).any(|h| h == next) {
            let goal = u.goal.unwrap_or(next);
            let way = find_path(&self.map, kind, &self.blocked(owner, kind), u.hex, goal).unwrap_or_default();
            let u = self.units.get_mut(&id).unwrap();
            u.path = way.into();
            u.driving.booked = 0;
            return;
        }
        let Some(tile) = self.map.get(next) else {
            self.units.get_mut(&id).unwrap().path.clear();
            return;
        };
        // Pushing trees over takes longer than going round them.
        let woods = |h: Hex| self.map.get(h).is_some_and(|t| t.terrain == Terrain::Forest);
        let pushes = u.fells() && self.map.biome != Biome::Moon && (woods(next) || woods(u.hex));
        let cost = if pushes { FELLING } else { kind.cost(tile.terrain).unwrap_or(1.0) };
        let felt = kind == Kind::Vehicle && self.waves.iter().any(|(o, _, at, far)| *o != owner && at.distance(u.hex) <= *far);
        let top = u.top(&self.base.veterans) * if felt { self.base.suppression.vehicles } else { 1.0 } * HEX_WIDTH / cost;

        // Book the next hexagon, and the one after that in time to go on without a stop.
        let far = next.to_plane().distance(u.at);
        let want = if far < top * BRAKE * 0.5 + LEAD { 2 } else { 1 }.min(u.path.len());
        let (mut booked, mut waits) = (u.driving.booked.min(u.path.len()), None);
        while booked < want {
            let h = u.path[booked];
            waits = self.in_the_way(claims, u, h);
            if waits.is_some() {
                break;
            }
            let there = claims.entry(h).or_default();
            if !there.contains(&id) {
                there.push(id);
            }
            booked += 1;
        }
        // Swinging wide must not take it where there is no room.
        let sense = match u.driving.turning {
            Turning::Shunt(way, _) => way,
            _ => 1.0,
        } * if u.driving.astern { -1.0 } else { 1.0 };
        let nose = Hex::from_plane(u.at + dir(u.heading) * sense * 0.75);
        let mine = nose == u.hex || u.path.iter().take(booked).any(|h| *h == nose);
        let open = |h: Hex| self.map.get(h).is_some_and(|t| kind.cost(t.terrain).is_some()) && !self.occupied.contains_key(&h);
        let boxed = !mine && (!open(nose) || self.in_the_way(claims, u, nose).is_some());
        // Two may cut the same corner. One of them holds back for a moment.
        let near = Hex::from_plane(u.at).spiral(1).into_iter().filter_map(|h| claims.get(&h)).flatten();
        let close = near.filter_map(|o| self.units.get(o)).any(|o| {
            let gap = o.at - u.at;
            let goes = !o.path.is_empty() && o.driving.booked > 0 && o.driving.waits != Some(id);
            gap.length() < CLOSE && gap.dot(dir(u.heading) * sense) > 0.0 && o.blocks(u) && (o.path.is_empty() || goes && (o.id < id || o.driving.held > 0.0))
        });
        let u = self.units.get_mut(&id).unwrap();
        u.driving.held = if close { u.driving.held + dt } else { 0.0 };
        let holds = close && u.driving.held < 1.5;
        (u.driving.booked, u.driving.waits) = (booked, waits);
        // Nobody waits before they have come to where they have to.
        let stands = booked == 0 || far < 0.5;
        if waits.is_none() {
            u.driving.waited = 0.0;
        } else if stands {
            u.driving.waited += dt;
            u.driving.act -= dt;
        }
        if holds {
            u.driving.pace = 0.0;
        } else if booked > 0 {
            let rem = far + (booked - 1) as f32 * HEX_WIDTH;
            let step = u.steer(gear, top, rem, boxed, dt);
            u.vitals.travel(step / HEX_WIDTH);
            let to = next.to_plane() - u.at;
            let far = to.length();
            if far < HEX_WIDTH * 0.5 {
                u.hex = next;
            }
            let way = dir(u.heading) * if u.driving.astern { -1.0 } else { 1.0 };
            let past = far < 0.6 && to.dot(way) <= 0.0;
            if far < 0.05 || past || far < 0.35 && booked > 1 {
                u.path.pop_front();
                u.driving.booked -= 1;
                if u.path.is_empty() {
                    (u.goal, u.shifting) = (None, false);
                    (u.driving.pace, u.driving.turning) = (0.0, Turning::No);
                }
            }
        } else {
            u.driving.pace = 0.0;
        }
        let u = &self.units[&id];
        if let Some(by) = waits.filter(|_| u.driving.act <= 0.0 && !u.path.is_empty()) {
            self.units.get_mut(&id).unwrap().driving.act = 0.4;
            self.unblock(id, by, claims);
        }
    }

    /// Somebody is in the way: ask them for room, go round them, or let them pass.
    fn unblock(&mut self, id: Id, by: Id, claims: &Claims) {
        let (u, o) = (&self.units[&id], &self.units[&by]);
        let (waited, last, left) = (u.driving.waited, u.path.len() == 1, u.path.len());
        if o.team != u.team {
            // They won't make way.
            if !self.go_round(id, claims) && waited > 2.0 && last {
                self.units.get_mut(&id).unwrap().halt();
            }
            return;
        }
        if o.can_yield() {
            if !self.make_way(by, id, claims, 0) && !self.go_round(id, claims) {
                self.settle_for_less(id, waited, left);
            }
            return;
        }
        if o.path.is_empty() {
            if !self.go_round(id, claims) {
                self.settle_for_less(id, waited, left);
            }
            return;
        }
        // Do they wait for each other, all in a ring?
        let (mut ring, mut at) = (vec![id], by);
        while !ring.contains(&at) {
            ring.push(at);
            match self.units.get(&at).and_then(|o| o.driving.waits) {
                Some(next) => at = next,
                None => {
                    // Whoever is in front will go on.
                    if waited > 3.0 {
                        self.go_round(id, claims);
                    }
                    return;
                }
            }
        }
        // One of them gives way: who is not under orders, or else the newest.
        ring.retain(|i| self.units.get(i).is_some_and(|o| o.team == self.units[&id].team));
        ring.sort_by_key(|i| (self.units[i].marching, std::cmp::Reverse(*i)));
        for loser in &ring {
            if self.go_round(*loser, claims) {
                return;
            }
        }
        for loser in ring {
            let to = self.units[&loser].driving.waits.unwrap_or(id);
            if self.make_way(loser, to, claims, 0) {
                return;
            }
        }
    }

    /// Nobody can move, and there is no other way: near enough is good enough.
    fn settle_for_less(&mut self, id: Id, waited: f32, left: usize) {
        let u = self.units.get_mut(&id).unwrap();
        if waited < 3.0 || left > 3 && waited < 12.0 || u.attack.is_some() {
            return;
        }
        u.halt();
        if left > 3 {
            let (owner, def) = (u.owner, u.def.clone());
            let name = self.base.unit(&def).map_or(def, |d| d.name.clone());
            self.players[owner as usize].tell(Notice::Stuck, say!("rules.cant_get_through", name = name));
        }
    }

    /// Another way to where it is going, past everybody nearby.
    fn go_round(&mut self, id: Id, claims: &Claims) -> bool {
        let u = &self.units[&id];
        let mut shut = self.blocked(u.owner, u.kind);
        shut.extend(u.hex.spiral(4).into_iter().filter(|h| *h != u.hex && self.in_the_way(claims, u, *h).is_some()));
        self.reroute(id, shut)
    }

    fn reroute(&mut self, id: Id, shut: HashSet<Hex>) -> bool {
        let u = &self.units[&id];
        let Some(goal) = u.goal.filter(|g| !shut.contains(g)) else { return false };
        let way = find_path(&self.map, u.kind, &shut, u.hex, goal).filter(|w| w.last() == Some(&goal) && w.len() <= u.path.len() + 8);
        let Some(way) = way else { return false };
        let u = self.units.get_mut(&id).unwrap();
        u.path = way.into();
        (u.driving.booked, u.driving.waits) = (0, None);
        true
    }

    /// Go somewhere off the way of `other`, and come back later. If there is no
    /// room, those behind have to go first.
    fn make_way(&mut self, id: Id, other: Id, claims: &Claims, depth: u32) -> bool {
        let (u, o) = (&self.units[&id], &self.units[&other]);
        let theirs: HashSet<Hex> = o.path.iter().take(AHEAD).copied().chain([o.hex]).collect();
        let shut = self.blocked(u.owner, u.kind);
        let mut from: HashMap<Hex, Hex> = HashMap::from([(u.hex, u.hex)]);
        let mut open = VecDeque::from([u.hex]);
        // Where somebody else is going they would only meet again.
        let (mut spot, mut second, mut behind) = (None, None, vec![]);
        while let Some(h) = open.pop_front() {
            if h != u.hex && !theirs.contains(&h) {
                if self.free_seat(id, h).is_some() {
                    spot = Some(h);
                    break;
                }
                second = second.or(Some(h));
            }
            for n in h.neighbors() {
                if from.contains_key(&n) || u.hex.distance(n) > 7 || shut.contains(&n) || !self.map.can_step(u.kind, h, n) {
                    continue;
                }
                if let Some(by) = self.in_the_way(claims, u, n) {
                    if by != other && self.units[&by].team == u.team && !behind.contains(&by) {
                        behind.push(by);
                    }
                    continue;
                }
                from.insert(n, h);
                open.push_back(n);
            }
        }
        let Some(spot) = spot.or(second) else {
            return depth < 6 && behind.into_iter().any(|b| {
                let b_u = &self.units[&b];
                (b_u.can_yield() || !b_u.path.is_empty()) && b_u.driving.back.is_none() && self.make_way(b, other, claims, depth + 1)
            });
        };
        let mut way = VecDeque::from([spot]);
        while from[&way[0]] != u.hex {
            way.push_front(from[&way[0]]);
        }
        let until = self.time + 8.0;
        let u = self.units.get_mut(&id).unwrap();
        let back = Back { to: u.goal.unwrap_or(u.hex), marching: u.marching, until };
        let back = u.driving.back.map_or(back, |b| Back { until, ..b });
        (u.path, u.goal) = (way, Some(spot));
        u.driving.reset();
        u.driving.back = Some(back);
        u.choose_gear(None);
        true
    }

    /// Every now and then: look out for those who come the other way, and go back to
    /// where one was before making way.
    pub(super) fn mind_traffic(&mut self) {
        let mut ways: HashMap<Hex, Vec<(Id, usize)>> = HashMap::new();
        for u in self.units.values().filter(|u| u.gear.is_some() && !u.path.is_empty()) {
            for (i, h) in std::iter::once(&u.hex).chain(u.path.iter()).take(AHEAD).enumerate() {
                ways.entry(*h).or_default().push((u.id, i));
            }
        }
        let mut claims = None;
        let ids: Vec<Id> = self.units.values().filter(|u| u.gear.is_some()).map(|u| u.id).collect();
        for id in ids {
            let u = &self.units[&id];
            if let Some(back) = u.driving.back.filter(|_| u.path.is_empty()) {
                let used = |h: &Hex| ways.get(h).is_some_and(|w| w.iter().any(|(o, _)| *o != id && self.units.get(o).is_some_and(|o| o.team == u.team)));
                let mut blocked = self.blocked(u.owner, u.kind);
                if !back.marching {
                    // Only a place to stand: nobody has to move for that.
                    let claims = claims.get_or_insert_with(|| self.claims());
                    blocked.extend(u.hex.spiral(6).into_iter().filter(|h| *h != u.hex && self.in_the_way(claims, u, *h).is_some()));
                }
                let way = find_path(&self.map, u.kind, &blocked, u.hex, back.to).filter(|w| w.last() == Some(&back.to)).unwrap_or_default();
                let busy = way.iter().take(5).any(used);
                let free = way.last().is_some_and(|h| self.free_seat(id, *h).is_some());
                // Those it made way for may still be standing there.
                if (busy || !free) && self.time < back.until {
                    continue;
                }
                let u = self.units.get_mut(&id).unwrap();
                u.driving.back = None;
                if free {
                    u.go(way);
                    u.marching = back.marching;
                }
                continue;
            }
            // Somebody of ours comes along the same way: the newer one keeps aside.
            if u.path.len() < 2 || u.driving.back.is_some() {
                continue;
            }
            let ahead: Vec<Hex> = u.path.iter().take(5).copied().collect();
            let oncoming = ahead.windows(2).find_map(|w| {
                let there = |h: &Hex| ways.get(h).into_iter().flatten();
                there(&w[1]).find_map(|(o, i)| {
                    let meets = *o < id && self.units.get(o).is_some_and(|o| o.team == u.team);
                    (meets && there(&w[0]).any(|(p, j)| p == o && *j == i + 1)).then_some(*o)
                })
            });
            let Some(o) = oncoming else { continue };
            let mut shut = self.blocked(u.owner, u.kind);
            let o = &self.units[&o];
            shut.extend(o.path.iter().take(AHEAD).copied().chain([o.hex]));
            shut.remove(&u.hex);
            let claims = claims.get_or_insert_with(|| self.claims());
            shut.extend(ahead[0].spiral(2).into_iter().filter(|h| *h != u.hex && self.in_the_way(claims, u, *h).is_some()));
            self.reroute(id, shut);
        }
    }

    /// Infantry that stands about steps aside for the vehicles of its side, and goes
    /// back afterwards.
    pub(super) fn dodge(&mut self, dt: f32) {
        let vehicles: Vec<(u8, Vec2, Vec2, f32, bool)> = self
            .units
            .values()
            .filter(|u| u.kind == Kind::Vehicle)
            .map(|u| (u.team, u.at, dir(u.heading), if u.bulk > 0.0 { u.bulk } else { 1.0 }, u.driving.pace > 0.2))
            .collect();
        if vehicles.is_empty() {
            return;
        }
        for u in self.units.values_mut().filter(|u| u.kind.on_foot() && !u.stunned()) {
            if !u.path.is_empty() {
                u.post = None;
                continue;
            }
            if self.occupied.contains_key(&u.hex) || self.map.get(u.hex).is_some_and(|t| t.terrain == Terrain::House) {
                continue;
            }
            // From the line down the middle of it.
            let gap = |p: Vec2, v: &(u8, Vec2, Vec2, f32, bool)| {
                let along = (p - v.1).dot(v.2).clamp(-0.55 * v.3, 0.55 * v.3);
                (p - v.1 - v.2 * along, 0.45 * v.3 + 0.12)
            };
            let near = |p: Vec2, at_all: bool| {
                vehicles.iter().filter(|v| v.0 == u.team && (v.4 || at_all) && v.1.distance_squared(p) < 4.0).find_map(|v| {
                    let (g, room) = gap(p, v);
                    (g.length() < room).then_some((g, v.2))
                })
            };
            let pace = u.speed * HEX_WIDTH * dt;
            if let Some((g, along)) = near(u.at, false) {
                let side = if along.perp().dot(g) < 0.0 { -along.perp() } else { along.perp() };
                let to = u.at + side * pace * 1.6;
                let post = *u.post.get_or_insert(u.at);
                let stands = self.map.get(Hex::from_plane(to)).is_some_and(|t| u.kind.cost(t.terrain).is_some());
                if to.distance(post) < 1.1 && stands && !self.occupied.contains_key(&Hex::from_plane(to)) {
                    u.at = to;
                }
            } else if let Some(post) = u.post.filter(|p| near(*p, true).is_none()) {
                let to = post - u.at;
                if to.length() <= pace {
                    (u.at, u.post) = (post, None);
                } else {
                    u.at += to.normalize() * pace;
                    if u.aim.is_none() {
                        u.heading = turn(u.heading, yaw(to), dt * 7.0);
                    }
                }
            }
        }
    }
}
