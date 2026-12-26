//! Buildings and units, loaded from `assets/data/tech.ron`.

use crate::economy::Stock;
use crate::units::Kind;
use bevy::prelude::Resource;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

const EMBEDDED: &str = include_str!("../assets/data/tech.ron");

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Footprint {
    Small,
    Large,
}

impl Footprint {
    pub fn radius(self) -> i32 {
        match self {
            Footprint::Small => 0,
            Footprint::Large => 1,
        }
    }
}

/// Where a building may stand, beyond flat clear ground.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum Site {
    #[default]
    Any,
    /// Next to water.
    Shore,
    /// On an iron ore deposit.
    Ore,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildingDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub cost: Stock,
    pub build_time: f32,
    pub health: f32,
    pub footprint: Footprint,
    #[serde(default)]
    pub makes: Stock,
    #[serde(default)]
    pub uses: Stock,
    /// Extra ore per second for each ore tile under or next to the building.
    #[serde(default)]
    pub per_ore: f32,
    /// Energy it can hold.
    #[serde(default)]
    pub storage: f32,
    /// Output scales with daylight.
    #[serde(default)]
    pub solar: bool,
    /// Reloads units nearby.
    #[serde(default)]
    pub supply: Option<Supply>,
    /// Relay chains have to lead back to one of these.
    #[serde(default)]
    pub hub: bool,
    /// Lens height, if the model is itself a relay post.
    #[serde(default)]
    pub own_post: Option<f32>,
    #[serde(default)]
    pub site: Site,
    #[serde(default)]
    pub requires: Vec<String>,
    #[serde(default = "yes")]
    pub placeable: bool,
    #[serde(default)]
    pub produces: Vec<String>,
    /// Where the `research` in the tree is done.
    #[serde(default)]
    pub researches: bool,
    /// Where finished units come out, in the model's space (front = -Z).
    #[serde(default)]
    pub exit: (f32, f32, f32),
    pub model: String,
}

fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub cost: Stock,
    pub build_time: f32,
    /// Hexes per second on cost-1 terrain.
    pub speed: f32,
    pub kind: Kind,
    pub health: f32,
    pub energy: f32,
    /// Energy to move one hex.
    pub move_energy: f32,
    /// `None` for units that don't fight.
    #[serde(default)]
    pub ammo: Option<u32>,
    #[serde(default)]
    pub weapon: Option<WeaponDef>,
    /// Height above the ground, for flying units.
    #[serde(default)]
    pub hover: f32,
    /// Constructs buildings. Only flying units can.
    #[serde(default)]
    pub builds: bool,
    #[serde(default)]
    pub deploys_into: Option<String>,
    pub model: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponDef {
    /// In hexes.
    pub range: u32,
    pub damage: f32,
    /// Seconds between shots.
    pub every: f32,
    /// Energy per shot.
    pub energy: f32,
    /// What a depot charges per round.
    pub steel: f32,
    /// Where shots leave the turret, or the unit if it has none.
    pub muzzle: (f32, f32, f32),
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResearchDef {
    pub id: String,
    pub name: String,
    pub cost: Stock,
    pub time: f32,
    /// Other research that has to come first.
    #[serde(default)]
    pub requires: Vec<String>,
    /// The unit this unlocks.
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub upgrades: Vec<Upgrade>,
}

/// Factors on the stats of some units, or of all if none are named.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Upgrade {
    pub units: Vec<String>,
    pub health: f32,
    pub energy: f32,
    pub ammo: f32,
    pub speed: f32,
    pub damage: f32,
    /// Extra hexes.
    pub range: u32,
}

impl Default for Upgrade {
    fn default() -> Self {
        Self { units: vec![], health: 1.0, energy: 1.0, ammo: 1.0, speed: 1.0, damage: 1.0, range: 0 }
    }
}

impl Upgrade {
    fn apply(&self, u: &mut UnitDef) {
        u.health *= self.health;
        u.energy *= self.energy;
        u.speed *= self.speed;
        u.ammo = u.ammo.map(|n| (n as f32 * self.ammo).round() as u32);
        if let Some(w) = &mut u.weapon {
            w.damage *= self.damage;
            w.range += self.range;
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Supply {
    pub range: i32,
    /// Seconds to fill an empty unit.
    pub full_load: f32,
}

/// How relay posts charge units; see units.rs.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recharge {
    pub range: i32,
    pub rate: f32,
}

#[derive(Clone, Debug, Deserialize, Resource)]
pub struct TechTree {
    pub start: Stock,
    pub day_length: f32,
    pub build_radius: i32,
    pub relay_range: i32,
    pub recharge: Recharge,
    pub buildings: Vec<BuildingDef>,
    pub units: Vec<UnitDef>,
    #[serde(default)]
    pub research: Vec<ResearchDef>,
    /// Research finished in this game; the unit stats already include it.
    #[serde(skip)]
    pub done: HashSet<String>,
}

impl TechTree {
    /// Load from disk so the tree can be edited without a rebuild; fall back
    /// to the copy compiled into the binary.
    pub fn load() -> TechTree {
        let path = crate::assets::assets_dir().join("data/tech.ron");
        match std::fs::read_to_string(&path) {
            Ok(text) => match Self::parse(&text) {
                Ok(tree) => return tree,
                Err(e) => bevy::log::error!("{}: {e}; using built-in tech tree", path.display()),
            },
            Err(_) => bevy::log::info!("no {}; using built-in tech tree", path.display()),
        }
        Self::embedded()
    }

    pub fn embedded() -> TechTree {
        Self::parse(EMBEDDED).expect("embedded tech.ron is valid")
    }

    pub fn parse(text: &str) -> Result<TechTree, String> {
        let tree: TechTree = ron::from_str(text).map_err(|e| e.to_string())?;
        tree.validate()?;
        Ok(tree)
    }

    fn validate(&self) -> Result<(), String> {
        let ids: Vec<&str> = self.buildings.iter().map(|b| b.id.as_str()).collect();
        for b in &self.buildings {
            if b.health <= 0.0 {
                return Err(format!("building '{}' needs health", b.id));
            }
            for r in &b.requires {
                if !ids.contains(&r.as_str()) {
                    return Err(format!("building '{}' requires unknown building '{r}'", b.id));
                }
            }
            for u in &b.produces {
                if self.unit(u).is_none() {
                    return Err(format!("building '{}' produces unknown unit '{u}'", b.id));
                }
            }
        }
        for r in &self.research {
            if r.unit.is_none() && r.upgrades.is_empty() {
                return Err(format!("research '{}' does nothing", r.id));
            }
            if self.unit(&r.id).is_some() {
                return Err(format!("research '{}' has the same id as a unit", r.id));
            }
            if let Some(q) = r.requires.iter().find(|q| self.research(q).is_none()) {
                return Err(format!("research '{}' requires unknown research '{q}'", r.id));
            }
            let units = r.unit.iter().chain(r.upgrades.iter().flat_map(|u| &u.units));
            if let Some(u) = units.into_iter().find(|u| self.unit(u).is_none()) {
                return Err(format!("research '{}' names unknown unit '{u}'", r.id));
            }
        }
        for u in &self.units {
            if u.builds && u.kind != Kind::Flying {
                return Err(format!("unit '{}': only flying units can build for now", u.id));
            }
            if u.ammo.is_some() != u.weapon.is_some() {
                return Err(format!("unit '{}': ammo and weapon go together", u.id));
            }
            if let Some(d) = &u.deploys_into
                && self.building(d).is_none()
            {
                return Err(format!("unit '{}' deploys into unknown building '{d}'", u.id));
            }
        }
        Ok(())
    }

    pub fn building(&self, id: &str) -> Option<&BuildingDef> {
        self.buildings.iter().find(|b| b.id == id)
    }

    pub fn unit(&self, id: &str) -> Option<&UnitDef> {
        self.units.iter().find(|u| u.id == id)
    }

    pub fn research(&self, id: &str) -> Option<&ResearchDef> {
        self.research.iter().find(|r| r.id == id)
    }

    /// Name, cost and time of something that can be queued: a unit or research.
    pub fn item(&self, id: &str) -> Option<(&str, Stock, f32)> {
        let unit = self.unit(id).map(|u| (u.name.as_str(), u.cost, u.build_time));
        unit.or_else(|| self.research(id).map(|r| (r.name.as_str(), r.cost, r.time)))
    }

    /// The research a unit is still waiting for.
    pub fn locked_by(&self, unit: &str) -> Option<&ResearchDef> {
        self.research.iter().find(|r| r.unit.as_deref() == Some(unit) && !self.done.contains(&r.id))
    }

    /// Names of the research that has to come before `def`.
    pub fn research_first<'a>(&'a self, def: &'a ResearchDef) -> Vec<&'a str> {
        let open = def.requires.iter().filter(|r| !self.done.contains(*r));
        open.map(|r| self.research(r).map_or(r.as_str(), |d| d.name.as_str())).collect()
    }

    /// Finish some research: units get their new stats. Counts only once.
    pub fn complete(&mut self, id: &str) {
        let Some(def) = self.research(id).cloned() else { return };
        if !self.done.insert(def.id) {
            return;
        }
        for up in &def.upgrades {
            for u in self.units.iter_mut().filter(|u| up.units.is_empty() || up.units.contains(&u.id)) {
                up.apply(u);
            }
        }
    }

    /// What some research does, in words.
    pub fn effect(&self, def: &ResearchDef) -> String {
        let name = |id: &String| self.unit(id).map_or(id.clone(), |u| u.name.clone());
        let mut out: Vec<String> = def.unit.iter().map(|u| format!("Unlocks {}", name(u))).collect();
        for up in &def.upgrades {
            let factors = [("health", up.health), ("energy", up.energy), ("ammo", up.ammo), ("speed", up.speed), ("damage", up.damage)];
            let mut what: Vec<String> =
                factors.iter().filter(|(_, f)| *f != 1.0).map(|(n, f)| format!("{:+.0}% {n}", (f - 1.0) * 100.0)).collect();
            if up.range > 0 {
                what.push(format!("+{} range", up.range));
            }
            let who = if up.units.is_empty() { "all units".into() } else { up.units.iter().map(name).collect::<Vec<_>>().join(", ") };
            out.push(format!("{}: {who}", what.join(", ")));
        }
        out.join(". ")
    }

    /// Requirements of `def` not yet met, given how many finished buildings
    /// of each id the player owns.
    pub fn missing<'a>(&'a self, def: &'a BuildingDef, owned: &HashMap<String, u32>) -> Vec<&'a str> {
        def.requires
            .iter()
            .filter(|r| owned.get(*r).copied().unwrap_or(0) == 0)
            .map(|r| self.building(r).map_or(r.as_str(), |b| b.name.as_str()))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_tree_parses() {
        let tree = TechTree::parse(EMBEDDED).unwrap();
        assert!(tree.building("hq").is_some());
        assert_eq!(tree.unit("mcv").unwrap().deploys_into.as_deref(), Some("hq"));
    }

    #[test]
    fn unlocks_follow_requirements() {
        let tree = TechTree::embedded();
        let works = tree.building("steelworks").unwrap();
        let mut owned = HashMap::new();
        assert_eq!(tree.missing(works, &owned).len(), 2);
        owned.insert("mine".to_string(), 1);
        assert_eq!(tree.missing(works, &owned), vec!["Pumping Station"]);
        owned.insert("pump".to_string(), 1);
        assert!(tree.missing(works, &owned).is_empty());
    }

    #[test]
    fn hub_builds_the_drones_that_build_everything_else() {
        let tree = TechTree::embedded();
        let hub = tree.building("hq").unwrap();
        assert!(hub.produces.iter().any(|u| tree.unit(u).unwrap().builds));
        let drone = tree.unit("drone").unwrap();
        assert!(tree.start.covers(drone.cost) && drone.cost.energy <= hub.storage);
    }

    /// Following the unlocks from a hub, everything can be reached.
    #[test]
    fn whole_tree_is_reachable() {
        let tree = TechTree::embedded();
        let mut owned = HashMap::from([("hq".to_string(), 1)]);
        for _ in 0..tree.buildings.len() {
            for b in &tree.buildings {
                if tree.missing(b, &owned).is_empty() {
                    owned.insert(b.id.clone(), 1);
                }
            }
        }
        assert_eq!(owned.len(), tree.buildings.len());
    }

    /// One building for each unit type, building units of that type.
    #[test]
    fn every_type_has_its_factory() {
        let tree = TechTree::embedded();
        for (id, unit, kind) in [
            ("barracks", "rifleman", Kind::Infantry),
            ("factory", "apc", Kind::Vehicle),
            ("aircraft_factory", "helicopter", Kind::Flying),
            ("shipyard", "gunboat", Kind::Boat),
        ] {
            let b = tree.building(id).unwrap();
            assert!(b.produces.iter().all(|u| tree.unit(u).unwrap().kind == kind));
            assert!(b.produces.contains(&unit.to_string()) && tree.locked_by(unit).is_none(), "{unit} should need no research");
            let u = tree.unit(unit).unwrap();
            assert!(u.kind == kind && u.ammo.is_some() && !u.builds);
        }
    }

    /// All research can be reached, one way or another, and unlocks what it says.
    #[test]
    fn research_unlocks_units_and_improves_them() {
        let mut tree = TechTree::embedded();
        assert!(tree.buildings.iter().any(|b| b.researches));
        assert!(tree.locked_by("tank").is_some() && tree.locked_by("rocketeer").is_some());
        let design = tree.research("tank_design").unwrap().clone();
        assert_eq!(tree.research_first(&design), ["Composite Armour"]);

        let apc = tree.unit("apc").unwrap().clone();
        tree.complete("armour");
        tree.complete("armour");
        assert_eq!(tree.unit("apc").unwrap().health, apc.health * 1.25, "counts once");
        assert_eq!(tree.unit("rifleman").unwrap().health, TechTree::embedded().unit("rifleman").unwrap().health);
        assert!(tree.research_first(&design).is_empty());

        for _ in 0..tree.research.len() {
            let open: Vec<String> =
                tree.research.iter().filter(|r| tree.research_first(r).is_empty()).map(|r| r.id.clone()).collect();
            open.iter().for_each(|id| tree.complete(id));
        }
        assert_eq!(tree.done.len(), tree.research.len());
        for b in &tree.buildings {
            assert!(b.produces.iter().all(|u| tree.locked_by(u).is_none()));
        }
        assert_eq!(tree.unit("gunboat").unwrap().weapon.as_ref().unwrap().range, 8);
        assert!((tree.unit("drone").unwrap().energy - 130.0).abs() < 1e-3, "named no units, so applies to all");
    }

    #[test]
    fn research_says_what_it_does() {
        let tree = TechTree::embedded();
        let effect = |id| tree.effect(tree.research(id).unwrap());
        assert_eq!(effect("tank_design"), "Unlocks Battle Tank");
        assert_eq!(effect("armour"), "+25% health: APC, Battle Tank");
        assert_eq!(effect("cells"), "+30% energy: all units");
        assert_eq!(effect("gunnery"), "+1 range: Battle Tank, Gunboat");
    }

    #[test]
    fn rejects_unknown_requirement() {
        let bad = EMBEDDED.replace("requires: [\"mine\", \"pump\"]", "requires: [\"nope\"]");
        assert_ne!(bad, EMBEDDED);
        assert!(TechTree::parse(&bad).is_err());
    }
}
