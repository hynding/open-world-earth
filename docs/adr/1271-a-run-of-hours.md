# 1271: A run of hours goes a flight again and again

Status: accepted.

## Context

Sessions of an hour and more were never tried by themselves. What is never let go shows only then.

## Decision

- **`--soak HOURS` goes a flight again and again,** and `--soak-file FILE` writes a line for every
  minute of the world. With nothing drawn it goes as fast as it will.
- **`ci/soak.sh HOURS`** goes two flights side by side, on foot and along the coast, and fails if
  memory, the time of a frame, what is in the world or what is held of the map grew.

## Consequences

- With nothing drawn, what the renderer holds is not seen. `DRAWN=1` shows it, at the speed of the
  clock.
