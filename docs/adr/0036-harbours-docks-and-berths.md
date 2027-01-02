# 0036: Harbours are water, with their docks and the boats at them

Date: 2026-12-28. Status: accepted.

## Context

open-world can float docks and boats on the tide (its record 0283). Overture has the outline of
Marina del Rey's water and a line for each of its docks. The heights of the survey are wrong
there: one end of the basins lies 0.4 m over the sea with a straight edge where two flights
meet, and docks and boats were measured as ground of 1 to 2 m, so the terrain had mud flats.

## Decision

- Inside water that is mapped as a marina or a harbour, ground up to 2.6 m is the sea. Its
  modelled floor falls 0.4 m for each metre from the wall to 4 m, so that boats float at the
  lowest tide.
- The lines of piers that touch such water are docks. One that crosses a longer one is cut in
  two there. Those from 4.5 to 32 m long that lead off another and end in the water have berths.
- A berth is put on each side where there is room, no wider than the gap to the next dock, and
  about four in five have a boat. The source does not say where boats are, so this is a guess.

## Consequences

- Ground tiles have to be made again, and built tiles are of format 12.
- A marina that is only mapped as land use, and not as water, gets no docks.
