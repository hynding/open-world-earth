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
- **A handover goes to the neighbour's own door.** The server app opens a
  WebSocket to the address in `--neighbour`, the same one clients use,
  sends the one message and waits for the neighbour to hang up. No second
  listener, port or protocol. The neighbour takes it only with the key.
- **A client follows.** `earth-composition` wraps a remote client's
  session in `Following`, which connects to the address the server gives
  and moves the client there. The desktop client uses the tungstenite
  adapter and the browser client its own WebSocket adapter. The player
  keeps the same tiles; only the server changes.

`ci/gate.sh servers` runs it: two server programs with the street cut 15 m
east of its start, a player who stays on the second, one who walks over
the edge and back with nothing drawn, and one drawn on the desktop who
crosses once.

## Consequences and what is owed

- The address in `--neighbour` must be one both the other servers and the
  players' devices can reach.
- The key and everything else cross the network in the clear until
  connections are encrypted (owed from decision 0010).
- Opening the connection to a neighbour holds the server's frame until
  the neighbour answers or the attempt gives up. A neighbour that is down
  costs the players on this server a pause for each player handed to it,
  and that player is lost between the two.
- The browser client's following is built and not run: no gate step has a
  browser tab cross.
- What does not cross, and that nobody sees over the edge, is recorded in
  open-world decision 0032.
- Areas are typed by hand. Nothing cuts a region into parts, starts the
  servers or checks that the parts cover the map without overlap.
