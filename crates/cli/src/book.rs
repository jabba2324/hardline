//! `tree`: both sides' tech trees and units in tables, worked out from tech.ron. It
//! needs no match, and unlike `menu` it shows what the enemy can have as well.

use hardline_sim::economy::Stock;
use hardline_sim::faction::Faction;
use hardline_sim::tech::{BuildingDef, Class, ResearchDef, TechTree, UnitDef, WeaponDef};
use std::fmt::Write;

fn price(s: &Stock) -> String {
    format!("{:.0}/{:.0}/{:.0}", s.steel, s.water, s.energy)
}

/// Damage per second to such a target, in the long run.
fn rate(w: &WeaponDef, class: Class) -> f32 {
    if !w.can_hit(class) || w.damage <= 0.0 { 0.0 } else { w.rate() * w.hit(class) / w.damage }
}

/// What a hit or a second of fire does to infantry, vehicles, boats, aircraft and buildings.
fn against<'a>(weapons: impl Iterator<Item = &'a WeaponDef> + Clone) -> String {
    let one = |c: Class| {
        let able = weapons.clone().filter(|w| w.can_hit(c) && w.damage > 0.0);
        if able.clone().any(|w| w.fells.contains(&c)) {
            return "kills".into();
        }
        let hand = able.clone().filter(|w| w.by_hand()).map(|w| w.hit(c)).fold(0.0, f32::max);
        let rate = able.filter(|w| !w.by_hand()).map(|w| rate(w, c)).fold(0.0, f32::max);
        if rate > 0.0 {
            format!("{rate:.0}")
        } else if hand > 0.0 {
            format!("{hand:.0} once")
        } else {
            "-".into()
        }
    };
    Class::ALL.map(one).join(" / ")
}

fn reach<'a>(weapons: impl Iterator<Item = &'a WeaponDef>) -> String {
    let one = |w: &WeaponDef| if w.least > 0.0 { format!("{}-{}", w.least, w.range) } else { w.range.to_string() };
    let mut all: Vec<String> = weapons.map(one).collect();
    all.dedup();
    if all.is_empty() { "-".into() } else { all.join(", ") }
}

/// Every unit against every enemy, as fought out by the simulation: "tank heavy_tank -22 1 10"
/// is what more the first has left, in percent, one on one, with as many as are made in
/// the same time, and for the same steel. Written by the ignored test `every_fight` of
/// hardline-sim.
const FIGHTS: &str = include_str!("../../../assets/data/fights.txt");
const CLEAR: f32 = 25.0;

/// Whom it beats one on one, dearest first; who beats it, cheapest first; and who only
/// does in numbers, for the same steel.
fn fights(tech: &TechTree, id: &str) -> [String; 3] {
    let mut out = [vec![], vec![], vec![]];
    for l in FIGHTS.lines() {
        let w: Vec<&str> = l.split(' ').collect();
        let (foe, sign) = match w[..2] {
            [a, b] if a == id => (b, 1.0),
            [a, b] if b == id => (a, -1.0),
            _ => continue,
        };
        let left = |i: usize| w[i].parse::<f32>().unwrap_or(0.0) * sign;
        if left(2) >= CLEAR {
            out[0].push(foe);
        } else if left(2) <= -CLEAR {
            out[1].push(foe);
        }
        if left(2) > -CLEAR && left(4) <= -CLEAR {
            out[2].push(foe);
        }
    }
    let steel = |u: &&str| tech.unit(u).map_or(0.0, |d| d.cost.steel);
    out.iter_mut().for_each(|v| v.sort_by(|a, b| steel(a).total_cmp(&steel(b))));
    out[0].reverse();
    out.map(|v| if v.is_empty() { "-".into() } else { v.join(", ") })
}

/// Everything that has to be researched for it, first things first.
fn path<'a>(tech: &'a TechTree, r: &'a ResearchDef, out: &mut Vec<&'a ResearchDef>) {
    r.requires.iter().filter_map(|id| tech.research(id)).for_each(|p| path(tech, p, out));
    if !out.iter().any(|o| o.id == r.id) {
        out.push(r);
    }
}

fn ids(v: &[String]) -> String {
    if v.is_empty() { "-".into() } else { v.join(", ") }
}

fn buildings(out: &mut String, tech: &TechTree) {
    *out += "\n### Buildings\nMakes and uses are per second.\n\n| Building | Steel/water/energy | Seconds | Health | Needs | What it is for |\n| --- | --- | --- | --- | --- | --- |\n";
    let ours = |b: &&BuildingDef| (b.placeable || b.hub) && b.side.is_none_or(|s| Some(s) == tech.side);
    for b in tech.buildings.iter().filter(ours) {
        let mut needs: Vec<String> = b.requires.clone();
        needs.extend(tech.building_locked_by(&b.id).map(|r| format!("research {}", r.id)));
        let mut what = vec![];
        for (word, s) in [("makes", &b.makes), ("uses", &b.uses)] {
            let list: Vec<String> = [("steel", s.steel), ("water", s.water), ("energy", s.energy), ("ore", s.ore)].iter().filter(|x| x.1 > 0.0).map(|(n, x)| format!("{x} {n}")).collect();
            if !list.is_empty() {
                what.push(format!("{word} {}", list.join(", ")));
            }
        }
        if !b.produces.is_empty() {
            what.push(format!("trains or builds {}", b.produces.join(", ")));
        }
        if let Some(w) = &b.weapon {
            what.push(format!("range {}, damage a second to infantry / vehicles / boats / aircraft / buildings {}", reach([w].into_iter()), against([w].into_iter())));
        }
        what.push(b.description.trim_end_matches('.').to_string());
        let _ = writeln!(out, "| `{}` {} | {} | {:.0} | {:.0} | {} | {} |", b.id, b.name, price(&b.cost), b.build_time, b.health, ids(&needs), what.join("; "));
    }
}

fn research(out: &mut String, tech: &TechTree) {
    *out += "\n### Research, at an academy\n\"All in all\" counts everything that has to come before it, one after the other at one academy.\n\n| Research | Steel/water/energy | Seconds | After | All in all | What it does |\n| --- | --- | --- | --- | --- | --- |\n";
    for r in &tech.research {
        let mut way = vec![];
        path(tech, r, &mut way);
        let (steel, time) = way.iter().fold((0.0, 0.0), |(s, t), r| (s + r.cost.steel, t + r.time));
        let mut effect = vec![];
        let news: Vec<&str> = r.buildings.iter().chain(&r.units).map(String::as_str).collect();
        if !news.is_empty() {
            effect.push(format!("unlocks {}", news.join(", ")));
        }
        if !r.upgrades.is_empty() || !r.improves.is_empty() {
            let only = ResearchDef { units: vec![], buildings: vec![], ..r.clone() };
            effect.push(tech.effect(&only));
        }
        let _ = writeln!(out, "| `{}` {} | {} | {:.0} | {} | {steel:.0} steel, {time:.0} s | {} |", r.id, r.name, price(&r.cost), r.time, ids(&r.requires), effect.join(". "));
    }
}

fn units(out: &mut String, tech: &TechTree) {
    *out += "\n### Units\n\n| Unit | Steel/water/energy | Seconds | Research | Health | Speed | Range | Damage a second to infantry / vehicles / boats / aircraft / buildings | Beats one on one | Loses one on one to | Overwhelmed by numbers of | What is special |\n| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |\n";
    for u in made(tech) {
        let mut notes: Vec<String> = u.gifts().collect();
        if u.weapon.is_none() {
            notes.insert(0, if u.by_riders() { "No gun of its own" } else { "Unarmed" }.into());
        }
        let turns = matches!(Class::from(u.kind), Class::Vehicle | Class::Boat) && !u.turret && u.weapon.as_ref().is_some_and(|w| !w.suicide) && u.launches.is_none();
        if turns {
            notes.push("Has to turn its whole hull to aim".into());
        }
        for w in u.weapons() {
            if w.suicide {
                notes.push("Blows itself up on the target".into());
            }
            if w.splash > 0.0 {
                notes.push(format!("Hurts what is within {} hexes of the hit", w.splash));
            }
            if let Some(f) = w.fallout {
                notes.push(format!("Leaves radiation for {} s, on your own as well", f.seconds));
            }
            if w.fuse > 0.0 {
                notes.push(format!("Plants charges that go off after {} s", w.fuse));
            }
        }
        notes.dedup();
        let [one, two, many] = fights(tech, &u.id);
        let lock = tech.locked_by(&u.id).map_or("-", |r| r.id.as_str());
        let _ = writeln!(
            out,
            "| `{}` {} | {} | {:.0} | {lock} | {:.0} | {} | {} | {} | {one} | {two} | {many} | {} |",
            u.id,
            u.name,
            price(&u.cost),
            u.build_time,
            u.health,
            u.speed,
            reach(u.weapons()),
            match (&u.weapon, &u.launches) {
                (None, _) => "-".into(),
                (Some(w), Some(_)) => format!("{:.0} for each drone that hits", w.damage),
                _ => against(u.weapon.iter().chain(&u.also)),
            },
            if notes.is_empty() { "-".into() } else { notes.join(". ") }
        );
    }
}

/// The units a side can make, in the order of its buildings.
fn made(tech: &TechTree) -> Vec<&UnitDef> {
    tech.buildings.iter().flat_map(|b| &b.produces).filter_map(|id| tech.unit(id)).collect()
}

pub fn tree(only: Option<&str>) -> Result<String, String> {
    let sides: Vec<Faction> = match only {
        None => Faction::ALL.to_vec(),
        Some(w) => vec![match w.to_lowercase().as_str() {
            "alliance" | "neoalliance" => Faction::NeoAlliance,
            "federation" | "starfederation" => Faction::StarFederation,
            _ => return Err("Usage: tree [alliance|federation]".into()),
        }],
    };
    let mut out = String::from(
        "# Tech trees and units of both sides\n\
         All numbers are before upgrades; `kills` means one hit does it, `once` that it can do it once. The fights were fought in the \
         game itself on open ground. One on one, those it beats are listed dearest first and those it loses to cheapest first; who is in neither list is \
         about even, or neither can hit the other. \"Overwhelmed by numbers of\": they lose or are even one on one, but win when both sides spend the \
         same steel. Making that many takes time and room. Cover, support, repairs, upgrades and good handling change that: \
         long-range and fast units do better than it says when you keep them at a distance.\n",
    );
    for side in sides {
        let tech = TechTree::embedded().side(side);
        let _ = write!(out, "\n## {}\n", side.name());
        buildings(&mut out, &tech);
        research(&mut out, &tech);
        units(&mut out, &tech);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tree_has_everything_of_both_sides() {
        let all = tree(None).unwrap();
        let tech = TechTree::embedded();
        for id in tech.buildings.iter().flat_map(|b| b.produces.iter().chain([&b.id])).chain(tech.research.iter().map(|r| &r.id)) {
            assert!(all.contains(&format!("| `{id}` ")), "{id} is missing");
        }
        // Every row has as many cells as its heading.
        for table in all.split("\n\n").filter(|t| t.starts_with('|')) {
            let cells: Vec<usize> = table.lines().filter(|l| l.starts_with('|')).map(|l| l.matches('|').count()).collect();
            assert!(cells.iter().all(|n| *n == cells[0]), "{table}");
        }
        let row = |id: &str| all.lines().find(|l| l.starts_with(&format!("| `{id}` "))).unwrap().to_string();
        assert!(row("war_machines").contains("| tank_design |") && row("war_machines").contains("880 steel, 78 s"), "{}", row("war_machines"));
        assert!(row("tank_hunter").contains("turn its whole hull"));
        // All who fight on land were in the fights.
        for u in tech.buildings.iter().flat_map(|b| &b.produces).filter(|u| tech.unit(u).unwrap().weapon.is_some()) {
            assert!(FIGHTS.split_whitespace().any(|w| w == u), "{u} never fought: run `every_fight` again");
        }
        assert!(FIGHTS.split_whitespace().all(|w| w.parse::<f32>().is_ok() || tech.unit(w).is_some()), "fights of units that are gone");
        assert!(tree(Some("federation")).unwrap().len() < all.len() && tree(Some("moon")).is_err());
    }
}
