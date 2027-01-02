# 0440: The page watches its pointer

Status: accepted
Date: 2026-12-30

## Context

In the core's record 0643 the mouse looks around by itself, for which a browser has to hold the
pointer for the page. The browser gives it up for Escape without passing the key on, and it may
refuse the pointer: it does for about a second after Escape.

## Decision

- `PointerWatch` looks every frame whether the page holds the pointer. Lost after it was held is
  the player's doing, and opens the menu. Asked for and not given within a second and ten
  frames is a refusal,
  after which the next click asks again.
- A browser gives the pointer only just after the player has pressed something, unless the game
  gave it back itself. Where neither is so the page does not ask, which would be an error in the
  console, and takes it as a refusal.
- It looks rather than listens: the browser's events would need closures kept for as long as the
  page, for something that is one question a frame.
- On the desktop the system does not take the pointer away, so its adapter never says so; there
  the window losing its focus does the same.

## Consequences

- Leaving the page while the mouse is held, as with Alt and Tab, opens the menu too.
