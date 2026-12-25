# 0031: Speech is packed with Opus, in Rust

Date: 2026-12-25. Status: accepted. Adds to 0006 and 0010.

## Context

Players speak to each other (open-world 0061). That needs a codec that is the
same in a desktop program and in a browser tab, a microphone in each, and
sound that is played as it arrives.

## Options for the codec

- **libopus through C bindings** is the reference, and does not build for the
  browser without a second toolchain.
- **The browser's own WebCodecs** has Opus, and the desktop does not have
  WebCodecs, so there would be two codecs to keep in step.
- **ropus**, a port of Opus to Rust, builds for both and needs nothing else.

## Decision

- **`earth-voice-opus`** packs speech with ropus at 24 kbit/s, about 3 kB a
  second, for every client. The composition crate puts it in, so no
  application can have another.
- **`earth-microphone-cpal`** listens to a computer's default microphone, on
  the same library Kira plays through.
- **`WebMicrophone`** in `earth-platform-web` listens in a browser, which asks
  the player first. It gives a microphone only to a page at an https address
  or on the same computer. The browser takes echo and noise out.
- **`earth-audio-kira`** plays streams with a sound of its own that is fed from
  outside. When nothing has come it is silent and goes on.
- `--microphone tone` hears a tone instead, so that voices can be tried on a
  computer with no sound devices.

## Consequences

- Each adapter passes its port's conformance checks. The decoder is given
  20,000 packets of noise, since strangers choose what it reads.
  `ci/web-microphone.mjs` tries the browser's microphone in Chromium.
- ropus is young and has few users. It is behind the port, and libopus could
  take its place on desktops without a change to what is sent.
- On a desktop with loudspeakers, others may hear themselves back: nothing
  there takes the echo out. Headphones avoid it.
- No one has listened to it: the machines it was built on have no sound
  devices. What is checked is that the sound that comes out is like the sound
  that went in.
