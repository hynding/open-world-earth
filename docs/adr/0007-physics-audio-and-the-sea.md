# 0007: Rapier, Kira, play in the clients and a modelled sea floor

Status: accepted, 2026-12-19.

## Context

Phase 3 of open-world (its decision record 0011) simulates a person and a
car on the server half through the physics port and plays sounds through
the audio port. This repository supplies the adapters, turns play on in
the clients, and has to give the sea something under it to swim in.

## Decision

- **`earth-physics-rapier` is the physics adapter**, and the only crate that
  names `rapier3d` (0.36). It keeps Rapier's world in 32-bit numbers
  measured from the port's movable origin, so it is accurate where the
  Earth's surface is, millions of metres from zero. Moving the origin
  shifts every body and refreshes the collision structures at once, so
  rays asked before the next step are right. Forces last one step, as the
  port says. Triangle meshes are built with Rapier's fix for inner edges,
  so a ball or a wheel does not catch on the seam between two flat
  triangles of ground. Height fields are refused: the core sends ground as
  triangle meshes. Results are not promised bit-identical across machines;
  phase 6 decides whether to pay for Rapier's deterministic build.
- **`earth-audio-kira` is the audio adapter**, and the only crate that names
  `kira` (0.12, with WAV and PCM decoding). A placed sound is made quieter
  with distance and moved left or right by the adapter itself, so every
  placed sound shares the main mixer track and there is no per-sound
  track to run out of. There is no Doppler shift yet. On a machine with no
  audio device the adapter still decodes and keeps count and reports that
  nothing is audible, so a headless capture and a server behave the same
  as a desktop. Its tests drive a real Kira manager that renders into
  memory.
- **Both adapters pass their port's conformance checks, and Rapier passes
  the core's scripted play check** (`check_play`: walk, drive, swim), the
  same one the core runs on its null adapter.
- **The Bevy interface adapter draws pictures.** An image widget becomes an
  image node whose texture is replaced when the widget's revision changes.
  The small map is the first user.
- **Play is an option of the same application.** `play START` puts a player
  on the ground at a named start or a position; `scenario NAME` and
  `arcade` choose what is played and how forgiving it is. With it the
  composition gives the server half Rapier and its own tile store over a
  second storage adapter, as a server on another machine would have, and
  adds the core's play module. Without it nothing changes and no physics
  runs.
- **The desktop client can be scripted.** `--script` presses keys on given
  frames and `--frame-seconds` sets how long each captured frame stands
  for, so the gate can make a player run into the sea or drive down a
  street and read from the log that it happened.
- **The sea floor is modelled, not surveyed** (measured since 1460). The detailed heights are
  flattened to zero over water and the global heights are zero this close
  to shore, and no host with soundings is reachable from the build
  machine. The pipeline measures every sea point's distance to the nearest
  land on a 10 m grid and deepens the floor with it: 3 m for every 100 m
  out to 300 m, then 0.8 m for every 100 m. At the edge of the detailed
  area the floor rises back to the surface so it meets the flat sea
  beyond. Only the detailed levels carry it; coarse tiles still draw the
  sea as a surface. The manifest says so.

## Consequences

- The beach slopes into the water at a gentle, even grade everywhere. Real
  sand bars, the harbour mouth and the canyon off Point Dume are not
  there. Replacing the model with soundings (NOAA's coastal relief model,
  if its host is allowed) changes one function in the pipeline.
- The drawn water is flat and still; the core's sea is set calm to match.
- The browser client now contains Rapier and Kira, which makes the
  download larger. Sound in a browser starts only after the player has
  clicked or pressed a key, by the browser's rule.
- Sound has only been checked as far as the mixer: no machine used so far
  has an audio device.
