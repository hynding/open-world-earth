# 0030: Encrypted sessions over WebTransport and TLS

Date: 2026-12-25. Status: accepted. Adds to 0010 and 0017.

## Context

Nothing said in a session was encrypted, and a player in a browser had only
WebSocket, where one lost packet holds up all behind it. A page served over
https may not open a plain `ws://` connection at all, so a hosted browser
client could not have joined anything. WebTransport answers both for
browsers: datagrams and streams over QUIC, always encrypted.

## Options

- **WebRTC data channels** reach every browser, and need a second server to
  introduce the two ends and a large library.
- **WebTransport** is one connection to one address. Chromium and Firefox
  have it, and Safari from version 26.4.
- **Our own encryption over UDP** is not something to write ourselves, and
  browsers would not speak it.

## Decision

- **A new adapter, `earth-net-webtransport`**, on `wtransport` (QUIC by
  quinn, TLS 1.3 by rustls). It has the server, and a client for desktops.
  The browser's client is in `earth-platform-web`, on the browser's own.
- **Reliable messages** share one two-way stream. **Unreliable ones** are
  datagrams, or, too large for one, a stream each, given up after a second.
- **`earth-net-tungstenite` also speaks `wss://`**, by rustls. Both use
  aws-lc-rs, which has a key exchange that keeps what is recorded today from
  being read by a quantum computer later.
- **One address, `https://`.** Clients try WebTransport and, if it never
  connects, encrypted WebSocket at the same number, never a connection that
  is not encrypted.
- **`earth-server --encrypt`** makes a certificate at every start and prints an
  address that holds its hash (open-world 0060). It is good for 13 days,
  because browsers take a certificate by its hash alone for at most 14.
  **`--certificate` and `--key`** take the files a web server uses.
- **An encrypted server has no other door**: no `ws://`, no `udp://`, and no
  neighbour that is not encrypted too.
- What strangers can cost is bounded: how many may be connecting, for how
  long, and how much they may have sent and not read.

## Consequences

- Both adapters pass the port's conformance checks. `ci/web-transport.mjs`
  tries the browser's client against the server in Chromium.
- A browser cannot give a WebSocket a certificate's hash, so a browser reaches
  a server started with `--encrypt` by WebTransport or not at all.
- Plain sessions stay the default, for a game on one's own network, and the
  server says that they are not encrypted.
- A server started with `--encrypt` has a new address at every start.
- Three libraries come in with this (wtransport and rustls, and aws-lc-rs
  under them, which is C and assembly and needs a C compiler to build).
- Not tried across a real network, or in Safari or Firefox.
