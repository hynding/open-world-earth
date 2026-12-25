# 0051: Piers stand on piles

Date: 2026-12-25. Status: accepted.

## Context

The map has a pier as an outline. The pipeline made it a block from the sea
floor to the deck, and the open-world mesh gave its sides windows.

## Decision

- The pipeline writes a pier as a deck (open-world 0082): 1.1 m thick, its top
  where it was, on piles that go 15 m down, into the bed at the far end.
- Tiles two or more levels up from the finest leave the piles out.

## Consequences

- Built tiles must be made again: `--only built`.
- The depth of the deck and the spacing of the piles are ours, not measured.
