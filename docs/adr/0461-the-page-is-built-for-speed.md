# 0461: The page is built for speed, apart from what only starts it

Date: 2026-12-30. Status: accepted.

## Context

The page was built to be small. It has one thread for the game, so what a frame
costs there decides how smoothly it runs, and the download is kept by the
browser after the first visit.

## Decision

- `web-release` builds for speed (`opt-level = 3`). The libraries that only read
  shaders, scripts, fonts and modules, or that we hardly use, are still built to
  be small.
- An address names each option once, so `rule` takes several rules apart by
  commas: `?play=street&rule=traffic.density=2,holiday.house_share=0`. The page
  also takes `weather` and `weather-seed`, like the desktop.

## Consequences

- On a machine with no graphics card, the page's own work on a street went from
  about 18.5 ms a frame to 15.
- The game's module goes from 13.1 to 15.3 MB as sent (compressed). What it
  first loads of the world comes on top of that.
