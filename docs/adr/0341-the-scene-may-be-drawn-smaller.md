# 0341: The scene may be drawn into a smaller picture

Date: 2026-12-29. Status: accepted.

## Context

open-world asks for fewer dots on a large screen or a slow device (its ADR
0542). The interface has to stay sharp, and most players should not pay for a
further picture.

## Decision

- Below a share of 1 the 3D camera draws into a picture of its own, which a 2D
  camera shows under the interface. At a share of 1 neither the picture nor the
  second camera is there.
- Edges are brought out again with Bevy's contrast adaptive sharpening. FSR and
  DLSS need motion vectors or do not run in a browser.
- The plain renderer takes the request and draws at full size.

## Consequences

- A change of the share makes a new picture, so open-world changes it in steps
  of a tenth.
- What asks Bevy for the size of the 3D camera's picture gets the smaller one;
  places on the screen come from the window.
