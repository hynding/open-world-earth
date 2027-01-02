# 0060: Kira gives each voice a track of its own, and can play onto a tape

Date: 2026-12-25. Status: accepted.

## Context

The audio port can now muffle and echo a sound (open-world 0101). In Kira
0.12.6 effects belong to tracks, and every sound shared the main one. Machines
in the cloud have no loudspeaker, so nothing we play had ever been checked
after mixing.

## Decision

- Every voice plays on its own sub-track, with a low-pass filter and a send to
  one reverb track. The track goes when its sound ends.
- The filter is ours, not Kira's. Kira's works its numbers out, a tangent
  among them, for every sample of every voice. Ours does so once for each short
  run of samples, and does nothing at all for a clear voice.
- Pitch as things pass is worked out by the adapter from the velocities it is
  given, between half and twice.
- A limiter on the main track turns the mix down at once when it would be cut
  off, and lets go in about a tenth of a second.
- `recorded` gives an adapter with a tape in place of a device. The desktop
  client uses it for `--sound-file FILE.wav`, also with `--headless`, so a
  scripted session can be measured or listened to afterwards.
- The carousel's organ stands in the Looff Hippodrome and plays from 10 to 22.
  Its waltz is our own.

## Consequences

- The tests measure what comes out: how much a muffled tone loses, that an
  echo dies away, how much higher an approaching tone is.
- The tape is kept in memory until the client closes: about 23 MB a minute.
- Browsers use the same adapter. What it sounds like there has not been
  recorded.
