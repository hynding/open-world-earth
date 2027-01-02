# 0620: A frame is read back once, and becomes a JPEG in the adapter

Date: 2026-12-30. Status: accepted. Follows open-world 0822.

## Context

The core asks for copies of frames, for the album and for films. Bevy reads back one
picture of a window in a frame: a second one asked for in the same frame never comes.

## Decision

- **Everything a frame is wanted for is gathered**, a file or any number of copies, and the
  frame is read back once for all of it.
- **The adapter makes the JPEG**, with the encoder of `earth-codec-image`, at
  quality 88. It makes the picture smaller first if the core asked for fewer pixels.
- **Blur is Bevy's depth of field**, in its Gaussian kind, which runs in a browser as well.
  The f-number follows from how wide the core wants a far point to be, so a long lens blurs
  no more than a wide one, and no circle is wider than a set number of pixels.
- The thin wgpu renderer copies nothing and draws everything sharp, and says so.

## Consequences

- A film of 960 pixels takes the machine as long as it takes to draw and read back 24
  frames for each second of it, on a slow machine many times as long as the film lasts.
- `--capture` takes its own picture: on that one frame a copy may be lost.
