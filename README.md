# Hardline

A real-time strategy game for two on a hex grid, in Rust with Bevy 0.20. People
play it with graphics; AIs and scripts play the same matches from a command line.

    cargo run                                   # start screen
    cargo run -- --faction federation --seed 7  # straight into a match alone, to try things

| Part | What it is |
|---|---|
| `src/` | The graphical client |
| `crates/cli` | `hardline-cli`, the client without graphics, for shells and AIs |
| `crates/client` | What both clients share: sessions, commands, prices, reconnecting |
| `crates/server` | `hardline-server`, which runs the matches; also part of the graphical client, to host them |
| `crates/index` | `hardline-index`, the list of servers that clients look at |
| `crates/sim` | The rules, the map and the messages; no graphics, no network |
| `crates/net` | WebSocket and index requests, and finding games on the local network |
| `bots/bot.py` | An example opponent in Python, which plays through `hardline-cli` |

## Ready-made programs

[Releases](https://github.com/jabba2324/hardline/releases) have both clients for Linux
(x86-64) and macOS (Apple chips), the graphical client for Windows (x86-64), and the server
and index for Linux. On Linux and macOS the graphical client comes with `hardline-cli`, its
guide and the example bot, for playing against an AI.

**macOS:** unzip `hardline-macos-arm64.zip` and drag Hardline to Applications. It isn't
signed with an Apple certificate, so macOS blocks it the first time. Try to open it, then
choose Open Anyway in System Settings, Privacy & Security; or run
`xattr -dr com.apple.quarantine /Applications/Hardline.app`. The same goes for `hardline-cli`.

**Windows:** unzip `hardline-windows-x86_64.zip` and start `hardline.exe` in it; keep
`assets` beside it. It isn't signed, so Windows may warn about an unknown publisher the first
time: choose More info, then Run anyway. Hosting on your network makes Windows ask whether
Hardline may be reached from there; allow it for private networks. It needs Windows 10 or 11
and a graphics card with DirectX 12 or Vulkan. `hardline-cli` and the bot run in WSL: unpack
`hardline-cli-linux-x86_64.tar.gz` there. To join a match hosted on the same PC they need the
address that the lobby shows (`--server`), and the firewall has to let WSL in.

**Linux:** unpack an archive and run the program in it; keep `assets` beside `hardline`.
They need glibc 2.36 or later (Debian 12, Ubuntu 24.04), and the graphical client a
Wayland desktop and Vulkan.

## On your own network, or alone

**LAN / Skirmish** on the start screen hosts a match in the game itself; nothing else
has to run, and no internet connection is needed. Others on the network see it in the
same place, and have to have the same version. If it doesn't show up, type in the address
that the lobby shows. A firewall may have to let through TCP port 7777 (or the next free
one, up to 7786), and UDP port 7778 for being found. The match ends when its host leaves.

- **Alone:** press Start alone, to explore. Reveal the map does without the fog of war.
- **Against the example bot:** `python3 bot.py --level easy`, `normal` or `hard`. It joins
  whatever game waits on the network. On a Mac it is in
  `/Applications/Hardline.app/Contents/Resources/`.
- **Against an LLM:** the lobby has a button that copies instructions for it, with the
  command to join by. Slower matches give it time to think.
- **Against your own program:** `hardline-cli play --json` takes commands and answers with
  a line of JSON each. [docs/PLAYING.md](docs/PLAYING.md) describes it, and
  [bots/bot.py](bots/bot.py) is there to copy.

## Playing on servers

    docker compose up --build        # a server and an index on this machine

`cargo run -p hardline-index` and `cargo run -p hardline-server` do without Docker.
The settings of each are at the top of its `main.rs`. A client finds servers through
the public index, `https://gsi.23242526.click`, or another one in `HARDLINE_INDEX` or
`--index` (`http://localhost:7770` for your own), or by an address typed in on the
start screen.

Servers are for matches between players: a match needs two, a lobby that hasn't started
closes after 30 minutes, and a pause ends after 10.

**Hosting a server for others:** open TCP port 7777 on your router to the machine it
runs on, and have the server register at the public index:

    HARDLINE_INDEX=https://gsi.23242526.click HARDLINE_NAME="My server" ./hardline-server

Clients get your public IP address unless `HARDLINE_URL` has another, such as
`ws://play.example.com:7777/ws`, or `wss://play.example.com` behind a proxy with TLS.
The index lists a server only if it can reach it, so look for it in the list.

Whoever opens a match gets a lobby with a four-letter code. Both players choose
a side and a start position there, and the match begins once both are ready. The
host sets the speed; slower helps an AI opponent. The server alone decides what
happens, and sends each player only what their units and buildings can see. A lost
connection is taken up again. Whoever has neither a Command Hub nor an
MCV left has lost.

**AI players** use `hardline-cli`: one command per call, a script on
stdin (`play`), or an MCP server (`mcp`). [docs/PLAYING.md](docs/PLAYING.md)
is the guide to give them.

The host can make a new map in the lobby, from any text as its seed or a random
one. The same seed always makes the same map, capitals or not, on every machine.
The seed decides the landscape too; choosing another adds it to the seed, as in
`rusty canyon (tundra)`, so passing on the seed is enough to pass on the map.

Others can watch a match from its lobby to its end, unless the host said no. They
see everything, so players are told who is watching.

`deploy/` runs an index and a server for good, with or without Traefik: put a
`docker-compose.yml` and `.env` (from `env.example`) in a folder and run
`deploy/update.sh FOLDER`.

## The game

You start with one MCV on an island generated from Perlin noise, always with
water and an iron ore deposit nearby. Drive it somewhere flat and deploy it into
a Command Hub. The hub builds Builder Drones, which construct everything else.

**Factions.** You choose a side in the lobby; both players may take the same.
Players are told apart by the colour they choose in the lobby: it is that of the band under
what they own, and of the laser links between their buildings. The sides look different
in everything, down to the HUD's colours. Their economy does the same; their infantry, vehicles,
defences, ships and aircraft do not (see below), and each makes its power in its own way.

- **NeoAlliance:** hard-edged and a little dystopian; raw concrete, dark
  cladding, off-white armour, blue panels and a few cold light strips.
- **StarFederation:** steam-driven war works; squat battered blocks of stone and
  riveted iron, raked orange fins, copper boilers and kilns, spikes and spires.

**Economy.** Everything costs steel, water and energy to build and draws energy
to run, except the hub, relay posts and what makes energy. Mines and steel
works also draw water. Short of something, buildings slow down.

Each side has a power building of its own, which works by day and by night: the
NeoAlliance's windmill and the StarFederation's Tesla coil. A Command Hub has room
for 500 energy, 1000 water, 1000 ore and 2000 steel (`storage` in `tech.ron`), and each
further hub for as much again. The bar at the top shows a number in amber when there is no room for more: mines, pumps
and steel works then stop until there is.

**Builder Drones.** A hub guides three at most, and each of them up to three building
sites, waiting ones included (`guides` and `backlog` in `tech.ron`; walls don't count).

**Storms.** Days and nights come and go, but only for show. Lightning storms come
at random. While one lasts, windmills race and lightning strikes the Tesla coils:
both give half as much energy again. But all units see and shoot 20% less far, and
buildings see less far, too. Turrets keep their range.

| Building | Does |
|---|---|
| Windmill | Energy; NeoAlliance only |
| Tesla Coil | Energy; StarFederation only |
| Pumping Station | Water; must stand next to water |
| Ore Mine | Iron ore; must stand on a deposit |
| Steel Works | Turns ore and water into steel |
| Relay Post | Extends the relay network |
| Barracks | Trains infantry |
| Heavy Weapons Factory | Builds vehicles |
| Aircraft Factory | Builds aircraft, and reloads those within 2 hexes, for steel; needs Aviation from an Academy |
| Shipyard | Builds ships; must stand beside open water; needs Naval Engineering |
| Academy | Researches new units, and upgrades for units and economy buildings |
| Supply Depot | Reloads units within 3 hexes, for steel |
| Orbital Plasma Cannon Uplink | Super weapon of the NeoAlliance; needs Super Weapons from an Academy |
| Nuclear Missile Silo | Super weapon of the StarFederation; needs Super Weapons from an Academy |

**Defences** have a tab of their own in the side panel. Turrets fire by themselves, never run
out, and need a relay link and energy. Select one and right-click to choose its target.
Tier 2 takes Fortifications at an Academy, tier 3 Heavy Fortifications after it.

| Defence | Tier | Side | Does |
|---|---|---|---|
| Autocannon Turret | 1 | NeoAlliance | Bursts that are best against vehicles; aircraft too |
| Suppressor Turret | 1 | NeoAlliance | No damage: its sound waves suppress every enemy within 5 hexes |
| Infantry Nest | 1 | NeoAlliance | Cover for four of your infantry, who heal in it; needs no relay link |
| Gatling Turret | 1 | StarFederation | Best against infantry and aircraft |
| Wall | 1 | Both | Joins up with walls and defences beside it; sinks into the ground for your own units |
| Rocket Launcher | 2 | NeoAlliance | Four rockets at a time, at anything |
| Flame Turret | 2 | StarFederation | Short reach, burns everybody in front of it |
| Flak Cannon | 2 | StarFederation | Deadly to aircraft, and to nothing else |
| Plasma Cannon | 3 | NeoAlliance | One heavy shot at a time, at whatever is on the ground or the water |
| Heavy Artillery | 3 | StarFederation | A howitzer: 14 hexes, if somebody sees the target, but nothing closer than 5 |

**Super weapons** come last and cost a lot: Super Weapons at an Academy takes Elite Infantry and War
Machines. Each player can have one at a time. It has to charge, which takes a lot of energy: 4 minutes for
the uplink, 6 for the silo. Then press T, or the button in the side panel, and click anywhere on the map.
Everybody is warned and sees a red ring where it is going to hit, 5 or 8 seconds later. It spares nobody, not even
your own. The silo does more damage over a wider circle and leaves radiation for a minute. Neither
destroys a Command Hub in full health (`strike` in `tech.ron`).

**Wrecks:** vehicles, aircraft and buildings that are destroyed on land leave some, with a quarter of the steel
they cost, for three minutes (`wrecks` in `tech.ron`). The StarFederation's Scrap Collector takes them apart. It finds
those within 8 hexes by itself; right-click a wreck to send it to another. Shots at the ground there ruin wrecks.

**Relays.** Every building but the nest and walls has a relay mast on its roof that links by laser
to the nearest connected one within 8 hexes. Every chain has to lead back to a Command Hub;
a building without a link is offline and does nothing. You can build up to 16
hexes from a linked building and bridge the gap with Relay Posts.

**Units** are Flying, Boat, Infantry or Vehicle, which decides where they can go.
All have health and energy; those that fight also have ammo. Moving and firing
use energy, and each shot uses a round. Units recharge from the base only near a
linked relay, and limp at 15% speed when empty. A linked Supply Depot
reloads units near it; every round costs steel, and it works slower when the base
is short of energy or water.

| Unit | Type | From | Role |
|---|---|---|---|
| MCV | Vehicle | Start; tier 3 from the Heavy Weapons Factory | Deploys into a Command Hub, the first or another one |
| Builder Drone | Flying | Command Hub | Constructs everything else |
| Marine, Conscript | Infantry | Barracks | Cheap; good in woods and hills |
| Rocket Trooper | Infantry | Barracks, NeoAlliance | Far reach against vehicles and aircraft; slow to reload, poor against infantry |
| Sergeant | Infantry | Barracks, NeoAlliance | Nobody within 4 hexes flees, and those who do turn round |
| Grenadier | Infantry | Barracks, StarFederation | Short reach; hits vehicles and everybody who stands close together |
| Flak Trooper | Infantry | Barracks, StarFederation | Shoots at aircraft and nothing else |
| Engineer | Infantry | Barracks | Unarmed; repairs buildings within 2 hexes, one at a time, for a little steel; one engineer per building |
| Sniper | Infantry, tier 2 | Barracks, NeoAlliance | Kills any soldier with one shot, from far away |
| Medic | Infantry, tier 2 | Barracks, NeoAlliance | Unarmed; heals infantry within 2 hexes, one at a time, for nothing; one medic per patient |
| Jet Trooper | Infantry, tier 2 | Barracks, NeoAlliance | Walks or flies, and shoots from either |
| Cruise Missile Trooper | Infantry, tier 3 | Barracks, NeoAlliance | Artillery with the longest range, best against buildings |
| Commando | Infantry, tier 3 | Barracks, NeoAlliance | Every hit kills a soldier; swims; destroys buildings and ships with C4 |
| Mech Suit | Infantry, tier 3 | Barracks, NeoAlliance | Plasma for everything on the ground, rockets for aircraft; very tough |
| Mechanic | Infantry, tier 2 | Barracks, StarFederation | Unarmed; repairs vehicles within 2 hexes, one at a time, for a little steel; one mechanic per vehicle |
| Commissar | Infantry, tier 2 | Barracks, StarFederation | Shoots one who flees, and the others stand |
| Flamethrower | Infantry, tier 2 | Barracks, StarFederation | Sets fire to everyone close by |
| Mortar Trooper | Infantry, tier 3 | Barracks, StarFederation | Artillery, best against buildings |
| Cyborg | Infantry, tier 3 | Barracks, StarFederation | A cannon for vehicles and buildings, a gatling gun for soldiers and aircraft; very tough |
| Fanatic | Infantry, tier 3 | Barracks, StarFederation | Blows up with every enemy on the hex they reach |
| APC | Vehicle | Heavy Weapons Factory, NeoAlliance | Carries 6 infantry, who fire out of it; an autocannon, best against vehicles |
| Rocket ATV | Vehicle | Heavy Weapons Factory, NeoAlliance | Quick and thin; two rockets at a time, for vehicles and aircraft |
| Supply Drone | Vehicle | Heavy Weapons Factory, NeoAlliance | Unarmed; reloads vehicles within 2 hexes, for steel; finds mines and defuses them |
| Medium Tank | Vehicle, tier 2 | Heavy Weapons Factory, NeoAlliance | Tough, big gun, best against buildings |
| Suppressor | Vehicle, tier 2 | Heavy Weapons Factory, NeoAlliance | Unarmed; its sound waves suppress every enemy within 5 hexes |
| Plasma Tank | Vehicle, tier 3 | Heavy Weapons Factory, NeoAlliance | Heavy plasma shots at whatever is on the ground or the water |
| Cruise Missile Platform | Vehicle, tier 3 | Heavy Weapons Factory, NeoAlliance | Artillery: six cruise missiles in a volley, 14 hexes |
| Gatling Tank | Vehicle | Heavy Weapons Factory, StarFederation | Two rotary guns, for infantry and aircraft |
| Scrap Collector | Vehicle, tier 1 | Heavy Weapons Factory, StarFederation | Unarmed; takes wrecks apart for their steel |
| Flak Truck | Vehicle | Heavy Weapons Factory, StarFederation | Carries 8 infantry, who can't fire; shoots at aircraft only |
| Mine Drone | Vehicle | Heavy Weapons Factory, StarFederation | Unarmed; lays mines, and finds the enemy's |
| Heavy Tank | Vehicle, tier 2 | Heavy Weapons Factory, StarFederation | Two barrels; the toughest and slowest tank, best against buildings |
| Flame Tank | Vehicle, tier 2 | Heavy Weapons Factory, StarFederation | Burns everything within 3 hexes |
| Artillery Tank | Vehicle, tier 3 | Heavy Weapons Factory, StarFederation | Artillery: a howitzer, 13 hexes |
| Fanatic Biker | Vehicle, tier 3 | Heavy Weapons Factory, StarFederation | The fastest on the ground; blows up beside its target |
| Frigate | Boat, tier 2 | Shipyard, NeoAlliance | Carries 6 infantry, who fire from its deck; torpedoes for submarines |
| Destroyer | Boat, tier 2 | Shipyard, NeoAlliance | The Rocket Launcher, at sea |
| Drone Carrier | Boat, tier 3 | Shipyard, NeoAlliance | Artillery: sends out attack drones, and builds new ones |
| Navy SEAL | Infantry, tier 3 | Shipyard, NeoAlliance | Dives, and blows up ships, submarines and buildings; a machine gun on land |
| Flak Boat | Boat, tier 2 | Shipyard, StarFederation | Carries 8 infantry, who can't fire; shoots at aircraft only |
| Submarine | Submarine, tier 2 | Shipyard, StarFederation | Unseen; torpedoes for anything that floats |
| Missile Submarine | Submarine, tier 3 | Shipyard, StarFederation | Torpedoes, and cruise missiles onto land |
| Scuba Fanatic | Infantry, tier 3 | Shipyard, StarFederation | Quick under water; goes off beside a ship |
| Helix | Flying, tier 2 | Aircraft Factory, NeoAlliance | Carries 6 infantry, who fire from its doors; a light gun of its own |
| Rocket Drone | Flying, tier 2 | Aircraft Factory, NeoAlliance | Two rockets at a time, for vehicles and aircraft |
| Reconnaissance Drone | Flying, tier 2 | Aircraft Factory, NeoAlliance | Unarmed; sees 15 hexes, further than anything else |
| Sonic Bomber | Flying, tier 3 | Aircraft Factory, NeoAlliance | The fastest of all; ten bombs in a row over its target, then back for more |
| Plasma Drone | Flying, tier 3 | Aircraft Factory, NeoAlliance | A smaller Plasma Cannon for whatever is on the ground or the water |
| Gatling Drone | Flying, tier 2 | Aircraft Factory, StarFederation | Deadly to infantry and aircraft, lightly armoured |
| Chinnuk | Flying, tier 2 | Aircraft Factory, StarFederation | Carries 10 infantry, who can't fire; no gun, thick plates |
| Suicide Drone | Flying, tier 2 | Aircraft Factory, StarFederation | Crashes into its target, on the ground, on the water or in the air |
| Zeppelin | Flying, tier 3 | Aircraft Factory, StarFederation | Slow and very tough; drops napalm on what is below it |
| Jammer Drone | Flying, tier 3 | Aircraft Factory, StarFederation | Unarmed; hides everything within 5 hexes and shortens the enemy's reach there |

Drones take waiting building sites by themselves; right-click a site to send
more, which builds it faster. Right-click an enemy to attack it, or Ctrl +
right-click anything, even a spot on the map. A unit out of range moves up first;
an order to move ends the attack.

**Stances** decide what units do without being told: *cease fire* never shoots,
*return fire* shoots back from where it stands, *return fire and pursue* (the
default) also follows the attacker until it is dead, and *attack* goes for any enemy
in range. A hit on a unit within 4 hexes counts as one on themselves. Orders come
first.

**Ships and passengers:** right-click a Frigate or Flak Boat with infantry selected and they
go on board from the shore; Unload (U) puts them ashore at the nearest land. Mechs and Cyborgs
take two places. If the ship sinks, only those who can swim get away. A Helix or Chinnuk
works the same way, except that it comes down right where they stand, and sets them down anywhere on
land. If it is shot down, only Jet Troopers get away. An APC and a Flak Truck do so on the ground; whoever is
inside climbs out of the wreck with half their health.

**Mines:** a Mine Drone carries six and gets new ones at a Supply Depot. Lay a mine (M) puts one right
there, Ctrl + right-click on the ground puts one at that place, one after the other. The enemy can't see a mine unless a
drone of theirs that finds mines (Supply Drone, Mine Drone) has come within 5 hexes. Then all their infantry can shoot
it, and a Supply Drone defuses it. Units go round the mines their side knows of, and your own never
hurt you. Mines do more to vehicles than to infantry.

**Suppression:** enemy infantry within 5 hexes of a Suppressor or Suppressor Turret lies down and
crawls, vehicles drive half as fast, and both miss one shot in ten more. They can still shoot. Ships and aircraft
don't mind, and two at once do no more than one (`suppression` in `tech.ron`).

**More than one hub:** War Machines at an Academy lets the Heavy Weapons Factory make another MCV. Each hub brings its
own power, storage and relay network, and you are out only when you have neither a hub nor an MCV.

**Bombers** fly on their own once they have a target. A Sonic Bomber can't stop: it drops its carpet as it passes over,
and comes round again while it has any left; with nothing to do it circles. A Zeppelin has to be
right above what it bombs. Napalm sets the ground on fire for 6 seconds, which hurts every enemy
who stands in it, but none of your own; two fires in one place don't hurt more than one. When they have dropped
everything, both fly back by themselves to the nearest Aircraft Factory or Supply Depot.

**Jamming:** within 5 hexes of an enemy's Jammer Drone you see only what is 2 hexes or less from something of yours,
apart from the drone itself, and your units there reach 35% less far. Turrets don't. A second drone makes it no worse
(`jamming` in `tech.ron`).

**Under water:** submarines and divers are seen only by what has sonar (Frigate, Shipyard, other
submarines and divers), by whatever is right beside them, and by everybody for 4 seconds after they
fire. Only torpedoes and divers can hit them.

**What can hit what:** only rifles, machine guns, rockets and flak reach aircraft. Tanks
and grenades don't, and neither do plasma and bombs; flak hits nothing else (`only` in `tech.ron`). Grenades and flak also hurt
enemies close to where they burst, but never your own (`splash`).

**Misses:** one shot in ten lands beside its target and does nothing (`miss` in
`tech.ron`). Being shot at is still enough for a unit to react.

**Morale:** units that fight may flee when at least two around them, and 40% of the
group, are lost within 10 seconds. Each time one more falls, every one left within 4
hexes has a 50% chance of it, or 25% in cover. They run about 8 hexes, roughly away
from the enemy, take no orders until then, and hold out for 10 seconds afterwards.
Those who fled count as lost, so a beaten group can break up. See `morale` in `tech.ron`.

**Infantry tiers:** the first tier comes with the Barracks. The second (Veteran Infantry)
and the third (Elite Infantry) are one research project each at an Academy. The two kinds
of artillery need somebody else to see the target, and can't hit what is close.
Ships come in tier 2 with the Shipyard, and in tier 3 with High Seas Fleet; aircraft in tier 2 with the
Aircraft Factory, and in tier 3 with Air Supremacy. Vehicles come in tier 2 with Heavy Tracked Chassis
and in tier 3 with War Machines.
C4 and Fanatics destroy any building but a Command Hub, which loses a quarter of its health.

**Towns:** most maps have one about as far from one player as from the other, and one
not far from each start: blocks of houses along streets, in the manner of the biome.
Up to five infantry of one player can go into each house; nobody else can until they
have left. Vehicles have to keep to the streets, and houses can't be destroyed.

**Crowding:** at most five infantry of a player can stand on a hex, and one vehicle or
boat (`crowd` in `tech.ron`). Passing through is always possible.

**Cover:** infantry takes 20% less damage in a forest, whatever that looks like in
the biome, in a nest, and in the houses of a town (`cover` and `urban` in `tech.ron`).
Weapons can have a `bonus` against infantry, vehicles, boats,
aircraft or buildings; see `tech.ron`.

**Buildings** have health, which builds up as they are constructed. A destroyed
one leaves rubble that can be built over, and whatever depended on its relay
goes offline.

**Research** at an Academy unlocks units or improves their stats, or the output of
mines, steelworks, pumps and power buildings. That goes for what is there
already as well as anything new, until the end of the game. An academy works on one
thing at a time; a second one works alongside it.

Everything a unit can be told also has a button in the side panel, while the unit is selected. Those with
dots (Move, Attack, Get in, Unload at, Mines at, Salvage, Rally point, Super weapon) wait for a left click on the place or target; a right click or
Esc takes them back. `hardline-cli` has a command for each.

| Input | Action |
|---|---|
| WASD, arrows, screen edges | Pan |
| Wheel, Q/E | Zoom, rotate; over the side panel, the wheel scrolls a long menu |
| Left click / drag | Select / box select (Shift adds) |
| Right click | Move, attack an enemy, set the rally point of a selected barracks, factory or shipyard, or cancel placement |
| R | Then left-click where new units go from the selected building |
| Del | Cancel a building that is still going up, for the part of its price that is not built yet |
| Ctrl + right click | Attack anything, or a spot |
| X | Stop |
| J | Jet Troopers take off, or land |
| U | Whoever is on board gets off |
| M | Mine Drones lay a mine |
| Right click on a wreck | Scrap Collectors take it apart; Salvage in the side panel does the same |
| T | Then left-click where the super weapon hits |
| Tab | Next menu: base, then each kind of building you have that makes something |
| F1-F4 | Stance: cease fire, return fire, pursue, attack |
| Space, or right click on the MCV | Deploy it; the cursor shows whether it can |
| O | Shut down the selected building, or start it again |
| 1-9, 0, -, =, [, ] | What the open menu shows, in order |
| Point at an icon | Price, requirements and purpose |
| G | Show the hex grid |
| H, Esc | Go to the hub, or the next one; cancel |
| P | Pause (host only) |
| F10 | Menu: speed, leave |

## Changing the game

- **Tech tree:** `assets/data/tech.ron` holds costs, running costs, build times,
  requirements, sight, research, relay range and day length. The game reads it for every
  match it hosts; servers have it built in, or read the file in `HARDLINE_TECH`. `model` names the files in `assets/models` and
  `assets/icons`, which each faction has its own of: `na_<model>`, `sf_<model>`.
- **Rules:** `crates/sim/src/rules.rs`, with movement by type in `units.rs` and the
  economy in `economy.rs` beside it. `src/play.rs` turns what the rules say into a scene.
- **Terrain:** thresholds are in `classify`, and noise scale and island shape in
  `GameMap::generate`, both in `crates/sim/src/map.rs`.
- **Factions:** names and HUD colours are in `src/faction.rs`; the HUD is `src/ui.rs`, the
  start screen and lobby `src/menu.rs`.
- **Models:** in `tools/blender`, `alliance.py` and `federation.py` hold each
  side's buildings and units, `details.py` what both build with (plating, vents,
  tracks, gangways) and `kit.py` the basic shapes and scenery. Then run
  `blender -b --factory-startup --python tools/blender/make_models.py -- "sf_*"`
  (or other names; none means all). Surfaces are matched by material name in
  `src/assets.rs`; `look.py` repeats them for renders in Blender.
  The relay masts stand where `lens` in `tech.ron` says, on whatever roof is
  there: export both sides again after moving one.
- **Towns:** the houses are in `towns.py`, four for each biome.
- **Infantry:** `men.py` in the same folder dresses a human body for each side and
  `motion.py` turns motion capture into the clips in `assets/data/men.bin`; run
  `fetch_sources.sh` first, for what both start from. Which clip plays when, how
  often men kneel or lie down to fire, and how long the dead stay is in `src/men.rs`;
  how they fall in `src/ragdoll.rs`. The second and third tier wear what is in
  `elites.py`, which also has the missiles, bombs and charges.
- **Shots and explosions:** `src/combat.rs` says what each weapon and blast is made of,
  layer by layer; `src/fx.rs` draws those pictures and holds their colours.
- **Icons:** rendered from the models, so run `make_icons.py` the same way after
  changing one. An upgrade's icon is named after its id in `tech.ron`.
- **App icon:** `make_app_icon.py` in the same folder makes it for macOS, Windows and the
  window; the rest of the macOS app is in `packaging/macos`.
- **The battle behind the start screen:** who fights there and what stands there is in
  `crates/client/src/show.rs`; the camera is in `src/show.rs`.
- **Textures:** `make_ground.py` and `make_surfaces.py` in the same folder make
  them; `import_surfaces.py` fetches the scanned ones (stone, brick, slate,
  cobbles, timber, concrete, cladding, sheet metal) from
  [Poly Haven](https://polyhaven.com/textures), which are public domain (CC0).
- **Light and time of day:** `src/lighting.rs`. Ground and water shaders are in
  `assets/shaders`.

## Checking it

    cargo test --workspace
    cargo run -- --playtest out/               # plays the economy offscreen
    cargo run -- --playtest out/ --units       # factories, units, weapons, depots
    cargo run -- --playtest out/ --research    # the academy
    cargo run -- --playtest out/ --battle      # stances, an engineer, a turret and a nest against a tank
    cargo run -- --playtest out/ --infantry    # two squads in the open: how men move, fire and fall
    cargo run -- --playtest out/ --elites      # what the second and third tier can do, scene by scene
    cargo run -- --playtest out/ --forces      # defences and ships, a wall by hand, a ride on a ship
    cargo run -- --playtest out/ --wings       # aircraft, scene by scene, and a flight for a rifleman
    cargo run -- --playtest out/ --wheels      # vehicles, scene by scene, a mine by hand, a ride
    cargo run -- --playtest out/ --doom        # a super weapon by its button, and what a Scrap Collector does
    cargo run -- --playtest out/ --town        # riflemen take a house and hold it
    cargo run -- --playtest out/ --title       # the start screen and the battle behind it
    cargo run -- --playtest out/ --lan         # hosting a match, company, exploring alone
    cargo run -- --playtest out/ --online --server localhost --index http://localhost:7770   # against a second player
    # any of these takes --seed and --biome, and --faction, but --units and --battle are for the NeoAlliance
    cargo run -- --screenshot shot.png --time 0.8 --zoom 20
    cargo run -- --timings                     # frame and GPU pass times
    cargo run -- --map-preview map.png

Those check the graphical client. The game itself is tested by AI agents that
play it through `hardline-cli`; their briefs are in [playtests/](playtests/README.md).

On every push to `main`, [GitHub Actions](.github/workflows/build.yml) runs the tests,
builds all programs (`tools/package.sh`) and tries them on clean machines
(`tools/smoke.sh`). A run keeps its packages for two weeks; pushing a tag such as
`v0.2.0` publishes them as a release.

Building on Fedora needs the packages in `tools/install-deps.sh`. The window is
Wayland only.

## License

[MIT](LICENSE). The scanned textures from [Poly Haven](https://polyhaven.com/license)
are in the public domain (CC0), and so is the [MakeHuman](http://www.makehumancommunity.org/)
body the infantry is built on. The infantry's movements come from motion capture data
obtained from [mocap.cs.cmu.edu](http://mocap.cs.cmu.edu), created with funding from
NSF EIA-0196217 and converted to BVH by Bruce Hahne.
