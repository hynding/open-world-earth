# 1660: The practice field is at the airport

Status: accepted
Date: 2027-01-02

## Context

The framework lets a world have one place where nothing counts (its record 1863). It has to have room
for an aeroplane to take off and for a car to go wrong, with nobody in the way.

## Decision

- It is the grass beside the runway of Santa Monica Airport, in `scenarios/try-it-out.scenario`. The
  text is content of `earth-places`, and both the menu and the sessions get it from there, so that
  they are always the same.
- It reaches three kilometres: to the sea for whoever flies, and not as far as the hills.
- No sledgehammer, axe or spade is lent, as what is broken or dug there stays so.

## Consequences

- A server of a part of the map without the airport refuses to take anybody there, and says so.
