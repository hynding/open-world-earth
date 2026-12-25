# 0080: Jobs run on a few threads, and the parts of a frame can be timed

Date: 2026-12-25. Status: accepted.

## Context

open-world makes tiles as jobs (its ADR 0120). The task port had only the null
adapter, which runs a job where it is given. Nobody could say where the time
in a frame went either, least of all on a machine with a graphics card.

## Decision

- `earth-platform-native` has `WorkerTasks`: threads of the standard library
  and one queue, the most urgent job first. It takes no library. A thread pool
  such as rayon would add its own rules for little: jobs are few, long and
  independent.
- The desktop client gives its tiles two threads fewer than the machine has,
  from one to six, and the ground of its server half two threads of their
  own. The dedicated server does as the client does.
- A headless run, or one that takes a single picture, makes its tiles in the
  frame, so that a script finds the same world each time. So does a page in a
  browser, which has one thread.
- Rapier and Avian give `Shape::Ready` for every shape.
- `earth-client --timings` prints, when it ends, how long each part of the
  frames and ticks took: the mean, the middle, the 95th and 99th in a hundred
  and the longest, in milliseconds.

## Consequences

- `--timings` measures this program's own work and not the graphics card's.
  It runs on any machine, so the first numbers with a real card can come from
  one short drive.
- Threads for pages need headers that isolate the page, which not every host
  can send. That is left for later.
