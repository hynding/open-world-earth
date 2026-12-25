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

## Consequences

- Twelve stretches of the E Line between Santa Monica and Westwood are off the
  ground. They are 27 to 374 metres long.
- A bridge whose ends lie on two different segments of track is not found.
