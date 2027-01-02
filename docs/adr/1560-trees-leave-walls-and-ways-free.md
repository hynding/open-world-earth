# 1560: Trees leave walls and ways free

Status: accepted
Date: 2027-01-01

## Context

Trees are measured from the air, by their crowns. Their trunks were put under the middle of the
crown, and 10,599 of 79,513 buildings had one in or against a wall. Others stood before doors,
on the ramps of garages and under awnings, so that players could not get in.

## Decision

- A measured tree is planted only where its trunk is 0.8 m clear of every wall.
- Once the buildings of a tile are as they will be read, trees before the doors of shops, halls,
  homes and flats, on garage ramps and under awnings are taken out. The tile is written and read
  once before that, because doors follow from corners as they are rounded in the file.

## Consequences

- 15,046 of 647,533 trees are gone. No trunk stands in a building; 29 of some 64,000 doors still
  have one before them, where a neighbour's tile holds the tree, and 77 garage ramps.
- Built tiles have to be made again. Their format is the same.
