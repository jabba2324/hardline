# Hexfront (working title)

A real-time strategy prototype on a hex grid, in Rust with Bevy 0.20.

    cargo run                                  # random map
    cargo run -- --seed 7 --biome desert       # alpine, desert, tundra or alien
    cargo run -- --faction federation          # skip the choice of sides

## v1

You start with one MCV on an island generated from Perlin noise, always with
water and an iron ore deposit nearby. Drive it somewhere flat and deploy it into
a Command Hub. The hub builds Builder Drones, which construct everything else.

**Factions.** You choose a side at the start. Both play by the same rules and
differ in looks: every building and unit, its icon and the HUD's colours.

- **NeoAlliance:** clean white and chrome, glass, light-blue light.
- **StarFederation:** steampunk; riveted rusty iron, brass, brick and boilers,
  with rusty orange.

**Economy.** Everything costs steel, water and energy to build and draws energy
to run. Mines and steel works also draw water. Short of something, buildings
slow down.

| Building | Does |
|---|---|
| Solar Panels | Energy, by day only |
| Battery Bank | Stores energy for the night |
| Pumping Station | Water; must stand next to water |
| Ore Mine | Iron ore; must stand on a deposit |
| Steel Works | Turns ore and water into steel |
| Relay Post | Extends the relay network |
| Barracks | Trains infantry |
| Heavy Weapons Factory | Builds vehicles |
| Aircraft Factory | Builds aircraft |
| Shipyard | Builds boats; must stand beside open water |
| Academy | Researches new units and upgrades |
| Supply Depot | Reloads units within 3 hexes, for steel |

**Relays.** Every building has a post that links by laser to the nearest
connected post within 8 hexes. Every chain has to lead back to a Command Hub;
a building without a link is offline and does nothing. You can build up to 16
hexes from a linked building and bridge the gap with Relay Posts.

**Units** are Flying, Boat, Infantry or Vehicle, which decides where they can go.
All have health and energy; those that fight also have ammo. Moving and firing
use energy, and each shot uses a round. Units recharge from the base only near a
linked relay post, and limp at 15% speed when empty. A linked Supply Depot
reloads units near it; every round costs steel, and it works slower when the base
is short of energy or water.

| Unit | Type | From | Role |
|---|---|---|---|
| MCV | Vehicle | Start | Deploys into a Command Hub |
| Builder Drone | Flying | Command Hub | Constructs everything else |
| Rifleman | Infantry | Barracks | Cheap; good in woods and hills |
| APC | Vehicle | Heavy Weapons Factory | Fast, with a turreted autocannon |
| Rocket Trooper | Infantry | Barracks, after research | Slow to reload, hits hard |
| Battle Tank | Vehicle | Heavy Weapons Factory, after research | Tough, big gun |
| Gunboat | Boat | Shipyard | Longest range |
| Fighter Helicopter | Flying | Aircraft Factory | Quickest, lightly armoured |

Drones take waiting building sites by themselves; right-click a site to send
more, which builds it faster. There is no enemy yet: units fire only when told
to, with Ctrl + right-click on a unit, a building or a spot on the map. A unit out of range
moves up first; an order to move ends the attack.

**Buildings** have health, which builds up as they are constructed. A destroyed
one leaves rubble that can be built over, and whatever depended on its relay post
goes offline.

**Research** at an Academy unlocks units or improves their stats, for units in the
field as well as new ones, until the end of the game. An academy works on one
thing at a time; a second one works alongside it.

| Input | Action |
|---|---|
| WASD, arrows, screen edges | Pan |
| Wheel, Q/E | Zoom, rotate |
| Left click / drag | Select / box select (Shift adds) |
| Right click | Move, or cancel placement |
| Ctrl + right click | Attack a unit, building or spot |
| Space | Deploy the selected MCV |
| 1-9, 0, -, = | Build menu |
| Point at an icon | Price, requirements and purpose |
| G | Show the hex grid |
| H, Esc | Go to the hub, cancel |
| F5, F6 | New map, restart this map |
| F7 | Change sides, which restarts the map |

## Changing the game

- **Tech tree:** `assets/data/tech.ron` holds costs, running costs, build times,
  requirements, research, relay range and day length. It is read at startup, so no rebuild
  is needed. `model` names the files in `assets/models` and
  `assets/icons`, which each faction has its own of: `na_<model>`, `sf_<model>`.
- **Units:** movement by type, energy and moving parts are in `src/units.rs`,
  flying and construction in `src/drone.rs`, weapons in `src/combat.rs`.
- **Terrain:** thresholds are in `classify`, and noise scale and island shape in
  `GameMap::generate`, both in `src/map.rs`.
- **Factions:** names and HUD colours are in `src/faction.rs`; the HUD is `src/ui.rs`.
- **Models:** in `tools/blender`, `alliance.py` and `federation.py` hold each
  side's buildings and units, and `kit.py` the shared parts and scenery. Then run
  `blender -b --factory-startup --python tools/blender/make_models.py -- "sf_*"`
  (or other names; none means all). Surfaces are matched by material name in
  `src/assets.rs`.
- **Icons:** rendered from the models, so run `make_icons.py` the same way after
  changing one. An upgrade's icon is named after its id in `tech.ron`.
- **Textures:** `make_ground.py` and `make_surfaces.py` in the same folder.
- **Light and time of day:** `src/lighting.rs`. Ground and water shaders are in
  `assets/shaders`.

## Checking it

    cargo test
    cargo run -- --playtest out/               # plays the economy offscreen
    cargo run -- --playtest out/ --units       # factories, units, weapons, depots
    cargo run -- --playtest out/ --research    # the academy
    # any of these takes --faction, --seed and --biome
    cargo run -- --screenshot shot.png --time 0.8 --zoom 20
    cargo run -- --timings                     # frame and GPU pass times
    cargo run -- --map-preview map.png

Building on Fedora needs the packages in `tools/install-deps.sh`. The window is
Wayland only.
