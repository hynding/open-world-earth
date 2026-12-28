# 0035: Sports grounds come from the land use layer

Date: 2026-12-28. Status: accepted.

## Context

open-world can lay out courts, fields, playgrounds and golf courses from an outline and a kind
(its record 0281). The pipeline did not read any.

## Decision

- They come from the `land_use` type of Overture's base theme, in the same release and under the
  same licence as the infrastructure layer.
- The game is the first in the `sport` tag. A pitch with none is a field of grass, or is left out
  if it is paved. Games that need nothing to be seen are left out.
- Of two that lie over one another the one whose game is known is kept, and then the larger.
  Those inside a building are left out, and no tree is planted on any.
- Golf courses, grass and cemeteries go in as land where nothing grows wild.

## Consequences

- Santa Monica and the Palisades have 922 of them. Build the tiles again with `--only built`.
- Running tracks are not read yet.
