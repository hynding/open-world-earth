# 0560: The shaders move what lies on something toward the camera

Date: 2026-12-30. Status: accepted.

## Context

A street lies on the ground and its markings on the street. So that what is
under them does not come through, open-world says of such a surface by what
share of its distance it counts as nearer the camera. We had the graphics card
do that, with a depth bias.

A card counts a depth bias in steps of the last place of the depth, and takes
the size of a step from the nearest corner of the whole triangle. A long piece
of street reaches from far ahead to behind the camera, where a step has no
sensible size. In a browser on some streets the bias grew so large that the
street hid whoever stood on it, up to the knees or to the neck, with the lower
half of crates, the fallen leaves and the lane markings. Which streets, and how
much, depended on where the camera stood.

## Decision

- `nearer.wesl` moves the depth of each vertex by the share it is given, which is
  right at any distance. The shaders of water and leaves do the same.
- What lies on something and has nothing more to it has a material for that,
  `LaidMaterial`.
- The card's own depth bias is always 0. Bevy still goes by the bias of a
  material when it puts what blends in order.

## Consequences

- What stands on a street is seen whole, on every card and in every browser.
- A new kind of material takes `nearer` and calls `moved_by_shader_alone!`, or
  its surfaces are not moved at all.
- The plain renderer (`earth-render-wgpu`) always did it this way.
