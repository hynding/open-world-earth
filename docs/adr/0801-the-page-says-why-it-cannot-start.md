# 0801: A page that cannot start says why, and asks again for what a press allows

Date: 2026-12-31. Status: accepted.

## Context

The game draws with WebGPU and has no older way to fall back on. Without it the page said only
that there were no graphics, after it had loaded the whole game. Yet what helps differs: Safari
before 26 has to be updated, Firefox on Linux has a switch, and a page that is not encrypted gets no
WebGPU from any browser.

Browsers other than Chromium also differ in what they do before a press and when space is short.
Firefox opened the microphone and never heard anything from it when that happened before the first
press. Safari may delete what a page keeps after a week without a visit.

## Decision

- The page looks for graphics first, and loads the game only when there are some. Otherwise it says
  what is missing in that browser on that system, and what to do about it.
- The microphone asks to be heard at every press until it is, as the loudspeaker does (0760).
  A device that cannot leave out echo or noise is asked again without those wishes.
- Once the game runs, the page asks for its kept things to be kept for good. Firefox is left out,
  because it would put a question to the player in the middle of the game.
- What is saved to a file, or read from one, goes through elements that are on the page, as a
  browser may forget the others.

## Consequences

- What the page says about versions gets old. It is all in `whyNoGraphics` in `index.html`.
- There is still no way to play without WebGPU.
