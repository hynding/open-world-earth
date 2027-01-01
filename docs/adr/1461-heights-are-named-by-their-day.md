# 1461: Files of heights are named by their day, from before the fire

Date: 2027-01-01. Status: accepted. Corrects 0004 and 1340.

## Context

In the hills a quarter of the ground was more than 2 m out of the laser survey of 2023. The file of
heights was taken from the folder `current`, which the USGS fills anew when it has newer surveys.
It did so on 16 September 2025 for the square that holds the Palisades, with a survey flown on 21
and 22 January 2025, two weeks after the fire had begun. So the ground was that of after the fire,
against the rule that the Palisades are shown as they were before it, and nothing noticed because
heights had no date.

## Decision

- A tile of `elevation usgs-3dep-13` may name its edition: `n35w119@2024-02-07`. It is read from the
  folder of earlier editions, whose files do not change. The regions that ship name one for each.
- `snapshot-before` holds for dated heights, and for the sea floor, as it does for pictures, the map
  and the survey. Heights without a day are still allowed, for a region that somebody begins with
  the tool; the manifest then says nothing of when they are from. A test holds the regions that ship
  to naming it.
- Downtown Los Angeles is built from the same laser survey as Santa Monica, with limits of its own.
- A low walk over sand that the map calls a bridge lies on the ground if its deck is nowhere more
  than 0.6 m above it, where 0.3 m was asked. The sand is more uneven in this edition, and a deck
  stood across the beach path.

## Left out

- The laser survey for greater Los Angeles. It covers the region, but at 1.5 m it is 4.5 thousand
  million squares: some 80 GB to fetch and 22 GB to hold, and the pipeline holds a survey whole. It
  has to be read and used a piece at a time first. That region has the dated heights and the
  measured sea floor.

## Consequences

- Of Santa Monica's ground 1.7 in 100 is more than 2 m out, where 24.8 was, and half is within
  0.22 m, where 0.80 m was. `at-most ground-out` is 0.03 now, where it was 0.30.
- Downtown, 1.9 in 100 tops of buildings are more than 2 m out, where 24.2 were, and about 1 in
  100 roofs has the wrong shape, where 40 had.
- The challenge `higher-ground` climbs the bluff some metres farther south.
- Terrain and built tiles of all three regions must be made again. Roads and houses stand on the
  new ground, as they do on any.
- Creeks, pools and yards are worked out quickly enough for a city again: greater Los Angeles had
  not been built since they came, and no longer finished in an hour.
