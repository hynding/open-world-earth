# 0044. Rocks cast shadows, and tide pools are laid by the region

Date: 2026-12-31. Status: accepted.

## Decision

- **Rocks, cave roofs and the ground cast shadows**: the material of the ground no longer refuses
  to. It is dark in a cave by day.
- **`tide-pools LAT LON COUNT REACH`** in a region file lays so many tide pools within so many
  metres of a place, where the beach is between the tides (open-world 0356). Santa Monica and the
  Palisades have two such places, below Castellammare and by the Getty Villa.
- **No strip of grass lies between two tracks**: the middle of a street that trams run in is bare.

## Consequences

- Terrain tiles and built tiles have to be made anew. Their numbers stay.
