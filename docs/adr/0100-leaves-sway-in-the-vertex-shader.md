# 0100: Leaves sway in the vertex shader

Date: 2026-12-25. Status: accepted.

## Context

open-world ADR 0144 lets a material say how far the wind moves it, with each
vertex's share in its colour's alpha. There can be 40,000 wild plants in
view.

## Decision

- **Bevy**: a third kind of material beside the plain one and the water, an
  extension of Bevy's lit material (`wind.rs`, `wind.wesl`). The push and the
  time are worked out once a frame, and the vertex shader moves each vertex:
  a steady lean, a gust every three seconds and a quicker flutter.
- **The thin renderer** draws leaves still. It takes single pictures.
- The material stays out of the depth pass before the main one, as the water
  does, because that pass would draw plants where they stand in still air.

## Consequences

- Shadows of leaves stay still.
- Plants cost one more shader and no more work on the processor.
