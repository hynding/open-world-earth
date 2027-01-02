# 0027: Shining things mirror the sky that is drawn

Date: 2026-12-27. Status: accepted.

## Context

Paint, glass and wet asphalt were lit by the sun and by one even light from
all around, so they looked like matt plastic: nothing in them changed with the
sky.

## Decision

The renderer's adapter makes a small picture of what is all round, 32 texels
to a side and in six sizes for rougher things: the zenith and the horizon in
the colours the environment is given in, a darker skyline and a dark ground.
It takes the place of the even light, and carries that light's own colour and
strength, so that nothing is lit twice. It is made anew when one of those
colours has changed by more than a fiftieth.

The render port is as it was: vehicles only ask for a smoother material, and
the colours of the sky were there already.

## Consequences

- Cars, windows of cars, the sea and wet streets take on the colours of noon,
  dusk and rain.
- Buildings and other cars are not in the mirror; only the sky is.
- On software rendering a frame takes as long as before.
