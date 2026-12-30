# 0320: A page that stops says so, and saves as it goes

Date: 2026-12-29. Status: accepted.

Builds on open-world 0524.

## Context

When the program stopped at a fault, or the browser took the graphics card away, the last picture
stayed on the page and nothing answered. On a desktop the window closes, which says it. A page that
was closed lost up to two minutes of play.

## Decision

- **The page says what happened over the last picture, with one button, "Carry on"**, which begins
  the page again: with `?continue=1` where the page keeps the game, and as it was where a server does,
  which puts the player back in their place.
- **The lost graphics device is not made anew in place.** Every mesh, picture and material the
  adapter handed over is gone with it. Beginning again takes the same time and cannot go half wrong.
- **What kills the program without its own words**, such as a memory that cannot grow, is caught by
  the page's script.
- **The page stores the save at hand when it is hidden or goes**, and when the graphics device is
  lost. After a fault of the program's own it does not.
- **HTTP 403 and 410 mean that a file is not there.** Stores of files often answer 403 for a name
  they do not hold, and asking again would not help.

## Consequences

- The words on the page are in English, as those it shows while loading are.
