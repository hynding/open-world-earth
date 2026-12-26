# 0001: The shape of the Bevy adapter

Status: accepted, 2026-12-18.

## Context

Bevy owns the window, the input devices, the frame loop and the renderer as
one application. The core has three ports for these (render, platform, host)
and requires that handles are valid as soon as they are returned and that a
wrong handle is an error at the call.

## Decision

`earth-render-bevy` implements all three ports. Splitting them into three
crates would mean three crates naming Bevy, against the one-library rule.

The core's frame handler runs inside one Bevy system. Port calls made during
it are validated against a ledger of live handles, given their handle at
once, and pushed onto a command queue. A later system in the same frame
applies the queue to Bevy's own entities and assets. Bevy's entity store is
an implementation detail of drawing; the simulation never sees it.

World positions are 64-bit. The adapter subtracts the render origin, which
the runtime keeps near the camera, and hands Bevy 32-bit positions.

## Consequences

- Draw calls cost one queue entry and one ledger lookup each. Instanced
  batches will be added to the port before entity counts make this matter.
- A second renderer can be written against the same ports without touching
  the core, and checked with the same conformance suite.
- The adapter can save one frame as a PNG and exit, which is how the phase
  gate proves that pixels were drawn.
