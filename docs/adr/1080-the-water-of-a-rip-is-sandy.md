# 1080: The water of a rip current is sandy

Date: 2026-12-31. Status: accepted.

## Context

open-world 1282 has rip currents seen from the beach and marks where they are in the colours
of the sea's surface. This repository draws them.

## Decision

- The sea's material has one more uniform, how strong the rips are. It changes with the tide
  and the waves, and the material is written again only once it has changed by 0.02.
- In the shader a marked place gets the colour of sand stirred up in the water, in ragged
  patches, and the white of the breakers is held back there. At high water, or with no
  waves, nothing is changed.
- No derivative is taken after an early return, so browsers take the shader too.

## Consequences

- The thin renderer used for quick pictures draws no sandy water. It shows the foam and the
  signs, which are ordinary meshes.
- The currents of open-world 1280 and 1281 take the automatic player 525 s over the pier
  triathlon instead of 512 s, because the tide runs against the swim. Its medals are set anew
  by the rule of 0071: gold 552 s, silver 683 s, bronze 893 s.
