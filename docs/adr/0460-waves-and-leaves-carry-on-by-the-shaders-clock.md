# 0460: Waves and leaves carry on by the shader's clock

Date: 2026-12-30. Status: accepted.

## Context

open-world says each frame where the waves and the gusts have got to. We wrote
that into every water and leaf material, and Bevy builds a changed material's
bindings anew: seventeen of them each frame, whether or not any water is in
view.

## Decision

- `SeaClock` holds the sea as it was last told, when that was, and how fast each
  part of it moves on. The shaders work out the rest from `globals.time`.
- While what we are told agrees with what the shaders have worked out, nothing
  is sent. When the wind turns, time jumps or the game is slowed, it is.

## Consequences

- A steady sea costs nothing on the processor.
- A shader that moves with the sea takes its phases from the clock, not from the
  material as it stands.
- The plain renderer (`earth-render-wgpu`) has no waves and is as it was.
