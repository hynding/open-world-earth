# 0042: A run that ends in a picture waits for its tiles

Status: accepted
Date: 2026-12-29

## Context

A run with `--capture` has frames of a set length, so that the same script gives the same picture.
What the world held in a frame still hung on the machine: tiles were read and made on threads
beside the frames (0080). The ground at the start came a frame later on a slower computer, the
player set out a frame later, and walked past the car the script was to get into. Checks of the
game passed on one machine and failed on the other.

## Decision

- Without a server, a run that draws nothing or ends in a picture reads its tiles *in step*: every
  poll of the file storage and of the worker threads waits for all that was asked for before it, and
  gives the answers in the order they were asked for.
- The threads stay, so tiles are still made several at a time.
- A game that somebody plays, and any run with a server, goes on without waiting, as before.

## Consequences

- The same script does the same on every machine, drawn or not.
- The first frames of such a run take longer, and there are fewer of them to wait for the land.
- No port changes: an adapter may take as long over a poll as it likes.
