# Phase 4 gate: Living world

Phase 4 is built in three stages. The gate in the roadmap reads: a player
goes from plane to freefall, wingsuit, parachute and sea in one unbroken run
and buys an item in a shop, a simulated 24-hour day runs with weather
changes and traffic, and a scripted scenario replays identically on the
headless server.

**The gate is not yet passed.** This page records each stage as it lands.
Stage 1 covers the first clause, less the shop.

## Stage 1: air, water and traversal gear

Run on 2026-12-19 with `ci/gate.sh play`, on a cloud machine with no
graphics card (software Vulkan, software WebGPU in Chromium) and no sound
device, against the tilesets of phase 3, with open-world pinned at c294f85.
The views of `ci/gate.sh desktop` and the server part were not repeated;
nothing they draw changed except the near plane while following a player.

### The same headless checks on both adapters

`ow_runtime::play::check::check_jump` plays the gate's run in one unbroken
session on a made-up coast: walk to the aeroplane, take off, climb, turn
out to sea, jump, fall, open the wingsuit, open the parachute, come down in
the sea, dive and come back up. `check_gear` plays the jetpack, the
motorcycle, the grappling line and the boat. Both also check what the
player is drawn as at each stage.

| | Null adapter | Rapier 0.36 |
| --- | --- | --- |
| Take-off run | 366 m | 366 m |
| Jumped from | 741 m over the sea | 741 m |
| Speed of the fall after 6 s | 39.0 m/s | 39.0 m/s |
| Wingsuit glide | 2.58 to 1 | 2.58 to 1 |
| Descent under the parachute | 3.8 m/s | 3.8 m/s |
| Came down | 1,646 m out to sea, unhurt | the same |
| Dived | to the sea floor, 4.2 m of water overhead | the same |
| Jetpack | up 8.1 m, level flight, down; 1.5% of the fuel | the same |
| Motorcycle | 36.0 m/s on the ground | the same |
| Grappling line | not run: the adapter has no walls to hook, and says so | hooked the house wall and lifted the player 0.96 m |
| Boat | 17.8 m/s, on the surface, will not let its driver off at speed | the same |
| Frames | 16,212 and 6,377 | 16,212 and 6,848 |

The numbers agree because the new craft and gear are pure maths that need
no physics adapter (open-world decision record 0012). The wingsuit glide is
measured against height lost plus the height its spent speed is worth,
because the suit is still slowing from the fall while it is measured.

### In the region, on the desktop

Each line is the client's own log. The steps of phase 3 (beach, village,
bluff, swim, drive) passed again with the same results.

| Evidence | What was done | Result |
| --- | --- | --- |
| `native-play-jetpack.jpg` | Jetpack on, up from the beach, then forward | on a jetpack; started 0.0 m above the ground |
| `native-play-ride.jpg` | Walked to the motorcycle on Wilshire, rode off | riding, 0.0 m above the ground |
| `native-play-boat.jpg` | Ran down the beach, swam out, took the boat | on foot, swimming, then boating |
| `native-play-fly.jpg` | Ran to the aeroplane at Santa Monica Airport, took off toward the sea | flying; wheels 1.2 m above the runway when boarded |
| `native-play-freefall.jpg` | Started 1,500 m over the beach | in freefall |
| `native-play-wingsuit.jpg` | The same, wingsuit opened | gliding |
| `native-play-parachute.jpg` | Started at 800 m, wingsuit then parachute | under a parachute |
| `native-play-fall-to-sea.jpg` | One unbroken fall from 1,500 m | in freefall, gliding from 1,029 m, under a parachute from 220 m, into the sea 2.2 km from the start, swimming |

### Faults the gate showed, and their fixes

- **The falling player was not drawn.** The near plane grows with the
  camera's height, and at 1,000 m it was 20 m away, beyond the player. It
  is now capped while the camera follows a player. The headless checks now
  also assert what the player is drawn as, though this fault was in the
  camera, which only a capture shows.
- **The boat was moored in a different place from run to run**, depending
  on which tiles had loaded when the server looked, and a scripted swimmer
  missed it. The search now waits for the ground it has not seen.
- **"Press E to get out" showed at speed**, when it cannot be done (owed
  from phase 3). The prompt is now shown only when slow enough.

### What was not shown

- **The whole run from the aeroplane in the real region.** The take-off is
  shown at the airport and the fall from a start in the air; the two are
  joined only in the headless check. A scripted flight to jump height over
  the sea is about 3,600 frames of software rendering, and is left for the
  phase gate.
- **A landing.** The aeroplane takes off and is wrecked by a hard or
  crooked landing in the unit tests; no scripted player lands one.
- **Craft are not solid.** The aeroplane, the boat and the motorcycle
  follow the ground and the sea but pass through buildings and each other.
- **No wind**, so the parachute and the wings fly through still air until
  weather arrives in stage 3. The swing on the grappling line ignores walls
  between the player and the hook. The aeroplane burns no fuel.
- **No sounds** for any of the new gear.
- **The grappling line in the real region**: shown only against the house
  of the headless check.
- **The feel of the controls and the frame rate**, as in every phase so
  far: the machine has no graphics card.
- Still owed from phase 3: a sweep of the whole region on foot and by car,
  a real building stopping a walker in a capture, far place names showing
  through buildings, and balls on roads looking half sunk.
