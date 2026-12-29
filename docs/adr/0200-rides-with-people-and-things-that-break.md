# 0200: The pier's rides have people, and some landmarks break

Status: accepted
Date: 2026-12-29

## Context

Open-world decisions 0400 to 0403 let a drop tower move, townspeople ride, landmarks break and piles
come down. This says how the first region uses them.

## Decision

- The drop tower has four sides of three seats on a mast of 20.6 m. It rises to 16.8 m, falls in
  three bounds and stands for 28 seconds. The real ride's height and program were not measured: these are our own.
- The map has two short fences where the tower's seats come down, and they are left out. Its line
  goes round the curved railing that the map has nine metres before it.
- The coaster's line goes up the steps to its platform, and the carousel's in through the front door
  of its building.
- The pier's sign, the coaster and the drop tower are steel, and the lifeguard towers and the
  pergola are wood. Those can break. City Hall, the clock tower and the carousel's building cannot:
  they are walls in one piece with rooms in them, and would need walls that break as the map's do.
- `--play drop-tower` starts beside the tower.

## Consequences

- A test holds that no townsperson walks through a wall, and another that no single low post brings a
  whole landmark down.
- The gate rides the tower, drives into a lifeguard tower and steers a boat into a pile.
