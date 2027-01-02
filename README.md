# open-world-earth

An open-world simulator of the real Earth, written in Rust for desktop and
the browser, starting with Santa Monica and Pacific Palisades.

This repository holds everything that touches a third-party library: the
adapters, the apps and the data pipeline. The engine-free core, the port
interfaces and the runtime live in
[open-world](https://github.com/hynding/open-world), which uses only the Rust
standard library.

## Layout

| Folder | What is in it |
| --- | --- |
| `crates/adapters/` | One crate per wrapped library or platform. [Ports and adapters](docs/ports-and-adapters.md) lists them all, and how to put in another. |
| `crates/composition/` | Assembles the application from adapters, shared by every app. |
| `crates/content/` | Things of a place, made from the core's types alone. `earth-landmarks` holds the landmarks of Santa Monica and Pacific Palisades, `earth-places` their climate, coast, places, bus lines, missions and words. |
| `apps/client-native/` | The desktop client, `earth-client`. |
| `apps/client-web/` | The browser client, drawn with WebGPU. |
| `apps/server/` | The dedicated server, `earth-server`. |
| `apps/mod-tool/` | `earth-mod`, which begins, checks and bundles mods and writes reference pages. |
| `apps/crowd/` | Players without screens, `earth-crowd`, to try a server with many. |
| `pipeline/earth-pipeline/` | Builds the tileset for a region from open data, and begins new regions. |
| `mods/` | Mods that ship, and examples for the guide in `docs/modding.md`: rules, items, models, places and scripts that people add without changing the program. |
| `regions/` | One file per region: its bounds, snapshot date and sources. |
| `ci/` | The checks. There are no hosted workflows. |
| `docs/plans/` | The approved plans. Start with `architecture-and-roadmap.md`. |
| `docs/adr/` | Decisions specific to this repository. |

## Building the world

The world is streamed from a tileset that the pipeline builds from open
data. It is not committed; build it once (about 3.5 GB of downloads, then
six minutes on four cores):

```sh
cargo run --release -p earth-pipeline -- build --region regions/santa-monica-palisades.region
```

This writes two layers to `data/tiles`:

- `terrain`: 5,206 tiles (94 MB), the whole globe coarsely, and Santa
  Monica and Pacific Palisades down to 2.4 m per picture pixel, as they
  were in September 2024, with 227 pools, fountains and ponds and 128 km
  of creeks from Overture Maps.
- `built`: 3,069 tiles (18 MB) holding the region's 79,228 buildings,
  20,067 roads, railways and paths, 2,634 place and street names, five
  piers and 644,383 trees, from the Overture Maps release of 18 December
  2024, the last before the fire. Buildings and roads are as mapped;
  heights, roofs and trees are as a USGS laser survey measured them in
  autumn 2023.

The build then compares the town with the survey and the satellite picture,
and fails if more is guessed or out than the region file allows. To look at
tiles that are there already:

```sh
cargo run --release -p earth-pipeline -- compare --region regions/santa-monica-palisades.region \
    --around -118.530,34.043,-118.520,34.051
```

This lists what is out in `data/tiles/compared.txt` and draws that part of
the town over the survey in `data/tiles/compared.png`.

`--only built` or `--only terrain` rebuilds one layer. To play somewhere else, begin a
region of your own with `earth-pipeline new-region`: see `docs/new-region.md`.

## Running

Building takes Rust, CMake and a C++ compiler: one of the three physics engines is C++.

```sh
cargo run -p earth-client                        # a window on Santa Monica Bay
cargo run -p earth-client -- --view globe        # start in space
cargo run -p earth-client -- --view street       # stand on Wilshire Boulevard
cargo run -p earth-client -- --map               # the map view, north up
cargo run -p earth-client -- --tour              # fly from space to the Palisades
cargo run -p earth-client -- --play 34.01137,-118.49839,225 --mod skate-plaza  # play with a mod
cargo run -p earth-server                        # the world with no window
```

Started without asking for a place, the game opens with the ways to begin: go on
with the saved game, step in and be shown how to play, or step in alone. The
first steps ask for one thing at a time, from looking around to buying something,
and show the way where one has to go somewhere. Escape and then 6, "Things to
do", leaves one out, stops them or takes them up again, and leads to what there is
to do near by. `welcome off` opens on the view alone, and `welcome on` with the
list whatever else is asked for.

The key under Escape tells of whatever you look at while you play, changes it and takes typed
lines: see `docs/looking-at-things.md`.

Drag to move the ground under the pointer and turn the wheel to come nearer to
it, from space down to a street; the second mouse button, or Shift, goes round
what is in the middle, and a double click flies nearer. T finds a street, a
town, a country or a sea anywhere on the globe and flies there. Enter steps
into the world as a character where you look (inside the blue line, where it is
built in full), and Z steps out again. B changes between satellite, street and
terrain maps; comma and full stop change the hour, square brackets the month
and C the weather, and Y has all of that as a list; K puts a pin in and P draws
the heights from pin to pin; N turns north up and R looks straight down. H lists every
key.

W, A, S and D fly as well; E and Q rise and sink; the arrow keys look around;
Shift flies faster; M opens and closes the map view; L shows and hides names
and borders; Tab starts and stops the tour; Escape opens the menu, which also
leads out of the game. Speed grows with height, so the same keys cross a street or an ocean. Tiles built before the
names of the world were added need them once:
`cargo run --release -p earth-pipeline -- build --region FILE --only atlas`.

Options, as `--name value` on the desktop or `?name=value` in the browser:
`view` (a place name: `globe`, `california`, `bay`, `street`, `village`,
`pier`, `palisades`, `ridge`; or `LAT,LON,HEIGHT[,HEADING,PITCH]`), `time`
(`2024-09-04T20:30Z`), `time-rate`, `quality` (`low` to `ultra`),
`fixed-detail`, `welcome`, `tour`, `map`, `map-style` (`satellite`, `street` or
`terrain`), `no-city`, `no-names` and `state` (a named
version of the world; a state holds only the layers that differ from
`base`).

A game is saved while it is played. In the browser that needs nothing, and
`?continue` carries on from the newest save. The desktop client keeps it in the
folder `saves` when it is started without asking for a place, or where
`--saves FOLDER` says, and `--continue` carries on. F9 saves at once.
The game menu (Escape) lists the saved games: go back to any of them, or save
apart in one of four places that the game never writes over by itself.
`earth-server --world FOLDER` keeps a server's world the same way, with
everyone who was in it, their vehicles and dogs, and the server's lists. It is
saved every minute and when the server is stopped.

While playing, Escape (Start on a gamepad, "Menu" on a touch screen) opens a menu
that leads to everything: belongings, phone, map, things to do, challenges, friends, photos,
saving, settings and the way out. H lists what can be done just then and with which
control, and does what is chosen. Every list is chosen from by number, with the
arrows and Enter, or with the mouse, whose second button goes back. A click in
the world takes the mouse up to look around; then its buttons strike and guard.

"Your look" in that menu, under its last line, has your face, hair, clothes and build.
The camera turns to you while you choose, everybody you play with sees it, and it is
kept with your settings.

O opens the settings: the size of text and a dark ground behind it, how much
is seen, volumes, captions, how fast the view turns, and every key. They are
kept between sessions, in the browser or in the folder `settings`
(`--settings FOLDER`). P stops the world and takes pictures of it with a camera
of its own; they go to the folder `pictures` (`--pictures FOLDER`) or are
downloaded.

Under "Sound" in the settings, "Headphones" has the sounds of the world come from all round
the head, and "Music that follows what happens" turns the score on and off. "Shoes", on the
page of clothes of "Your look", are heard with each step.

The phone (N) has a camera of its own, for what is before you or for yourself, and
an album under its line 9, which the menu calls "Pictures and films". The album
keeps 60 pictures between sessions, with your settings. It also keeps the last
minute of play (F8, or a line of the album) as a moment, as often as twelve times.
Cut shots from a moment while it plays: where they begin and end, whether the camera
goes along, goes round, stands beside the way, looks through your eyes or stays
where you put it, how fast, how much blurs and how wide the lens is. Shots become a
film, which you watch or have written into the folder `pictures` as an AVI file
with the sound of what it shows. The phone also warns of lightning, heavy rain, strong wind, fog and
heat before they come (`--rule warnings.enabled=0` for none).

Under Controls, then Help, is "Physics of a world of your own": arcade or real
handling, the gravity and air of the Moon, Mars, Titan or Jupiter, and how
much things grip, bounce, bear and are blown about. A choice counts as
soon as the settings are closed, wherever you play alone or host the game. The same can be given at the start
as rules, for example `--rule world.gravity_m_s2=1.62`,
`--rule world.air_density_kg_m3=0` or `--rule world.grip=0.05`.

To play, add `--play START`, where START is `street`, `beach`, `wheel` (on
the pier, at the foot of the big wheel), `village`, `bluff`, `stables`, `shop`,
`airport` or `LAT,LON[,HEADING]`. E uses whatever is near: a car, a boat, a
shop's counter, the wheel. T searches the map: type `cafe`, or the name of a
place, and Enter shows the way to it. `--scenario-file scenarios/what-if-power-cut.scenario`
and the files beside it are things to try.

Eight of them are challenges against the clock, with medals. Ask for one by
name with `--scenario NAME`, or `?scenario=NAME` in the browser; each has its
own start. An orange marker stands at the next place to go to.

| Name | What it is |
| --- | --- |
| `beach-sprint` | On foot along the beach path and back, under a minute |
| `pier-triathlon` | Swim, ride and run along the beach by the pier |
| `pier-slalom` | A boat round eight marks and home |
| `sand-landing` | Out of the sky over the bay, and down on the sand |
| `coast-drive` | From Pacific Palisades village down to the coast road |
| `gift-run` | Buy a present and take it to the park on the bluff |
| `higher-ground` | Out of the way of a storm surge at dusk |
| `hospital-flight` | By helicopter from the beach to the roof of a hospital in Westwood |

The best and the last run of each are kept beside the settings. The best runs
along as a pale ghost, and U opens the list of them: whom to race, and which to
watch again.

`earth-server --attempt NAME` has an automatic player attempt one.

Some people have more on their minds. They call out as you come by, and E hears
what it is about. What you answer and what you do decide how it ends.

| Name | Where | What it is |
| --- | --- | --- |
| `ring-in-the-sand` | The beach north of the pier | A ring lost in the sand, and a man who would buy it |
| `where-theo-goes` | The park on the bluff | A brother who slips away every day |
| `ten-to-curtain` | Fourth Street | An actor with two places to be |
| `down-from-the-ridge` | The trail above the stables | A hiker with a turned ankle |
| `who-waters-the-trees` | The Palisades village | Somebody to follow unseen, and a picture of them |
| `six-postcards` | Palisades Park and the pier | Six pictures for a sister far away |
| `dark-corner` | Second Street and Arizona Avenue | A generator to mend and to guard, and traffic to direct |
| `after-the-shaking` | The Palisades village | Eleven things to do after an earthquake, laid out for eight players |
| `red-bags-blue-bags` | The beach north of the pier | Two teams clean the sand for points |

The phone (N) has them under `8 Jobs`, shows the way to each, and lets you give
one up. `--scenario NAME` starts beside one. `earth-server --attempt NAME
--ending ENDING` has the automatic player go to one of its endings. With `--players 8`
eight of them share its tasks. A mission is
a text file: [docs/missions.md](docs/missions.md) tells how to make one in the
game or by hand, and `--scenario-file FILE` plays one of your own.

To make a challenge of your own, open "Challenges and missions" with U (or from the menu) and
choose "Make a challenge from here". Go to where it is to begin and put the
start line there, then do the same at each place to reach. Vehicle, size of the
places, medals and name are in the same list. "Try it" takes you to its start;
once you have finished it yourself it can be shared, with everybody on a server
or as a file. The desktop client puts such files into the folder `challenges`
(`--challenges FOLDER`) and takes in those it finds there; a browser downloads them and asks for them.
A server keeps what players share with `--challenges FILE`.

"Make a mission from here", in the same list, tells a story instead: people with something to
say, answers that lead to different scenes, weather and events by the clock, and several
endings. "Make a mission of what you do from now on" notes where you go, what you drive, whom
you talk to and what the weather does while you play, and makes the scenes of it.

### With friends

`cargo run -p earth-client -- --play beach --host 7777 --name Ann` lets friends
into the game you play. It prints a link; in the game Y opens the list of
friends, which copies it. A friend joins with
`earth-client --connect 'LINK' --name Bo` and starts beside you. The link holds
this computer's address on its own network. For friends elsewhere, let port 7777
through to it, TCP and UDP, and put your outside address in the link.

`earth-server --listen 0.0.0.0:7777 --play beach --encrypt --private` keeps a
world that only the invited come into; it prints the link too, and `invitation`
typed at it makes a new one. Whoever is in can pass on an invitation of their
own. In a browser a link is the page's address with `?connect=` and
`&invitation=` in it, and Y copies that one there.

Y also says how far friends are and what they do, shows the way to them, calls a
cab to them, hides where you are, and leaves the group. J marks the place you
look at for them for three minutes. In the chat, `/g` before a line keeps it
among friends.

Friends do things together. E beside what one of them drives gets the others in,
as far as there are seats, and E lets them out again when it is slow. Whoever is
near a friend who takes a mission on is on it as well, and is paid like them; the
phone's page of jobs joins one from farther away. The same goes for orders from a
shop, where what is paid is shared. E beside a friend hands them money or things.
Whoever drives a friend away from the police is looked for too.

### With strangers

Y also leads to reporting a player, with a few reasons to choose from, and to
watching a friend instead of playing. In the chat these are `/report NAME
REASON`, `/watch NAME` and `/play`. `earth-client --connect ADDRESS --watch`, or
`&watch` in a browser's address, comes only to watch.

Whoever keeps order reads what was told with `/reports`, puts it away with
`/settle NUMBER`, and makes a place where nobody can be harmed with `/safe
METRES NAME`. At the server the same are `reports`, `settle NUMBER` and `safe
LAT LON METRES NAME`; `--reports FILE` and `--safe-places FILE` keep both.
Three rules go with them: `session.watching` (0 nobody is watched, 1 those of
one's group, 2 anyone), `session.watchers` (how many may watch) and
`session.safe_everywhere=1`.

To see how many players a machine holds, have some without screens join:

```sh
cargo run --release -p earth-crowd -- --spread /tmp/w32 --players 32
cargo run --release -p earth-server -- --listen 127.0.0.1:7777 --world /tmp/w32
cargo run --release -p earth-crowd -- ws://127.0.0.1:7777 --players 32
```

Four cores hold 64 in one street. Of players who are far apart from each other they
hold 32 with `earth-server --steps 30`.

`ci/busy.sh HOURS` has 32 such players come and go for hours on a server of its own, go about
the whole region and try whatever the server offers them, while bridges fall and cars burn near
them. The server is stopped and started again in the middle.

For the browser, build the client and serve it with the tiles beside it:

```sh
ci/build-web.sh
ln -s "$PWD/data/tiles" apps/client-web/dist/tiles
python3 -m http.server -d apps/client-web/dist 8080
```

The browser client needs a browser with WebGPU; `docs/other-browsers.md` says
which have it and what was tried in them. On Linux the desktop client
needs the X11 or Wayland, ALSA and udev development packages and a Vulkan
driver.

### Experiments

`earth-server --experiment NAME` lives through a stretch of the town many times with nothing drawn,
changes one thing from one time to the next, and writes what it counted as tables: a street that is
closed, a crowd on the pier, rush hour, dark signals, rain, an earthquake. `--list-experiments` names
them, and [docs/experiments.md](docs/experiments.md) says how far each can be trusted and how to
write one.

## Checks

```sh
ci/check.sh        # format, adapter boundaries, lints, tests, docs, browser build
ci/gate.sh         # runs the client, the browser client and the server for real
```

`ci/gate.sh` needs the tileset. It saves a screenshot of every named view
and the map from the desktop client and of four views from a browser tab
into `ci/out/`, and fails if any is blank, was taken before the world
finished loading, shows no buildings where the city should be, or holds
more tiles than the quality tier allows. `ci/gate.sh memory` checks in two
minutes that busy streets still fit into a browser tab.

```sh
ci/speed.sh COMMIT # is this version slower than that one? 20 quiet minutes
ci/soak.sh 4       # does anything grow in four hours of play?
ci/busy.sh 2       # does a busy server hold for two hours?
```

The first two go the fixed flights in `flights/`. None of them draws anything, so they
need the tileset and no graphics card. In the game, F3 shows what each part of a frame
takes and what memory is used.

## Working on both repositories

The framework is pinned to one commit of open-world in `Cargo.toml`. To change
both together, check open-world out beside this folder and run
`ci/use-local-core.sh`; undo it with `ci/use-local-core.sh off` before
committing `Cargo.lock`. `ci/pin-core.sh COMMIT` pins another commit, and settles
a merge in which both sides had changed the pin.

## Licence

Code is MIT. Baked map data derived from OpenStreetMap is under the ODbL and
is kept apart from the code. A built tileset carries its own
`ATTRIBUTION.txt` and a manifest of every source and its licence.
