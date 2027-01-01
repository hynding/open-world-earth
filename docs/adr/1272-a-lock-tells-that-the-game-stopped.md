# 1272: A locked file tells that the game stopped by itself

Status: accepted.

## Context

A fault in the program can write down what it was. A driver that fails, or a system short of memory,
ends the program without a word.

## Decision

- **While the game is played, a file in the settings folder is held locked,** with what the game did
  last. It is taken away at a good end. A start that finds one nobody holds makes the report.
  A lock goes with its program, however that ends, where the number of a process is used again.
- **A fault writes its words, its place and the calls that led there at once,** beside that file.
  A fault in a job that the game survives counts for nothing if the game then ends well.
- **Control-C and being ended by the system are good ends.**
- **The player's own folder is written as `~`,** in the words and in the calls.
- **In a browser** the words of a fault, or that drawing stopped, go to the site's own storage. A
  tab that the browser ends, for want of memory above all, leaves nothing: pages are ended without
  a word all the time, and a marker would take each of them for a stop.
- Runs that nobody plays leave no marker.

## Consequences

- A computer that loses its power is told of as a stop too. The report says that it may be that.
