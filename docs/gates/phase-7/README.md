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

## What was not shown

- **The paid geodata adapter the roadmap names is not built.** It needs
  an account and money, which are Steve's to give. The pack adapter is a
  second geodata adapter, not that one.
- **Bevy is named by two adapters now**, the renderer and Avian's. That
  breaks the letter of the one-library-one-crate rule and is an exception
  waiting for Steve's word (decision 0012, status proposed).
- **Several servers for one region** are not started. A hundred players
  is shown headless only, on foot, with nobody driving or fighting.
- Avian: no shared session over a socket, no browser build, no speed
  measured against Rapier, and one drawn step only.
- Downtown Los Angeles: one drawn step. Its picture shows the place name
  of a neighbouring district over the street, towers as plain blocks,
  and the 10 m imagery as smears between them. Nothing there was run in
  the browser. Its tiles and both packs are built, not hosted.
- The pack was read from disk only: range reads over HTTP are written
  and unit-tested against a store that has them, not run against a real
  host.

## Gate statement

Passed: a second region from configuration alone; a second geodata
adapter and a second physics adapter with no change to any core
interface. Not passed as written: the physics swap did need two fixes to
the core's behaviour, the named paid geodata adapter is not built, a
hundred players is shown headless only, and several servers is not
begun. The phase stays open.
