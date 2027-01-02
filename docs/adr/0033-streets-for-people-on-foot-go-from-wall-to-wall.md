# 0033: Streets for people on foot go from wall to wall

Date: 2026-12-27. Status: accepted.

## Context

The map has the line of a street for people on foot, such as the Third Street Promenade, and
not its width. It was laid as a path 2 m wide, and between the shops lay the satellite
picture, brown and blurred.

## Options

- **One width for all of them** is wrong for a lane and for a square.
- **The room between the buildings**, which the same source has outlines of.

## Decision

- `built::malls` looks for the walls to both sides every 3 m along the line, up to 24 m away,
  and lays the street from one to the other. In the open it is 6 m wide.
- It is laid in strips side by side, because a road is flat across and the ground is not. The
  one in the middle is 3.3 m wide and goes on from end to end, over roads for cars too. Those
  beside it are 2.8 m wide and stop at such roads.
- Where the map has the same street more than once, the longest line is laid and the others
  are left out.
- Those wider than 14 m have trees and benches by turns in two rows, on the seams between
  strips and beyond where stalls stand on market days.
- They are laid last, so that shops keep the doors they had: which wall a door is in goes by
  the lines of the streets.
- open-world lays footpaths between 2.05 and 4 m wide of slabs, and tells by the width which
  strip is walked (`is_street_on_foot`) and which are only paving (`is_paving_beside`). The
  tile format does not change.

## Consequences

- The built tiles have to be made again with `--only built`, which takes about a minute.
- The trees and benches are ours, not the source's, and so are the kinds of trees.
- A stall that stands in the street has the paving under it.
- Whoever is out in a tile with such a street is someone else than before, so gate steps that
  meet people there start in other places.
