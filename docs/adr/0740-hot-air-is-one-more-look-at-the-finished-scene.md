# 0740: Hot air is one more look at the finished scene

Date: 2026-12-30. Status: accepted.

## Context

open-world record 0942 lets an environment say that the air over the ground is hot. What
it does is bend everything seen behind it, whatever that is made of, so no material can
draw it.

## Decision

- **Both renderers go over the finished scene once more** and take each dot near the
  horizon from a little beside where it was. How far off a dot is comes from the depth
  buffer. In `earth-render-bevy` this is after bloom and before the picture is developed;
  in `earth-render-wgpu` it is after the picture is done.
- **Noise moves with the bearing and with the time**, so the wavering stays over its place
  when the camera turns.
- **Up to 13 thousandths of a radian under the horizon, ground farther than 100 m shows
  what is as far over the horizon**, broken up by the same noise: the wet look of a hot
  road.
- **The pass is there only while the air is hot.** The camera's depth can be read by
  shaders only then.
- The numbers in `shimmer.wesl` and `shimmer.wgsl` are the same and are changed together.
- **Nothing in it asks how things differ from one dot to the next**, and textures are read
  at a named level: a browser refuses the rest where some dots return early.

## Consequences

- One more pass over the picture on hot days, in which most dots are copied.
- The sky and things nearer than 30 m stay as they are.
- A device that cannot read a depth buffer of several samples goes without.
