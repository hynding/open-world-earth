# Phase 7 gate: Scale out

The roadmap's gate: both adapter swaps need no change to the core, and a
second region builds from configuration alone. **Part of this gate is
passed and part is not; see the statement at the end.**

Run as `ci/gate.sh scale` on 2026-12-19, open-world at f324549, on
software rendering. `ci/check.sh` passed in both repositories first.

## A second region from its region file alone

`regions/downtown-los-angeles.region` is the only thing added for it:
bounds, the elevation tile, the imagery scene and the map release. No
code names the place.

| Step | What the log says | Picture |
| --- | --- | --- |
| build and validate | 3806 terrain tiles, 7288 shared edges compared, 70.4 MB, 0 problems; 24664 buildings, 17479 road pieces, 6852 trees and 1609 names, 0 problems | |
| `scale-downtown` | a player started at 34.0494, -118.2530 and ran up the street; shops, people, traffic and crows were found by the same code as in Santa Monica | [native-scale-downtown.jpg](native-scale-downtown.jpg) |

## A second geodata adapter: one packed file

`earth-geodata-pack` reads a whole tileset from one `.owpk` file through
the geodata port, with range reads where the store has them (decision
0011). `--tiles FILE.owpk` chooses it on the desktop, the server and the
browser.

| Step | What the log says | Picture |
| --- | --- | --- |
| `scale-pack` | packed 8279 files into 107.2 MB; the usual drive down Wilshire Boulevard, read from the pack | [native-scale-pack.jpg](native-scale-pack.jpg) |

## A second physics adapter: Avian

`earth-physics-avian` implements the physics port on Avian 0.8 (decision
0012). `--physics avian` chooses it on the desktop and the server.

- The port's conformance checks and all 23 play checks pass on Avian and
  on Rapier (`cargo test -p earth-physics-avian -p earth-physics-rapier`).
- `scale-avian`: the same drive, with the log saying "bodies are
  simulated by avian"; the player walks to the car and gets in at the
  same place, to five decimals of a degree, as on Rapier, and drives off. [native-scale-avian.jpg](native-scale-avian.jpg)

## What the swaps needed in the core

- **Geodata:** nothing.
- **Physics:** no method or type of the port changed. The new adapter
  passed 21 of 23 play checks as first written. The other two were
  faults in the core that Rapier had hidden or shared, fixed in decision
  0030 of open-world: where a player is first stood indoors, and the
  client's lead of its own player walking into a crate (which failed on
  Rapier too, unseen since the prediction change because this
  repository's adapter tests had not been run at that pin).

## A hundred players in one place

The core's new crowd check (open-world decision 0031) runs in both
physics adapters' tests: a server and a hundred clients on a link with
150 ms each way and one unreliable message in fifty lost. Everyone joins,
stands in rows and walks out in a fan for 12 seconds. On Rapier and on
Avian every client is shown all 99 others afterwards, no client is sent
more than 72,000 bytes a second, and the eight people nearest each player
are shown within 2.5 m of where their own screens have them.

As first run it failed: each client was shown about half the crowd,
because the nearest players took the whole send budget every time. The
core now gives far things their turn.

In a release build the whole run, server and all hundred clients in one
thread, takes about 13 s on Rapier and 14 s on Avian. The server's share
of that alone is not measured. It is a headless check: no hundred-player
session has been drawn or run over a socket.

## Two servers for one map

`ci/gate.sh servers` starts two server programs with the street cut in
two along a line 15 m east of its start, each told its half, the other's
address and a shared key (decision 0013; open-world decision 0032).

- Ben joins the second server and stays, 40 m up the street from the
  first server's start.
- Hal is drawn on the first server. He is alone on it, and sees Ben up
  the street over the edge: the blue figure in the road in
  `native-servers-across.jpg`. Each server shows its neighbour the
  players within 150 m of the edge, ten times a second.
- Ada joins the first with nothing drawn and walks north-east. Five
  metres past the edge the first server hands her to the second and
  tells her client to move; she is welcomed to "East", is told of Ben,
  and walks on from where she was. She walks backwards over the edge and
  is handed back to "West".
- Gil is drawn on the desktop and crosses once. His last frame, taken on
  the second server, is `native-servers.jpg`.

![From the first server: the blue figure up the road is a player of the second](native-servers-across.jpg)

![The street as the second server has it, after walking over from the first](native-servers.jpg)

In the core's own check, on a link 150 ms each way, the player is away
0.4 s between being told to move and standing on the other server, is
put 0.9 m from where the first server had them, and while walking up to
the edge is shown to the players beyond it within 2.2 m of where their
own screen has them.

What starts on a server's side is that server's, and its neighbour shows
it (open-world decision 0034). Townspeople, cars in traffic and vehicles
left standing within 300 m of anyone near the edge are seen over it, a
car shown this way is solid, and each server's own traffic waits behind
the other's. `check_shared` runs this on Rapier and on Avian in
`ci/check.sh`, and `ci/gate.sh servers` fails unless each server was
shown some of the other's.

What this is not: whoever is on the other side cannot be talked to,
struck or robbed from here, and animals, loose things and damage are
still each server's own. Someone on foot crosses with their health,
money and belongings.

**A car crosses with its driver** (open-world decision 0033). Five
metres past the edge the first server hands over the driver and the car
they drive, takes the car out of its own world, and the second puts it
down under them still moving. The core's check drives east over the edge
and reverses back, and runs in `ci/check.sh` on Rapier and on Avian: the
car arrives with its speed, the driver is away 0.4 s, and the server
left has one car fewer. In `ci/gate.sh servers` Ivy, with nothing drawn,
walks to the first server's car, gets in and drives up the street: the
first server says she is handed over at the wheel, the second that she
has her car, and her own log that she is driving there. No driven
crossing has been drawn.

Two things were found on the way. The key that gets into a car greeted a
townsperson standing nearer instead, though the prompt said "Press E to
drive"; it now does what the prompt says. And a client that ended
without a goodbye was logged by the server as a fault of its own; a
message that may be lost, to a peer that has just gone, is now simply
lost.

The first run of this step also showed that two clients on one machine share
the device's private number and are taken for one player, so the step
gives each its own.

The servers keep one clock (open-world decision 0032). In the gate the
second server is started 36 minutes ahead of the first; the first's log
says `the clock is put forward 2160 s to keep time with East`, and from
then on both have the same hour and the same weather. The clock
furthest on leads, so no clock runs back.

**Players over the edge have their names.** Each server sends the names
with the figures it shows its neighbour, the neighbour puts them over
the figures' heads and in a line of the session's record. In the gate
Hal's record says `in sight on another server: Ben on East` and Ben's
says the same of Ada on West while she is there. A client is also sent
its own player in full twice when it joins or comes back, so that one
lost message does not leave it without a figure for a second.

**The run found a fault in the traffic, now mended** (open-world
cc6a7b3). The start's own car stands in a lane of the cross street. A
car in traffic stopped behind it and stayed, the next stopped behind
that, and the queue stood across the road in front of the start: the
grey car in the earlier `native-servers-across.jpg`. Whether Ada and Ivy
got past it was luck. Drivers now pull out round a parked car as they
come up to it, wait 6 s for a person standing in the lane and then go
round them, and wait if neither side is clear; both physics adapters
run the core's check of it. The traffic stays on in this part of the
gate. A second look found cars going round clipping the start's car,
which stands across their lane; a parked car is now gone round by its
size and the way it faces (open-world f6b6926).

**A motorcycle crosses with its rider** (open-world 28c257a). Until now
anyone riding was never handed over and rode on into the neighbour's
part of the map on the server they had left. The handover now carries a
motorcycle or a bicycle, the way it points and its speed. In the gate
Kay steps to the first server's motorcycle, gets on and rides over the
edge: the first server says `Kay is handed over to East riding`, the
second `a player handed over riding has what they rode`, and her own
log has her riding on both. The core's check also counts the
motorcycles on each side.

**An aeroplane, a boat and a submersible cross, between three servers in
a row.**
Whoever flew or sailed over an edge stayed with the server they left.
The handover now also carries a boat, a submersible or an aeroplane,
with its height, how fast it rises and, for the aeroplane, its throttle
and whether its wheels are down. The gate starts three more servers:
Field with the airport, Shore with the town and the beach (on Avian,
with a neighbour on each side) and Sea with the water from 80 m off
the sand. These three are a part of their own, `ci/gate.sh crossings`,
which takes about two minutes and needs no browser build. Amy takes off from Santa Monica Airport on Field and crosses
the edge 700 m on in the air: Field says `Amy is handed over to Shore
flying`, and her own log has her flying over Shore about 155 m above
the ground, which the gate requires to be at least 50 m. Bo swims out
to the boat on Shore and sails it to Sea: `Bo is handed over to Sea at
the helm`. Cy swims out to the submersible, gets in, dives and drives
over the same edge: `Cy is handed over to Sea in a submersible`, and
they arrive still under water, 2 m above the sea floor. Whoever arrives in a vehicle is told to wait for the moment
before it is under them again, not that they stand, fall or swim where
it was. A motorcycle that meets one of the loose crates by the street
start now shoves it aside: before, the crate stopped it dead, which
failed Kay's ride in about one run in three. The core's check also takes off, turns and flies
over an edge on both physics adapters. An
aeroplane's bank and a boat's sideways drift are not carried, and a
wrecked aeroplane stays where it fell. Nothing here is drawn: these
players have no screens.

**The two servers run different physics libraries.** The first is
started with `--physics avian` and says `bodies are simulated by avian`;
the second says `rapier`. Ada on foot, Ivy at the wheel of her moving
car, Gil and the browser tab are each handed from one library's world
to the other's, which is the second physics adapter at work in a shared
session. It is not timed there; the crowd check above times it.

**A browser tab crosses** (`web-servers.jpg`). Joy joins the first
server from a tab; once her street is drawn the gate holds the W key
down in the tab, as a person would, until the second server has
welcomed her. The first server must hand her over once and see her
leave, and she must be told of Ben.

![A browser tab, walked from the first server to the second](web-servers.jpg)

The first try found a fault. A tab on software rendering is slow to
leave the server it has been moved from, so that server cut it off
after five seconds, as it is meant to. The socket adapter did not
report disconnects it made itself, so the server kept the player,
standing past the edge, handed her over again every few seconds, and
showed the second server a ghost named Joy. The net port now says both
ends hear of a disconnect, the conformance check requires it, and
`earth-net-tungstenite` does it.

## Greater Los Angeles

`regions/greater-los-angeles.region` is a third region file: Malibu to
Pomona, Santa Clarita and the San Gabriel Mountains to Long Beach and
Anaheim, about 10,000 km², 40 times the first region (decision 0014).
`ci/gate.sh greater` builds it if it is not there, validates it, and
plays in four places that are in neither earlier region, and drives
along one of them.

| | Santa Monica and Palisades | Greater Los Angeles |
|---|---|---|
| Imagery scenes | 1 | 4 |
| Terrain tiles | 5,206 (94 MB) | 51,038 (992 MB) |
| Built tiles | 3,069 (15 MB) | 49,104 (612 MB) |
| Buildings | 80,009 | 3,603,034 |
| Roads | 20,067 | 743,873 |
| Trees | 118,598 | 2,682,341 |
| Build time | about 6 minutes | 30 minutes |
| As one packed file | 107 MB | 1,484 MB, 100,146 files, packed in a minute |

![On foot on Hollywood Boulevard](native-greater-hollywood.jpg)

![Driving east along Hollywood Boulevard](native-greater-hollywood-drive.jpg)

The drive starts where the walk does: into the start's car and 340 m east
along Hollywood Boulevard, past North Cahuenga Boulevard, among the
street's own traffic and people. The gate fails unless the car ends 200 m
to 800 m east of the start. Tried by hand for twice as long, the same
drive ran on to Vine Street, knocked someone down there and ended as a
wreck with a fine: the rules of the first region hold in this one.

![On foot in Long Beach, by East Broadway](native-greater-long-beach.jpg)

![On foot in the middle of Pomona](native-greater-pomona.jpg)

![On foot in Valencia, Santa Clarita](native-greater-santa-clarita.jpg)

![Hollywood Boulevard in a browser tab, read from the one packed file](web-greater.jpg)

The whole region also packs into one file of 1.5 GB. The browser tab
above is told only that file's address and asks for the parts it needs:
26 MB in 506 requests before its street is drawn. The gate packs the
region, opens the tab on it and fails if it reads more than 60 MB.

It was built twice. The first time it was 5,400 km² and ended where one
imagery scene ends, short of Anaheim and Santa Clarita. A region file may
now name several scenes, which are blended where they overlap; this one
names four from one pass, and Pomona and Santa Clarita above are each
coloured from a different scene than Hollywood.

The first build of all was stopped by the machine for want of memory
while planting trees: the pipeline kept a table entry for every 3 m cell
under a roof or a road. It now keeps one bit a cell. It also read every
building row of the region before siting any, which took 4.6 GB for the
smaller region; it now reads them a group at a time. The larger region
builds in 6.3 GB at most (3.9 GB for its city since 2026-12-24), and the
first region's built layer comes out byte for byte the same.

## A second scripting adapter: WebAssembly

Scripts ran on Rhai alone. `earth-script-wasm` runs them as WebAssembly
text on the wasmi interpreter (decision 0015): the plan named wasmtime,
and wasmi was taken because one library then serves the desktop, the
server and a browser tab. A script's values cross as handles, its fuel
is the port's operation budget, and a host function is reached by
pausing the script, not from a second thread.

- The port's conformance checks pass, and the adapter's own limits hold
  (memory, values held, endless loops, endless calls, stray handles).
- `scenarios/storm-run-wasm.scenario` is the storm run of the living
  world with its script rewritten in WebAssembly text. `ci/gate.sh
  scale` plays it on the street, records it and replays the recording to
  the same world, with the same lines in the log as the Rhai one: the
  storm breaks, the weather turns, and the player ends with $280.
- The same script runs in a browser tab (`scenario=storm-run`), which
  ran no scripts before: `web-storm.jpg` is the street once the script
  has set the hour and brought on its storm. Nobody walks in that tab,
  so the scenario's steps are not finished there and no money is paid.
- The apps name neither adapter. Each script goes to the adapter for
  its language, told by how it begins.

![The storm a WebAssembly script brought on, in a browser tab](web-storm.jpg)

## A second renderer: thin, on wgpu, for the world viewer

`earth-render-wgpu` serves the rendering port without Bevy (decision
0016). It draws off screen to one picture, with no window, input or
text, and nothing in open-world changed to make room for it.
`earth-client --renderer wgpu --capture FILE` draws the world viewer
with it, in about two seconds on this machine.

- The port's conformance checks pass, and a test draws a small scene far
  from the world's origin and reads its pixels: an unlit square in its
  own colour, a lit one hidden where a nearer one covers it, a texture
  the right way round, and the sky in the clear colour.
- `ci/gate.sh scale` draws the globe, the pier and the Palisades with
  both renderers and compares each pair shrunk to 32 by 18, so that
  names and fine edges do not count. They may be 0.08 of full brightness
  apart in the root mean square; they are 0.040, 0.029 and
  0.031.

| The thin renderer | Bevy |
| --- | --- |
| ![The globe, thin renderer](thin-globe.jpg) | ![The globe, Bevy](native-thin-globe.jpg) |
| ![The pier, thin renderer](thin-pier.jpg) | ![The pier, Bevy](native-thin-pier.jpg) |
| ![The Palisades, thin renderer](thin-palisades.jpg) | ![The Palisades, Bevy](native-thin-palisades.jpg) |

## What a hundred players cost the server

The crowd check now times the server's ticks, by a clock the test gives
it, while the hundred walk. In an optimised build on this machine one
tick takes 3.8 ms on Rapier (9 ms at most) and 4.7 ms on Avian (15 ms at
most), of the 16.7 ms a tick has at 60 a second. `ci/gate.sh scale` runs
it and fails if the mean passes 16.7 ms. This is the check's own small
coast with no town, traffic or animals, and one thread.

## The whole game, run again with pictures

Every part of `ci/gate.sh` that plays the game was run again on 2026-12-26, on
software rendering, one part at a time. A part that failed was run again after the game
was mended, so the parts passed on four versions of this repository and not on one:

| Part | Passed on |
| --- | --- |
| `living` and `servers` | 65f9965 |
| `events` | cbba318 |
| `damage` | 0bea35f |
| `desktop` | 0b594f1 |

The desktop part drew 41 pictures. A few of what it showed:

| | |
| --- | --- |
| ![On the big wheel over the pier](native-play-wheel.jpg) | ![On the roller coaster](native-play-coaster.jpg) |
| ![A rattlesnake warns on a hill path](native-play-snake.jpg) | ![A gas leak that burns in the street](native-play-gas.jpg) |
| ![Up a ladder of the pier](native-play-ladder.jpg) | ![The eclipse of April 2024](native-play-eclipse.jpg) |

In that run's `play-find` a dark block hides most of the picture: the camera stood behind
a shop's awning. The camera has since been kept out of there, and has not been drawn by
the gate again.

## The pier's rides with people on them

Pictures from 2026-12-29, on software rendering. Townspeople line up for the coaster, the carousel
and the drop tower, ride them and walk off. The drop tower moves and a player can sit in it. Cars
break landmarks of steel and wood piece by piece, and boats break the pier's piles.

| | |
| --- | --- |
| ![On the drop tower, over the bay](native-play-drop-tower.jpg) | ![The coaster's train and the line for it](native-pier-coaster-line.jpg) |
| ![Changing riders at the drop tower](native-pier-drop-tower-line.jpg) | ![The carousel with people on its horses](native-pier-carousel-riders.jpg) |
| ![A lifeguard tower that lost a leg and its ramp to a car](native-play-landmark.jpg) | ![A pile of the pier broken by a boat](native-play-pile.jpg) |

## What was not shown

- **The paid geodata adapter the roadmap names is not built.** It needs
  an account and money, which are Steve's to give. The pack adapter is a
  second geodata adapter, not that one.
- **Bevy is named by two adapters now**, the renderer and Avian's. That
  breaks the letter of the one-library-one-crate rule. Steve approved
  the exception on 2026-12-19 (decision 0012).
- **Several servers**: two, side by side, with areas typed by hand. Every
  vehicle and craft crosses, the car, motorcycle, bicycle, aeroplane,
  boat and submersible among them, and none has been drawn crossing.
  Players seen over the edge are named. The servers keep one clock, and
  so one sky, and show each other their townspeople, traffic and parked
  vehicles, but not animals, loose things or damage. A browser tab has
  crossed on foot.
- **UDP** was run on one machine, with loss made up by the client, and
  never over a real network. It is not encrypted.
- **WebAssembly scripts** are written by hand as text; no script was
  compiled from another language, binary modules are not taken, and no
  speed was measured. Rhai scripts still do not run in a browser tab.
- **The thin renderer** draws no shadows, point or spot lights, metal
  or roughness, and no interface, so its pictures carry no place names
  and no attribution line. It folds light to the screen by a plain
  curve, so its colours are a little apart from Bevy's. It has no
  window, is not built for the browser, and nothing is played with it.
- A hundred players is shown headless only, on foot, with nobody driving
  or fighting, and timed without a town around them.
- Greater Los Angeles: five drawn steps, four on foot and one drive of
  340 m in Hollywood. A scripted drive in Long Beach ended against a
  wall and was taken out. One browser tab on foot, from
  the packed file. Not run on two servers. Its tiles are hosted nowhere.
- Avian: one server of the two-server run uses it, over sockets; no
  browser build, and one drawn step only. Its speed is measured against
  Rapier in the crowd check alone.
- Downtown Los Angeles: one drawn step. Its picture shows the place name
  of a neighbouring district over the street, towers as plain blocks,
  and the 10 m imagery as smears between them. Nothing there was run in
  the browser. Its tiles and both packs are built, not hosted.
- The pack was read from disk only: range reads over HTTP are written
  and unit-tested against a store that has them, not run against a real
  host.

## Gate statement

Passed: a second region from configuration alone, and a third the size
of a city; second adapters for geodata, physics, scripting and rendering
with no change to any core interface. Not passed as written: the physics
swap did need two fixes to the core's behaviour, the named paid geodata
adapter is not built (it needs an account and money, which are Steve's
to give), a hundred players is shown headless only, and two servers
share only their players, the cars they drive and the clock. The phase
stays open.
