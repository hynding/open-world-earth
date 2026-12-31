# 0960: The page listens to how it is tilted

Date: 2026-12-31. Status: accepted. Belongs to the core's record 1161.

## Context

Browsers say how a phone lies with the angles alpha, beta and gamma of the W3C's
[Device Orientation](https://www.w3.org/TR/orientation-event/), for pages over https. Safari
does so only after the player allowed it, and asks them only while the page handles a touch.
Chrome has had [the same question](https://groups.google.com/a/chromium.org/g/blink-dev/c/ckd2rFmT3PA)
since version 151 and allows it unasked for now. The angles are about the phone and not about
its picture. iPhones and Android count `screen.orientation.angle`
[opposite ways round](https://bugs.webkit.org/show_bug.cgi?id=254863).

## Decision

- `tilt.js` listens only while the game wants to know. It asks for leave at once, and if that is
  refused for want of a touch, again in the handler of each touch, click or key until there is
  an answer.
- A no, or three seconds without a word from a page that is in sight, is a refusal. The game is
  told once and the page stops listening.
- Which way is up follows from beta and gamma alone, in `web_tilt.rs`, where it is tested. How
  far the picture is turned is read from `window.orientation`, which is old but means the same on
  both kinds of phone, and from `screen.orientation` where that is missing.
- A device counts as one that may be tilted when it has a touch screen and the page is secure.

## Consequences

- Tilting does not work on a page over plain http, but for one from the same machine.
- A laptop with a touch screen is offered it, and told after three seconds that it has no sensor.
- It was tried in Chromium with made-up angles, and never on a phone.
- A game window put into another page needs that page's leave for its sensors.
