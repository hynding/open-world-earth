# 0038: Fences between gardens

Date: 2026-12-28. Status: accepted.

## Context

The map has under 800 walls, fences and hedges for 80,000 buildings, nearly all round schools and
other public ground. Houses stood on one lawn that ran from street to street.

## Decision

- The builder of the tiles puts a fence, a hedge or a wall between most houses that are
  neighbours (`built/gardens.rs`): a 1.8 m wooden fence for 62 in 100, a hedge for 18 and a wall
  for 20. Twelve in a hundred pairs have none. What a pair has is drawn from where they stand,
  so a rebuild makes the same.
- A line goes half way between the walls of two houses, along the street of one of them or
  square to it. It ends where the next garden begins.
- Front gardens stay open, as they are in Santa Monica: nothing stands before the front of
  either house. Nothing stands on a road, a path, a pool or by a wall either.
- A building of up to 80 m² by a larger one is its garage, and has no garden of its own.
  Buildings over 450 m² have none.

These lines are made up. No parcel map is used: the free one of the county has terms of its own,
which nobody has looked at.

## Consequences

- There are about 32,700 more pieces of barrier, and the built tiles are 5 % larger. The format
  does not change.
- People can climb over them, and cars break wooden fences, as with those of the map.
