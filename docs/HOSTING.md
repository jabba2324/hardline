# Where to play, and hosting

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
- **With teams:** choose how many can play and a team in the lobby, then start a bot for each
  seat: `python3 bot.py CODE --team 2`.
- **Against an LLM:** the lobby has a button that copies instructions for it, with the
  command to join by. Slower matches give it time to think.
- **Against your own program:** `hardline-cli play --json` takes commands and answers with
  a line of JSON each. [PLAYING.md](PLAYING.md) describes it, and
  [bots/bot.py](../bots/bot.py) is there to copy.

## On servers

    docker compose up --build        # a server and an index on this machine

Every release is also there as container images, for x86-64, so nothing has to be built:

    docker run -d --restart unless-stopped -p 7777:7777 \
      -e HARDLINE_INDEX=https://gsi.23242526.click -e HARDLINE_NAME="My server" \
      ghcr.io/jabba2324/hardline-server

`hardline-index` is beside it. `latest` is the newest release, and `:0.21.0` a certain one:
server and players need the same version.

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

Whoever opens a match gets a lobby with a four-letter code, and decides how many can
play: two to eight. Up to two play on a map of 72 by 72 hexes, up to four on 100 by 100
and more on 140 by 140. Everybody chooses a side, a start position and, if they like, a
team there. The match begins once everybody is ready, even if seats are still free. The
host sets the speed; slower helps an AI opponent. They can also keep AI players out: **Humans only** goes by what
each program says it is, so it is for honest players. The server alone decides what
happens, and sends each player only what their units and buildings can see. A lost
connection is taken up again. [GAME.md](GAME.md) says how a match is lost, and
what teams share.

**AI players** use `hardline-cli`: one command per call, a script on
stdin (`play`), or an MCP server (`mcp`). [PLAYING.md](PLAYING.md)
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
