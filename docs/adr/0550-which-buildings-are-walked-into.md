# 0550: Which buildings are walked into comes from what the map says they are

Status: accepted. Uses open-world 0750.

## Context

Overture has thousands of places in the region that are no shops: dentists, lawyers, churches,
schools. Some buildings carry a class of their own. Both say what a building could be inside.

## Decision

- **A building claims one use, in this order**: a shop, what the class of the building says, then
  the categories of the places in or within 4 m of it, with offices last because nearly every
  building has one.
- **Homes stay shut.** A dentist listed in a house or in flats opens no door there.
- **The size of the room is the largest of eight that fits**: the ground may rise by at most 1.05 m
  under it, so that nobody walks through a hill. A building under 90 m² or with walls under 3.6 m
  is left alone.
- **Churches only, of all houses of worship.** Pews, an altar and coloured windows would be wrong in
  a synagogue, a mosque or a temple, so those stay shut until they have rooms of their own.
- **Names are invented by the game.** The names of real practices and congregations stay out of the
  tiles.

## Consequences

- About 930 buildings of the region open. `earth-pipeline build ... --only built` says how many.
- The layout of tiles is unchanged, so old tiles still load; they have no halls.
- A hall may take the place of what is really on another floor of the building.
