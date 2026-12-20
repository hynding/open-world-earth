# 0013: Servers that share a map

Status: accepted (2026-12-19). Decided by Claude on Steve's behalf; he can
reverse it.

## Context

The core can now hand a walking player from one server of a map to a
neighbour (open-world decision 0032). It leaves three things to the
host: telling each server its part of the map and its neighbours,
carrying a handover from one server to another, and connecting a client
to the server it is told to move to.

## Decision

- **A server is told its part when it is started.** `earth-server` takes
  `--area SOUTH,WEST,NORTH,EAST` in degrees, `--neighbour
  NAME=ADDRESS=SOUTH,WEST,NORTH,EAST` once for each neighbour, and
  `--server-key N`, a number every server of the map is given. A
  neighbour needs an area and a key. With none of these a server has the
  whole map, as before.
- **Servers talk at each other's own door.** The server app keeps one
  WebSocket open to the address in each `--neighbour`, the same one
  clients use. Handovers go over it, and so does what the server shows
  the neighbour of the players near the edge, ten times a second. No
  second listener, port or protocol. The neighbour takes nothing without
  the key. The connection is made on a thread of its own and tried again
  every 5 s, so a neighbour that is down does not hold the world up; a
  handover that cannot be delivered in 10 s is given up and said so.
- **A client follows.** `earth-composition` wraps a remote client's
  session in `Following`, which connects to the address the server gives
  and moves the client there. The desktop client uses the tungstenite
  adapter and the browser client its own WebSocket adapter. The player
  keeps the same tiles; only the server changes.

`ci/gate.sh servers` runs it: two server programs with the street cut 15 m
east of its start, a player who stays on the second, one drawn on the
first who sees that player over the edge, one who walks over the edge
and back with nothing drawn, and one drawn on the desktop who crosses
once.

## Consequences and what is owed

- The address in `--neighbour` must be one both the other servers and the
  players' devices can reach.
- The key and everything else cross the network in the clear until
  connections are encrypted (owed from decision 0010).
- A player handed to a neighbour that stays down is lost between the
  two: their client is told to move and finds nobody there.
- The browser client's following is built and not run: no gate step has a
  browser tab cross.
- What does not cross, and that only players are seen over the edge, is
  recorded in open-world decisions 0032 and 0033. A driven car crosses
  with its driver since 0033, and `ci/gate.sh servers` has a step for it
  with nothing drawn.
- Areas are typed by hand. Nothing cuts a region into parts, starts the
  servers or checks that the parts cover the map without overlap.
