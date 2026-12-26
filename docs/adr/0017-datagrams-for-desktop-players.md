# 0017: Datagrams for desktop players

Date: 2026-12-25. Status: accepted. Adds to 0010.

## Context

Sessions travel over WebSocket, which is one stream: a lost packet holds up
everything behind it until it has been sent again. The core already sends the
state of the world as messages that may be lost, and repeats what matters.
Only the transport kept that from helping. The plan named lightyear; it wants
to own the entities and the prediction, which the core does itself.

## Decision

- **A new adapter, `earth-net-udp`, on the standard library's sockets.** No
  third-party library: the format is small and the port asks for little.
- **Reliable messages** are cut into numbered pieces and sent again, in a new
  datagram, when the one that carried them is passed by three others or not
  answered in time. A window that shrinks on loss bounds what is under way.
  **Unreliable ones** are sent once. Datagrams are at most 1,200 bytes.
- **No caller costs the server anything until answers are known to reach
  it.** A hello is answered with a cookie, made from the address and a key,
  that must be sent back. The answer is shorter than the hello, so the server
  cannot be turned on someone else.
- **Both doors have one number.** A server listens for WebSocket on TCP and
  for datagrams on UDP at the same port, and puts them together in one
  session (`Together`). A player who came over `udp://` is handed on to a
  neighbour over `udp://` as well.
- `--loss-percent` with `--lag-ms` stands in for a poor line, at the
  datagrams themselves.

## Consequences

- The adapter passes the port's conformance checks, delivers 200 messages
  each way in order with 15% lost, and takes half a megabyte over a line of
  100 ms there and back with 5% lost in under 8 s.
- Browsers still come in over WebSocket. WebTransport and TLS stay owed:
  both need a certificate, which is for whoever hosts a server.
- Nothing is encrypted, as before. Someone who can read the line can read the
  session and send in a player's name.
- `ws://` stays the default, because a home router or an office network lets
  it through more often. Players choose `udp://`.
- Servers still speak to each other over WebSocket.
