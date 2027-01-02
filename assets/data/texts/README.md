# Texts

What the menus, the HUD and the messages say. Change what is between the quotes on the
right, and start the game again.

| File | What is in it |
|---|---|
| [`main_menu.ron`](main_menu.ron) | The start screen, the lists of games and servers, and opening a match. |
| [`options.ron`](options.ron) | The options page. |
| [`lobby.ron`](lobby.ron) | The lobby, where players choose sides and starts, and inviting an AI. |
| [`match_menu.ron`](match_menu.ron) | The menu during a match [F10], and what is shown when it is over. |
| [`hud.ron`](hud.ron) | On the screen during a match: the bar at the top, the line at the bottom, names over places. |
| [`side_panel.ron`](side_panel.ron) | The panel at the side: what is selected, the tabs and what a button needs. |
| [`orders.ron`](orders.ron) | The order buttons, their explanations, and what to click next. |
| [`answers.ron`](answers.ron) | What units and buildings answer to an order, or why they can't. |
| [`building.ron`](building.ron) | Why a building can't stand somewhere, or can't be built yet. |
| [`news.ron`](news.ron) | What happens during a match: attacks, losses, things that are ready, who has won. |
| [`units.ron`](units.ron) | Descriptions of units, buildings and weapons, put together from their numbers. |
| [`places.ron`](places.ron) | Names of landscapes, grounds, tech buildings, the two sides and the ways to win. |
| [`server.ron`](server.ron) | What a server and the connection to it have to say. |
| [`words.ron`](words.ron) | Single words that are put into other texts. |

- `{words in braces}` are filled in by the game. Keep them as they are; they may be moved or
  left out. `\n` starts a new line.
- Whatever is missing, or a file that can't be read, is replaced by what the game was built
  with. It says on the console what is wrong.
- The font of the game has English letters only, none with accents.
- Messages of a match (`answers`, `building`, `news`, `server`) come from the server. Changing them changes your
  own matches, not those on other people's servers.

Elsewhere: names and descriptions of units, buildings and research are in
[`tech.ron`](../tech.ron), what units say in [`voices.ron`](../voices.ron), and what the
announcer says in [`announcers.ron`](../announcers.ron). Those two have recordings, which have to
be made again after a change.
