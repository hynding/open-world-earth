# 0381: Sounds are decoded a packet at a time, and Ogg Vorbis is one of them

Date: 2026-12-30. Status: accepted. Builds on open-world 0582.

## Context

Kira decodes a whole file before it says how long it is. A mod's sound may be
made to go on for hours.

## Decision

- `earth-audio-kira` decodes with Symphonia, which is what Kira decodes with
  itself, packet by packet, and gives up as soon as more has come out than was
  allowed. The adapter names both libraries.
- Ogg Vorbis is switched on beside WAV: a tune is a tenth of the size.
- Rates from 1,000 to 96,000 samples a second are taken, and what is no number
  is made silence, which would else go round in the echo for ever.

## Consequences

- Thirty seconds take 11.5 MB decoded, or 23 MB at the highest rate. Eight
  sounds of mods are kept decoded at once.
