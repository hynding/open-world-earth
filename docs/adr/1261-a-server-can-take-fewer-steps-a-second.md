# 1261: A server can take fewer steps a second

Date: 2027-01-01. Status: accepted.

## Context

With 32 players far apart a server on four cores manages about 50 steps a second, not 60 (open-world
ADR 1460). A server that falls behind runs slow: everything in the world goes slower for everybody.

## Decision

- **`earth-server --steps 20|30|60` says how many steps the world takes a second.** 60 stays what it
  is without the option.
- Clients learn it from what they are sent, and need no option.

## Consequences

- At 30 a second, 32 players all over the map are kept up with on four cores.
- Fewer steps make steering and bumps a little coarser, and what one does is seen up to 17 ms
  later. For a few players, 60 is better.
