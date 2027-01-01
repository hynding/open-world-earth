# 1260: A crowd without screens tries a server

Date: 2027-01-01. Status: accepted.

## Context

How many players a server holds was only ever measured with eight desktop clients. Each of those
loads the map and draws, or works out all it would draw, and a machine holds no more than a few.

## Decision

- **`earth-crowd ADDRESS --players N` has N players join a server over its real connections** and
  walk, run, drive and fly about. Each is a `LightPlayer` of the runtime: it speaks, acknowledges
  and compares as a client does, and keeps no map, physics or picture.
- **It tries only servers on the same machine.** Any other address is refused.
- **It says** how many ticks a second the server made of those it means to make, what each player
  was sent, the longest silence, and how often what a player held was not as the server had it.
  It ends with an error if those are not good enough.
- **`earth-crowd --spread FOLDER` writes a server's world in which these players were last seen all
  over the map**, each with a car at hand. Spread out is the hard case; one street is the easy one.

## Consequences

- Thirty-two players and the server fit one 4-core machine. The players take some of its time, so
  a server by itself does a little better than is measured.
- The crowd does not try what a client does with what it is sent. The checks with real clients stay.
- It takes half a minute for each run and is not part of `ci/check.sh`.
