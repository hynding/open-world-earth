# 0590: The desktop game and the server are timed as they are played

Status: accepted.

## Context

`--timings` with `--headless` ran frames as fast as they came and made the tiles of the map inside
them. That times the work of a tile together with the frame it is in, which no player meets: with a
window the tiles are made on other threads. And a server that others join could not say what took
long at all.

## Decision

- **`--real-time` with `--headless`** runs the desktop game without a window at 60 frames a second,
  with tiles made beside the frames as with one. What it draws goes nowhere, so it times all but
  the drawing.
- **`--timings` on `earth-server --listen`** prints the same table when the server stops.
- **The table says when the longest of each was**, in seconds from the start, which tells what comes
  with loading from what comes in the middle of play.
- **A mesh of triangles on a static body has no density in Rapier.** It is never asked what a
  street weighs, and to work it out held up a tick for up to 26 ms.

## Consequences

- `body_mass` of a static body made of a mesh says 0 kg, as the port now allows (open-world 0790).
- Without `--real-time` a headless run is as it was, and the same twice over.
