# 0260: Arabic is drawn in Noto Sans Arabic, and a page asks the browser how to begin

Date: 2026-12-29. Status: accepted. Builds on 0026 and open-world 0460 to 0463.

## Context

Fira Mono (0026) has no Arabic letters. And a browser already knows if its owner wants little
motion or more contrast, which the page never asked.

## Decision

- **The renderer's adapter also holds Noto Sans Arabic at medium weight**, cut down to the
  Arabic block with all its joined forms, with its licence beside it: the SIL Open Font
  License 1.1. It is 51 kB.
- **Only a line with Arabic in it asks for that font, after Fira Mono**, so that names, digits
  and marks look as they do elsewhere. The engine joins the letters and orders the line; an
  unseen mark at its start has it run from the right even where a name begins it.
- **On a first visit the page starts with no flashing lights and a still camera where the
  browser says "reduced motion"**, and with a dark ground behind letters where it says "more
  contrast". What the player chose before wins.
- **The picture has a name and a hint for screen readers**: how to have the game read aloud.

## Consequences

- Hebrew and other scripts need a font each, added the same way.
- On the desktop the player chooses these themselves: there is no one place to ask.
