# 0050: The first region's landmarks are written in code, in a content crate

Date: 2026-12-25. Status: accepted.

## Context

The map gives a landmark an outline and a height, so City Hall and the
carousel building stood as plain blocks. The core can stand a model in a
block's place (open-world 0080). The models, and where they stand, belong to
this region and not to the engine. Making them in a modelling tool would add
files to load, licences to track and a loader the thin renderer lacks.

## Decision

- A new kind of crate, `crates/content/`, holds things of a place. It uses
  only `ow-*` types and `ci/boundaries.sh` checks it as it does compositions.
- `earth-landmarks` builds each model from simple pieces and lists where they
  stand: the pier's entrance sign, carousel building, roller coaster and drop
  tower; eleven lifeguard towers; City Hall; the Clock Tower Building; the
  statue of Saint Monica, the pergola and the Idaho Gate in Palisades Park;
  and, in Pacific Palisades as it was before January 2025, the Business Block
  and Will Rogers' ranch house.
- Outlines and places come from the map we already ship, and heights and looks
  from public descriptions. Details are our own approximation.
- Shops and rides keep invented or plain names. The pier sign says only
  "Santa Monica Pier".

## Consequences

- The map does not hold the pergola, so its place along the park is ours.
- A cleared block takes its shop front with it: the carousel building, the
  Clock Tower Building and the Business Block each lose one shop.
- The coaster is ridden from the platform with the steps (open-world 0081);
  the start place `coaster` is at their foot. The drop tower stands still.
- Left out: private landmarks, which the plan says need a check first (the
  Getty Villa and the Lake Shrine), and the Promenade's dinosaur fountains,
  whose design is under copyright.
- `examples/landmark_peek.rs` in the pipeline prints the ground, the block
  and the nearest road at a point, for placing the next one.
