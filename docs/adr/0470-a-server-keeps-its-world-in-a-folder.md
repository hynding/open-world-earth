# 0470: A server keeps its world in a folder, and is asked to stop

Status: accepted. Uses open-world 0670.
Date: 2026-12-30

## Context

`earth-server` had files for its bans, moderators and shared challenges, each named by an option of
its own, and nothing for the world. It ended the moment it was sent a signal, so there was no
moment for a last save. The standard library has no way to hear a signal.

## Decision

- `--world FOLDER` keeps the world: a save every minute and one as the server stops, by the
  same `SaveKeeper` that keeps a player's own game, so that a damaged newest save falls back
  on the one before it. The lists and the invitation are kept in the folder too, unless other
  files are named for them.
- The server does not start over a world that does not read, nor in a folder that holds
  somebody's own game. Both are left as they are, and it says so.
- `ctrlc` with its `termination` feature tells `earth-platform-native` of Control-C, of
  SIGTERM, which service managers send, and of the closing of a console on Windows. The frame
  loop then ends as it would by itself. A second signal ends the program at once. Bevy already
  brought `ctrlc` into the lock file. It is MIT or Apache 2.0.
- `stop` typed at the server does the same.

## Consequences

- A server that loses its power goes back a minute at most.
- The link to a private server stays good when it is started again.
- The folder holds the private numbers of the players' devices and is to be kept private.
