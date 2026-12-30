# 0670: Packed meshes keep their box

Date: 2026-12-30. Status: accepted.

## Context

A browser tab holds little memory for tiles, and most of it goes to corners of
meshes. open-world (0870 there) says which meshes may be packed and how far a
corner may move. Bevy can hold a position as three shares of the box round the
mesh, in 8 bytes instead of 12.

Bevy 0.20.1 loses that box. As it hands a mesh to the graphics side it works
the box out again, cannot do so from packed positions, and forgets it. Every
corner then lies in one point: houses, pavements and trees are gone.

## Decision

- The adapter packs positions, normals, texture coordinates and colours, each
  as `MeshPacking` says, so that the budget counts what is really held.
- Colours no brighter than white take 4 bytes, ten bits a channel. Bevy has no
  packing for that, so the adapter makes them itself.
- `boxes.rs` keeps the box of each packed mesh and gives it back right after
  Bevy has handed the mesh over.
- Pictures of ground go to the card in blocks (BC1 or ETC2) where it takes them.
  The adapter reports which.

## Consequences

- A street looks as it did: pictures before and after are 0.005 apart, where two
  renderers may be 0.08.
- A test in `boxes.rs` fails once a newer Bevy keeps the box. The file can then
  be removed.
- The plain renderer (`earth-render-wgpu`) packs nothing and refuses blocks.
