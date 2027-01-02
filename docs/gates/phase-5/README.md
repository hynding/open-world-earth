# Phase 5 gate: Destruction

The gate in the roadmap reads: damage survives a tile unloading and
reloading, and a save and load.

Phase 5 is built in stages. **Stage 1 meets the gate as written**, for
trees and for the walls of buildings. The phase is not finished: knock-downs,
the conflict system, activities and the rest of its list are still to come,
and this page records each stage as it lands.

## Stage 1: damage, fire and saved games

Run on 2026-12-19 with `ci/gate.sh damage`, on a cloud machine with no
graphics card (software Vulkan) and no sound device, against the tilesets
of phase 4 stage 2, with open-world pinned at dc2028a. `ci/check.sh` passed
on the same tree. The design is decision record 0015 in open-world.

### The headless checks on both adapters

Each passes on the null adapter in open-world and on Rapier here.

| Check | What it does | On Rapier |
| --- | --- | --- |
| `check_damage` | A car fells a young tree. The check drives on until the tree's tile has been dropped, backs up until it has been read again, saves, and carries on from the save in a new session. The damage must be the same at every step for the server and for the player, and the car must be found where it was left, as damaged as it was | `a_felled_tree_stays_down_through_a_dropped_tile_and_a_save_on_rapier` |
| `check_fire` | A grove is lit on a dry wind and burns from crown to crown; a tree standing apart is spared; the same session burns the same way twice; someone standing close loses health; a storm puts a fire out | `a_grove_burns_on_a_dry_wind_and_a_storm_puts_a_fire_out_on_rapier` |
| `check_crash` | A car crashes through a row of trees, is damaged and hurts its driver, is looked over, mended for money and driven away | `a_car_crashed_through_trees_is_damaged_and_mended_on_rapier` |
| `check_breach` | A car at speed knocks a hole in the wall of a timber cabin; the hole is told to the player, leaves rubble and is still there after a save and a load | `a_car_knocks_a_hole_in_a_timber_wall_and_is_stopped_by_it_on_rapier` |

The first of these is the gate: the tile really is dropped and read again
between the blow and the save.

### In the region, on the desktop

| Evidence | What was done | Result |
| --- | --- | --- |
| `native-play-fell.jpg` | Started in Ocean Park, got into the car, drove 137 m at a young tree, braked, backed up and got out; the game was saved on the way out (`--save`) | "a car at 26 m/s brought down a 7 m tree"; the car kept 87% of its strength; "1 things in the world are not as built; 1 tiles drawn again"; a save of 156 bytes. The crown and lengths of trunk lie on the grass ahead |
| `native-play-fell-again.jpg` | A new run carried on from that save (`--load`) | "carrying on from a save: 1 things in the world are not as built"; nobody struck the tree; the player has the health they saved with (85%) and the car stands where it was left |
| `native-play-breach.jpg` | Started 125 m from a low pitched-roof shop by the beach and drove at its wall | "a car at 27 m/s broke through the timber wall of a building"; the hole opens into the shop's room, the section lies as rubble in front of it, and the car is wrecked |
| `native-play-crash.jpg` | Drove into a wall in town | "a car at 19 m/s struck the wall of a building, which held"; the car lost 25 m/s and all of its strength |

### What was not shown

- **Fire is shown only in the headless checks.** There is no drawn step
  and no fire scenario. A fire is started only by a scenario's script or
  a check; nothing in free play starts one. The Palisades fire scenario
  has not been made and will be made only on Steve's explicit request.
- **A tile dropped and read again is shown only in the headless check**,
  on a made-up coast. In the region the gate shows the save and the load.
- **A hole in a wall cannot be gone through or mended**, is the same size
  whatever struck it, and the wall stays solid. Whether a building is
  timber or masonry is guessed from its height and roof, since the data
  does not say.
- **Buildings do not burn or fall, and street fittings do not break.**
  Only the player's car does damage or takes it: traffic, the motorcycle,
  boats and aircraft do not.
- **Loose pieces are not saved**: after the load the felled tree's crown
  and trunk are gone and only the stump is left, too small to make out in
  the second picture.
- **Saving and loading are options of the desktop client** (`--save`,
  `--load`), not a key or a menu in play, and the browser client has
  neither.
- **No flames, smoke, dust or sound** for any of it: a burning tree is
  drawn with a crown the colour of flame.
- A save does not say which build of the tiles it was made on.
- Everything owed from phase 4 is still owed.

## Stages 2 to 5: knock-downs, the law, an earthquake, a dog, a submersible, fishing, a bicycle and crashes in traffic

Run on 2026-12-19 with `ci/gate.sh damage` and `ci/gate.sh events`, on
the same machine and tilesets, with open-world pinned at 2c26b22.
`ci/check.sh` passed on the same tree. The designs are decision records
0016 to 0024 in open-world. The stage 1 steps were run again at this pin
and passed; its pictures here are from this run.

### The headless checks on both adapters

Each passes on the null adapter in open-world and on Rapier here
(`cargo test -p earth-physics-rapier on_rapier`: 18 passed).

| Check | What it does |
| --- | --- |
| `check_knock` | A car knocks someone down; they are thrown, lie, get up and walk back; people near run; the driver is fined |
| `check_law` | A push is seen, an officer sets out on foot, reaches the player and hands out the penalty; running makes it worse; it is forgotten in time |
| `check_sub` | A submersible is boarded afloat, dives, settles on the sea floor, uses air and comes up |
| `check_quake` | A strong earthquake brings walls down and throws people; a moderate one only frightens them; the same session shakes the same way twice; switched off, nothing happens |
| `check_pet` | A stray dog is made friends with, follows, waits at the water's edge and is told to stay |
| `check_fishing` | A cast from the shore, a wait that depends on the hour, a bite, a strike in time and one missed |
| `check_cycle` | A bicycle is mounted, pedalled, sprinted until the rider is winded, and coasts |
| `check_collide` | The player's car runs into a car in traffic: both slow, the struck car sits and drives on, or is a wreck and is towed; the law hears of it |
| `check_solid` | A walker comes up against people standing in the street and goes round; with the rule off, through |

### In the region, on the desktop

| Evidence | What was done | Result |
| --- | --- | --- |
| `native-play-knock.jpg` | Drove up Wilshire Boulevard at someone on the pavement edge, with no traffic | "a car at 18 m/s knocked someone down; 1 people ran; the driver was fined $75.00"; they came to rest 30 m on |
| `native-play-push.jpg` | Pushed a passer-by over, with the law set to answer at once (`law.sought_at=1`) | "an officer who set out 120 m away reached a player after 26 s; the penalty was $250.00" |
| `native-play-quake.jpg` | Ran `scenarios/what-if-earthquake.scenario` on the street and saved on the way out | Magnitude 6.7, 10 km down: the ground moved at up to 0.50 m/s for 16 s; of 1,030 buildings in reach 96 lost part of a wall; 116 wall sections came down; nobody lost their footing and 23 people ran |
| `native-play-quake-again.jpg` | A new run carried on from that save | "carrying on from a save: 96 things in the world are not as built"; the ground did not shake again |
| `native-play-dog.jpg` | Backed up to the stray behind the start, made friends and walked up the street | "a player made friends with a dog"; "the dog is now following" |
| `native-play-sub.jpg` | Started in the bay, swam 20 m to the moored submersible, got in and dived | "the submersible settled on the sea floor, 9 m down", then lifted off and drove on |
| `native-play-fish.jpg` | Walked down the sand at the beach start into the shallows, cast, waited and struck | "You landed a California corbina of 38 cm and let it go." |
| `native-play-cycle.jpg` | Backed up to the bicycle, got on and rode up the street, sprinting | Riding at 34 km/h with stamina falling (50% when the frame was taken) |
| `native-play-collide.jpg` | Drove up Wilshire Boulevard into the back of a car in traffic | "a car ran into a car in traffic at 19 m/s, which has 76% of its strength left and has stopped"; the player's car is at 67%, the driver at 64% health, and "Someone has called the police." |

### Faults the gate found

- Messages to the player were drawn below the bottom of the window when
  a prompt had two lines. The HUD now keeps them on screen.
- On Rapier the crash check struck a second car while backing off. The
  check now waits for every struck car, and the rule that a struck car
  is towed is unchanged.

### What was not shown

- **The officer walks through walls** to reach the player, and the push
  step sets the law to answer a first offence. As shipped a first push
  is only noted.
- **Only walls give way in an earthquake.** Nothing falls from shelves,
  no building comes down whole, roads and the ground do not crack, and
  cars drive on. In the earthquake picture a traffic car that stopped
  just behind the player is cut through by the camera and shows as a
  grey slab.
- **The dog** walks through walls and is mostly out of the frame in its
  picture. **The submersible** has no water drawn around it under the
  surface, so its picture looks like a craft in fog.
- **Saves do not hold** the dog's friendship, the submersible, a line
  in the water, a car stopped after a crash, or a penalty not yet paid.
- **No rod, line or fish is drawn**, and the angler in the picture is
  standing waist deep where the sand shelves.
- **The bicycle is drawn as a small motorcycle**, and it is ridden on
  the pavement in its picture because that is where it stands.
- **Traffic cars are struck but do not strike**: one does not run into
  the player or into another, and a struck car is not pushed along.
- People are solid to someone walking, not to each other or to cars
  below the speed that knocks them down.
- No sound for any of it, and nothing here was run in the browser.
- Everything owed from stage 1 and from phase 4 is still owed.

## Stage 6: surfing and a storm surge

Run as `ci/gate.sh events` on 2026-12-19 with open-world at 5bbc84e: all
eleven steps passed, the nine of stages 2 to 5 again and these two.

### The headless checks on both adapters

`check_surf` and `check_surge` pass on the null adapter in open-world and
on Rapier here (and, since phase 7, on Avian).

### In the region, on the desktop

| Step | What the log says | Picture |
| --- | --- | --- |
| `play-surf` | a player caught a wave in 1.7 m of water, its face 1.1 m tall; ends surfing at 18 km/h | [native-play-surf.jpg](native-play-surf.jpg) |
| `play-surge` | a storm surge began: the sea rises 3.0 m over 20 s, stands for 60 s and falls back over 180 s; the player ends swimming where the beach was | [native-play-surge.jpg](native-play-surge.jpg) |

### What was not shown

- **The wave is a flat grey slab** under the rider, and no board is
  drawn. The sea around it is still flat.
- **The surge is the sea drawn higher.** Nothing is carried by it, no
  building is damaged, and nothing is left wet or strewn when it falls
  back. In the picture the surfing prompt is on screen although the
  player is only swimming.
- Neither was run in the browser, and neither has sound.

## Gate statement

The roadmap's gate for phase 5 is that what is broken stays broken:
through a dropped tile, a save, and a session carried on. That holds for
felled trees, walls a car has been through and walls an earthquake
brought down, on both physics adapters and drawn on the desktop (stages
1 to 5). Activities and what-ifs planned for the phase are in and gated:
fishing, a bicycle, a dog, a submersible, surfing, an earthquake and a
storm surge.

Left out of the phase, and said so here rather than passed: strikes and
injury between people, a jointed body for someone knocked down,
buildings burning, street fittings that break, a save key and autosave
in play, a power cut, a pier to fish from, and volleyball. The brush
fire what-if is not built and waits for Steve's word. Everything under
"What was not shown" above is still owed.
