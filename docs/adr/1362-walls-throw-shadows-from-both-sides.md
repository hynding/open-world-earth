# 1362: Walls and roofs throw shadows from both sides

Date: 2027-01-01. Status: accepted.

## Context

Walls are cut in pieces round their windows and doors. Between two pieces there are gaps thinner than a
point of the shadow picture, and the sun drew rows of dashes through them on the walls and floors of
large rooms. Only faces that look at the sun threw shadows, so nothing behind a gap stopped it.

## Decision

In the pass that draws shadows the material of walls and roofs draws both sides of each face. The inside
of a wall and the ceiling, a hand's breadth behind a gap, then stop what comes through.

## Consequences

Most of the dashes are gone, not all: some are left on one wall of a large hall when the sun stands low. No
mesh grows. The shadow pass fills more points, and its number of corners stays the same.
