//! What all units have in common: the four types and how each gets about, and
//! their health, ammo and energy.

use crate::camera::MainCamera;
use crate::economy::Economy;
use crate::game::{Building, Construction, Hull, Path, Selected, Toast, Unit};
use crate::hex::HEX_WIDTH;
use crate::map::Terrain;
use crate::tech::{TechTree, UnitDef};
use bevy::prelude::*;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
pub enum Kind {
    Flying,
    Boat,
    Infantry,
    Vehicle,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Flying => "Flying",
            Kind::Boat => "Boat",
            Kind::Infantry => "Infantry",
            Kind::Vehicle => "Vehicle",
        }
    }

    /// Soldiers are drawn larger than life, or you would never spot them.
    pub fn scale(self) -> f32 {
        if self == Kind::Infantry { 1.6 } else { 1.0 }
    }

    /// How slow a terrain is for this type; `None` is impassable.
    pub fn cost(self, terrain: Terrain) -> Option<f32> {
        match self {
            Kind::Flying => Some(1.0),
            Kind::Boat => terrain.is_water().then_some(1.0),
            Kind::Vehicle => terrain.ground_cost(),
            // On foot, woods and hills matter less.
            Kind::Infantry => terrain.ground_cost().map(|c| 1.0 + (c - 1.0) * 0.4),
        }
    }
}

/// A unit's current health, energy and ammo; the maximums are in its `UnitDef`.
#[derive(Component, Clone, Debug)]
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
        let mut s = format!("Health {:.0}/{:.0}\nEnergy {:.0}/{:.0}\n", self.health, def.health, self.energy, def.energy);
        if let (Some(have), Some(max)) = (self.ammo, def.ammo) {
            s += &format!("Ammo {have}/{max}\n");
        }
        if let Some(w) = &def.weapon {
            s += &format!("Damage {:.0}, range {}\n", w.damage, w.range);
        }
        s
    }
}

/// `range` hexes as a distance over the ground.
pub fn reach(range: i32) -> f32 {
    (range as f32 + 0.5) * HEX_WIDTH
}

/// Units charge near a linked relay post (every building has one), from the
/// base's energy. There is no other way to get energy back.
pub fn recharge(
    time: Res<Time>,
    tech: Res<TechTree>,
    mut economy: ResMut<Economy>,
    buildings: Query<&Building, Without<Construction>>,
    mut units: Query<(&Unit, &Transform, &mut Vitals)>,
    mut gizmos: Gizmos,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let reach = reach(tech.recharge.range);
    for (unit, tf, mut v) in &mut units {
        let Some(def) = tech.unit(&unit.def).filter(|d| v.energy < d.energy) else { continue };
        let away = |lens: &Vec3| lens.xz().distance(tf.translation.xz());
        let post = buildings.iter().filter(|b| b.online).map(|b| b.node.lens);
        let Some(lens) = post.min_by(|a, b| away(a).total_cmp(&away(b))).filter(|l| away(l) <= reach) else { continue };
        let given = (tech.recharge.rate * dt).min(def.energy - v.energy).min(economy.stock.energy);
        if given > 0.0 {
            v.energy += given;
            economy.stock.energy -= given;
            economy.net.energy -= given / dt;
            gizmos.line(lens, tf.translation + Vec3::Y * 0.1, Color::srgb(1.0, 0.1, 0.06));
        }
    }
}

/// Supply depots reload the units around them, for steel. A depot needs its
/// relay link, and slows down when the base is short of energy or water.
pub fn resupply(
    time: Res<Time>,
    tech: Res<TechTree>,
    mut economy: ResMut<Economy>,
    mut toast: ResMut<Toast>,
    buildings: Query<&Building, Without<Construction>>,
    mut units: Query<(&Unit, &Transform, &mut Vitals)>,
    mut gizmos: Gizmos,
) {
    let dt = time.delta_secs();
    if dt <= 0.0 {
        return;
    }
    let depots: Vec<_> =
        buildings.iter().filter(|b| b.online).filter_map(|b| Some((b, tech.building(&b.def)?.supply.as_ref()?))).collect();
    for (unit, tf, mut v) in &mut units {
        let Some((def, max)) = tech.unit(&unit.def).and_then(|d| Some((d, d.ammo?))) else { continue };
        let Some(gun) = def.weapon.as_ref().filter(|_| v.ammo.is_some_and(|n| n < max)) else { continue };
        let near = |b: &Building, range| b.origin.to_plane().distance(tf.translation.xz()) <= reach(range);
        let Some((depot, supply)) = depots.iter().find(|(b, s)| near(b, s.range)) else { continue };
        let rounds = max as f32 / supply.full_load * economy.power * economy.flow * dt;
        let paid = v.load(rounds, max, gun.steel, economy.stock.steel);
        if paid > 0.0 {
            economy.stock.steel -= paid;
            economy.net.steel -= paid / dt;
            let from = depot.origin.to_plane().extend(depot.ground + 0.7).xzy();
            gizmos.line(from, tf.translation + Vec3::Y * 0.15, Color::srgb(1.0, 0.72, 0.2));
        } else if economy.stock.steel < 1e-3 && toast.timer <= 0.0 {
            toast.show(format!("No steel to reload {}", def.name));
        }
    }
}

/// A separately moving piece of a unit's model.
pub struct Attachment {
    pub model: &'static str,
    pub at: Vec3,
    pub motion: Motion,
}

pub enum Motion {
    /// Radians per second about each axis.
    Spin(Vec3),
    Turret,
    /// 1 or -1: which half of the stride it starts on.
    Leg(f32),
}

/// Where the moving pieces go; the models are in tools/blender/make_models.py.
pub fn attachments(model: &str) -> Vec<Attachment> {
    use Motion::*;
    let part = |model, at: [f32; 3], motion| Attachment { model, at: at.into(), motion };
    match model {
        "drone" => [(0.34, 0.31, -34.0), (-0.34, 0.31, 34.0), (0.34, -0.31, 34.0), (-0.34, -0.31, -34.0)]
            .map(|(x, z, spin)| part("drone_rotor", [x, 0.075, z], Spin(Vec3::Y * spin)))
            .into(),
        "rifleman" | "rocketeer" => vec![
            part("rifleman_leg", [0.033, 0.215, 0.0], Leg(1.0)),
            part("rifleman_leg", [-0.033, 0.215, 0.0], Leg(-1.0)),
        ],
        "apc" => vec![part("apc_turret", [0.0, 0.5, 0.02], Turret)],
        "tank" => vec![part("tank_turret", [0.0, 0.38, 0.06], Turret)],
        "gunboat" => vec![part("gunboat_turret", [0.0, 0.2, -0.62], Turret)],
        "helicopter" => vec![
            part("helicopter_rotor", [0.0, 0.3, 0.0], Spin(Vec3::Y * 27.0)),
            part("helicopter_tail_rotor", [0.07, 0.3, 1.13], Spin(Vec3::X * 41.0)),
        ],
        _ => vec![],
    }
}

#[derive(Component)]
pub struct Rotor(pub Vec3);

/// Turns towards the target; see combat.rs.
#[derive(Component)]
pub struct Turret;

#[derive(Component)]
pub struct Leg(pub f32);

pub fn animate_parts(
    time: Res<Time>,
    mut rotors: Query<(&Rotor, &mut Transform), Without<Leg>>,
    mut legs: Query<(&Leg, &ChildOf, &mut Transform)>,
    walkers: Query<(&Unit, &Path)>,
) {
    for (r, mut tf) in &mut rotors {
        tf.rotate_local(Quat::from_scaled_axis(r.0 * time.delta_secs()));
    }
    for (leg, parent, mut tf) in &mut legs {
        let Ok((unit, path)) = walkers.get(parent.parent()) else { continue };
        let swing = if path.steps.is_empty() { 0.0 } else { (time.elapsed_secs_wrapped() * unit.speed * 6.0).sin() * 0.6 };
        tf.rotation = tf.rotation.slerp(Quat::from_rotation_x(swing * leg.0), (time.delta_secs() * 14.0).min(1.0));
    }
}

/// Bars over a selected unit, or over a building that is selected or damaged.
#[derive(Component)]
pub struct Bars(Entity);

/// One bar's filled part: 0 health, 1 energy, 2 ammo.
#[derive(Component)]
pub struct Fill(usize);

const BAR: f32 = 46.0;

#[allow(clippy::type_complexity)]
pub fn show_bars(
    mut commands: Commands,
    tech: Res<TechTree>,
    units: Query<(Entity, &Unit, &Vitals, &GlobalTransform), With<Selected>>,
    buildings: Query<(Entity, &Building, &Hull, Has<Selected>, Option<&Construction>)>,
    mut bars: Query<(Entity, &Bars, &mut Node, &Children)>,
    slots: Query<&Children, Without<Bars>>,
    mut fills: Query<(&Fill, &mut Node), Without<Bars>>,
    camera: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) {
    let Ok((cam, cam_tf)) = camera.single() else { return };
    // Whose bars to show, where, and how full each is.
    let mut wanted: Vec<(Entity, Vec3, Vec<f32>)> = vec![];
    for (e, unit, v, tf) in &units {
        let Some(def) = tech.unit(&unit.def) else { continue };
        let mut parts = vec![v.health / def.health, v.energy / def.energy];
        if let (Some(have), Some(max)) = (v.ammo, def.ammo) {
            parts.push(have as f32 / max.max(1) as f32);
        }
        wanted.push((e, tf.translation() + Vec3::Y * 0.95, parts));
    }
    for (e, b, hull, selected, site) in &buildings {
        // A site is only as sound as it is finished.
        let sound = site.map_or(1.0, |c| c.progress / c.total);
        if selected || hull.health / hull.max < sound - 0.01 {
            let top = b.origin.to_plane().extend(b.ground + b.height.min(1.6) + 0.3).xzy();
            wanted.push((e, top, vec![hull.health / hull.max]));
        }
    }
    let mut shown = vec![];
    for (e, bar, mut node, children) in &mut bars {
        let Some((_, at, parts)) = wanted.iter().find(|w| w.0 == bar.0) else {
            commands.entity(e).despawn();
            continue;
        };
        shown.push(bar.0);
        match cam.world_to_viewport(cam_tf, *at).ok().filter(|p| p.y > 40.0) {
            Some(p) => {
                node.display = Display::Flex;
                node.left = Val::Px(p.x - BAR / 2.0);
                node.top = Val::Px(p.y - 10.0);
            }
            None => node.display = Display::None,
        }
        for c in children.iter().filter_map(|c| slots.get(c).ok()).flatten() {
            if let Ok((fill, mut n)) = fills.get_mut(*c) {
                n.width = Val::Percent(parts.get(fill.0).copied().unwrap_or(0.0).clamp(0.0, 1.0) * 100.0);
            }
        }
    }
    for (e, _, parts) in wanted.iter().filter(|w| !shown.contains(&w.0)) {
        let colors = [Color::srgb(0.36, 0.85, 0.38), Color::srgb(1.0, 0.8, 0.25), Color::srgb(0.85, 0.88, 0.92)];
        commands
            .spawn((
                Bars(*e),
                Node {
                    position_type: PositionType::Absolute,
                    display: Display::None,
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    ..default()
                },
                GlobalZIndex(-1),
                Pickable::IGNORE,
            ))
            .with_children(|b| {
                for (i, color) in colors.into_iter().enumerate().take(parts.len()) {
                    b.spawn((
                        Node { width: Val::Px(BAR), height: Val::Px(4.0), ..default() },
                        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.65)),
                        Pickable::IGNORE,
                    ))
                    .with_children(|slot| {
                        slot.spawn((
                            Fill(i),
                            Node { width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
                            BackgroundColor(color),
                            Pickable::IGNORE,
                        ));
                    });
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_type_has_its_own_terrain() {
        use Terrain::*;
        assert!(Kind::Boat.cost(Water).is_some() && Kind::Boat.cost(Beach).is_none());
        assert!(Kind::Vehicle.cost(Water).is_none() && Kind::Infantry.cost(DeepWater).is_none());
        assert!(Kind::Infantry.cost(Forest) < Kind::Vehicle.cost(Forest));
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
        let def = tech.unit("apc").unwrap();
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
