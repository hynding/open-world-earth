# 1520: The server runs experiments, each run on a core of its own

Status: accepted
Date: 2027-01-01

## Context

open-world can live through a stretch of the town many times and count what happens there
(open-world 1720 and 1721). Somebody has to give it the map, start the runs and write the tables.

## Decision

- `earth-server --experiment NAME|FILE` does, and `--list-experiments` says what ships. There is no
  app of its own: the server already opens tiles and draws nothing.
- Every run opens the tiles itself and makes its ground on its own thread, so runs share nothing.
  As many go on at once as the machine has cores, unless `--cores` says otherwise.
- The examples are text files in `experiments/`, and `earth-places` holds them, because where a
  street or the pier is, is a fact of the place.
- Results go to `results/NAME/`, which is not committed.
- How far the numbers can be trusted stands in the guide, example by example, with what was
  measured to say so.

## Consequences

- An experiment goes 20 steps a second where the game goes 60. It can be tried with more
  (`--steps 60`) and with the other physics library (`--physics avian`), to see whether a result
  hangs on either.
- Memory is used once per core, about 200 MB each downtown.
