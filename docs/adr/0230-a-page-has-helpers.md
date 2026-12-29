# 0230: A page has helpers

Date: 2026-12-29. Status: accepted.

## Context

A page made its tiles, pictures and sounds between its frames on its one thread
(ADR 0081). Though each was cut into steps, starting on a street held it up for
up to 1.4 s at a time. open-world now names the heavy work as errands, bytes in
and bytes out, for another copy of the program to run (its ADR 0431).

## Decision

- The page starts one or two copies of itself in web workers: half as many as
  the machine has cores, and no more than two. `?helpers=N` asks for another
  number, and 0 for none.
- A helper is started from `helper.js`, which is part of `earth-platform-web`
  and runs on both sides. It is given the module the page has compiled, so that
  nothing is downloaded or compiled twice. It needs no shared memory, no special
  headers and no second build.
- `TabTasks` hands out the errands, the most urgent first, two to a helper. One
  that a helper cannot do is done by the page, and a helper that fails is let
  go. A browser that starts none works as before.
- A turn of the jobs that stay on the page goes by the shorter of the last two
  rests. Before, one slow frame gave the jobs a long turn, which made the next
  frame slow too. Where every frame is slow the turns are as long as they were.
- The page says that it is loading until the program has come.

## Consequences

- Each helper has a memory of its own beside the page's.
- What is left on the page: shaders the engine reads and checks (about 0.7 s in
  the first ten), the first frame of the engine, and the shapes of buildings the
  simulation collides with, which cannot be sent as bytes.
