# 0020: Walls, fences and power lines from the map

Date: 2026-12-25. Status: accepted.

## Context

The core can stand barriers, poles and wires (open-world ADR 0057). The
Overture infrastructure layer has them as lines and points. Its lines run
straight through gates, and some lie a metre or two out, along a road's edge.

## Decision

- Lines and outlines of class `wall`, `retaining_wall`, `fence`, `hedge` and
  `guard_rail` go into the finest tiles, with the `height` tag where it is a
  plain number of metres.
- They are cut 0.4 m clear of every road's edge, 1.3 m clear of a path's
  middle and 1.8 m either side of a gate or entrance. A piece under 1 m is
  dropped.
- What goes all round something with no gate on the map gets an opening in
  the middle of each of its four sides. The rides on the pier are fenced
  like that, and nobody could reach the big wheel.
- One within 2 m of a pier's deck stands on the deck, and none goes up or down
  steeper than 45 degrees: it is broken there. A fence on a deck is 1.1 m high
  where the map does not say.
- `power_pole` and `power_tower` points stand unless in a road or a building.
- `power_line` and `minor_line` hang from the pole nearest each corner, and a
  corner without one gets a tower from 100,000 volts up, else a timber pole.
- The map has ten times as many poles as wires. A timber pole that no line
  comes to is wired to at most two others, nearest first, 12 to 65 m away and
  more than a right angle apart. This is a guess, and reads as a row of poles.

## Consequences

- Santa Monica and the Palisades have 695 pieces of barrier (30 km), 520 poles
  and towers and 514 spans of wire. Two poles hold nothing.
- `barrier_check` in the pipeline's examples prints these from the tiles.
