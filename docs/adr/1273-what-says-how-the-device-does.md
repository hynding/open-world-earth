# 1273: Two small libraries say what memory the game takes and what the battery holds

Status: accepted.

## Context

Linux says both in files; macOS and Windows want calls to the system, which are `unsafe`.

## Decision

- **`memory-stats`** (MIT or Apache-2.0) for the memory of the program, and **`starship-battery`**
  (ISC), which carries on the older `battery` crate, for the battery. Both are named in
  `earth-platform-native` only. `sysinfo` can do the first and much more, and brings much more.
- **They are asked once a second, and the battery every five,** on a thread of its own: some systems
  take tens of milliseconds to answer.
- **A browser says what it lives on only in some makes,** Chrome and Edge among them. Elsewhere the
  game does not know and draws as if it were plugged in.

## Consequences

- macOS and Windows are compiled for by these libraries and were not tried here.
