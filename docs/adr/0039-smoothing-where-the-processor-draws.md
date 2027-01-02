# 0039: Edges are smoothed in the finished picture where the processor draws it

Date: 2026-12-29. Status: accepted.

## Context

Without a graphics card a browser or a desktop draws with the processor. On Wilshire Boulevard
each frame in such a tab took 18 s, and the ground had settled only after 17 minutes. Loading and
making the tiles is 42 s of that. Timed one kind of drawing at a time, on 4 cores at 1280 by 720:

| What is drawn | A frame |
|---|---|
| Nothing | 0.2 s |
| The three shadow maps | under 0.4 s |
| The solid surfaces, four samples a pixel (Bevy's default) | 17.5 s |
| The same, with the depth of everything drawn first | 19.3 s |
| The same, one sample a pixel | 7.0 s |
| The same, one sample and the finished picture smoothed (FXAA) | 7.3 s |

Drawing depth first does not help because this renderer shades a pixel before it looks at the
depth.

## Decision

A camera takes one sample a pixel and has the finished picture smoothed when the graphics device
says that it is a processor (`smoothing.rs`). Graphics cards, also those built into a processor,
go on with four samples.

## Consequences

- The ground on Wilshire Boulevard settles in 7.6 minutes in such a tab, together with lighter
  tiles (core 0297).
- Thin things far off, such as wires, are a little more broken there than with four samples.
- The checks on machines without a graphics card draw this way. Four samples are only seen on a
  graphics card.
