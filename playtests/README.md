# Playtests

Playtests are played, not scripted: AI agents get these pages as their brief,
play through the command-line client against a real server, and report what they
found. Anyone who can run a shell command can be a player, people included.

| Brief | Players | What it tests |
| --- | --- | --- |
| [duel.md](duel.md) | 2, against each other | A whole online match: server list, lobby, economy, fog, combat, winning |
| [systems.md](systems.md) | 1, alone | Every rule in turn, including what must be refused |
| [spectacle.md](spectacle.md) | 2, against each other | A match for a person to watch, on land, at sea and in the air |
| [observer.md](observer.md) | 1, besides a duel | The observer slot, and whether both sides were told the truth |

Every player also gets [docs/PLAYING.md](../docs/PLAYING.md), the same guide an
AI opponent plays by. If a player is confused by it, that is a finding.

## Running one

1. Build and start the servers:

       cargo build -p hardline-cli -p hardline-server -p hardline-index
       HARDLINE_ALLOW_PRIVATE=1 target/debug/hardline-index &
       HARDLINE_INDEX=http://localhost:7770 HARDLINE_NAME="Playtest" target/debug/hardline-server &

2. Give each agent its brief, for example:

   > Read docs/PLAYING.md and playtests/duel.md, then play as RED (the host).
   > Use HARDLINE_SESSION=red and HARDLINE_INDEX=http://localhost:7770.

   and the other the same as BLUE (the guest), at the same time. Give each its
   own folder for notes and scripts, or they overwrite each other's.

3. Compare the reports. A finding only counts once it has been reproduced;
   then it gets a fix and, if it is about the rules, a unit test in `crates/sim`.

Anyone can follow a match while it is played: press Watch in the graphical
client, or use `hardline-cli watch CODE`. The observer's brief
is for that.
