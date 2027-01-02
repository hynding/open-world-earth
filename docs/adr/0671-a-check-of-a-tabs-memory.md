# 0671: A check of what busy streets take of a tab's memory

Date: 2026-12-30. Status: accepted.

## Context

New detail made streets heavier with every feature, and nothing said so. The
gate looked at a tab's memory at four views and on the beach, all of them
light. On Wilshire a tab was at its limit, with the town as coarse as it can
be drawn.

## Decision

- The desktop client has `--as-a-tab`: it keeps to what a browser tab may take,
  in memory for tiles and in frame rate. With `--headless` it weighs the same
  tiles as a real tab, to within a few megabytes, in seconds.
- `ci/gate.sh memory` stands a player on five busy streets this way. It fails
  when tiles go over the allowance, and when the town is at its coarsest,
  since then there is nothing left to leave out.
- The client logs what the town in sight weighs, by kind of surface and level of
  tile, so that what grew is found by name.

## Consequences

- When this check fails, make the new detail lighter. Do not raise the allowance.
- It says nothing about the browser itself. The browser part still does that.
