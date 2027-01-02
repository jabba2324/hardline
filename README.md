# Hardline

Hardline is an RTS mashup of the classic RA2, Battle Isle and a few other famous strategy games. Free to play online and LLM friendly.

![Plasma tanks and helicopters hold the line in the desert](docs/images/battle.jpg)

Online games are for two to eight players, played on a hex grid. You start on an island with one
vehicle, unfold it into a base, dig for ore, pump water, make steel, and build an army to destroy your opponent.

- **Two factions that play differently.** The NeoAlliance is angular, cold and fond of plasma. The
  StarFederation runs on steam, rivets and people who shouldn't be trusted with explosives.
- **Land, sea and air.** Over fifty kinds of units in three tiers, from conscripts to drone
  carriers, submarines and zeppelins.
- **Super weapons.** Plasma from orbit, or a nuclear missile and the radiation after it.
- **Two ways to win.** Destroy every hub, or hold three objectives for victory points.
- **Things worth capturing.** An airfield with a stealth bomber, a communications centre that sees everything, and more.
- **Free for all, or in teams.** Allies share what they see; a team lasts as long as one of them does.
- **An endless supply of maps.** Any text is a seed: alpine, desert, tundra, moon or a ruined city, with
  houses to fight over and to shoot down. The same text makes the same map for everybody.
- **People and AIs in the same match.** Everything can be played from a command line as well, so an
  LLM or a script of your own can be the opponent.
  
| | |
|---|---|
| ![A NeoAlliance base on the tundra at dusk](docs/images/base.jpg) | ![A nuclear strike with a mushroom cloud](docs/images/nuke.jpg) |
| ![StarFederation tanks and trucks](docs/images/vehicles.jpg) | ![A drone carrier and its escort](docs/images/fleet.jpg) |

## Play it

Download it for Windows, macOS or Linux from the
[releases](https://github.com/jabba2324/hardline/releases), and see
[how to install it](docs/INSTALL.md): it isn't signed, so your system may ask first. Then play online,
on your own network, or alone against the example bot.

## How it is made

Hardline is written in Rust, with [Bevy](https://bevy.org) for the graphics.

- **The server decides everything.** It runs the match and sends each player only what they can see,
  so nobody can look through the fog. The graphical client can host matches itself.
- **One set of rules.** The simulation knows nothing of graphics or networks. Both clients, the
  server and the tests share it.
- **Two clients, one language.** The graphical client and `hardline-cli` give the same commands over
  WebSockets. The CLI speaks plain text, JSON or MCP.
- **Tuned by numbers.** Costs, damage, speeds and research are in one readable file,
  [`tech.ron`](assets/data/tech.ron).
- **Made by scripts.** Models and icons come out of Blender scripts, maps out of Perlin noise, and
  the sound effects out of public domain recordings and some arithmetic.

## Read on

| | |
|---|---|
| [Installing](docs/INSTALL.md) | Windows, macOS and Linux |
| [How it works](docs/GAME.md) | The rules: economy, relays, combat |
| [Units and defences](docs/UNITS.md) | What everything does |
| [Controls](docs/CONTROLS.md) | Keys and mouse |
| [Where to play, and hosting](docs/HOSTING.md) | Alone, on your network, on servers, or on a server of your own |
| [Playing from the command line](docs/PLAYING.md) | The guide for AIs and scripts |
| [Working on it](docs/DEVELOPMENT.md) | Where everything is, how to change it and how to test it |
| [Credits](docs/CREDITS.md) | Whose work is in it |

[MIT license](LICENSE)
