# 0210: Runs are kept beside the settings, and a sprint to run again

Date: 2026-12-29. Status: accepted. Builds on 0071 and open-world 0410.

## Context

A client can keep a player's best and last run of each challenge. The apps
have to say where. The seven challenges take from two to nine minutes, which
is long for a first try at beating oneself.

## Decision

- **The desktop client keeps runs in the folder of the settings**, under
  `runs/`, one file to a run. Without a settings folder they last until the
  client closes.
- **A page keeps them in the browser's storage for the site**, where the
  settings and saved games are. A run of a few minutes takes about a hundredth
  of the room there. When there is none left the player is told and goes on.
- **An eighth challenge ships, `beach-sprint`**: about 300 m along the beach
  path and back, under a minute for whoever does not stop.

## Consequences

- Clearing a site's data in the browser forgets the best times with the rest.
- Best times do not go from a desktop to a browser.
