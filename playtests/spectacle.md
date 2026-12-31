# A match for somebody to watch

Two players against each other, on any server, with a person looking on in the graphical
client. They want to see a real fight with everything the game has. Read
[docs/PLAYING.md](../docs/PLAYING.md) first, in one go, and use only `hardline-cli` with your own
`HARDLINE_SESSION`, in a folder of your own. Fill in: your name and side, the match's code, both
starts, and the speed (0.5 gives everybody time to think).

## Fair play

- Don't read the game's source, the server's logs or anything of the other player's.
- No bot script. No `surrender`, `leave` or pause, and leave the speed alone.

## Pace

The match doesn't wait. Think briefly, give several orders in one call, act, look, act again.
End most calls with `wait 5` to `wait 15` and `status`, and never wait more than 30 seconds.

## What makes it good

1. **Economy first, and quickly.** Several steel lines and power. A hub guides three drones with three
   sites each and holds 2000 steel, so spend it. A second hub comes with `war_machines`.
2. **An army from the first minutes**, with `stance` and a `rally` point, scouts, then attacks in
   groups, again and again. Not one unit at a time: `rally` somewhere safe and go together.
3. **Land, sea and air.** Look at `map` early: is there water between the bases, or beside
   both? Then research `naval` at the academy as soon as the economy runs, build a `shipyard`
   (`sites shipyard`) and send ships at whatever the enemy has near the shore. Try for
   ships on the water by the middle of the match, and `fleet` after that. Turn to aircraft as well.
   If the other one has ships, answer them. Without water that leads anywhere, say so in the report.
4. **Show what your side has**, as you can afford it:

   | | NeoAlliance | StarFederation |
   | --- | --- | --- |
   | Early | autocannon turrets, infantry in APCs, rocket ATVs | gatling tanks, grenade buggies, mines, Scrap Collectors on the wrecks |
   | Middle | medium tanks with a suppressor; helicopters and drones | heavy tanks and flame tanks with mechanics, flak trucks with infantry; aircraft |
   | Sea | frigates with infantry on deck, destroyers; then drone carriers and SEALs | flak boats that land infantry, submarines; then missile submarines and scuba fanatics |
   | Late | plasma tanks, cruise missile platforms, mechs, commandos | tank hunters, nuclear artillery, fanatics on foot and on motorbikes, cyborgs, zeppelins |
   | At last | `uplink` | `silo` |

   A super weapon costs 1800 steel and takes minutes to charge. Don't lose the front for it.
5. **Pulling back:** in the stances `attack` and `pursue` units stop to fight on the way. Give them
   `return` first.

The enemy has lost with neither a Command Hub nor an MCV left. Go on until `status` says so; after 75
minutes of real time stop, and report without leaving. After a lost connection, `rejoin`.

## The report

Who won and when; the match in five to ten lines; whether ships and aircraft were worth it, and
if you built none, why; bugs (the exact command, the answer, and what you expected); what was
confusing; what was too strong or too weak.
