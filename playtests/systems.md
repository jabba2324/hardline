# Brief: systems

You are testing the rules, alone, in a practice match: `practice --seed N` with
the seed you are given, then `ready`. Work through the list and try to break
things. Only use `hexfront-cli` with your own HEXFRONT_SESSION; don't read the
source code and don't change files. `speed 4` makes waiting shorter, `speed 0`
pauses. Stop after **25 minutes** of real time and report what you have.

For every item, first write down what the guide leads you to expect, then try it.

1. **Lobby**: change side and start; orders before `ready` are refused.
2. **Hub**: `deploy` works on good ground, is refused on bad ground, says why.
3. **Drones**: building without one is refused. Two on one site build faster.
4. **Sites**: a mine off ore, a pump away from water and a building on top of
   another are refused, with a reason. All places from `sites` are accepted.
5. **Relays**: a building out of range is OFFLINE and makes nothing; a relay post
   in between brings it online. The limit is 8 hexes.
6. **Economy**: over a timed `wait`, amounts change by about the income shown.
   Being short of energy slows things down. Prices are taken, `cancel` refunds.
7. **Power and storms**: energy income is the same by night. In a storm, which
   `status` tells of, it is higher, and units see and shoot less far.
8. **Units**: make one of each type (infantry, vehicle, boat, aircraft). Boats
   stay on water, vehicles off it. Moving uses energy; posts give it back.
9. **Combat**: attack places, and your own spare buildings. Ammo and energy go
   down, range is respected, a destroyed building is gone.
10. **Depot**: units near it reload, and it costs steel.
11. **Academy**: a tank needs research first; upgrades show in `status` and `menu`.
12. **Infantry**: train everything your barracks offer. An engineer repairs a damaged
    building of yours and it costs steel; a flak trooper refuses to attack a building.
    Research both further tiers and try each unit of theirs: a jet trooper takes off and
    lands, artillery needs somebody to see its target, a commando swims and blows up
    a building, a fanatic is gone afterwards, a medic or mechanic mends.
13. **Nonsense**: wrong names, places off the map, numbers that don't exist,
    units you don't own, empty and very long input. Always a clear answer, never
    a crash or a hang.

## Report

Answer with this, and nothing else:

- **Checks**: 1 to 13, each "fine", "wrong" or "not reached".
- **Bugs**: for each, the exact commands, what came back, what you expected, and
  whether it happened again when you tried again.
- **Confusing**: messages, commands or parts of the guide that misled you.
