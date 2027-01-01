# 1060: Ways lead onto the piers

Date: 2026-12-31. Status: accepted.

## Context

Overture draws the street down to Santa Monica Pier as a line over the sand. The tiles laid it on
the ground, so it ran in under the deck. The only way up was a ladder. The two flights of steps from
the beach are not in the source at all.

## Decision

- **A street or path that meets a pier's edge is led onto it.** Its last stretch rises to the deck,
  no steeper than 1 in 2, and the part on the pier lies on the planks.
- **The region file names the steps from the beach**, `pier-steps LAT LON LAT LON`, top first and
  then foot. The pipeline has no other word of them. Two are named for Santa Monica Pier.
- **Outings on the pier have the deck's height**, so that the way leads up (core ADR 1260).
- **Rocks of tide pools slope at their feet** and stand closer together. They looked like pots that
  somebody had put down on the sand.

## Consequences

- Built and terrain tiles have to be made again; their formats do not change.
- Where the steps are is right to a few metres; their shape is not surveyed.
