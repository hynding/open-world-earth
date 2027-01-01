# 1050: We set how loud a sound is, not Kira

Status: accepted
Date: 2026-12-31

## Context

Kira keeps how loud a sound is in decibels, and turns that into a share for every sample, 48,000 times
a second for each sound. A browser has no instruction for the power that this takes. With the forty
sounds of a busy street it was 10% of all that the page did.

## Decision

- The adapter plays each loaded sound at full loudness in Kira, inside a sound of its own that sets
  the loudness (`loud.rs`). It works the share out at the ends of each short run of samples. Between
  them decibels that change evenly are a share multiplied by the same number each time.
- It takes its commands the way Kira's own sounds do, so changes start and end at the same samples.

## Consequences

- A test plays both beside each other. They differ by less than one part in 50,000, but for the last
  sample before silence.
- Panning, pitch and stopping are Kira's as before.
