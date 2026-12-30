# 0610: The net of light on the sea floor is worked out in the ground's shader

Date: 2026-12-30. Status: accepted.

## Context

open-world record 0810 lets ground say that it is a shallow sea floor and asks the renderer
for the pattern of light there. A picture that is played as a film repeats and has to be
loaded, and drawing the light in a pass of its own costs a browser too much.

## Decision

- `grain.wesl` adds up eight trains of waves that fit into 32 m. It goes from a dot of the
  floor back up to the surface in one step, and the light there is one over how much the
  waves stretch or squeeze the sheet of rays: bright where they meet.
- The net is soft close to the surface, sharpest at a few metres and gone deep down. It moves
  by the shader's clock.
- The ground's materials are told the height of the sea and how strong the net is only when
  the tide has moved 4 cm or the strength has changed a step.

## Consequences

- Ground without `shallows` skips all of it.
- The thin renderer, `earth-render-wgpu`, does not draw the net.
