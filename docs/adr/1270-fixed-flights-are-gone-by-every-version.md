# 1270: Fixed flights are gone by every version

Status: accepted.

## Context

How fast a version is was measured by hand, by whoever worked on speed, on ways that were not kept.

## Decision

- **A flight is a file in `flights/`:** how long it takes, when measuring begins, where and when, and
  then either where the camera goes or what is pressed. `earth-client --flight FILE` goes it and
  closes; `--speed-file FILE` adds what was measured.
- **Five of them:** along the coast, from space down and up again, on foot, by car and by plane.
- **With `--headless --real-time`,** which times all but the drawing and needs no graphics card. On a
  computer with one, `DRAWN=1` times the whole.
- **`ci/speed.sh COMMIT` goes them with both versions by turns** and fails by the rule of open-world
  decision 1471. The program of the earlier version is built once and kept under `target/speed/`.
- **It is not part of `ci/check.sh`:** it takes 20 minutes of a quiet machine.

## Consequences

- A version from before this one cannot go a flight. The first to be held against is this one.
- A flight that is changed is another flight: give it another name.
- Where the format of the tiles changed, each version needs its own (`TILES_BEFORE`).
