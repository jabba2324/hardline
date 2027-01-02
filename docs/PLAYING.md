# Playing Hardline from the command line

Hardline is a real-time strategy game on a hex map. You play it with
`hardline-cli`: every call is one command, and the match goes on between calls.
It does not wait for you, so act, look, act again.

`hardline-cli help` is the short version of this page. `hardline-cli menu`
always has the current prices and requirements; trust it over this page.

## Setting up

    export HARDLINE_SESSION=red        # your own seat; needed if several play on one machine
    export HARDLINE_PLAYER="Red"       # the name others see
    export HARDLINE_INDEX=http://...   # list of servers, if not the usual one

If `hardline-cli` is not on the path, it is `target/debug/hardline-cli` in the
project, built with `cargo build -p hardline-cli`.

## Getting into a match

| Command | What it does |
| --- | --- |
| `servers` | Servers, games hosted on your network, and matches waiting for a player, with their codes |
| `create --speed 0.5 --biome alpine` | Open a lobby; others join it by its code. `--players 4` makes room for four, up to 8; else it is two. `--mode territory` plays for objectives. `--unwatched` keeps observers out, `--humans` AI players, `--seed` picks the map |
| `join CODE` | Enter a lobby |
| `watch CODE` | Look on, seeing all sides; `status`, `map`, `look` and `wait` work |
| `practice --seed 7` | Play alone, without a server |
| `generate rusty canyon` | In the lobby, if you created the match: make a new map from any text. The same text always gives the same map; without any it is a random one. Everybody has to get ready again |
| `landscape tundra` | The same, but only changes the landscape. That becomes part of the seed: `rusty canyon (tundra)` |
| `seats 4` | In the lobby, if you created the match: room for 2 to 8 players. More than 2 or 4 take a larger map, made from the same seed |
| `mode territory` | In the lobby, if you created the match: what it takes to win, `conquest` or `territory` |
| `humans on` | In the lobby, if you created the match: only people can take a seat, AI players can't. `humans off` takes it back |
| `choose team 2` | In the lobby: whoever has the same team is your ally. At first everybody has their own. A change means that everybody has to get ready again |
| `choose federation 3 blue` | In the lobby: your side, your start position, your colour, or any of them. Colours: green, red, yellow, purple, blue, orange, cyan, white; nobody can have one that is taken |
| `reveal` | Alone in a game hosted on your network: play without fog of war. There, `ready` starts the match even without an opponent |
| `ready` / `unready` | The match begins once everybody there is ready, full or not |
| `rejoin` | Back into the last match, if your client stopped |

**Who is an AI.** Whoever plays through `hardline-cli` is shown to others as an AI, and can't take a seat in a match
for humans only, which `servers` names as such. A person who plays this way adds `--human`, or sets
`HARDLINE_HUMAN=1`. Looking on is open to everybody.

**Who wins.** A player without a Command Hub and without an MCV is out, and everything of theirs blows up. The
last one left wins, or the last team. Allies see what each other sees, and share nothing else. You can't
attack them, and your units don't; super weapons hit everybody. `status` lists what your allies have with
their names. Once out you can keep watching with `status` and `wait`, or `leave`.

**Territory.** That is how every match is won, unless it is played for `territory`, which the lobby and `status` show. Then there
are three objectives near the middle, `*` on the map, always on land. Put infantry on one for 15 seconds (`move 4,7 Q,R` with its exact
place) to capture it. It stays yours when they leave, until an enemy does the same. Each brings your team a victory point every second, and
500 win. So take them early, leave a soldier or two and a turret near each, and take back what you lose at once: whoever holds two of three
wins in the end. Losing your last hub still puts you out.

**Tech buildings** are in every match, `T` on the map: two or four of them, which nobody can destroy. Infantry within 2 hexes captures one
in 15 seconds. `status` lists them with their places, who holds them and how far somebody is with capturing.
The Propaganda Centre halves the risk that your infantry flees; the Scrap Yard takes 10% off the steel for vehicles; the
Communications Centre shows you the whole map, except near enemy jammers; the Airfield has a stealth bomber.
Send three soldiers to the nearest one early: that is cheap and lasts.
Neither objectives nor tech buildings change hands while enemies of each other are there, so drive off
whoever is near first. Jet Troopers have to land to capture.

The two sides have the same economy, and their own infantry, vehicles, defences,
ships and aircraft (see below). The lobby lists the start
positions; `map Q,R 12` shows the land around one before you choose.

## Looking

| Command | What it does |
| --- | --- |
| `status` | All you have, enemies in sight, and news since you last asked |
| `menu` | What you can build, make and research, what it does, and what stands in the way |
| `tree` or `tree federation` | Tables of every building, research and unit of both sides, with numbers and what beats what. Needs no match |
| `sites mine` | The best places for a building, best first |
| `map` or `map Q,R 15` | The land as letters, with units and buildings |
| `look Q,R` | One tile |
| `wait 20` | Until something happens, at most 20 seconds |
| `wait 60 steel 200` | Until you have 200 steel, at most 60 seconds. Trouble ends it early, so look before you build |

## Orders

| Command | What it does |
| --- | --- |
| `deploy` | Turn the MCV into a Command Hub |
| `build windmill 12,-3` | Place a building; a drone goes and builds it |
| `make drone` | Queue a unit or research. With several factories, add the building's number |
| `cancel 14` | Take the last thing off building 14's queue, for a refund. If 14 is still going up, give it up, for the part of its price that is not built yet |
| `rally 14 10,20` | Building 14 sends the units it makes there from now on; `rally 14 off` keeps them outside its door |
| `move 4,7 10,20` | Send units; those that died meanwhile are left out. `move army 10,20` and `move tank 10,20` work, too |
| `reverse 7 10,20` | The same, but vehicles and boats drive backwards, a third slower, with their front to the enemy. Up to 3 hexes, and when they leave a fight, they do so by themselves |
| `attack army 31` | Attack enemy 31, or a place: `attack army 10,20`. Turrets take this order as well, by their number: `attack 14 31` |
| `stop all` | Stop. `stop 14` lets a turret choose for itself again |
| `board 4,7,9 12` | Infantry goes on board ship 12, from the shore, or into vehicle or aircraft 12 |
| `unload 12`, `unload 12 10,20` | Let them out on the nearest land, or there |
| `mine 12`, `mine 12 10,20` | Mine drone 12 lays a mine where it is, or there. Give several, one after the other |
| `salvage scrapper 57` | Scrap Collectors take wreck 57 apart; `status` lists the wrecks |
| `strike silo 10,20` | Your super weapon fires at a place, anywhere on the map, once it is charged |
| `bomb 10,20` | The stealth bomber of an airfield you hold drops its EMP bomb there, anywhere on the map, 6 seconds later. Then it reloads for 2:30 |
| `fly jet`, `land jet` | Jet Troopers take off, or land |
| `stance army attack` | What units do about enemies by themselves; see below |
| `speed 0.5` | Only whoever created the match; 0 pauses |
| `shutdown 14`, `startup 14` | Stop a building, so that it uses nothing and does nothing; and start it again. It still passes the relay link on. Handy when energy is short |
| `surrender`, `leave` | Give up; go |

More drones on one site build it faster: `move 6,8 12,-3` sends two to help there.
Idle ones only go to sites that have none.

Places are `Q,R`. The distance between two is the largest of |dQ|, |dR| and
|dQ + dR|; `look Q,R` gives it from your base. Units are numbers or kinds separated by commas, or `all`,
`army`, `idle`. Numbers are in `status`, after the `#`.

Times in `status` are seconds of play. `wait` counts real seconds, so at speed 0.5
a wait of 20 is 10 seconds of play.

## Rules that matter

- **Winning**: the enemy is out once they have neither a Command Hub nor an MCV.
  Nothing else has to go. The same goes for you, so guard yours. Late in a match either side can
  have several hubs: `make war_machines` at an academy, then `make mcv` and `deploy` it elsewhere.
- **Relays**: a building only works if its relay links to another linked one,
  at most 8 hexes away, back to the Command Hub. OFFLINE buildings do nothing.
  A relay post bridges a gap.
- **Drones** put up every building except the hub. Without one you can't build;
  more of them build several things at once, or one thing faster. Each Command Hub guides three
  drones at most, and there can be three building sites for each drone you have, waiting ones
  included (walls don't count). `status` says how many you have of both. Lost drones can be replaced.
- **Storage**: a hub has room for 500 energy, 1000 water, 1000 ore and 2000 steel, and each further
  hub for as much again. What comes in beyond that is lost: a mine or pump stops while there is no
  room, and steelworks too. `status` says "full". Spend steel before it gets there.
- **Ore runs out.** Each ore tile holds about 400, and the tiles near your start 6000 altogether, the
  same for everybody. A mine digs evenly in its own tile and the six around it, makes less with each one that is
  empty, and stops with the last. `status` says how much every mine has left and for how long, `sites mine`
  how much there is at each place, and a message warns you 45 seconds before the end. So your first
  patch lasts for five or six minutes with a big economy: put relay posts towards the next one, and
  defend it, well before that. An empty mine costs nothing; `cancel` takes it down, and frees the ground.
  Enemies go for the same patches: look at their mines, too. You only see what is left where you look.
- **Everything costs** steel, water and energy, and buildings use energy (some
  water) all the time, all but the hub, relay posts and what makes energy. Short of either, buildings slow
  down, making units included, and leave you the last 30 for orders: spend it on power or a pump, as nothing else ends the
  shortage, and anything that costs more has to wait until it is over.
- **Power** comes from windmills (`windmill`) if you are NeoAlliance and Tesla
  coils (`tesla`) if you are StarFederation. They are alike: 8 energy a second, by
  day and by night. The hub stores 500 and makes 3 a second itself. Day and night
  are only for show.
- **Storms**: now and then, at random, there is a lightning storm for 35 to 60
  seconds. `status` says so. Power buildings then make half as much again, but
  every unit sees and shoots 20% less far, and buildings see less far too. Turrets
  keep their range. It is a good time to spend energy, and to come close unseen.
- **Steel** decides how much of everything you get, and one steelworks is not
  enough. You can have any number of mines, steelworks and pumps, and each line
  adds nearly as much as the first. A steel line is a mine, a steelworks and a pump. It makes about 6
  steel a second, uses 9 energy a second, and pays for itself in under two minutes.
  A mine with 6 or more ore tiles feeds more than one steelworks. Water runs out next:
  a pump gives 4 a second, a steelworks takes 3 and a mine 1, and units cost water.
  For each line also build one or two power buildings.
- **Research** at an academy (needs a steelworks) lasts for the whole match. It
  unlocks units, improves them, and improves every economy building you have or
  will have: `make furnaces` gives 30% more steel for the same ore, and there is
  one each for mines, pumps and power. The more of a building
  you have, the more its upgrade is worth. See `menu`.
- **Room**: steelworks, factories and academies take seven flat tiles. `sites` offers
  the tiles nearest the hub to everything, so put power buildings elsewhere
  or there will be no room left for large buildings. Leave units a way out:
  `build` warns if it shuts something in or closes a way through, and `sites` avoids
  such places. An army that has to walk round your own base comes too late.
- **Production** goes on in every building at once. You can have several barracks,
  factories and so on; `make` picks the one with the shortest queue. If units
  wait in queues while you have steel to spare, build another. If the queues are
  empty for lack of steel, build another steel line instead.
- **Units** use energy to move and fire, and charge near your own linked buildings. Without
  any they only crawl.
  Ammo runs out; a supply depot reloads units near it, for steel.
- **Stances** decide what a unit does about enemies without being told:
  - `cease`: never shoots, not even when ordered to attack.
  - `return`: shoots back when hit, but stays where it is.
  - `pursue`: shoots back when hit, and follows the attacker until it is dead. All
    units start like this.
  - `attack`: goes for any enemy that comes into its weapon's range, and follows it.
    On a `move` it stops to fight and then goes on: good for guards and for an advance.

  Units take a hit on another of yours within 4 hexes as one on themselves, so keep
  groups together. They don't care about your buildings: set your guards to
  `attack`. Your orders come first. Units
  on a `move` don't turn back to fight; those with a turret, and aircraft, shoot
  back on the way.
- **Turrets** fire at any enemy in range by themselves and never run
  out of ammo. They need a relay link and some energy, and fire slower when energy
  is short. `make defences` at an academy unlocks the second tier, `make heavy_defences` the third.
  - *NeoAlliance*: `autocannon_turret`, best against vehicles, good against aircraft and weaker against
    infantry; `suppressor_turret`, which pins down whoever comes near but does no damage; `nest`, no turret but
    cover in which your infantry heals; then `launcher`, four
    rockets at a time against anything; then `plasma`, one heavy shot at a time against the ground.
    The first two do well together, and so does infantry in a nest beside them: a crowd on foot is
    what the autocannon is slow with.
  - *StarFederation*: `gatling`, good against infantry and aircraft, which needs only a hub, so one can
    stand before the first attack comes; then `flame`, short but deadly, and `flakgun`, for aircraft
    only; then `artillery`, which reaches 14 hexes if somebody of yours sees the target, and
    nothing closer than 5. It can shell the enemy from your own base: `attack 14 10,20`.
- **Walls** (`build wall Q,R`) join up with walls and defences next to them. Your own units pass
  through, the enemy's don't, shots go over. The enemy has to walk round or shoot a way through.
- **Infantry differs by side**; all of it comes from the barracks, the first tier without research.
  `menu` lists yours. *NeoAlliance*: `marine`; `rocketeer`, with a long reach against
  vehicles and aircraft; `sergeant`, near whom (4 hexes) nobody flees. *StarFederation*:
  `conscript`; `grenadier`, with a short reach against vehicles and crowds; `flak`,
  which shoots at aircraft and nothing else. Both have the `engineer`: unarmed, it repairs
  your buildings within 2 hexes by itself, for a little steel, while it stands still; one engineer per
  building at a time, so a second one there takes another.
- **Animals** go right up to what they attack and need no ammo. They capture nothing, can't hurt buildings, and no EMP
  stops them. By themselves they go for prey within 6 hexes, so set `stance` to hold what should stay where it is.
  `dog` (NeoAlliance, barracks, no research): faster than any soldier, kills infantry with one bite, and does nothing to vehicles.
  Send several at once at soldiers who are busy with others. `bear` (StarFederation, with `make veterans`): very tough, kills
  infantry with one blow and tears vehicles apart; stop it with fire from far away, aircraft, or many rifles. `stingray`
  (NeoAlliance, shipyard) notices submarines and divers 13 hexes away: keep one with your fleet. `kraken` (StarFederation, with `make fleet`)
  crushes ships and submarines that it reaches; only torpedoes and divers can hit it while it is under water.
- **Better infantry** takes research at an academy: `make veterans` unlocks the second
  tier, and after it `make elites` the third, each with three units at once.
  - *NeoAlliance, second*: `sniper`, who kills any soldier with one shot from 8 hexes;
    `medic`, who heals infantry within 2 hexes, one at a time, for nothing (a second medic takes another patient); `jet`, who walks or flies
    (`fly jet`, `land jet`) and shoots from either. In the air they use energy, and only
    what hits aircraft can hit them.
  - *NeoAlliance, third*: `cruise`, artillery; `commando`, whose every hit kills a
    soldier, who swims, and whose C4 destroys a building or ship at one go: `attack` it,
    and they run clear while the fuse burns for 4 seconds; `mech`, a plasma gun for the
    ground and rockets for aircraft.
  - *StarFederation, second*: `mechanic`, who repairs vehicles within 2 hexes, one at a time, for steel (a second one takes another vehicle);
    `commissar`: when soldiers near them flee, they shoot one, and the rest stand and
    don't flee again for 15 seconds; `flamer`, deadly to infantry within 2 hexes.
  - *StarFederation, third*: `mortar`, artillery; `cyborg`, a cannon for vehicles and
    buildings and a gatling gun for soldiers and aircraft; `fanatic`, who runs into
    what you `attack` and destroys every enemy on that hex, and is gone.
- **Vehicles** come from the factory (`factory`): the first tier without research, the second with
  `make tank_design` (after `armour`), the third with `make war_machines`.
  - *NeoAlliance*: `apc`, no gun, carries six infantry, who fire out of it: once somebody armed is on
    board it takes `attack` and `stance` like any other; `atv`, quick, rockets for vehicles and aircraft;
    `supply_drone`, unarmed, reloads your vehicles within 2 hexes and defuses mines; second `tank`, and `suppressor`,
    unarmed, see below; third `plasma_tank`, and `missile_platform`, artillery with a volley of six.
  - *StarFederation*: `gatling_tank`, for infantry and aircraft; `buggy`, quick, grenades within 5 hexes,
    your first answer to vehicles; `mine_drone`; second `flak_truck`, carries eight infantry, who can't
    fire, and shoots at aircraft only, `heavy_tank`, tough and slow, and `flame_tank`, deadly
    within 3 hexes; third `artillery_tank`, whose shells leave radiation that hurts your own as well, so keep
    them out of it, and `tank_hunter`, which beats any vehicle from 8 hexes but has no turret and little against
    infantry and nothing against aircraft: put it behind others, facing the enemy, and pull it back with `reverse`; and `biker`, a
    fanatic with explosives, faster than anything else, who destroys what they reach and hurts all enemies within 1.8 hexes.
  - If a carrier is destroyed, whoever is inside climbs out with half their health.
- **Mines** (StarFederation): a `mine_drone` carries six, and gets more at a depot. `mine 12 10,20` where the
  enemy has to come through: narrow places, the way to your base. Nobody sees them but those with a `supply_drone` or
  `mine_drone` within 5 hexes. Once found, any infantry of that side can `attack` them, and a supply drone defuses them
  by itself when it stands within 2 hexes. Units walk round mines that are known. If yours blow up out of nowhere,
  bring a drone that finds mines. A mine drone has no weapon: it only lays mines.
- **SUPPRESSED** in `status`: a `suppressor` or `suppressor_turret` (NeoAlliance, first tier, no research) is within
  5 hexes. Infantry only crawls, vehicles go at half their speed, and both shoot a little worse. It does no damage, so
  it needs guns beside it; against it, artillery and aircraft are best.
- **Artillery** (`cruise`, `mortar`, `missile_platform`, `artillery_tank`) fires further than it sees: have somebody else look
  at the target. It can't hit what is close to it, and needs guards.
- **Wrecks**: vehicles, aircraft and buildings that are destroyed on land leave wrecks, whoever they belonged to, with a
  quarter of the steel they cost, for three minutes. A `scrapper` (Scrap Collector, StarFederation, first tier, no research) takes them
  apart and brings you that steel at once, wherever it is. By itself it goes to wrecks within 8 hexes; `salvage` sends it to
  one. It is unarmed. The NeoAlliance can't use wrecks, but shooting at the ground where they lie ruins them.
- **Super weapons**: `make super_weapons` at an academy (after `elites` and `war_machines`) unlocks `uplink` (Orbital Plasma
  Cannon Uplink, NeoAlliance) or `silo` (Nuclear Missile Silo, StarFederation). You can have one at a time. It needs a relay link and
  a lot of energy, and charges slower when that is short: 4 minutes for the uplink, 6 for the silo. `status` counts down.
  `strike uplink Q,R` then hits any place on the map, 5 or 8 seconds later, and it charges again. Everybody is told where,
  so get your units out of there; it spares nobody, yours neither. A silo does more damage over a wider circle, and leaves
  **radiation** for a minute, which hurts whatever stands in it, infantry most. Neither destroys a hub at full
  health: at most they take half (uplink) or three quarters (silo) of its health. Everybody hears of it when one is built: go and
  destroy it, it has only 1500 health.
- **EMP**: the bomb of an airfield's bomber stops everything within 5 hexes for 30 seconds, yours as well: vehicles, ships,
  turrets and buildings, hubs and super weapons included. Aircraft there crash. Infantry goes on, except Mech Suits and
  Cyborgs. It does no other damage, and nobody can shoot the bomber down. Use it on a base's turrets just before your
  infantry arrives, or on tanks that are about to overrun you. `status` says what is stopped.
- **Ships and aircraft** take research too: `make naval` for the shipyard, `make aviation` for the
  aircraft factory. The first ships come with the shipyard, the others with `make fleet`; the first aircraft
  with the aircraft factory, the others with `make air_power`.
  - *NeoAlliance*: `frigate`, carries six infantry, who fire from it, and has torpedoes for submarines;
    `destroyer`, rockets against anything; later `carrier`, artillery whose drones can be shot
    down, and `seal`, a diver who blows up ships and submarines, and fights on land as well.
  - *StarFederation*: `flak_boat`, carries eight infantry, who can't fire, and shoots at aircraft only;
    `submarine`, torpedoes for all that floats; later `missile_sub`, which also sends small nuclear
    missiles onto land, and their radiation hurts your own as well, and `scuba`, who swims up to a ship and goes off.
  - If a ship sinks, so does everybody on board but those who can swim or dive.
- **Aircraft** go anywhere. An aircraft factory reloads those within 2 hexes.
  - *NeoAlliance*: `helix`, carries six infantry, who fire from it once it attacks something or its stance is
    `attack`; `rocket_drone`, for vehicles and aircraft; `recon_drone`, unarmed, sees 15 hexes: send it ahead, and let
    artillery fire at what it finds; later `bomber`, which drops ten bombs in a row on its way over
    the target and comes back by itself for more, so give it targets that stand close together; and
    `plasma_drone`, for what is on the ground.
  - *StarFederation*: `gatling_drone`, for infantry and aircraft; `chinnuk`, carries ten infantry, who can't fire;
    `suicide_drone`, which crashes into whatever you `attack` with it, aircraft too; later `zeppelin`, slow, tough,
    and it sets fire to whatever it is above; and `jammer`, unarmed: keep it over your army.
  - `board 5,6,7 12` calls an aircraft to where the infantry stands; `unload 12 Q,R` sets it down there, behind the
    enemy's walls if you like. If it is shot down, all on board are lost but those with a jetpack.
  - **Jammed** (in `status`): an enemy's jammer drone is within 5 hexes. You see only what is right beside you there,
    and your units reach 35% less far. Shoot it down; it can always be seen.
  - **Burning ground** hurts your units as long as they stand on it: move them off.
- **Under water** nobody sees submarines and divers but those with sonar (frigate and shipyard
  7 hexes, submarines and krakens 6, stingrays 13, SEALs 4, scuba fanatics 3) and whoever is right beside them. When
  they fire, everybody near can tell where they are for 4 seconds. Only torpedoes and divers can hit them.
- **C4 and fanatics** take only a tenth of a Command Hub's health at a time.
- **Mech suits and cyborgs** don't fall to one shot from a sniper or commando, but fit into no
  nest and no house.
- **Aircraft** can only be hit by rifles, machine guns (frigate, helix, gatling tank, drone and turret),
  rockets, flak and suicide drones. Tanks, grenades, flames, plasma and artillery can't. `menu` says what a weapon hits.
- **Grenades and flak** also hurt enemies next to where they burst, never your own.
- **Shots can miss**: about one in ten does nothing, whoever fires at whatever.
- **Veterans**: a unit with a weapon gets a level for every 10 enemy units and buildings that it destroys.
  Whoever fires the last shot gets the kill; walls, mines and the drones of a ship don't count, and what
  those drones destroy counts for the ship. Level 1 is 10% faster, level 2 does 15% more damage as well, and level 3
  also heals up to half of its health, from 10 seconds after the last hit. `status` shows the level of every unit and
  the kills of your own: keep those alive.
- **Morale**: units that fight may lose their nerve when too many around them are lost
  at once: two or more within 4 hexes and 10 seconds, killed or fled, that make up
  40% of those who were there. Each time one more falls, every one left has a 50%
  chance of fleeing, or 25% in cover; none near a sergeant. They run about 8 hexes, roughly away from the
  enemy, and take no orders until they are there; then they hold out for at least 10
  seconds. So bring enough, keep them together, and pull out of a losing fight in
  time. It works on the enemy as well: a sudden blow can rout a group.
- **Crowding**: at most five of your infantry can stand on a hex (four in a nest), and
  one vehicle or boat. Units find a free place in range by themselves when they
  attack, so a large army needs room: in a narrow place only its front can fight.
- **High ground**: `=` on the map is clear ground on top of cliffs (`O`, `F` and `H` are ore, forest and hills up
  there), and `/` a ramp, the only way up for everything that doesn't fly. What stands up there, turrets
  included, has 1 hex more range and sight against what is below, and can't be seen from below: hold it, put turrets
  and artillery there, guard its ramps, and send a recon drone before you walk up to one. `look Q,R` says
  on what level a hex is, whether it is high ground or a ramp, and next to which hexes there is a cliff. A way that
  looks short may lead round a cliff; `move` finds it. Ships can't land troops below a cliff.
- **Cover**: infantry in a forest (`f` on the map) takes 20% less damage. So does
  infantry in a nest, which holds four of your own: `build nest Q,R`, then `move`
  them onto it. A nest needs no relay link. `status` says who is in cover.
- **Flattened forest**: vehicles on tracks (Medium Tank, Heavy Tank and the like) push the trees over
  as they drive through a forest, at half speed. The hex then is clear ground for good: no cover
  for anybody, no delay for those who follow, and you can build there. Use it to open a way
  or to take the enemy's cover, and keep your tanks out of the forest your own infantry needs.
  `look` at a hex says whether a forest has been flattened there. Wheels flatten nothing.
- **Towns**: a house (`#` on the map) gives the same cover to up to five of your
  infantry: `move` them onto it. The enemy can't come in while you hold it, nor you
  while they do. Vehicles can't enter houses, and nobody can build on them.
- **Houses can be shot down**: `attack UNITS Q,R` on the hex of a house. Everybody inside loses 60% of their
  full health when it falls, whatever they had left, so this is the answer to infantry that has dug in;
  tanks, artillery and bombs do it fastest, and shells meant for those inside hit the house as well.
  `look Q,R` says what it still takes. Units never shoot at empty houses by themselves. Get your own people out of
  one that is being shelled. What is left is a ruin (`%`): cover like a house, open to infantry of both sides, closed
  to vehicles for good. So don't shoot down what blocks the way; it will still be in the way.
- **Cities** (`--biome city`): streets (`:`) two hexes wide are the only way for vehicles, and every block
  is a place for infantry to hide in. Don't send tanks down a street without infantry and eyes ahead of them. Hold
  the houses at the crossings. There is open ground for a base around each start and on the squares.
- **Some units are better against some targets**; `menu` says which. Tanks do
  50% more damage to buildings.
- **The hub is tough**: 20,000 health is more than 40 marines or 10 vehicles do with
  all the ammo they carry. To take one, bring a real army and a supply depot near
  the front, or keep fresh units coming. Its drones, panels and steelworks are
  much easier to hit, and a base without them soon stands still.
- **Fog of war**: you see enemies only near your units and buildings. Enemy
  buildings stay on your map as you last saw them.

- **An army is not something for later.** From your first barracks on, never let it
  stand idle, and put about half your steel into units and the buildings that make
  them. With less army than a scout sees on the other side, stop expanding until
  you have caught up. Keep units together near the hub or your outermost
  buildings: sent in one at a time they die one at a time. Units need energy to be
  made, too.

## An opening that works

1. `deploy` at once if the start is good, then `make drone` as soon as the hub stands.
2. Two windmills or Tesla coils, a pump, a mine and a steelworks.
   Use `sites` for each. Never spend the last steel before the steelworks stands.
3. A second drone, and barracks with two or three marines or conscripts, and a gatling turret (StarFederation) or
   a nest (NeoAlliance) beside the hub, within the first minute or two: enemy infantry can be there by 1:15.
   Scout towards the other starts.
4. A second steel line as soon as a few units guard the first, and then a third. Build
   the power for it first: steelworks without energy make nothing.
   Whoever stays on one is outproduced within minutes.
5. More barracks or a factory, an academy for better steelworks and units, a depot
   near the front. Attack with a group, and go for the hub.

## For scripts

`--json` after a command answers with one line of JSON. `hardline-cli play --json`
reads commands from standard input, a line each, and answers each with such a line,
so a script needs to start only one program:

    $ printf 'practice\nready\ndeploy\nquit\n' | hardline-cli play --json

| Command | Answer |
| --- | --- |
| Anything refused | `{"error": "why"}`; as a single call it also exits with 1 |
| An order | `{"text": "what happens now", "id": 14}`, where `id` is the building it started, or null |
| `status`, `wait`, `join`, `create`, `ready` and the like | See below |
| `menu` | `items`: `id`, `kind` (building, unit or research), `cost`, `available`, `done`, `queued`, `note` (what stands in the way) and `at` (the best building to make it in). Also `room` (for each resource), `drones` and `sites`, each with `have` and `most` |
| `sites BUILDING` | `sites`, best first: `at`, `distance` from the hub, `ore` tiles, `ore_left` in them, `linked`, `blocks_way`; and `problem`, if it can't be built now |
| `map [Q,R] [RADIUS]` | `tiles`: `at`, `terrain`, `level`, `high`, `ramp`, `cliffs` (the hexes beside it that a cliff cuts off), `ore`, `ore_left`, `shore` |
| `look Q,R` | One such tile with `in_sight`, `building` and `units` |
| `servers` | `servers`: `name`, `address`, `playable` (the same version) and `matches` |

`status` has:

- `state`: `lobby`, `playing`, `over`, `reconnecting` or `closed`; `why` for the last two
- `you`: your number, the `owner` of what is yours
- `outcome`: null, `won`, `lost` or `draw`; for those who watch `{"won_by": team}`
- `home`: where your hub is, or your MCV
- `lobby`: in the lobby, the `players`, where they can start (`starts`) and the map
- `view`: in the match, everything you can see: `time`, `day` (0 to 1; the sun is up until
  0.6), `weather` (`storm` is true while there is one), `economy` with `stock` and `net` change per second, `units` and `buildings`. `under` is true
  for what is under water. Only yours have `own` (energy, ammo, orders, `cargo`), `work` (the queue)
  and `charge` (seconds a super weapon has charged). `economy` also has `room`. `wrecks` have `id`, `def`, `hex` and `steel`; `fallout` is where there is radiation (`at` on the plane, `wide`, seconds `left`).
  `posts` are the tech buildings and objectives: `id`, `what` (`propaganda`, `scrap_yard`, `comms`, `airfield` or `{"objective": 0}`), `at`, `owner`, `taker` and `progress` (0 to 1)
  while it is being captured, `contested`, `reload` (seconds until the bomber is ready) and `stunned`. `points` lists `[team, victory points]`, and is empty in other matches.
  `players` are in the order of their numbers; those with the same `team` are allies, and `out` is true for who
  has lost. In the lobby's `players`, `team` counts from 0, while `choose team 1` counts from 1.
  A player's `colour` is a number: 0 green, 1 red, 2 yellow, 3 purple, 4 blue, 5 orange, 6 cyan, 7 white
- `news`: what happened since you last asked
- `waited`: after `wait`, why it ended

Places are `[q, r]`. Write them as `q,r` in commands. A long list of units in one
command is fine: `move 4,7,12 10,20`.

`bot.py` is a complete opponent in this way, meant to be copied and improved. Two of
them can play each other while you `watch`:

    python3 bot.py --create --server localhost --speed 4      # prints a code
    python3 bot.py CODE --server localhost

With `--players 4` at the first and `--team 1` or `--team 2` at each of four they play in teams; with
`--mode territory` at the first they play for objectives.
