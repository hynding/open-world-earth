# 0750: A server keeps the places players put up

Date: 2026-12-31. Status: accepted. Goes on from 0470 here, and 0951 in open-world.

## Context

Players put places up in a shared world while it runs. When the server stops they were gone.

## Decision

- `--places FILE` keeps them in a file, as `--challenges` keeps challenges, and in the folder
  of `--world` it is `places.txt`. The file is written whenever the list changes.
- It holds each place as the text of its mod, with the name and the private number of whoever
  put it up, so that they can still change it.
- A file that does not read stops the server from starting, as with the other lists.

## Consequences

- A place that is taken down is gone from the file too. Whoever runs the server can also edit it.
