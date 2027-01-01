# How Hardline works

What every unit and defence does is in [UNITS.md](UNITS.md), and which key does what in [CONTROLS.md](CONTROLS.md).
The numbers are all in [`assets/data/tech.ron`](../assets/data/tech.ron).

You start with one MCV on an island generated from Perlin noise, always with
water and an iron ore deposit nearby. Drive it somewhere flat and deploy it into
a Command Hub. The hub builds Builder Drones, which construct everything else.

**Factions.** You choose a side in the lobby; several players may take the same.
Players are told apart by the colour they choose in the lobby: it is that of the band under
what they own, and of the laser links between their buildings. The sides look different
in everything, down to the HUD's colours. Their economy does the same; their infantry, vehicles,
defences, ships and aircraft do not ([UNITS.md](UNITS.md)), and each makes its power in its own way.

- **NeoAlliance:** hard-edged and a little dystopian; raw concrete, dark
  cladding, off-white armour, blue panels and a few cold light strips.
- **StarFederation:** steam-driven war works; squat battered blocks of stone and
  riveted iron, raked orange fins, copper boilers and kilns, spikes and spires.

**Losing.** Whoever has neither a Command Hub nor an MCV left is out, and everything else of theirs blows
up. They can stay and watch: they see what their team sees, or everything once nobody of it is left.
The last one standing wins.

**Territory.** In the lobby the host chooses what it takes to win: Conquest, as above, or Territory. Then there
are three objectives in the middle of the map, on land and about equally far from everybody. Infantry that stands
on one for 15 seconds captures it, and it stays captured when they leave, until an enemy takes it. Each brings a
victory point every second, and 500 win the match. Losing the last hub still puts a player out. A team's
points count together.

**Tech buildings** are left over from before the war, two on maps for two players and all four on larger ones. Nobody
can destroy them. Infantry captures them in 15 seconds too, from up to 2 hexes away. Whoever did has what it brings until
somebody else takes it:

| Tech building | Brings |
|---|---|
| Propaganda Centre | Infantry is half as likely to lose its nerve and flee |
| Scrap Yard | Vehicles cost 10% less steel |
| Communications Centre | Shows the whole map, to allies as well; jammers still hide what is near them |
| Airfield | A stealth bomber that drops an EMP bomb anywhere, and then reloads for 2:30; it starts empty |

**Capturing** stops while soldiers, vehicles or ships of an enemy are there too, and what was done comes undone when nobody is. Any
infantry can do it, but Jet Troopers have to land first.

**An EMP** stops everything within 5 hexes for 30 seconds, whoever it belongs to: vehicles, ships, turrets and
buildings, even Command Hubs and super weapons, whose countdown waits. None of them take damage, but aircraft
crash. Infantry goes on, except for Mech Suits and Cyborgs. Nobody can shoot the bomber down; everybody is
warned, and sees a blue ring where the bomb goes off 6 seconds later (`landmarks` in `tech.ron`).

**Teams.** A match has room for two to eight players. Each is on their own at first; those who choose the
same team in the lobby are allies. Allies see what each other sees, and that is all they share: everybody has
their own resources, relay network, depots and units, and medics only look after their own. Units don't
shoot at allies, walls let them through, and vehicles make way for each other. Super weapons, radiation and
EMP spare nobody. A team is out with the last of its players, and wins with the last of its enemies.

**Economy.** Everything costs steel, water and energy to build and draws energy
to run, except the hub, relay posts and what makes energy. Mines and steel
works also draw water. Short of something, buildings slow down.

Each side has a power building of its own, which works by day and by night: the
NeoAlliance's windmill and the StarFederation's Tesla coil. A Command Hub has room
for 500 energy, 1000 water, 1000 ore and 2000 steel (`storage` in `tech.ron`), and each
further hub for as much again. The bar at the top shows a number in amber when there is no room for more: mines, pumps
and steel works then stop until there is.

**Ore runs out.** Every hexagon of a deposit holds a certain amount, which varies a little, and everybody has
the same amount near their start (`ore` in `tech.ron`). Mines dig in their own hexagon and the six around it, slow
down as these empty, and stop with the last one. Then it takes new mines, further out, where the enemy wants
them too. An empty mine costs nothing to run and can be removed.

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
| Ore Mine | Iron ore, until there is none left under and next to it; must stand on a deposit |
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

**Radiation** comes from the Nuclear Missile Silo and, in small clouds, from the shells of Nuclear Artillery and the missiles of a Missile Submarine. It makes
all infantry and vehicles in it ill, your own too, and gets weaker until it is gone. Where clouds overlap only the worst counts.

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

**Towns:** most maps have one about as far from one player as from the other, and one
not far from each start: blocks of houses along streets, in the manner of the biome.
Up to five infantry of one player can go into each house; nobody else can until they
have left. Vehicles have to keep to the streets.

**Shooting houses down:** any house can be brought down, by order (Ctrl and a right click)
or by what misses or bursts next to it. Nobody shoots at an empty house unasked. Smoke shows
how badly one has been hit. When it comes down, everybody inside loses 60% of their full
health (`collapse` in `tech.ron`), and a ruin is left: infantry of both sides can cross it
and has the same cover there as in a house, vehicles can't, and nobody can build on it. How much a
house takes depends on its kind, from 450 to 1600 (`houses.rs`).

**Cities:** one landscape is a city that the war has been through before. Streets two hexes
wide cut it into blocks of high-rises, flats, shops, factories and warehouses, with a park or an open
square here and there, and some houses are ruins from the start. There is room for a base
around each start, and ore and water as everywhere else.

**Driving.** Vehicles go only where they point. Tracks turn on the spot; wheels drive in curves, and turn round in
several moves; boats need a wide curve. The heavier, the slower they turn, so it pays to come from the side. Turrets
keep aiming meanwhile; the Tank Hunter and torpedoes need the whole hull turned towards the target. All but motorbikes
can reverse, at two thirds of their speed. `gear` in `tech.ron` has the numbers.

Vehicles and boats don't pass through each other. Those of one side make way: they keep aside when they
meet, those who stand about let others by and come back, and infantry steps aside. The enemy's stand their ground, so
a tank can hold a bridge.

**High ground.** Parts of every map lie well above the rest and end in cliffs, with two or three ramps
that lead up. Only aircraft and flying Jet Troopers cross a cliff; everybody else takes the ramps. Units and
turrets up there shoot and see 1 hex further against what is below, and nobody below sees what is up
there, unless somebody flies over it or stands on top. Aircraft gain and lose nothing by it. Where a cliff
meets the sea no ship can land troops and no pump can stand. Every start, every deposit next to one and
every objective can be reached by land.

**Forest.** Vehicles on tracks push trees over, at half their speed, and leave a lane: a
hex they have driven through gives no more cover, is open to everybody, and can be built on.
It stays like that. Vehicles on wheels squeeze past the trees, slowly, or go round. In the
desert it is the scrub that goes; boulders on the Moon stay.

**Crowding:** at most five infantry of a player can stand on a hex, and one vehicle or
boat (`crowd` in `tech.ron`). Passing through is always possible.

**Cover:** infantry takes 20% less damage in a forest, whatever that looks like in
the biome, in a nest, and in houses and ruins (`cover` and `urban` in `tech.ron`).
Weapons can have a `bonus` against infantry, vehicles, boats,
aircraft or buildings; see `tech.ron`.

**Buildings** go up in steps: a foundation, a frame, and then the cladding, panel by panel,
which the drones fit from the bottom up. A Command Hub unfolds out of its MCV. Their health
builds up as they are constructed. A destroyed
one leaves rubble that can be built over, and whatever depended on its relay
goes offline.

**Research** at an Academy unlocks units or improves their stats, or the output of
mines, steelworks, pumps and power buildings. That goes for what is there
already as well as anything new, until the end of the game. An academy works on one
thing at a time; a second one works alongside it.
