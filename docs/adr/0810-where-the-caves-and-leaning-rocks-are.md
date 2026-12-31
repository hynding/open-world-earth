# 0810: Where the caves and leaning rocks are

Date: 2026-12-31. Status: accepted.

## Context

The terrain tile can hold caves, arches and rocks that lean over (open-world decision 1010). None
of our sources has their shapes: heights every ten metres do not show them, and the map has only
the names of a few, such as Skull Rock and Cathedral Rocks.

## Decision

- The region file says where they are. `crag` and `cave` lines stand at the places that the map
  gives for named rocks. A `cave` is dug where the slope near its place is steepest.
- `sea-arch` and `sea-cave` lines stand in shallow water off the western shore. Theirs are places
  we chose.
- `rocks-by-trails 600` puts a cave or a leaning rock beside the trails of the hills, about one of
  each for every 600 m, away from roads and buildings. A cave goes only where the slope covers it.
- All their shapes are ours. Only the names' places come from the map.

## Consequences

- `--only terrain` has to be run for them to appear. Tiles without any are the same as before.
- The hills have more caves than the real ones do, so that a walker meets some.
- The floor of the sea that we model is not measured, so the depth in the arch is not real either.
