# 0621: The browser keeps pictures and moments in its own database

Date: 2026-12-30. Status: accepted.

## Context

Settings, saves and challenge runs lie in the browser's local storage, which holds some 5 MB
of text. Sixty pictures and twelve moments are more than that.

## Decision

- **`KeptFiles`** is a store over IndexedDB, with the paths of the files as keys. The
  page's side is `kept_files.js`; every request is answered at a later poll, as with files
  that are fetched.
- On the desktop the album lies with the player's settings, under `studio`. A film, or a
  picture that is asked for as a file, goes to the folder of `--pictures`.

## Consequences

- A browser may throw the album away when its disk is full, as it may everything of a site.
- A browser that keeps no database, as in some private windows, answers with what is wrong.
  The album then lasts until the page is closed.
