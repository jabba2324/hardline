//! What the commands that look answer with `--json`: the same as in words, but
//! for programs. Places are `[q, r]`.

use crate::report::home;
use hardline_client::{Item, Session, State};
use hardline_sim::hex::Hex;
use hardline_sim::map::GameMap;
use hardline_sim::proto::{ServerInfo, VERSION};
use hardline_sim::sites::ore_near;
use serde_json::{Value, json};

pub fn servers(all: &[ServerInfo]) -> Value {
    let one = |s: &ServerInfo| json!({ "name": s.name, "address": s.url, "playable": s.version == VERSION, "matches": s.matches });
    json!({ "servers": all.iter().map(one).collect::<Vec<_>>() })
}

pub fn status(s: &Session) -> Value {
    let (mut state, why) = match &s.state {
        State::Playing => (if s.lobby.is_some() { "lobby" } else { "playing" }, None),
        State::Reconnecting(why) => ("reconnecting", Some(why)),
        State::Closed(why) => ("closed", Some(why)),
    };
    if state == "playing" && s.view.outcome.is_some() {
        state = "over";
    }
    json!({
        "state": state,
        "why": why,
        "code": s.code,
        "you": s.you,
        "outcome": s.view.outcome,
        "home": home(s),
        "lobby": s.lobby,
        "view": if s.lobby.is_none() { json!(s.view) } else { Value::Null },
    })
}

pub fn menu(s: &Session) -> Value {
    let buildings = s.tech.buildings.iter().map(|b| ("building", &b.id, Item::Building(&b.id)));
    let units = s.tech.buildings.iter().flat_map(|b| b.produces.iter().map(|u| ("unit", u, Item::Unit(u))));
    let research = s.tech.research.iter().map(|r| ("research", &r.id, Item::Research(&r.id)));
    let one = |(kind, id, item): (&str, &String, Item)| {
        let o = s.offer(item, None)?;
        // Buildings that could make it, the one with the shortest queue first.
        let at = if kind == "building" { None } else { s.maker(id).ok() };
        Some(json!({
            "id": id, "kind": kind, "name": o.name, "about": o.about, "cost": o.cost,
            "available": o.enabled && (kind == "building" || at.is_some()),
            "done": o.done, "queued": o.queued, "note": o.note, "at": at,
        }))
    };
    let scene = s.scene();
    let drones = json!({ "have": scene.drones + scene.hatching, "most": scene.most_drones() });
    let sites = json!({ "have": scene.backlog, "most": scene.most_sites() });
    json!({ "stock": s.view.economy.stock, "room": s.view.economy.room, "drones": drones, "sites": sites, "items": buildings.chain(units).chain(research).filter_map(one).collect::<Vec<_>>() })
}

pub fn sites(s: &Session, what: &str) -> Result<Value, String> {
    let def = s.tech.buildings.iter().find(|b| b.id.eq_ignore_ascii_case(what)).ok_or_else(|| format!("There is no building called '{what}'"))?;
    let scene = s.scene();
    let found: Vec<Value> = s
        .sites(&def.id, 12)?
        .into_iter()
        .map(|h| {
            json!({
                "at": h,
                "distance": home(s).map(|b| b.distance(h)),
                "ore": ore_near(&s.map, h),
                "linked": scene.works_at(def, h),
                "blocks_way": scene.blocks_way(def, h).is_some(),
            })
        })
        .collect();
    Ok(json!({ "building": def.id, "sites": found, "problem": scene.can_start(def).err() }))
}

fn ground(map: &GameMap, h: Hex) -> Option<Value> {
    let t = map.get(h)?;
    Some(json!({ "at": h, "terrain": t.terrain.name(), "level": t.level, "ore": t.ore, "shore": map.is_shore(h) }))
}

pub fn map(s: &Session, centre: Option<Hex>, radius: i32) -> Value {
    let centre = centre.unwrap_or_else(|| Hex::from_offset(s.map.width / 2, s.map.height / 2));
    let tiles: Vec<Value> = centre.spiral(radius).into_iter().filter_map(|h| ground(&s.map, h)).collect();
    json!({ "centre": centre, "radius": radius, "tiles": tiles })
}

pub fn look(s: &Session, h: Hex) -> Result<Value, String> {
    let mut v = ground(&s.map, h).ok_or("That is outside the map")?;
    v["in_sight"] = json!(s.lobby.is_none() && s.sight.sees(h));
    v["building"] = json!(s.occupied.get(&h));
    v["units"] = json!(s.view.units.iter().filter(|u| u.hex == h).map(|u| u.id).collect::<Vec<_>>());
    Ok(v)
}
