# 0019: Bus stops, benches and the like from the map

Date: 2026-12-25. Status: accepted.

## Context

The core can stand small things where the map has them (open-world ADR 0055).
The pipeline already read the Overture infrastructure layer, for piers alone.

## Decision

Points of these classes go into the finest tiles: `bus_stop`, `bench`,
`waste_basket`, `post_box`, `drinking_water` and `bicycle_parking`. A bus stop
has a shelter only where its `source_tags` say `shelter=yes`. Heights are those
of the ground, or of a pier's deck.

## Consequences

- Santa Monica and the Palisades have 1,359, of which 1,330 are drawn; the rest
  fall inside a building or on one another. 821 are bus stops. None there is
  tagged with a shelter.
- This release has no `traffic_signals`, `stop`, `street_lamp`,
  `fire_hydrant` or `parking_meter`, so those are still worked out or made up.
- It also has 438 power poles and 41 power lines, gates, bollards, walls and
  fences, which are not used yet.
