# 1152: Bevy bends meshes, with joints that hang on nothing but their instance

Date: 2027-01-01. Status: accepted. Builds on open-world 1350.

## Decision

- Each bone of an instance is an entity under it, with its transform as given by
  the port, and the matrices that Bevy multiplies it with are all ones: the
  runtime has worked in the place of the mesh already.
- An instance with bones is never left out for being beside the picture, for its
  box is that of its first pose.
- The thin wgpu renderer says that it has no bones.

## Consequences

- Shadows bend too, and there is no shader of ours in it.
- A figure of 60 bones is 60 more entities, so they are made only for those near
  (180 m).
