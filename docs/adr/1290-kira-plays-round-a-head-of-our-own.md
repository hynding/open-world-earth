# 1290: Kira plays each sound through a head of our own when headphones are worn

Status: accepted
Date: 2027-01-01

## Context

Kira places a sound by making one side louder. It has no way of hearing round a head, and no
library for that is in use here. The framework now has `Head` and asks adapters for an outlet and
for a stream of two channels (ADR 1490 and 1492 of open-world).

## Decision

- `earth-audio-kira` puts an `ow_sound::Head` at the end of the way of each sound that has a
  place, only while headphones are chosen. Kira's own panning is then off for it.
- What goes to the echo is taken before the head.
- The page's address and the command line take `headphones` and `no-score`. The page has its own
  list of the options it takes, and both had to be added there.

## Consequences

- Measured in Chromium on a busy street, on a machine without a graphics card: working out the
  sound takes 3.6% of the page's time over loudspeakers and 7.1% with headphones, and no piece of
  it came late. On the desktop, 48 heads at once take 2% of one core.
- Nobody has listened to it by ear, in Firefox or Safari, or on a phone.
