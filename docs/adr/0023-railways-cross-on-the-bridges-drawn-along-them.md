# 0023: Railways cross on the bridges drawn along them

Date: 2026-12-25. Status: accepted.

## Context

The transport segments of this Overture release say which stretches of a road
are on a bridge, and nothing of the kind for railways. The E Line lay on the
ground under its own viaducts.

## Decision

- The infrastructure collection draws each bridge as a line of its own, with
  the source's tags. Those tagged `railway` begin and end on the track.
- A stretch of track between two such ends is a bridge, and its deck is worked
  out as a road's is (ADR 0018).
- An end counts for a track it is within 1 metre of, so that the two tracks of
  a line, about 4 metres apart, are not taken for each other.
- The map ends such a bridge where its deck does, and the survey of the bare
  ground has none of the banks and walls the track climbs on. A deck that is
  not 5.8 metres over every road it crosses is lifted until it is, and gets a
  ramp of one in twenty at each end, down before the next road the track
  crosses on the ground. If that road is too near for a ramp of one in ten,
  the deck goes on over it too.
- The pieces the map has a track in are made one first, so that a ramp runs on
  from one to the next. Where three meet, at a set of points, they stay apart.

## Consequences

- The E Line passes over every street that its viaducts cross between Santa
  Monica and Westwood with room for a lorry, and over footpaths, which the
  ramps may cross, with 4 metres or more.
- The ramps are built as decks on columns, where some are banks in the city.
- Where a set of points is close to a bridge there is no room for the ramp,
  and it is steeper than a train could climb. Downtown has three such places.
- A bridge whose ends lie on two different segments of track is not found.
