# 1230: Loaded sounds share a track and are played by the adapter's own player

Date: 2027-01-01. Status: accepted.

## Context

In a page the sound is mixed on the same thread as everything else. In a mall it took 3.4 ms of
each frame, and up to 5 ms in some runs. Each voice had a Kira track of its own with its own
effects, and Kira's player worked out position, loudness and pan for every sample, also of sounds
too quiet to hear.

## Decision

- `loaded.rs` is a player of our own for sounds that are loaded whole. What a voice is heard with is
  worked out once a run of samples and led across it. A sound that cannot be heard only moves on.
  Samples with one channel are kept as one.
- `way.rs` holds what lies between a voice and the ear: how muffled it is and how much of it goes to
  the echo. All voices lie on one track. What goes to the echo is gathered in a basin that the
  reverb empties.
- Kira still does the output, the tracks, the reverb and the streams.

## Consequences

- Sound in a page takes 1.5 ms a frame where it took 3.3.
- `AudioPort` does not change, and its conformance checks pass as before.
- An effect for every voice belongs in `way.rs`; it is not a track of its own.
- Smaller mesh buffers for the page were tried in the same round, against two stops of a quarter of
  a second while it loads. They gained nothing: the stops come from drawing in software and come and
  go between runs. Bevy's sizes stay.
