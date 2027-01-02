# 0041: The sea mirrors the sky alone, and its waves come in groups

Status: accepted
Date: 2026-12-29

## Context

Seen from low down the sea had brown streaks: a wave that leaned away mirrored what lies below the
horizon, which in the surroundings the renderer keeps is the ground. And eight even trains of
ripples made a pattern of rows, with nothing finer than 0.9 m close by.

## Decision

- What the water mirrors is held at a little over the horizon. A wave that leans further mirrors the
  next wave in truth, which has the sky's colour as well.
- Each train of ripples but the two longest is bent by a longer one, and higher where that one is
  high, so that crests are short and come in groups.
- Three finer trains go with the three shortest. They are whole numbers of those, so nothing shows
  at the edges between tiles, and they fade where a pixel covers too much of them, as the others do.

## Consequences

- No port changes: the ripples of a material are the same eight.
- The other renderer draws the ripples as before.
