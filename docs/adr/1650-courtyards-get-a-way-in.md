# 1650: Courtyards come from the map and most get a way in

Date: 2027-01-02. Status: accepted. The shapes are open-world 1850 to 1852.

## Decision

- Holes in the outlines of buildings are courts from 12 square metres on. Smaller ones are shafts
  for light and stay filled.
- Where a footpath or drive of the map leads through the building into a court, the building is
  open there. The map has only six such ways in this region.
- The courts of flats, schools, offices and other buildings that are no houses get a passage of our
  own guess from the nearest street that is seen from its mouth, with a path, when the court is
  40 square metres or more. Those of houses stay shut, open to the sky.
- Courts have slabs unless the map has a sports ground there, and the larger ones a tree, benches
  and a flower box. These are our estimate too.
- Ways of the class `steps` are steps, 524 pieces here.
- Houses are settled on stilts once all else is in their tile.

## Consequences

- 1,215 courts, 672 with a way in, and 620 houses on stilts, 458 of them with a deck.
- Built tiles must be made again, `--only built`. Terrain stays.
- As many doors, halls and shops lead into rooms as before; 6 of 1,363 blocks of flats lost their
  halls to a passage.
