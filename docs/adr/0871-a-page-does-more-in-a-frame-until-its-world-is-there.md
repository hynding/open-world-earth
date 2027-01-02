# 0871: A page does more in each frame until its world is there

Status: accepted.

## Context

A page has one thread, and `TabTasks` gives jobs a quarter of the time that goes by, or 3 ms a frame
at the least. A step that takes longer is not cut short. While tiles were made in long steps, a
frame during loading took up to 140 ms, but the world was there soon. With the short steps of
open-world 1070 and 1071 frames stay short, and by the same rule the world took 1 to 3 s longer to
arrive, though nobody plays yet.

## Decision

Whoever starts a game in a page says so (`TabTasks::starts`). From the first job on, jobs then have
20 ms of each frame. That ends for good the first time there was nothing to do for two seconds, or
after 30 s. Then the usual rule holds.

## Consequences

- The world is there as soon as before.
- While playing nothing changes: what comes in on the way is made in the usual short turns.
- On a slow line the page waits for its files, not for its jobs. It may count as started early, and
  is then as quick as without this rule.
