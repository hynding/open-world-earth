# 0823: Letters are drawn in whole sizes

Date: 2026-12-31. Status: accepted.

## Context

Bevy draws a sheet of letters, a megabyte or more, for every size of text it is asked for, and keeps it. The
name over another player shrinks as they walk away, so it asked for a new size in nearly every frame. A page
with a friend walking in sight took 40 MB more every second and would have ended within two minutes; the
desktop client lost memory in the same way.

## Decision

`earth-render-bevy` rounds the size of all text down to whole pixels, so that nothing is wider than was laid
out. The names over players are laid out in whole pixels too.

## Consequences

Memory stays as it is while friends walk about: 400 to 436 MB in Chromium and Firefox over a minute.
Names change their size in steps of a pixel.
