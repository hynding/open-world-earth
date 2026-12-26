# 0022: The ground is graded for its roads

Date: 2026-12-25. Status: accepted.

## Context

The terrain keeps a height every 9.5 metres or so, and a road was laid on the
source's heights, level from side to side. On a slope one side of a road was
buried and the other stood in the air, and in 4 places of 100 the ground came
through the road. Cars and people move on the terrain, so they sank into roads
that stood above it. A real street lies on ground that was cut and filled.

## Decision

- Before anything is built, the pipeline lays the roads once and brings the
  heights of the terrain within 9 metres of a road's edge to the road's own,
  and lets them come back over 10 metres more. Where roads are close, the
  nearer and wider counts for more. Bridges, piers and paths change nothing,
  and the sea is not filled in.
- Buildings, roads, trees and all else are measured on the triangles the finest
  terrain tile has, not on the source, so they meet the ground that is drawn.
- Roads are drawn 8 centimetres over the ground, where it was 25.

## Consequences

- In the first region the share of road with ground over it fell from 3.9% to
  0.2% at the old 25 centimetres and is about 1% at 8, and the share that
  stands more than half a metre over the ground from 12% to under 0.5%.
- The terrain layer now depends on the roads, so both layers are rebuilt
  together when either source changes. `--only` still builds one, with the
  same grading.
- Hillsides right beside a road are gentler than they really are.
