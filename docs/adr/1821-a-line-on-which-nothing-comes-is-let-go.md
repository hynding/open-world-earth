# 1821: A line on which nothing comes is let go

Status: accepted
Date: 2027-01-02

## Context

A client whose program hangs, or whose computer sleeps, does not close its WebSocket. Its player
stood in the world for good, and everything that was to be sent to it was kept in memory. The
adapter for datagrams already lets go after ten silent seconds.

## Decision

`earth-net-tungstenite` asks a client from which nothing has come for 20 seconds with a ping, and
lets it go after 60. It lets go at once of one for which more than 16 MiB wait.

## Consequences

- A browser answers a ping by itself, so a tab in the background stays in.
- Whoever is let go finds their place again when they come back, as after any lost line.
- The whole book of damage after a great earthquake is far below 16 MiB.
