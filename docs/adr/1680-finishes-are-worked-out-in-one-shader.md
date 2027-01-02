# 1680: Finishes are worked out in one shader

Date: 2027-01-02. Status: accepted.

## Context

open-world ADR 1880 has a material say what it is of, and leaves it to the renderer to show that.

## Decision

- `finish.wesl` adds to Bevy's lit material: folds and threads in cloth, worn denim, blood and pores in
  skin, strands in hair, a clear coat on paint and clear glass. Everything follows from the place on the mesh,
  so it stays on whoever wears it.
- Each pattern fades out before it is finer than a pixel, so it never flickers.
- Folds and pores work out how steep they are along with how high they are. Asking how they change from
  pixel to pixel drew blocks of four.
- Paint and glass mirror the sky picture, which has no houses in it. A made-up skyline takes away the sky near
  the horizon, or every car looks as if it stood in fog.
- Glass is blended with its colour multiplied in, so that what it mirrors does not get weaker with how clear
  it is.

## Consequences

One more kind of material, and a pipeline for each of its uses. A pixel of cloth from close by costs more than
a plain one, one from some way off the same.
