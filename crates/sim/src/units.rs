//! What all units have in common: the four types and how each gets about, and
//! their health, ammo and energy.

use crate::{say, texts::text};
use crate::hex::HEX_WIDTH;
use crate::map::Terrain;
use crate::tech::{UnitDef, WeaponDef};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[serde(alias = "Flying")]
    Flying,
    #[serde(alias = "Boat")]
    Boat,
    #[serde(alias = "Infantry")]
    Infantry,
    /// Infantry that crosses water as well.
    #[serde(alias = "Swimmer")]
    Swimmer,
    /// Infantry that dives: out of sight in the water, and quick there.
    #[serde(alias = "Diver")]
    Diver,
    /// Infantry in something so large that no door lets it in, and that a single
    /// bullet does not stop.
    #[serde(alias = "Heavy")]
    Heavy,
    #[serde(alias = "Vehicle")]
    Vehicle,
    /// A boat that is always under water.
    #[serde(alias = "Submarine")]
    Submarine,
    /// Lies there out of sight until somebody treads on it.
    #[serde(alias = "Mine")]
    Mine,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Flying => text("units.flying"),
            Kind::Boat => text("units.boat"),
            Kind::Infantry => text("units.infantry"),
            Kind::Swimmer => text("units.infantry_swims"),
            Kind::Diver => text("units.infantry_dives"),
            Kind::Heavy => text("units.heavy_infantry"),
            Kind::Submarine => text("units.submarine"),
            Kind::Vehicle => text("units.vehicle"),
            Kind::Mine => text("units.mine"),
        }
    }

    /// Soldiers are drawn larger than life, or you would never spot them.
    pub fn scale(self) -> f32 {
        match self {
            Kind::Infantry | Kind::Swimmer | Kind::Diver => 1.45,
            Kind::Heavy => 1.8,
            _ => 1.0,
        }
    }

    /// Goes on two legs, whatever else it can do.
    pub fn on_foot(self) -> bool {
        matches!(self, Kind::Infantry | Kind::Swimmer | Kind::Diver | Kind::Heavy)
    }

    /// Can go into nests and houses, and hides among trees.
    pub fn hides(self) -> bool {
        matches!(self, Kind::Infantry | Kind::Swimmer | Kind::Diver)
    }

    /// Gets about on the water, or in it.
    pub fn swims(self) -> bool {
        matches!(self, Kind::Boat | Kind::Submarine | Kind::Swimmer | Kind::Diver)
    }

    /// Is a ship of some kind.
    pub fn is_ship(self) -> bool {
        matches!(self, Kind::Boat | Kind::Submarine)
    }

    /// Under the surface when it is on such ground.
    pub fn under(self, terrain: Terrain) -> bool {
        terrain.is_water() && matches!(self, Kind::Submarine | Kind::Diver)
    }

    /// How many places it takes up on board a ship; `None` if it can't go.
    pub fn berths(self) -> Option<u32> {
        match self {
            Kind::Infantry | Kind::Swimmer | Kind::Diver => Some(1),
            Kind::Heavy => Some(2),
            _ => None,
        }
    }

    /// How slow a terrain is for this type; `None` is impassable.
    pub fn cost(self, terrain: Terrain) -> Option<f32> {
        match self {
            Kind::Flying => Some(1.0),
            Kind::Mine => None,
            Kind::Boat | Kind::Submarine => terrain.is_water().then_some(1.0),
            Kind::Vehicle => terrain.ground_cost(),
            // On foot, woods and hills matter less.
            Kind::Swimmer if terrain.is_water() => Some(1.5),
            Kind::Diver if terrain.is_water() => Some(0.55),
            Kind::Infantry | Kind::Swimmer | Kind::Diver if terrain == Terrain::House => Some(1.4),
            Kind::Infantry | Kind::Swimmer | Kind::Diver | Kind::Heavy if terrain == Terrain::Ruin => Some(1.5),
            Kind::Infantry | Kind::Swimmer | Kind::Diver | Kind::Heavy => terrain.ground_cost().map(|c| 1.0 + (c - 1.0) * 0.4),
        }
    }
}

/// What a unit does about enemies without being told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    /// Never shoots at anything.
    CeaseFire,
    /// Shoots back, but stays where it is.
    ReturnFire,
    /// Shoots back, and goes after whoever it was until they are dead.
    #[default]
    Pursue,
    /// Goes for any enemy that comes into range.
    Attack,
}

impl Stance {
    pub const ALL: [Stance; 4] = [Stance::CeaseFire, Stance::ReturnFire, Stance::Pursue, Stance::Attack];

    pub fn name(self) -> &'static str {
        match self {
            Stance::CeaseFire => text("units.cease_fire"),
            Stance::ReturnFire => text("units.return_fire"),
            Stance::Pursue => text("units.return_fire_pursue"),
            Stance::Attack => text("units.attack"),
        }
    }

    /// One word, for commands and buttons.
    pub fn word(self) -> &'static str {
        match self {
            Stance::CeaseFire => "cease",
            Stance::ReturnFire => "return",
            Stance::Pursue => "pursue",
            Stance::Attack => "attack",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Stance::CeaseFire => text("units.never_shoots_at_anything"),
            Stance::ReturnFire => text("units.shoots_back_when_or"),
            Stance::Pursue => text("units.shoots_back_when_or_unit"),
            Stance::Attack => text("units.goes_for_any_enemy"),
        }
    }

    pub fn parse(s: &str) -> Option<Stance> {
        let plain = |s: &str| s.to_lowercase().replace([' ', '-', '_'], "");
        Self::ALL.into_iter().find(|k| plain(s) == plain(k.word()) || plain(s) == plain(k.name()))
    }
}

/// Why a weapon can't fire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Empty {
    Ammo,
    Energy,
}

/// A unit's current health, energy and ammo; the maximums are in its `UnitDef`.
#[cfg_attr(feature = "bevy", derive(bevy_ecs::prelude::Component))]
#[derive(Clone, Debug)]
pub struct Vitals {
    pub health: f32,
    pub energy: f32,
    /// `None` for units that don't fight.
    pub ammo: Option<u32>,
    /// Energy to move one hex.
    pub per_hex: f32,
    /// Part of the next round being loaded, already paid for.
    loading: f32,
}

const LIMP: f32 = 0.15;

impl Vitals {
    pub fn full(def: &UnitDef) -> Self {
        Self { health: def.health, energy: def.energy, ammo: def.ammo, per_hex: def.move_energy, loading: 0.0 }
    }

    /// As told by the server.
    pub fn seen(def: &UnitDef, health: f32, energy: f32, ammo: Option<u32>) -> Self {
        Self { health, energy, ammo, per_hex: def.move_energy, loading: 0.0 }
    }

    /// Use up one round and the energy to fire it.
    pub fn spend_shot(&mut self, weapon: &WeaponDef) -> Result<(), Empty> {
        if weapon.melee {
            self.energy = Some(self.energy - weapon.energy).filter(|e| *e >= 0.0).ok_or(Empty::Energy)?;
            return Ok(());
        }
        let rounds = self.ammo.filter(|n| *n >= weapon.rounds.max(1)).ok_or(Empty::Ammo)?;
        if self.energy < weapon.energy {
            return Err(Empty::Energy);
        }
        self.ammo = Some(rounds - weapon.rounds);
        self.energy -= weapon.energy;
        Ok(())
    }

    /// Has what it takes to start a fight.
    pub fn can_fight(&self, weapon: &WeaponDef) -> bool {
        (weapon.melee || self.ammo.is_some_and(|n| n > 0)) && self.energy >= weapon.energy * 5.0
    }

    /// Spend energy on moving `hexes`.
    pub fn travel(&mut self, hexes: f32) {
        self.energy = (self.energy - hexes * self.per_hex).max(0.0);
    }

    /// Research improved this kind of unit: take on the extra health and
    /// energy at once. Extra ammo has to be loaded.
    pub fn upgrade(&mut self, old: &UnitDef, new: &UnitDef) {
        self.health += new.health - old.health;
        self.energy += new.energy - old.energy;
        self.per_hex = new.move_energy;
    }

    /// Load up to `rounds` more, as far as there is room and `steel` to pay
    /// `price` for each. Returns the steel used.
    pub fn load(&mut self, rounds: f32, max: u32, price: f32, steel: f32) -> f32 {
        let Some(have) = self.ammo.filter(|n| *n < max) else { return 0.0 };
        let room = (max - have) as f32 - self.loading;
        let affordable = if price > 0.0 { steel / price } else { f32::MAX };
        let given = rounds.min(room).min(affordable).max(0.0);
        self.loading += given;
        let whole = (self.loading + 1e-3).floor();
        self.loading = (self.loading - whole).max(0.0);
        self.ammo = Some((have + whole as u32).min(max));
        given * price
    }

    /// Speed factor: with no energy left a unit limps, so it can still make it
    /// back to a relay post.
    pub fn pace(&self) -> f32 {
        if self.energy > 0.0 { 1.0 } else { LIMP }
    }

    /// "Health 60/60" and so on, one stat per line.
    pub fn describe(&self, def: &UnitDef) -> String {
        let mut s = say!("units.health_energy", health: ".0" = self.health, most_health: ".0" = def.health, energy: ".0" = self.energy, most_energy: ".0" = def.energy);
        if let (Some(have), Some(max)) = (self.ammo, def.ammo) {
            s += &say!("units.ammo", have = have, max = max);
        }
        // Everything that is special about it, unless that is a long list.
        let all = def.weapons().map(|w| 1 + w.bonuses().count()).sum::<usize>() + def.gifts().count();
        for w in def.weapons() {
            s += &format!("{}\n", w.headline());
            w.bonuses().filter(|_| all <= 4).for_each(|b| s += &format!("{b}\n"));
        }
        def.gifts().filter(|_| all <= 4).for_each(|g| s += &format!("{g}\n"));
        s
    }
}

/// `range` hexes as a distance over the ground.
pub fn reach(range: i32) -> f32 {
    (range as f32 + 0.5) * HEX_WIDTH
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tech::TechTree;

    #[test]
    fn shots_use_ammo_and_energy_until_either_runs_out() {
        let tech = TechTree::embedded();
        let def = tech.unit("gatling_tank").unwrap();
        let arms = def.weapon.as_ref().unwrap();
        let mut v = Vitals::full(def);
        assert_eq!(v.spend_shot(arms), Ok(()));
        assert_eq!(v.ammo, Some(def.ammo.unwrap() - 1));
        assert!((def.energy - v.energy - arms.energy).abs() < 1e-3);

        v.energy = arms.energy * 0.5;
        assert_eq!(v.spend_shot(arms), Err(Empty::Energy));
        assert_eq!(v.ammo, Some(def.ammo.unwrap() - 1), "a shot not fired costs nothing");
        v.ammo = Some(0);
        assert_eq!(v.spend_shot(arms), Err(Empty::Ammo));
    }

    #[test]
    fn each_type_has_its_own_terrain() {
        use Terrain::*;
        assert!(Kind::Boat.cost(Water).is_some() && Kind::Boat.cost(Beach).is_none());
        assert!(Kind::Vehicle.cost(Water).is_none() && Kind::Infantry.cost(DeepWater).is_none());
        assert!(Kind::Infantry.cost(Forest) < Kind::Vehicle.cost(Forest));
        assert!(Kind::Infantry.cost(House).is_some() && Kind::Vehicle.cost(House).is_none());
        assert!([Water, Mountain, Peak].iter().all(|t| Kind::Flying.cost(*t).is_some()));
    }

    #[test]
    fn moving_uses_energy_until_it_runs_out() {
        let mut v = Vitals { health: 1.0, energy: 5.0, ammo: None, per_hex: 2.0, loading: 0.0 };
        v.travel(2.0);
        assert_eq!((v.energy, v.pace()), (1.0, 1.0));
        v.travel(1.0);
        assert_eq!((v.energy, v.pace()), (0.0, LIMP));
    }

    #[test]
    fn reloading_costs_steel_per_round_and_stops_without_it() {
        let tech = TechTree::embedded();
        let def = tech.unit("gatling_tank").unwrap();
        let (max, price) = (def.ammo.unwrap(), def.weapon.as_ref().unwrap().steel);
        let mut v = Vitals::full(def);
        assert_eq!(v.load(5.0, max, price, 100.0), 0.0, "a full unit takes nothing");

        // In many small steps, as in the game.
        v.ammo = Some(max - 40);
        let mut paid = 0.0;
        for _ in 0..5000 {
            paid += v.load(0.013, max, price, 100.0);
        }
        assert_eq!(v.ammo, Some(max));
        assert!((paid - 40.0 * price).abs() < 0.05, "paid {paid}");

        // Steel for only ten rounds.
        v.ammo = Some(0);
        let mut steel = 10.0 * price;
        for _ in 0..1000 {
            steel -= v.load(0.1, max, price, steel);
        }
        assert_eq!(v.ammo, Some(10));
        assert!(steel.abs() < 1e-3);
    }

    #[test]
    fn only_fighting_units_have_ammo() {
        let tech = TechTree::embedded();
        for id in ["mcv", "drone"] {
            let def = tech.unit(id).unwrap();
            assert!(def.ammo.is_none() && !Vitals::full(def).describe(def).contains("Ammo"));
            assert!(def.health > 0.0 && def.energy > 0.0 && def.move_energy > 0.0);
        }
        assert_eq!(tech.unit("mcv").unwrap().kind, Kind::Vehicle);
        assert_eq!(tech.unit("drone").unwrap().kind, Kind::Flying);
    }
}
