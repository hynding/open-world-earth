# 0300: Friends come in by a link, to a private server or to a player's own game

Date: 2026-12-29. Status: accepted. Builds on open-world 0500 and the encrypted
sessions of open-world 0060.

## Context

A player could join a server whose address they knew. There was no way to keep
strangers out short of banning them, none for somebody without a server to
play with friends, and nothing to send to a friend but a line for a terminal.

## Decision

- **One link holds everything**: the server, the invitation and, for a server
  with a certificate of its own making, the certificate's hash. The desktop
  client takes it after `--connect`. In a browser it is the page's own address
  with the server and the invitation in its query, and either client takes the
  other's.
- **The list of friends (Y) copies the link** through the platform port. On the
  desktop that is Bevy's clipboard, which was in the build already; in a browser
  the page's, or the older way where a page is not trusted with it.
- **`earth-server --private`** lets in only the invited, and prints the link. Typing
  `invitation` makes a new one, and the old one is void.
- **`earth-client --play START --host PORT`** lets friends into the game one plays:
  both halves run in that program, joined by the connection in memory that a game
  alone has, with the ways in of a server beside it. It is always encrypted, with a
  certificate made for the run, and always private.
- **The doors of a server moved into the composition crate**, as two apps open them now.
- **Random numbers for invitations** come from the system's source for secrets, through
  the desktop platform adapter.

## Consequences

- The link names this computer's address on its own network. Friends elsewhere reach it
  only once the port is let through to it, on TCP and UDP, and with the outside address
  in the link. Nothing here opens ports or passes connections on.
- A game that is hosted ends with its program. It is saved as a game alone is, with what its
  own player has.
- A browser cannot host.
- Safari copies only in the very moment of a key press, which the game's frame may miss.
