# 0820: The UDP transport goes by how long answers take

Date: 2026-12-31. Status: accepted.

## Context

A datagram that was not answered within about 0.3 s was taken for lost and sent again. Over a line whose
answers take longer, by distance or because it is full, every one was sent again, over and over, and
since only the copies were timed the transport never learnt how long an answer takes. Two players sharing
200 kbit/s were still not welcomed after 45 seconds. The transport also filled a line until it lost
something, so that all that was sent waited behind up to a second of other things.

## Decision

An answer to a datagram that was taken for lost still counts: it says how long the way is, it saves what
it carried from being sent again, and it takes back the slowing down. The first answer is waited for
1.2 s. What is under way at once shrinks when answers come 80 ms later than at their best, before
anything is lost. A loss where nothing waits costs 5% of it, where it was 30%, because many lines lose
some for reasons of their own.

`NetCapabilities::whole_bytes` tells the game what fits in one datagram.

## Consequences

Over such a line 100 kB now goes across in under 12 s beside the game's updates, and those come within
0.35 s. The format on the wire is as it was.
