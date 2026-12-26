# 0081: A page makes its tiles between its frames

Date: 2026-12-25. Status: accepted.

## Context

A page in a browser has one thread. Its tiles were made in the frame they
arrived in (ADR 0080), and while a neighbourhood loaded the picture hung for
100 to 400 ms at a time. Threads for pages need shared memory, which a browser
gives only to a page served with special headers, and a second build of the
whole module.

## Decision

- `earth-platform-web` has `TabTasks`: a queue of jobs, the most urgent first,
  gone through when results are asked for. Jobs get about a quarter of the
  time that goes by, at least 3 ms and at most a second a turn. After a turn
  that ran long they rest for as long again.
- The two halves of a page, the client and the server, share one queue, so
  that both together take no more of a frame than one would.
- open-world cuts the making of a tile into steps for such a port (its ADR
  0120), since a job cannot be cut short from outside. A turn does as many
  steps as fit, so that a page with slow frames does not need one for each
  step.
- The browser build uses the 128-bit vector instructions of WebAssembly. Every
  browser that has WebGPU has them.
- What makes tiles, moves bodies and reads pictures is built for speed, and
  the rest for size.

## Consequences

- A page shows its first whole picture a little later, and moves while it
  loads.
- Runs in a page are no longer the same from one to the next. They never were
  across machines, since tiles come over the network.
- The module takes about 5 MB more memory in a tab, for the queue and for
  code built for speed. Its download is as large as before, about 34 MB.
