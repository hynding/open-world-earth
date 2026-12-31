# 0821: WebTransport bears losses, and drops what is old

Date: 2026-12-31. Status: accepted.

## Context

Over a line with an answer in 270 ms and 2% of packets lost, encrypted players saw others 0.4 to 0.6 s late
and unevenly in up to a third of the frames, where UDP was even at 0.1 s. QUIC's usual congestion
control takes each loss for a full line and sends less and less, and what may be lost waited for
its turn in a buffer of a megabyte.

## Decision

`earth-net-webtransport` uses QUIC's BBR, which goes by what arrives and how fast. At most 32 kB of
datagrams wait to go out, and then the oldest is thrown away. The browser's side keeps at most 32
datagrams, each for at most 0.3 s.

Over WebSocket nothing can be lost, so an unreliable message is not sent at all while earlier ones still wait at
this end, in the desktop client, the server and the page.

## Consequences

The same line is now even at 0.1 s with less than 1% of speech made up. The BBR of the library is marked
as experimental there; if it is ever dropped, a controller of our own with the same aim is a small file.
WebSocket stays the poorer way: everything waits for a lost packet, and others are shown 0.4 to 0.6 s
late over such a line. Desktop players without encryption use UDP already.
