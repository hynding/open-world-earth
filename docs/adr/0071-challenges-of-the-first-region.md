# 0071: Challenges of the first region, and how they are proven

Date: 2026-12-25. Status: accepted. Builds on open-world 0110 and 0111.

## Context

The scenarios here were what-ifs to watch. The plan asks for challenges that
use what the world already has. One that is written from a map can turn out to
be impossible: a wall stands in the way, the water is too shallow for a boat,
the traffic pushes the car away before anyone gets in.

## Decision

- **Six timed challenges ship**: `pier-triathlon`, `pier-slalom`,
  `sand-landing`, `coast-drive`, `gift-run` and `higher-ground`. Each has a
  start, a time limit and three medals.
- **`earth-server --attempt NAME`** has the automatic player of open-world
  play one on the real map with no window, about twenty times as fast as real
  time, and says how long each step took. `--record` keeps the session.
- **Medals are set from that.** Gold is five hundredths over the automatic
  player's time, silver three tenths and bronze seven tenths. It runs straight
  and drives with care, so a good player can beat gold.
- **`ci/scenarios.sh`** has it win gold in every one of them and plays the
  drive back on the other physics engine. The gate runs it.
- **A replay says which of three things happened** (open-world 0111). It fails
  when it differs on the build that made it, or leaves the course. A recording
  is played on the engine it names unless `--physics` says otherwise.
- **A build is named** by its git revision, with a plus when work was not
  committed as it was compiled, its target and its profile.

## Consequences

- Moving a street, a tree or a wall in the tiles can make a challenge
  impossible, and the script then says which and where the player stood.
- The drive has less traffic than usual and ends short of the pier, where the
  automatic player ran into the side of an underpass.
- A seventh, `hospital-flight`, came with the helicopters: from the beach to a
  landing place on a hospital's roof in Westwood. The automatic player flies
  it at 150 m above the ground, so whoever dares to go lower beats gold.
- `higher-ground` is a storm surge that never was. Nothing here is a fire: that
  waits for Steve's word.
- Work changed after the revision was noted is not always seen, so two builds
  made from a dirty tree can share a name.
