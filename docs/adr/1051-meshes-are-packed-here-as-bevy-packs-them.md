# 1051: Meshes are packed here, to the same numbers as Bevy packs them

Status: accepted
Date: 2026-12-31

## Context

What a mesh says of its corners is packed into fewer bytes before it goes to the graphics card. Bevy
does that, and rounds every number with a call that a browser has no instruction for. While a street
loaded, a page spent more than a second on it. What needs a page's own meshes is made in the page, so
giving it to a helper (record 0870) does not cover it all.

## Decision

- `pack.rs` in the render adapter packs positions, normals and places in pictures. It rounds by
  cutting off the fraction and looking at what is left, which gives the same whole number.
- Only Bevy can note on a mesh that it is packed. It is given a mesh of one corner to pack, and the
  packed corners are put in afterwards.

## Consequences

- A test packs odd meshes both ways and compares all of the result. When Bevy changes how it packs,
  that test fails, and this has to follow or go.
