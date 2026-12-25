# 0024: The map says which tracks trams run on, and which way

Date: 2026-12-25. Status: accepted.

## Context

Trams (open-world 0097) need to know which tracks are theirs, which way they
go along each, where they stop, and what people get on from. The Overture
release used has places where trains stop, each a point on the track itself,
and the outlines of platforms, both among its infrastructure. It has nothing
of which way a track is used.

## Decision

- Tracks are put in lines: one goes on into the next where neither has a
  straighter way to go on. A line with a stop on it is one that trams run on.
  Everything else, crossovers and sidings among it, is left as it was.
- Stops of underground trains and of trains to other cities are not counted.
- Trams keep right, so the track for the other way is on the left. A line
  that has more of the others on its right is turned round. With no other
  beside it, or as many on each side, it stays as the map has it, which is
  mostly the way the trams go.
- The tracks of such a line are marked one way, and a `TramStop` stands on
  the track at each stop, at the height of the rails.
- A platform near such a track is a deck one metre above it, as high as the
  floor of a tram. Where the map has it nearer than 1.42 m to the middle of
  the track it is moved back. Beside a viaduct it stands on piles.
- Steps go down to the ground from each end of a platform, along the track,
  unless a road, a building or a track is in the way. The map has stairs only
  as footpaths, and few of them. A roof on posts stands over the middle.

## Consequences

- Santa Monica and the Westside get 9 stops and 6 platforms on the E Line.
- Where the map has a track in a tunnel there is none, so trams come in and
  leave where a tunnel begins.
- Steps are flat-topped blocks, each 25 cm higher than the last, so that a
  viaduct's platform has some 25 at each end. All platforms in Santa Monica,
  the Westside and downtown got theirs at both ends.
