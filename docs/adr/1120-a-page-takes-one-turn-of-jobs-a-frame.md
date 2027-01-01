# 1120: A page takes one turn of its jobs a frame, and goes on between frames while it starts

Status: accepted
Date: 2027-01-01

## Context

A page does its jobs in its one thread, for a few milliseconds each time somebody asks what has come.
Server and client both ask, and in a slow frame the server asks several times. So a slow frame did
more jobs and became slower still: up to a second. Between frames the page did nothing for a third of
the time it took to load.

## Decision

- All who ask in one frame share one turn. Frames are told apart by the time the browser gives them.
- Until the first turn with nothing left to do, a turn is longer, and between two frames the page
  takes short turns of its own, each as a message to itself, so that the browser can draw and hear
  keys in between.

## Consequences

- Work no longer grows with the number of askers. A test counts the turns.
