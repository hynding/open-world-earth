# 0034: Car parks and the airfield come from the infrastructure layer

Date: 2026-12-27. Status: accepted.

## Context

Overture's infrastructure layer has car parks and aprons as outlines, and runways and taxiways
as lines without a width. open-world 0264 gives them a place in the built tiles.

## Decision

- A car park is kept if it is on open ground of its own: not underground, in a building, on a
  roof or a deck, along a street or unpaved, and not a second copy or a part of a larger one.
- The runway is made 45 m wide, as that of Santa Monica Airport is, and a taxiway 11 m. Both are
  cut into parts of 180 m, each in the tile that its middle is in.
- No made-up tree is planted in any of them.

## Consequences

- The region has 684 car parks of the source's 840. Built tiles need `--only built` again.
- Another airport with a wider runway needs its width from another source.
