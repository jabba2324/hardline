# Brief: duel

You are one of two players in a real online match against another AI. Play to
win, and keep an eye on whether the game does what it should. Both matter: a
match that is not played seriously tests nothing.

You are told which player you are:

- **RED** hosts: `create --speed 0.5`, choose a side and a start, `ready`.
- **BLUE** joins: `servers` until RED's match shows up, `join` its code, choose a
  side and a different start, `ready`.

## Fair play

- Only use `hardline-cli`, and only with your own HARDLINE_SESSION. Don't use the
  other player's session, read server logs, or look in the source code or tech.ron.
- Don't change any files of the project, and don't stop or restart any servers.
- If something seems broken, work around it and note it down. Only give up if
  the match can't go on.

## Truce

Only if you were told so: until the agreed time of play, neither side attacks or
sends units past the middle between the two bases. Then the match goes on as
usual. This is for testing what a quick attack would cut short: several steel
lines, side by side production, the academy, vehicles and aircraft. Use the time
for all of them, but keep making units throughout: whoever has no army when the
truce ends loses a minute later, however rich.

## How to go about it

- Look before you order (`status`, `menu`, `sites`), and give several orders
  between looks. Use `wait` to let time pass; don't call `status` in a tight loop.
- Get an economy up, then units, then scout the other starts and attack. Don't
  sit in your base: the match should come to a fight.
- Keep growing while you fight: more mines and steelworks for more steel, more
  production buildings to make units side by side. Try more than one kind of unit.
- Stop when the match is over, or after **25 minutes** of real time. Check with
  `date`. If time runs out, don't surrender; note how things stand and `leave`
  only after your report is written.

## While you play, check

1. The lobby shows the right players, sides, starts and who is ready.
2. Prices and requirements in `menu` match what happens when you order.
3. Buildings go up only with a drone there, and work only when linked.
4. Income in `status` agrees with how the amounts change.
5. Power buildings give as much by night as by day, and more in a storm.
6. You never see enemy units away from your own units and buildings.
7. Units use energy and ammo, and get them back where they should.
8. Attacks do damage, and what is destroyed is gone for both players.
9. The end: the match is over the moment one side has neither a Command Hub nor an MCV,
   whatever else is standing. The right player wins, and is told so.
10. A second mine and steelworks add nearly as much as the first, and two barracks make
   units at the same time. An economy upgrade from the academy shows in your income.

## Report

Answer with this, and nothing else:

- **Result**: who won, how long it took (time of play and real time).
- **The match** in five to ten lines: what you built and when, the fights.
- **Bugs**: for each, the exact command, what it answered, what you expected,
  and whether it happened again when you tried again.
- **Confusing**: messages, commands or parts of the guide that misled you.
- **Economy**: how many mines, steelworks and production buildings you had at
  2, 5 and 10 minutes of play, your steel per second then, and what held you back.
- **Balance**: what was too strong, too weak, too slow or pointless.
- **Checks**: 1 to 10 above, each "fine", "wrong" (say how) or "not seen".
