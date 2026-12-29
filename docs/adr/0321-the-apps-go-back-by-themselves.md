# 0321: The apps go back to a server they lost

Date: 2026-12-29. Status: accepted.

Builds on open-world 0523.

## Decision

- **`Following` holds the address of the server the player is on** and gives it to `Rejoin`, also
  after the player was handed to another server or chose one from the board.
- **The desktop makes each connection on a thread of its own**, as it does for the board: calling a
  server that is not there can take seconds, and the picture must not stand still.
- **While it tries, the board of servers is shown too**, so the player can go elsewhere.

## Consequences

- The WebSocket adapter, which can be cut off without noticing, needs no beat of its own: the core
  notices the silence, for every kind of connection.
- Tried against a real server behind a line that is cut, falls silent, and whose server is started
  again (`drops.sh`, kept with the project's files).
