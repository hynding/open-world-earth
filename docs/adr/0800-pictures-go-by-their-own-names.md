# 0800: In a browser, pictures in shaders go by their own names

Date: 2026-12-31. Status: accepted.

## Context

Bevy's lit material gives pictures and samplers a second name (`let texture = …`). WGSL has that
only as the language feature `texture_and_sampler_let`. Chromium has it, Firefox takes it, and
no Safari up to 27.4 lists it. WebKit's own shader compiler refused 14 of the game's 72 shaders for
it, among them everything that is lit, so the game would have drawn next to nothing in Safari.

## Options

- Wait for Safari. Those with older versions would never be able to play.
- Keep a changed copy of Bevy. It has to be changed again with every version.
- Change the text of the shaders as they come from Bevy.

## Decision

`unnamed.rs` in `earth-render-bevy` puts a picture's own name wherever its second name stands,
before a shader is made from the text. It is only done in a page.

## Consequences

- Shaders of our own must not give a picture or a sampler a second name with `let` either;
  those that do in the plain form are changed as well.
- A new version of Bevy that says it in another way is not caught by the tests, only by
  putting the page's shaders through WebKit's compiler. `docs/other-browsers.md` says how.
