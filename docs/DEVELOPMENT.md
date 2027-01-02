# Working on Hardline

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

## Changing the game

- **Tech tree:** `assets/data/tech.ron` holds costs, running costs, build times,
  requirements, sight, research, relay range and day length. The game reads it for every
  match it hosts; servers have it built in, or read the file in `HARDLINE_TECH`. `model` names the files in `assets/models` and
  `assets/icons`, which each faction has its own of: `na_<model>`, `sf_<model>`.
- **Texts:** `assets/data/texts` holds what the menus, the HUD and the messages say, in a
  file for each screen or topic; its [README](../assets/data/texts/README.md) says which.
  In the code it is `text("lobby.leave")`, or `say!("side_panel.units", units = 3)`, by file and
  key; a test checks that all of them exist and are used. Servers have the texts built in,
  or read the folder in `HARDLINE_TEXTS`.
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
- **Towns:** the houses are in `towns.py`, four for each biome, and those of the city in `city.py`.
  Every ruin is made there from the whole house (`ruined`), so after changing `town_desert_a` make
  `town_desert_a_ruin` again, too. Which house stands where and what it takes is in `crates/sim/src/houses.rs`.
- **HUD and menus:** `make_skin.py` makes the plates, buttons and frames of both sides
  (`assets/skin`), each in the states normal, hover, pressed and off; `src/skin.rs` puts them on.
- **Infantry:** `men.py` in the same folder dresses a human body for each side and
  `motion.py` turns motion capture into the clips in `assets/data/men.bin`; run
  `fetch_sources.sh` first, for what both start from. Which clip plays when, how
  often men kneel or lie down to fire, and how long the dead stay is in `src/men.rs`;
  how they fall in `src/ragdoll.rs`. The second and third tier wear what is in
  `elites.py`, which also has the missiles, bombs and charges.
- **Shots and explosions:** `src/combat.rs` says what each weapon and blast is made of,
  layer by layer; `src/fx.rs` draws those pictures and holds their colours.
- **Sounds:** `assets/data/sounds.ron` says how loud each is, how far it carries and how many
  there may be at once. `tools/sound/make_sounds.py` makes the files in `assets/sounds`,
  from recordings in the public domain, which it downloads, and from noise and sines.
  What is played when is in `src/sound.rs`, and where `Fx::noise` and `Fx::hum` are called;
  `src/mixer.rs` mixes it.
- **Voices:** the script is in `assets/data/voices.ron` and `announcers.ron`, and is meant to
  be edited. Each side has three soldiers' voices and an announcer's. Lines that several units
  share are in blocks of their own, and every voice of that side speaks them. After a change
  `tools/sound/make_voices.py` has what is new spoken by [ElevenLabs](https://elevenlabs.io),
  which needs an account there (see the top of the script; `--dry` says what it would cost).
  A test complains if a line has no file, or a unit nothing to say. Who says what when is in
  `src/voices.rs`.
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

## Who beats whom

`hardline-cli tree` prints both sides' buildings, research and units from `tech.ron`. What each
unit beats comes from `assets/data/fights.txt`, for which the simulation lets every unit fight
every enemy. After changing units, write it again; it takes a few minutes:

    cargo test -p hardline-sim every_fight -- --ignored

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
    cargo run -- --playtest out/ --territory   # objectives and tech buildings, and a bomber by its button
    cargo run -- --playtest out/ --town        # riflemen take a house and hold it, tanks shoot one down; also with --biome city
    cargo run -- --playtest out/ --title       # the start screen and the battle behind it
    cargo run -- --playtest out/ --lan         # hosting a match, company, exploring alone
    cargo run -- --playtest out/ --teams       # two against two, and losing before the ally does
    cargo run -- --playtest out/ --online --server localhost --index http://localhost:7770   # against a second player
    # each also leaves sound.wav there, what a player would have heard, sounds.txt, what was played, and voices.txt, what was said
    # any of these takes --seed and --biome, and --faction, but --units and --battle are for the NeoAlliance
    cargo run -- --screenshot shot.png --time 0.8 --zoom 20
    cargo run -- --film out/ --seconds 20      # the battle behind the start screen, 24 pictures a second and sound.wav
    cargo run -- --timings                     # frame and GPU pass times
    cargo run -- --map-preview map.png

Those check the graphical client. The game itself is tested by AI agents that
play it through `hardline-cli`; their briefs are in [playtests/](../playtests/README.md).

On every push to `main`, [GitHub Actions](../.github/workflows/build.yml) runs the tests,
builds all programs (`tools/package.sh`) and tries them on clean machines
(`tools/smoke.sh`). A run keeps its packages for two weeks; pushing a tag such as
`v0.2.0` publishes them as a release, and the server and index as container images
([images.yml](../.github/workflows/images.yml)).

Building on Fedora needs the packages in `tools/install-deps.sh`. The window is
Wayland only.
