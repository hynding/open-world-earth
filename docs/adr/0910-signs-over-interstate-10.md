# 0910: Four sign bridges stand over Interstate 10

Date: 2026-12-31. Status: accepted.

## Context

Interstate 10 ran through the town without a sign. The core puts up speed limits (core ADR 1112), but
says nothing about places: what is written over a freeway belongs to this repository.

## Decision

- `earth-landmarks` has four sign bridges, made and broken like its other landmarks: before Cloverfield
  Boulevard, Lincoln Boulevard, 20th Street and Centinela Avenue, each over one roadway.
- Each has two green signs: the freeway, its direction and where it leads, and the exit with how far it is by the map.
- Exit numbers are left out, since no source for them was at hand.
- They stand where the roadway of the map tiles has room for their legs. They are not measured from
  the real ones.

## Consequences

- A car can run into a leg.
- If the map tiles are built from a newer map in which the roadways have moved, their places in `SITES`
  have to be looked at again.
