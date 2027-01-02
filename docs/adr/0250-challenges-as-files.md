# 0250: Challenges are passed on in a folder, as downloads and on servers

Date: 2026-12-29. Status: accepted. Follows open-world 0450 to 0452.

## Context

Players make challenges in the game and pass them on. The core asks for a file
port; a desktop, a browser and a server each have their own way with files.

## Decision

- **The desktop client uses a folder, `challenges` where it was started unless
  `--challenges` names another.** What
  a player shares goes there. Asking for challenges takes in every `.scenario`
  file in it, and says where the folder is when there are none. A window to
  choose files with would need a library and does not exist on every system.
- **The browser downloads a file and shows its own list to choose from**, with
  nothing but the standard page interfaces.
- **`earth-server --challenges FILE`** keeps what players share and the best
  times, written like the bans: beside the file and moved into its place. A file
  that does not read stops the server from starting.

## Consequences

- The same challenge is not taken in twice, so files can stay in the folder.
- The server's file holds the private numbers of devices, as the bans do.
