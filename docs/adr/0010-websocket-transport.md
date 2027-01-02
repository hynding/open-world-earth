# 0010: Sessions travel over WebSocket first

Status: accepted (2026-12-19). Decided by Claude on Steve's behalf; he can
reverse it. It departs from the roadmap, which named lightyear.

## Context

Phase 6 puts several players in one world. open-world's decision 0027 keeps
replication (who is sent what, how often, and how a client smooths it) in the
core, because the roadmap's library, lightyear, replicates Bevy entities and
the core has none. What is left for this repository is the transport behind
the network port: carrying bytes between a server and its clients, on the
desktop and in a browser.

A browser page cannot open a UDP socket. It can use WebSocket (everywhere),
WebTransport (not yet in every browser, and it needs a certificate and an
HTTP/3 server) or WebRTC data channels (which need a signalling service).

## Decision

- **One transport for both clients first: WebSocket.** The server and the
  desktop client use `tungstenite` in the new adapter crate
  `earth-net-tungstenite`; the browser client uses the browser's own
  WebSocket through `web-sys` in `earth-platform-web`. A desktop player and
  a browser player join the same server.
- **Framing.** Every message is one binary WebSocket message whose first
  byte says how it was asked to be delivered (0 unreliable, 1 reliable and
  ordered). Both arrive reliably and in order, which the port allows: an
  adapter may deliver better than asked. Messages are at most 1 MiB.
- **Nothing blocks.** Sockets are non-blocking and are read and written in
  `poll`, on the thread that owns the adapter. The server needs no thread
  per player.
- **A delay can be added at either end** (`--lag-ms`), holding everything
  back that long each way, so the gate can show play at a distance.
- **The browser's socket stays on its thread.** The network port must be
  `Send`, and a browser object is not, so the adapter keeps a number into a
  thread-local list of sockets instead of the socket. No `unsafe` is used.
- **A device is known again by a private number** kept in the user's
  configuration folder on the desktop and in the site's local storage in a
  browser. It is sent only to the server joined.

## Consequences

- A lost packet holds up everything behind it (TCP), so play will stutter on
  a poor link where UDP would not. The core already sends less to those far
  away and repeats what matters, which is wasted here but ready for a
  transport that drops.
- No encryption yet: `ws://` only on the desktop. A page served over HTTPS
  may only open `wss://`, so hosting the web client needs the server behind
  a TLS proxy, or TLS in the adapter (a second library, a later decision).
- Owed: a UDP transport for desktop players, WebTransport for browsers that
  have it, and TLS. Each is a new adapter behind the same port; nothing in
  the core or the apps changes but the line that picks one.
