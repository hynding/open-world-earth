# 1840: Rooms and streets are worked out in shaders

Date: 2027-01-02. Status: accepted.

## Context

open-world ADRs 2040 and 2042 ask for rooms behind windows and for the wear of asphalt, and leave both to the
renderer.

## Decision

- `relief.wesl` follows the ray to the eye on into a box behind each clear pane: walls, ceiling, a floor with a rug, a
  door, a picture, and three flat shapes of furniture. By day it is dark and the sky on the pane stays; at night
  a lamp under the ceiling lights it in a colour of its own. From 45 to 75 m it gives way to the picture.
- Which house a window is in is told from the paint of the wall, which is the same all over it.
- `grain.wesl` draws the wear of asphalt where the first texture coordinate is below 0. Cracks are where smooth noise
  is 0, as wide everywhere because the slope of the noise is worked out with it. Everything fades before it
  is finer than a pixel.

## Consequences

No picture, mesh or memory more. Pixels of near walls and streets cost more than they did. Two houses of the same
paint whose windows begin in the same cell are lit alike.
