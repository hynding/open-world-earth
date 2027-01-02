# 1280: A program of its own for those who make mods

Date: 2027-01-01. Status: accepted. Adds to 0280 and 0382.

## Context

To make a mod one began with an empty file, and the client and the server could only say what was
wrong with one that was there.

## Decision

- `earth-mod` begins a mod from a pattern, checks, shows, bundles, unpacks and numbers mods, and
  writes the reference pages. It is an app beside the client and the server, and needs no window.
- It uses the same functions as `--mod` does (`earth_composition::mods`), so there is one judgement.
- Each pattern is a mod that works, and a test checks every one.
- `--mod` takes a folder and a bundle too, and brings what a mod needs: from those that ship, and else
  from beside it. One that is given by name goes before one that was brought.
- There is no store in the game and no download: mods are passed on as files.

## Consequences

- A need that is not found is something wrong with a mod, where `--check-mod` used to say nothing.
- The reference pages are written to `target/reference` by `ci/check.sh`, and not committed.
