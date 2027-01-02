# Looking at things and changing them while the game runs

Press the key under Escape (Backquote, and any other in the settings), or choose "Look at
and change things" in Escape, "What you can do here". On a phone and with a gamepad that is
the way in. A phone then has a button, Hold, for what the key does next; with a gamepad,
choose it in the menu once more.

1. **Look.** What the middle of the view rests on is named, with what it is doing, why, and
   some numbers: a person, a player, a car, traffic, a boat or aeroplane, an animal, a pet, a
   building, a tree, a street light, or the ground. Yellow corners stand round it. Play goes on
   as ever meanwhile.
2. **Hold on to it.** The same key keeps to that one thing and lists what may be changed about
   it. 7 types a line, 8 or Escape lets go, and 0 closes it all.
3. **Type a line.** The key once more goes straight to typing. Tab finishes a word, the up
   arrow brings earlier lines back, and Enter on nothing goes back to the list.

Lines are about the thing that is held on to, or about the world:

| Lines | What they do |
| --- | --- |
| `help`, `help weather` | name the commands, or explain one |
| `near person`, `near animal 300`, `find ada` and then `pick 2` | list what is around, and hold on to one of the list |
| `me`, `mine`, `keep`, `leave` | hold on to yourself, to what you drive, to what you look at, or to nothing |
| `stop`, `on`, `knock`, `heal`, `frighten`, `bring`, `go`, `remove` | for somebody or something |
| `mend`, `fill`, `flat`, `breakdown`, `wreck`, `push`, `set fuel 0.5`, `set speed 8` | for vehicles |
| `fell`, `burn`, `douse`, `mend`, `collapse` | for trees and buildings |
| `hour 18`, `weather rain`, `weather free`, `travel 34.01 -118.49` | for the world |
| `money 50`, `give water 2`, `items rope` | for your pockets |
| `quake 6`, `surge 2`, `tsunami 5`, `blackout 60`, `landslide`, `bridge`, `sewer`, `main`, `gas`, `fire` | have something happen |
| `rules traffic`, `rule traffic.density 2` | find a rule, and change it while the world runs; hyphens do for underscores |
| `hold`, `step 30`, `run`, `pace 0.25` | stop a world of your own, have it go on a little, and set how fast it goes |
| `count`, `ports`, `budget`, `budget tiles 200`, `budget shadows 100`, `budget frames 30` | count what there is, name the libraries in use, and tell or change what may be used up |

**On a server** everybody may look at what is in plain sight within 150 m, but is not told
what another player has in their pockets. Lists and changes are for whoever hosts the game
and for moderators; the server checks that itself and writes each change into its log with
the name. Three rules decide: `inspect.looks` (0: only moderators may look), `inspect.reach_m`
and `inspect.changes` (0: nobody may change anything, not even in a game of one's own).

What was changed is in a recording, and played back with it. A building is not set on fire
by any line.
