# 1020: The air over fires is drawn by the pass for hot air

Date: 2026-12-31. Status: accepted. Goes on from 0740.

## Context

The render port of open-world tells of hot air over fires (open-world ADR 1224). Both renderers
have a pass that bends the finished scene near the horizon.

## Decision

- **The same pass bends what is behind a fire.** For each dot it finds where the look passes
  nearest to the line from the foot of a plume to its top. It moves what is seen by a share of
  how wide the plume looks, at most 0.011 radians.
- **What is before the plume stays**, for the pass knows how far off each dot is.
- **Dots far from the horizon are still taken over as they are** when there is no fire. With one,
  a dot costs one short sum for each fire until it is known to lie outside.
- `shimmer.wesl` and `shimmer.wgsl` still hold the same numbers. Every texture is read at a named
  level, so browsers take it.

## Consequences

- Places are handed to the shader from the camera. In Bevy they are kept from the renderer's
  origin, and set again when that moves.
- A test draws stripes behind a plume and looks at which dots moved.

## Left out

What it costs on a real graphics card has not been measured.
