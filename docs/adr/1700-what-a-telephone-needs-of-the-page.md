# 1700: What a telephone needs of the page

Date: 2027-01-02. Status: accepted.

## Context

The page was written for a computer and tried at the size of a telephone. Three things only a
telephone does were missing. Its screen goes dark after half a minute without a touch, in the middle
of a ride or a film. Put on the home screen, the game opened with the browser's bars round it. And
Safari tells neither a page's memory nor, on a telephone, its true number of processors: it says 4 on
every iPhone. Such a device was given the same detail as a laptop.

## Decision

- **The page asks for the screen to stay lit** while it is played on a touch screen and is seen, and
  lets it go dark five minutes after the last touch. A browser that refuses is left alone.
- **The page says that it may open by itself** from a home screen, and its name there.
- **A device without a mouse that does not tell its memory, and tells fewer than 8 processors, is
  taken to have 4 GiB**, and so gets the lowest detail. iPads and newer telephones of other makers tell
  8 and keep the middle one. `?quality=` in the address still decides before all this.

## Consequences

- Whether a real iPhone holds the middle detail is not known, for none was tried. Should it, the rule in
  `probe` of `earth-platform-web` is the one line to change.
