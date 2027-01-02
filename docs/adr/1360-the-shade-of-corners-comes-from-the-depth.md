# 1360: The shade of corners comes from the depth of the finished picture

Date: 2027-01-01. Status: accepted.

## Context

The core asks for darker corners (open-world 1560). Bevy has such a pass, which needs a compute
shader, pictures that may be written to, a second drawing of everything for its normals, and no
multisampling. A browser lacks some of that and time for the rest.

## Decision

`corners.rs` and `corners.wesl` in the Bevy adapter draw three times over the whole picture, after what
is solid and before what is clear:

1. **Find**, at half the size: from the depth alone, how much of its surroundings each place sees within
   1.3 m, by twelve looks on a spiral that is turned from point to point. The way a surface looks comes
   from the depths beside it.
2. **Smooth**, over five by five of those points that are about as far away.
3. **Lay** it over the picture by multiplying, at full size, from the four nearest points that are as
   far away, so that it does not reach past an edge.

It fades out between 60 and 130 m. The light that comes from around by direction is in the small cube
picture of the sky that `skymirror.rs` keeps, which every material reads already.

## Consequences

- It darkens sunlight a little as well, which a pass that knows the light apart would not. That is why
  the core asks for less of it in the sun.
- Nothing is drawn twice, multisampling stays, and it runs in a browser.
- The wgpu adapter leaves it out.
