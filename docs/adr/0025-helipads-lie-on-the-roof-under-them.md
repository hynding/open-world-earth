# 0025: Helipads lie on the roof under them

Date: 2026-12-25. Status: accepted. Builds on open-world 0098.

## Context

Los Angeles has a landing place on nearly every tall building, because the
fire code asked for one for forty years. The map has them as outlines or
points of the class `helipad`, and says neither what they lie on nor how high.

## Decision

- The pipeline takes the middle of each and puts it on the tallest building
  whose outline holds it, or on the ground where there is none.
- A roof with a landing place is flat, whatever shape was made up for it.
- Two within 13 m of each other are one: the source has some twice.
- It is stored with the street furniture of its tile, so the tile format stays
  at 6. Tiles made before this have none.

## Consequences

- 30 come out around Santa Monica and Westwood and over 40 downtown.
- All are drawn alike, with a ring and an H that reads from the south, not as
  they are painted in reality. Real ones downtown carry a number.
- `hospital-flight` lands on one. A gate step takes a helicopter up from
  beside the beach.
