# 0029: Streets are lined with trees

Date: 2026-12-27. Status: accepted.

## Context

The source knows few of the trees that stand in pavements, and the picture of the ground is
too coarse to show them. Santa Monica without its palms and figs did not look like itself.

## Decision

- The pipeline plants trees along both sides of four streets in five that have a pavement:
  tall palms and low ones mostly on the avenues, shade trees mostly on the side streets. All
  streets of a quarter that run the same way have the same kind.
- They keep clear of junctions, buildings, paths, bridges, lamps, poles and bus stops, and
  stand in the line of the lamps, where people do not walk.
- They are ordinary trees of a tile: they can be hit, felled and burnt, and need no change
  of the format. They are made up, as the windows are, and stand for no real tree.

## Consequences

- Built tiles are rebuilt with `--only built`, and are about 4% larger.
- Where the source comes to know the real trees, those should take the place of these.
