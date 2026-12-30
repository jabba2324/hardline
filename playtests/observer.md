# Brief: observer

Two AI players, RED and BLUE, are about to play each other. You watch, and check
that watching works and that the match adds up.

- Look with `servers` until the match shows up (it can take a minute or two),
  then `watch` its code: in the lobby if you can, else once it is running.
- Only use `hexfront-cli` with your own HEXFRONT_SESSION. Don't use the players'
  sessions, read server logs or source code, or change files.
- Follow it with `wait`, `status`, `map` and `look`, about every 30 seconds.
  Stop when the match is over, or after **25 minutes** of real time.

## Check

1. The server list names the server and describes the match correctly.
2. In the lobby you see who chose what, and take no seat yourself.
3. You see all units, buildings and amounts of both players at all times.
4. Every order you try (`ready`, `speed 0`, `deploy`, `build`, `surrender`) is refused.
5. Amounts change in step with income; shortages end when something is built.
6. Fights: damage, ammo and losses are the same for both sides.
7. If you `leave` and `watch` again halfway, you are back in.
8. The match ends the moment one side has neither a Command Hub nor an MCV, and the right winner is announced.

## Report

Answer with this, and nothing else:

- **The match** in five to ten lines, with times of play: who did what, what
  decided it.
- **Bugs**: the exact command, what came back, what you expected, and whether it
  happened again.
- **Checks**: 1 to 8, each "fine", "wrong" (say how) or "not seen".
- **Worth watching?** What an observer misses, in two or three lines.
