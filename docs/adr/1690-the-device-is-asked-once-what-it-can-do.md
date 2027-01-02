# 1690: The graphics device is asked once what it can do

Date: 2027-01-02. Status: accepted.

## Context

Bevy 0.20.1 draws each thing by a chain of small steps. The one that hands over where the thing
stands (`SetMeshBindGroup`) asks the device for all its limits each time, only to learn whether
shaders can read storage buffers. In a browser each limit is a call out of WebAssembly, over
thirty for each thing, and a busy street draws fifteen hundred things a frame.

## Decision

- `draws.rs` in `earth-render-bevy` has a step of its own, `SetPlace`, which does the same for
  devices with storage buffers and asks nothing.
- It is put in place of Bevy's by registering new ways of drawing under the types of the old
  (`DrawMaterial`, `DrawPrepass`, `DrawDepthOnlyPrepass`), when the device is known.
- On a device without storage buffers, Bevy's own stays.

## Consequences

- The passes of a frame on the Promenade take a page 3.5 ms instead of 5.9.
- With a new version of Bevy, `SetPlace` has to be compared with `SetMeshBindGroup`, and goes once
  Bevy keeps the answer itself.
