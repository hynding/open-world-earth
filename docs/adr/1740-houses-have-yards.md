# 1740: Houses have yards

This record was numbered 0030 until another was found to have that number too.

Date: 2026-12-27. Status: accepted.

## Context

A pixel of the satellite picture is 10 m wide, as wide as a house. It mixes roofs, trees and
their shadows, so the ground between houses was brown and bare.

## Decision

- When the ground is built, `built::yards` lays a yard round every building of the source: a
  lawn, a dry garden or paving, 13 m wide round houses and 8 m round larger buildings, going
  over into the picture along its edge. Which one follows from where the building stands.
- It hides at most 78% of the picture, and 30% where that is as bright as sand.
- Pictures from level 13 on have it. They stay 256 pixels wide, and no format changes.

## Consequences

- The ground has to be built again with `--only terrain`, which takes about 4 minutes. It is
  about 1% larger.
- What grows round a house is ours, not the source's: the real garden may be another.
