# 1090: Yards and parks are furnished when tiles are made

Date: 2027-01-01. Status: accepted.

## Context

What is in a yard follows from the houses and is worked out in open-world (its 1291). It needs the
height of the ground, which only this pipeline has.

## Decision

- A tile of the finest level gets its yards last, when its trees are planted, so that the numbers of
  everything else that stands there stay as they were.
- A thing stands only where the ground under its corners is level to within a quarter of a metre.
- Parks get flower beds, chess tables, signposts, round seats, maps in stone, statues, rocks and logs
  by the rules the picnic tables follow: on level grass by a path, one to 1,800 square metres, and at
  most fourteen.

## Consequences

- Built tiles must be made again. They hold some 35,000 such things, at a dozen or so
  bytes each.
