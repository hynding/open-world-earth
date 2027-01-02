# 0650: Fire stations, the helicopter base and the harbour are the real ones

Date: 2026-12-30. Status: accepted. Follows 0510 and open-world 0850 to 0852.

## Context

The simulation asks a world where fire engines, ambulances, rescue helicopters and
rescue boats set out from.

## Decision

- **Fire stations**: twelve in and around Santa Monica and the Palisades, by number, at
  the places Overture Maps lists for them (release 2024-12-18.0). Which town or city runs
  one is not said, since what happens there is made up.
- **Helicopters** come from the direction of Van Nuys, where the city's fire helicopters
  are based. That place was written down from memory and matters only as a direction.
- **Boats** come from the direction of Marina del Rey.
- The places are in `places.rs` with the hospitals.

## Consequences

- Along the bluffs and the beach most help comes from Fire Station 1 or 69.
- Fire Station 2 has a low confidence in the source: it may be off by a street.

## Left out

The stations of the rest of Los Angeles: elsewhere help comes from the nearest one listed,
however far, and so from its side of the town.
