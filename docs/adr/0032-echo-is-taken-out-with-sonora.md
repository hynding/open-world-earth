# 0032: The echo of loudspeakers is taken out with sonora

Date: 2026-12-25. Status: accepted. Carries out open-world 0063.

## Options

- **`webrtc-audio-processing`** wraps the C++ library browsers use. It needs a
  C++ toolchain on every machine that builds.
- **`sonora`** is a port of that library to Rust under the same licence
  (BSD). It builds like everything else here and is widely downloaded.
- **`aec3`** is a port of the echo canceller alone, with far less use.
- **Our own adaptive filter** would be small and much worse when two people
  speak at once.

## Decision

- **`earth-echo-sonora`** has the echo canceller only. sonora's noise
  suppression and loudness control are left off.
- **`earth-audio-kira`** listens in at the end of its mixer, so that what is
  taken out is everything the game plays: voices, engines and rain.
- The desktop microphone says that it hears the loudspeakers. The browser's
  says that it does not.

## Consequences

- In the conformance check, a loudspeaker 45 ms away with a room around it is
  taken out to about a thousandth of a percent of its power, and a voice over
  it stays.
- That is a made-up room. It has not been tried with a real loudspeaker and
  microphone: the machines it was built on have neither.
- The canceller needs a second or so of sound to learn a room, so the first
  words after the game starts may bring some echo.
