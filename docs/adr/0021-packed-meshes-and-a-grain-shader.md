# 0021: Meshes are packed, and ground has a grain shader

Date: 2026-12-25. Status: accepted.

## Context

The render port gained a grain for ground seen from near (open-world 0091),
and the world's layers count their meshes as packed (open-world 0093).

## Decision

- `earth-render-bevy` hands Bevy meshes with normals in 4 bytes and colours in
  8, and indices in 2 bytes where a mesh has few enough vertices.
- A material with a grain is Bevy's standard one extended with `grain.wesl`,
  which works out small bumps and specks from the surface's own coordinates
  and fades them with distance. No picture is loaded for it.

## Consequences

- A test holds the packed size to what the layers count with, so the two
  cannot drift apart.
- The thin `wgpu` renderer draws ground without a grain.
