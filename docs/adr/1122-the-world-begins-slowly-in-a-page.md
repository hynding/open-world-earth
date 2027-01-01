# 1122: The world begins slowly in a page

Status: accepted
Date: 2027-01-01

## Context

In the first frame Bevy sets itself up, and in the next ones all that is in the world does something
for the first time. Those frames take 0.3 s and more, so the world fell behind the clock and did up to
eight steps in the next frame to catch up, which made that one slow as well.

## Decision

In a page the world waits for the first frame. In the next four it takes one step each, and until the
sixtieth frame no more than 0.05 s pass in a frame.

## Consequences

- The world's clock is a few seconds behind what it would have been. Nothing is drawn yet by then.
- The desktop is as it was.
