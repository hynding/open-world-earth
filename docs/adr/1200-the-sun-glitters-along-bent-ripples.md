# 1200: The sun glitters on the sea along bent ripples

Date: 2027-01-01. Status: accepted.

## Context

The ripples of the sea are a few straight trains of waves. Where the sun glittered on them it drew a
regular grid of bright squares, above all on still water in the marina.

## Decision

- Each train is bent by slow noise before it is taken, so that its crests wander. The finest trains are
  bent more, and come and go from place to place.
- How long the bends are and how far they go are named constants in `water.wesl`.

## Consequences

- The height of the sea is as it was: only how its surface catches the light changed, so nothing that
  floats moves otherwise, and the server knows nothing of it.
- The sea costs a few more looks at the noise for each point of the picture. It was not timed on a
  graphics card.
