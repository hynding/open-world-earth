# Phase 3 gate: Physics and play

Run on 2026-12-19 with `ci/gate.sh`, on a cloud machine with no graphics
card (software Vulkan for the desktop client, software WebGPU in Chromium)
and no sound device, against the tilesets built by `earth-pipeline` from
`regions/santa-monica-palisades.region`. The terrain tiles were rebuilt for
this phase with a sea floor (5,206 tiles, 94 MB, 10,012 shared edges
compared, no mismatches); the city tiles are those of phase 2.

The whole gate passed with open-world pinned at 57bc2aa. Two faults it
showed (below) were then fixed, and the play steps of both clients were run
again and passed with the pin at a869dec, which this commit records. The
view captures were not repeated; the core changes between the two are the
player's log line and the headless check.

The gate in the roadmap reads: a player can walk, swim and drive anywhere in
the region without falling through, and the same headless test passes on the
null and Rapier adapters.

**The gate is passed in part.** The headless test passes on both adapters,
and a player was shown standing, swimming and driving at five places in the
real region without falling through. "Anywhere" is not shown: nothing walks
the whole region, and what is listed under "What was not shown" is carried
into phase 4 rather than hidden.

## What passed

### The same headless test on both adapters

`ow_runtime::play::check::check_play` plays one scripted session through the
whole path (controls over the network port, the play session on the server
half, status and snapshots back to the client) on a made-up stretch of
coast with one house on it. It fails if the person or the car is ever under
the ground.

| | Null adapter | Rapier 0.36 (`earth-physics-rapier`) |
| --- | --- | --- |
| Walked to the car | 5.03 m | 5.03 m |
| Drove | 196.9 m, up to 25.0 m/s | 196.7 m, up to 25.0 m/s |
| Swam | 9.0 m | 9.0 m |
| Lowest point against the ground | 5 mm under | 5 mm under |
| Walked at the wall of the house | walks through; the adapter has no shape casts and says so | stopped 0.30 m short of the wall |
| Frames | 7,029 | 7,026 |

The null adapter is carried by the terrain data alone, which is why the
ground holds on both. Rapier also passes the physics port's conformance
checks, and Kira the audio port's.

### In the region, on the desktop

Each line is the client's own log: what the player was doing, and how far
above the fine ground under them. The gate fails a capture whose player is
more than half a metre under the ground or three metres over it, or whose
log never says.

| Evidence | What was done | Result |
| --- | --- | --- |
| `native-play-beach.jpg` | Put on Santa Monica beach by the pier | on foot, 0.0 m above the ground |
| `native-play-village.jpg` | Put on a street in Palisades village | on foot, 0.0 m above the ground |
| `native-play-bluff.jpg` | Put at the foot of the bluff below Palisades Park | on foot, 0.1 m above the ground |
| `native-play-swim.jpg` | Scripted keys: run down the beach into the sea | swimming, at the surface, from about 130 m from the start |
| `native-play-drive.jpg` | Scripted keys: get into the car on Wilshire Boulevard and drive | driving, 0.5 m above the ground (the car's balance point) |

The pictures show the person, the car, crates and balls to push about, the
sea with a surface of its own, the interface (health, stamina, speed and
gear) and the small map with the roads around the player.

### In the browser

| Evidence | View | Tile memory, of 288 MB allowed |
| --- | --- | --- |
| `web-globe.jpg` | The whole Earth | 5 MB |
| `web-bay.jpg` | Santa Monica Bay from 6 km | 204 MB |
| `web-pier.jpg` | Santa Monica Pier from 350 m | 252 MB, city drawn 3.8 times coarser to fit |
| `web-palisades.jpg` | Pacific Palisades from 900 m | 251 MB, city drawn 1.3 times coarser to fit |
| `web-play-beach.jpg` | Playing: put on the beach | 177 MB; on foot, 0.0 m above the ground |

- **The pier view now fits.** At the phase 2 gate it took 437 MB against
  288 MB. The streamer draws coarser until the tiles in use fit and the gate
  now fails a browser view that does not.
- Play runs in a browser tab with the same server half, Rapier and all,
  compiled to WebAssembly.

### The rest of the gate

- All eight desktop views and the map view still pass within 576 MB (the
  largest is the view back from the ridge, 351 MB), with the sea drawn.
- The dedicated server ticks at 60 a second (`server.log`).
- `ci/check.sh` passes in both repositories: formatting, the boundary
  rules, lints, tests, documentation and the browser build.

## Two faults the gate found, now fixed

- The first browser play picture was taken before the beach had been drawn.
  The step now waits for the terrain to settle and checks the player's
  height and the tile memory as well.
- The client worked out the player's height above the ground from whatever
  tile it had, and a coarse one put a person on the beach 245 m under it.
  It now gives the height only against the fine ground, and the gate fails
  a log that never gives one.

## What was not shown

- **Anywhere in the region.** Five places, not a sweep. A test that walks
  and drives a grid of places across the whole region on the real tiles is
  owed.
- **Frame rate and how play feels.** Everything ran on software rendering
  at a fixed step, with scripted keys. Nobody has held the controls, and
  frame rate on a real graphics card is unmeasured, as in phases 1 and 2.
- **Sound.** The audio adapter mixes and places sounds, and its tests
  render them to memory, but the machine has no sound device, so nothing
  has been heard.
- **The sea floor is modelled, not measured.** Both height sources are flat
  over the sea here and the survey hosts for sea depths were refused by the
  build machine's network policy. The pipeline deepens the floor with
  distance from the shore (3 m in every 100 m at first). The surface is flat
  and calm in free play; waves come with the weather in phase 4.
- **Buildings in the region stopping a walker.** Shown on Rapier with the
  made-up house, not yet at a real building in a capture.
- **Rough edges seen in the pictures:** far place names show through
  buildings; the prompt to get out of the car shows while driving; balls
  resting on a road look half sunk, because the road is drawn just above
  the ground they rest on; the parked car can sit across a kerb or slope.
- **Still carried from phase 2:** landmark models, stand-ins for far-off
  buildings, and the view out to Catalina.

## How to run it again

    cargo run --release -p earth-pipeline -- build --region regions/santa-monica-palisades.region
    ci/gate.sh            # everything; about two hours on software rendering
    ci/gate.sh play       # only the play steps of both clients

To play: `cargo run -p earth-client -- --tiles data/tiles --play beach`
(or `street`, `village`, `bluff`, or `LAT,LON`). W A S D to move, the mouse
or the arrow keys to look, Shift to run, Space to jump, E to get in and out
of the car, V to change the camera.
