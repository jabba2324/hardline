//! Buildings and units, loaded from `assets/data/tech.ron`.

use crate::economy::Stock;
use crate::units::Kind;
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};

/// The tree compiled into the program.
pub const EMBEDDED: &str = include_str!("../../../assets/data/tech.ron");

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
    /// Fires at enemies in range by itself, without running out of ammo.
    #[serde(default)]
    pub weapon: Option<WeaponDef>,
    /// The player's own infantry can go in and is in cover there: this many.
    #[serde(default)]
    pub shelters: u32,
    /// Needs a link to work, through the relay mast on it.
    #[serde(default = "yes")]
    pub linked: bool,
    /// Relay chains have to lead back to one of these.
    #[serde(default)]
    pub hub: bool,
    /// Where on the model its relay mast holds the lens: right, up, back.
    #[serde(default)]
    pub lens: Option<(f32, f32, f32)>,
    /// It is only there to pass the link on, so it is best far out.
    #[serde(default)]
    pub relay: bool,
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
    /// How far it sees, in hexes.
    #[serde(default = "building_sight")]
    pub sight: i32,
    pub model: String,
}

fn building_sight() -> i32 {
    6
}

fn unit_sight() -> i32 {
    7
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
    /// Aims without turning the whole unit.
    #[serde(default)]
    pub turret: bool,
    /// Height above the ground, for flying units.
    #[serde(default)]
    pub hover: f32,
    /// Constructs buildings. Only flying units can.
    #[serde(default)]
    pub builds: bool,
    #[serde(default)]
    pub deploys_into: Option<String>,
    /// How far it sees, in hexes.
    #[serde(default = "unit_sight")]
    pub sight: i32,
    pub model: String,
}

/// Kinds of target.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Infantry,
    Vehicle,
    Boat,
    Flying,
    Building,
}

impl BuildingDef {
}

impl From<Kind> for Class {
    fn from(k: Kind) -> Self {
        match k {
            Kind::Infantry => Class::Infantry,
            Kind::Vehicle => Class::Vehicle,
            Kind::Boat => Class::Boat,
            Kind::Flying => Class::Flying,
        }
    }
}

impl Class {
    fn plural(self) -> &'static str {
        match self {
            Class::Infantry => "infantry",
            Class::Vehicle => "vehicles",
            Class::Boat => "boats",
            Class::Flying => "aircraft",
            Class::Building => "buildings",
        }
    }
}

impl WeaponDef {
    /// What a hit does to such a target, before cover.
    pub fn hit(&self, class: Class) -> f32 {
        self.damage * self.bonus.get(&class).copied().unwrap_or(1.0)
    }

    /// "+50% against buildings", for each.
    pub fn bonuses(&self) -> impl Iterator<Item = String> {
        self.bonus.iter().map(|(c, k)| format!("{:+.0}% against {}", (k - 1.0) * 100.0, c.plural()))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponDef {
    /// In hexes.
    pub range: u32,
    pub damage: f32,
    /// Seconds between shots.
    pub every: f32,
    /// Energy per shot, from the unit's own.
    #[serde(default)]
    pub energy: f32,
    /// What a depot charges per round.
    #[serde(default)]
    pub steel: f32,
    /// Factors on the damage to some kinds of target.
    #[serde(default)]
    pub bonus: BTreeMap<Class, f32>,
    /// How fast shots fly, in tiles or so per second.
    #[serde(default = "bullet_speed")]
    pub speed: f32,
    /// Where shots leave the turret, or the unit if it has none.
    pub muzzle: (f32, f32, f32),
}

impl BuildingDef {
    /// Has running costs to save by shutting it down. The hub never is.
    pub fn can_shut_down(&self) -> bool {
        !self.hub && self.uses != Stock::default()
    }
}

fn bullet_speed() -> f32 {
    85.0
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
    #[serde(default)]
    pub improves: Vec<Improvement>,
}

/// Factors on what some buildings give, while they use as much as before.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Improvement {
    pub buildings: Vec<String>,
    #[serde(default = "one")]
    pub output: f32,
    #[serde(default = "one")]
    pub storage: f32,
}

fn one() -> f32 {
    1.0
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

/// When units lose their nerve and run.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Morale {
    /// So many of its side have to be lost, killed or fled...
    pub losses: usize,
    /// ...and this share of those who were there...
    pub share: f32,
    /// ...within so many hexes of it...
    pub range: i32,
    /// ...and so many seconds.
    pub within: f32,
    /// Then this is the chance of it every time one more falls; half in cover.
    pub chance: f32,
    /// How many hexes it runs.
    pub flight: i32,
}

/// How relay posts charge units; see units.rs.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recharge {
    pub range: i32,
    pub rate: f32,
}

#[cfg_attr(feature = "bevy", derive(bevy_ecs::prelude::Resource))]
#[derive(Clone, Debug, Deserialize)]
pub struct TechTree {
    pub start: Stock,
    pub day_length: f32,
    pub build_radius: i32,
    pub relay_range: i32,
    pub recharge: Recharge,
    /// How much less damage infantry in cover takes, 0..1.
    pub cover: f32,
    /// Units take an attack on another within this many hexes as one on themselves.
    pub support: i32,
    /// The chance that a shot misses, 0..1.
    pub miss: f32,
    pub morale: Morale,
    /// Most infantry of one player that can stand on a hex. Vehicles and boats stand alone.
    pub crowd: u32,
    pub buildings: Vec<BuildingDef>,
    pub units: Vec<UnitDef>,
    #[serde(default)]
    pub research: Vec<ResearchDef>,
    /// Research finished in this game; the unit stats already include it.
    #[serde(skip)]
    pub done: HashSet<String>,
}

impl TechTree {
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
            if !b.linked && (b.hub || b.relay || !b.produces.is_empty()) {
                return Err(format!("building '{}' can't do without a relay link", b.id));
            }
            if b.linked != b.lens.is_some() {
                return Err(format!("building '{}' needs a lens exactly if it is linked", b.id));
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
            if r.unit.is_none() && r.upgrades.is_empty() && r.improves.is_empty() {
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
            if let Some(b) = r.improves.iter().flat_map(|i| &i.buildings).find(|b| self.building(b).is_none()) {
                return Err(format!("research '{}' names unknown building '{b}'", r.id));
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

    /// Finish some research: units and buildings get their new stats. Counts only once.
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
        for up in &def.improves {
            for b in self.buildings.iter_mut().filter(|b| up.buildings.contains(&b.id)) {
                b.makes = b.makes.times(up.output);
                b.per_ore *= up.output;
                b.storage *= up.storage;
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
        for up in &def.improves {
            let factors = [("output", up.output), ("storage", up.storage)];
            let what: Vec<String> = factors.iter().filter(|(_, f)| *f != 1.0).map(|(n, f)| format!("{:+.0}% {n}", (f - 1.0) * 100.0)).collect();
            let who: Vec<&str> = up.buildings.iter().map(|id| self.building(id).map_or(id.as_str(), |b| b.name.as_str())).collect();
            out.push(format!("{}: {}", what.join(", "), who.join(", ")));
        }
        out.join(". ")
    }

    /// Requirements of `def` not yet met, given how many finished buildings
    /// of each id the player owns.
    pub fn missing<'a>(&'a self, def: &'a BuildingDef, owned: &BTreeMap<String, u32>) -> Vec<&'a str> {
        def.requires
            .iter()
            .filter(|r| owned.get(*r).copied().unwrap_or(0) == 0)
            .map(|r| self.building(r).map_or(r.as_str(), |b| b.name.as_str()))
            .collect()
    }
}

/// A name with its article.
pub fn a(name: &str) -> String {
    if name.ends_with("Panels") {
        return name.into();
    }
    format!("{} {name}", if name.starts_with(['A', 'E', 'I', 'O', 'U']) { "an" } else { "a" })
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
        let mut owned = BTreeMap::new();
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
        let mut owned = BTreeMap::from([("hq".to_string(), 1)]);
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
    fn every_economy_building_can_be_improved() {
        let before = TechTree::embedded();
        let mut tree = before.clone();
        for r in before.research.iter().filter(|r| !r.improves.is_empty()) {
            assert!(before.research_first(r).is_empty());
            tree.complete(&r.id);
            tree.complete(&r.id);
        }
        let mut improved = vec![];
        for (old, new) in before.buildings.iter().zip(&tree.buildings) {
            assert_eq!(old.uses, new.uses, "{} should use no more", old.id);
            let gives = |b: &BuildingDef| b.makes.array().iter().sum::<f32>() + b.per_ore + b.storage;
            if gives(new) > gives(old) {
                improved.push(old.id.as_str());
            }
        }
        improved.sort();
        assert_eq!(improved, ["battery", "mine", "pump", "solar", "steelworks"]);
        let ore = |t: &TechTree| t.building("mine").map(|b| b.makes.ore + 4.0 * b.per_ore).unwrap();
        assert!((ore(&tree) / ore(&before) - 1.3).abs() < 1e-3, "counts once, and with the ore around it");
        assert_eq!(before.unit("tank").unwrap().health, tree.unit("tank").unwrap().health, "units have their own");
    }

    #[test]
    fn research_says_what_it_does() {
        let tree = TechTree::embedded();
        let effect = |id| tree.effect(tree.research(id).unwrap());
        assert_eq!(effect("tank_design"), "Unlocks Battle Tank");
        assert_eq!(effect("armour"), "+25% health: APC, Battle Tank");
        assert_eq!(effect("cells"), "+30% energy: all units");
        assert_eq!(effect("gunnery"), "+1 range: Battle Tank, Gunboat");
        assert_eq!(effect("drills"), "+30% output: Ore Mine");
        assert_eq!(effect("storage"), "+50% storage: Battery Bank");
    }

    #[test]
    fn rejects_unknown_requirement() {
        let bad = EMBEDDED.replace("requires: [\"mine\", \"pump\"]", "requires: [\"nope\"]");
        assert_ne!(bad, EMBEDDED);
        assert!(TechTree::parse(&bad).is_err());
    }
}
