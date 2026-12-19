# Phase 4 gate: Living world

Phase 4 is built in three stages. The gate in the roadmap reads: a player
goes from plane to freefall, wingsuit, parachute and sea in one unbroken run
and buys an item in a shop, a simulated 24-hour day runs with weather
changes and traffic, and a scripted scenario replays identically on the
headless server.

**The gate is passed** as of 2026-12-19, on software rendering, with the
things listed under "What was not shown" in each stage still owed. Stage 1
covers the first clause, less the shop. Stage 2 adds the shop. Stage 3
adds the day, the weather, the traffic and the replay, and its last
section sets the gate's clauses against the evidence.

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

## Stage 2: people, shops, belongings and finding the way

Run on 2026-12-19 with the whole of `ci/gate.sh`, on the same machine,
with open-world pinned at 541e60d. The built tiles were rebuilt with
places in them (format version 2): 2,236 shops with a door, out of 3,824
places in the region that sell something (decision record 0008).

### The headless check on both adapters

`ow_runtime::play::check::check_town` plays one session in a made-up town:
the player stops someone on the street and asks the way, walks in through
a shop's door, buys a bottle of water at the counter, drinks it and gets
stamina back, and walks out again. Two short sessions follow: one at
night, when the shop is closed, and one without the starting gear, where
the jetpack does not start. It passes on the null adapter in open-world and on Rapier
here (`a_player_asks_the_way_walks_into_a_shop_and_buys_water_on_rapier`),
where the walk goes in through the doorway and over the shop's floor, not
through a wall.

### In the region, on the desktop

| Evidence | What was done | Result |
| --- | --- | --- |
| `native-play-shop.jpg` | Started outside a general store on the Third Street Promenade, walked in through its door, pressed E at the counter and 1 for the first line | "a player bought a beach towel for $22.90 at Salt Tide Trading Post and has $227.10 left"; 285 shops and 49 people set up around the player |
| `native-play-find.jpg` | Turned round, pressed T, typed "cafe" and Enter | "the way to Harbor Lantern Cafe: 80 m, about 1 min on foot", with the route drawn on the ground and on the map |

Every earlier desktop step passed again in the same run: the eight views,
the map, and the fourteen play steps of phase 3 and stage 1, the unbroken
fall to the sea among them. The server half's log now reaches the client's
log, and a warning in it fails a step.

The browser client drew its four views and put a player on the beach
within 177 MB of its 288 MB of tile memory, and the dedicated server kept
its tick rate.

### What was not shown

- **One shop to a building.** A building with several businesses has the
  first one only, so 1,588 places have no door.
- **A shop is a bare room**: a floor at the height of its door, a counter
  and a keeper, with no light of its own, no shelves and no ceiling. The
  camera goes through its walls, as the first picture shows.
- **People on the street have no bodies** and no plans for their day: they
  walk the pavements, stop for what is in their way, and can be walked
  through. Talking to one is shown only in the headless check.
- **Nothing can be sold back**, and there is one till: no panel for
  selling.
- **Shop names and place names show through walls**, as the second
  picture shows.
- **The shop names are invented** and no real business is named
  (decision record 0008); the label on the data still needs Steve's word.
- Everything owed from stage 1 is still owed.

## Stage 3: weather, traffic, wildlife, scripts and replays

Run on 2026-12-19 with `ci/gate.sh living`, on the same machine, with
open-world pinned at e804f4b for this stage's commit (3979609). The run
recorded here was made from the checkout one commit on (e55c003, pinned
at dc2028a), which changes nothing this part of the gate exercises.
Scripts run on Rhai in a new adapter crate, `earth-script-rhai`
(decision record 0009).

### The headless checks on both adapters

`check_day` runs a whole day in the made-up town with weather, people,
traffic and wildlife, and `check_replay` records the storm scenario and
plays it back. Both pass on the null adapter in open-world. Here the day
passes on Rapier (`a_day_passes_with_weather_people_and_traffic_on_rapier`)
and the replay on Rapier with Rhai, in the tests of `earth-script-rhai`
and `earth-composition`.

### In the region

| Evidence | What was done | Result |
| --- | --- | --- |
| `native-play-rain.jpg`, `native-play-clear.jpg` | Stood on 4th Street at 17:26 on 5 February 2024, once with that day's weather from seed 2024 and once with the weather held clear | "rain, 13 °C, wind 7 m/s from the south"; the frame's brightness is 0.59 in the rain against 0.69 in the dry; 43 cars on the roads around the player |
| `native-play-storm.jpg`, `storm-run.owrp` | Played `scenarios/storm-run.scenario` with the clock at sixty times real time: its script sets the hour, breaks a storm after twelve seconds and pays the player as each step ends. The session was recorded | "script: the storm breaks", "the weather turns at 15:11: a storm, 19 °C, wind 14 m/s from the south", money $250 then $260 then $270; a recording of 100,317 bytes |
| the gate's log | `earth-server --replay` played the recording back with no client and no drawing | 2,700 ticks played and 45 digests of the world compared: "the replay matched the recording" |
| `native-play-plane-to-sea.jpg` | One run of 4,300 frames from Santa Monica Airport: walked to the aeroplane, took off, flew out over the bay, jumped, fell, opened the wingsuit, then the parachute, came down in the sea and dived | on foot, flying, in freefall at 1,254 m, gliding at 1,221 m, under a parachute at 455 m, falling, diving, swimming, in that order with nothing between |
| the gate's log | `earth-server --day` ran 5 February 2024 on the region's tiles on Rapier, 21,600 frames | Weather went partly cloudy, overcast, rain, partly cloudy, with rain from 15:00 at up to 2.3 mm/h. People out: 0 at midnight, 17 at 13:00, 5 at 23:00. Cars: 0 at midnight, 26 at 18:00, 26,968 m driven. Crows from 06:00 to 19:00 |

### Faults the gate showed, and their fixes

- **Rain was brighter than a clear sky.** The first rain picture was
  lighter than the dry one, because overcast light was added to the sun
  and not put in its place. Fixed in open-world (e804f4b); the gate now
  compares the two frames' brightness and fails if rain is not darker.
- **The gate stopped without a word.** The step from the aeroplane to
  the sea was given 25 minutes; on a machine shared with other builds
  it needed more, `timeout` ended it, and the script exited with no
  line saying why. The limit is now `GATE_PATIENCE_SECONDS` (an hour
  unless set) and the gate says when it stops a client. Alone on the
  machine the step takes about 38 minutes.

### What was not shown

- **Rain and cloud are not drawn.** The light dims and the HUD says
  what the weather is; nothing falls and the sky has no clouds.
- **The sea is flat** in every weather.
- **Cars do not give way.** They keep to their lanes and their speed and
  stop for what is in front, but ignore crossings and lights, do not
  overtake or park, and came within 0.5 m of each other on the real
  streets.
- **Shopkeepers stand at their counters all night**; only the door
  closes.
- **Animals have no bodies** and nothing can touch them. Only crows
  were seen on this day; dolphins and the other birds are in the
  headless checks alone.
- **A replay is exact only** with the same build, the same physics
  adapter and the same tiles. The recording carries no mark of which
  those were, so playing it against others is reported as a mismatch
  and not as the wrong file.
- **No scripts in the browser**: Rhai runs on the server half, and the
  browser client plays free play only.
- **Weather is one sample** for the whole region, taken where the first
  player stands.
- Everything owed from stages 1 and 2 is still owed.

## The phase 4 gate

| Clause | Evidence |
| --- | --- |
| Plane to freefall, wingsuit, parachute and sea in one unbroken run | `native-play-plane-to-sea.jpg` and the ordered states in its log (stage 3); the same on both adapters headless (stage 1) |
| Buys an item in a shop | `native-play-shop.jpg` (stage 2) |
| A simulated 24-hour day runs with weather changes and traffic | The day on the server: four changes of weather, up to 26 cars (stage 3) |
| A scripted scenario replays identically on the headless server | 45 digests over 2,700 ticks matched (stage 3) |

All of it was drawn by a software renderer. Frame rate on a real
graphics card and the feel of the controls are still unmeasured.

