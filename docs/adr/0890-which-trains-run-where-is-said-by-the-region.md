# 0890: The region file says which trains run on which railway

Date: 2026-12-31. Status: accepted.

## Context

Overture gives every railway as a line with a name, or none. It says nothing of what runs on it,
of tracks that are still planned, or of those under the ground, and it draws planned lines like
the others.

## Decision

- A region file has lines `trains-on NAME: passengers`, `freight` or `none`, and `no-track NAME`.
  The first whose words are in a railway's name counts. A track with no name belongs to
  the line whose parts it joins, or to the passenger trains if they stop on it, and is a siding
  otherwise.
- `no-track` leaves out what could not be seen on the date the map shows: planned lines such as
  California High Speed Rail and Link Union Station, and the B and D Lines, which are under the
  ground there.
- Tracks are kept with every point where one meets another, so that trains find the points, and
  as they are on the map: no gap is closed and no line is drawn that is not there.
- The survey is of the bare ground, and the map does not always say that a railway is on a bridge.
  Where a track of trains would go down and up more steeply than 3 in 100 it is put on a bridge
  between the two sides, and where it would climb more steeply than 5 in 100 it gets a ramp. Lines
  that trains do not run on, such as Angels Flight, stay as they are.
- Stops for trains, platforms and the gates of level crossings come from the same data. A gate is
  put on either side wherever a road for cars crosses such a line on the level.
- The names of the stations are in `transit::TRAIN_STATIONS`.

## Consequences

- Around Santa Monica and the Palisades the map has no main line: only the E Line, whose trams can
  be ridden and driven, and the Getty Center Tram. Trains are downtown and in greater Los Angeles.
- The Regional Connector and the underground part of the K Line are not told apart from the rest
  of their lines, and are left as they were.
- The people mover at the airport and the Foothill extension are left as they were too.
