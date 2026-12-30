# 0340: Walls are given their relief in the shader

Date: 2026-12-29. Status: accepted.

## Context

open-world says how far out each place of a wall's picture stands (its ADR
0540). Real corners for every window would be millions of triangles. Bevy's own
parallax mapping wants a picture and tangents of its own, which the walls do not
have, and does not fade with distance.

## Decision

- `relief.wesl` extends Bevy's lit surface. It reads the depth from the red
  channel of the roughness picture, so no further picture is loaded, and works
  out how the picture lies on the wall from the change between neighbouring
  pixels, so no tangents are needed.
- It follows the line of sight in 5 to 14 steps, more at a shallow angle. Beyond
  the distance the material gives, it takes no steps, and further off it does not
  read the depth at all.
- Slopes turn the light, and places set back get less of the light from all
  around. The sky mirrored in glass keeps its strength.
- The silhouette of a wall stays flat, and what is set back gets no sharp shadow
  from the sun.
- The plain renderer (`earth-render-wgpu`) draws such walls flat.

## Consequences

- The cost is only paid for pixels on walls within tens of metres.
- Every material with relief shares one pipeline.
