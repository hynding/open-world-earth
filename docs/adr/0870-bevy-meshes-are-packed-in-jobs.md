# 0870: The Bevy renderer's meshes are packed in jobs

Status: accepted.

## Context

`earth-render-bevy` turned every mesh into a `Mesh` of Bevy and packed it when the frame that asked
for it ran. A tile near the eye has several large ones, and one took up to 14 ms. See open-world
1070.

## Decision

The adapter gives `packed_ahead` as its mesh packer. It makes the finished, packed `Mesh` on
whichever thread the job runs. `create_ready_mesh` only gives it a handle and keeps its measures for
the memory that is counted. The renderer on wgpu
keeps the defaults of the port.

## Consequences

- Both ways make the same `Mesh`, which the port's conformance check goes by.
- What a mesh weighs is known before it is handed over, so the share of a frame that goes to new
  tiles is still kept.
