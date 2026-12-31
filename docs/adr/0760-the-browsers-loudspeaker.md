# 0760: The page feeds the browser's loudspeaker itself, from the first press on

Date: 2026-12-31. Status: accepted.

## Context

A browser refuses every sound until the player has pressed something, and does not make up for
it afterwards: the page has to ask again. Kira's own way to a browser, through cpal, asks once,
when the page loads. So the browser game was silent.

Once it was woken, its sound tore while a street was loading: cpal has 85 ms of sound ready,
and after a longer frame it hurries through what was missed with two pieces heard at once. In
18 seconds after a press, 21 of 425 pieces came too late.

## Decision

- In a browser `earth-audio-kira` has a backend of its own for Kira, `page.rs`, with the page's
  side in `speaker.js`. It asks to be heard at every press while it is not.
- It works sound out 60 ms ahead. When that runs out it goes on from there after a short gap,
  and keeps half as much again ready, up to 350 ms. It comes back down while nothing is missed.
- A page out of sight is silent: it stands still, and what it was playing would go on for ever.
- What ends by itself and is played while the page is not heard is left out. It would all be
  heard at once with the first press.

## Consequences

- Working the sound out takes about a tenth of the page's time, which no earlier measurement
  of the browser had in it.
- A shot is heard 60 ms after it is seen at the best, and up to 350 ms while a street loads.
- Desktop sound is as it was.
