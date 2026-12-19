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
