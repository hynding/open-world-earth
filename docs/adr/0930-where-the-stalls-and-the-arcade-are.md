# 0930: Where the stalls and the arcade on the pier are

Date: 2026-12-31. Status: accepted.

## Context

open-world has stalls and arcade machines to play at (its decisions 1130 and 1131), and asks a
landmark where they stand. The map has the outlines of the buildings on Santa Monica Pier but does
not say which of them is the arcade, and has no stalls.

## Decision

- **The arcade takes the place of three small buildings in a row** beside the roadway of the pier,
  about where the real one is, with their outline: 26 by 7 metres. It has two doorways on its long
  side and one towards the roadway, 19 machines and a counter that takes tickets for prizes.
- **Three stalls stand across from it**, before the wall of the next building and clear of its
  door, with the way along the pier between.
- Their look is ours, and the signs say only what a place is: "ARCADE" and "PRIZES".
- `--play stalls` and `--play arcade` start before them.

## Consequences

- The blocks of those three buildings are gone. None of them had a door.
- The stalls are of wood and can be broken. The arcade cannot, like the carousel's building.
