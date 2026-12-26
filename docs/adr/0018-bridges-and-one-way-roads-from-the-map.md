# 0018: Bridges and one-way roads from the map

Date: 2026-12-25. Status: accepted.

## Context

The built tiles laid every road on the bare ground, so a street over the I-10
went down to the freeway and up again. The core can now say which stretches of
a road are bridges and which roads go one way (open-world ADR 0054).

## Decision

**Where a bridge is** comes from `road_flags` of the Overture segment, as
shares of its length. The survey of bare ground has no decks in it, so the
height is worked out:

- An end that meets an ordinary road is at the height of the ground there.
- Where only bridges meet, the height is what evens out the slopes, so a
  viaduct in many segments is one deck.
- Between its ends a deck is straight, and never under the ground.
- The map often ends a bridge part of the way down a bank. Where the ground
  rises outwards at both ends, the bridge is made longer until it stops
  rising, by at most 20 m and no further than the next point of the road,
  where another may join.

The deck of a pier stays as it was, one level.

**One-way roads** come from `access_restrictions` that deny everyone one
heading. A road closed forwards is turned round, so the tile's roads always
run the way their traffic goes.

**Widths**: one side of a divided main road was drawn as wide as a whole one.
It is now 9.9 m, three lanes, or 7 m for a smaller street. A ramp is 5 m.

**The height of the ground** is asked of a trait, `Heights`, so the tests lay
roads over a made-up cutting.

## Consequences

- Santa Monica and the Palisades have 321 stretches of bridge and 3,096
  one-way roads. Over the freeways most have 5 to 10 m under them.
- About 40 stretches still have less than 3.5 m under them. Some cross water
  or join the road they seem to cross; the others are where the survey
  smoothed the ground.
- `examples/bridge_check.rs` lists every bridge with its length, slope and the
  room under it.
- Railways on bridges stayed on the ground, because this release of the source
  has no flags for them. ADR 0023 takes them from the bridges themselves.
