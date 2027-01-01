# 1121: Shaders are let in a few at a time

Status: accepted
Date: 2027-01-01

## Context

Bevy puts the text of a shader together from what it imports, for every way of drawing anew. In a page
that holds up the frame: 45 ms for each of a dozen large ones, and up to 0.4 s when many were asked
for together. 0.16 s went to shaders whose imports had not loaded yet.

## Decision

- In a page, shaders wait until all have come. Those that others import go in first, and then three
  a frame.
- Comments and blank lines are left out before a shader is handed over: 28% of Bevy's largest. Lines
  keep their indentation, since our own changes to the text go by it.
- A thing of a kind that has not been drawn yet waits until all shaders are in, and then for its turn:
  one new kind a frame. Its first shadow comes in a later frame.
- The crates that put shaders together are built for speed, not size.

## Consequences

- The same shaders are compiled and the same things are drawn, some of them a few frames later.
- The desktop compiles beside the frame and does none of this, apart from the comments.
