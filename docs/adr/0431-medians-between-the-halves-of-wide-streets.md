# 0431: Medians between the halves of wide streets

Status: accepted
Date: 2026-12-30

## Context

The source has a wide street as two roads for one way each and nothing between them. San Vicente
Boulevard is known for the trees on its median.

## Decision

- From every place on a main road for one way the pipeline looks straight left for one that runs the
  other way. Where 3.5 m to 28 m are free between their edges, that is grass, in pieces of 10 m.
- There is none where another road or a path crosses, where something is built, or where cars
  park between the halves.
- Where it is wider than 6 m a row of trees stands on it, 14 m from anything that crosses. The
  trees that line a street leave that side out.

## Consequences

- About 2,500 pieces, 25 km, in the region of Santa Monica and the Palisades.
- The source does not say what is between. Some medians here are of concrete in truth, and
  narrower ones are missing.
