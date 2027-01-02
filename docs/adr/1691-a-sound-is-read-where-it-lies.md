# 1691: A run of a sound is read where it lies

Date: 2027-01-02. Status: accepted.

## Context

Some forty sounds play at once on a busy street, and a browser mixes them on the one thread of the
page. For every sample the mixer looked whether the sound begins, ends or comes round there, and
worked out both sides and the loudness with a division and two roots.

## Decision

- Nearly always a run of samples lies inside the sound. Then it is read straight from there, and
  the place in it is counted in whole parts of a sample (32 bits of them).
- Loudness and sides are put on afterwards, eight samples at a time. In those, a sound goes
  from side to side evenly.

## Consequences

- A sound takes a third to a half of the time natively, and about a quarter less in a browser.
- The tests still hold it against what Kira would play, to 0.0001.
