# 0070: Rhai runs in a browser tab

Date: 2026-12-25. Status: accepted. Replaces in part 0009 (the interpreter's
thread) and 0015 (which adapter a browser tab has).

## Context

The Rhai adapter ran each script on a thread of its own, since Rhai's
callbacks must own what they use and the host is only lent for one call. A
page has no thread to give, so a browser tab ran only scripts written in
WebAssembly text. All but one of our scenarios are written in Rhai.

## Decision

- **The interpreter runs on the thread that calls it.** For the length of a
  call the host stands in a scoped thread-local, where the callbacks find
  it. Outside a call there is nothing there, and a callback that finds
  nothing gives the script an error.
- **The scoping is `scoped-tls-hkt` 0.1.5**, a small crate made for lending a
  value with a lifetime in this way. The `unsafe` it takes is in there and
  not in ours. It is used in the Rhai adapter alone.
- **A browser tab has both languages.** `Scripts` no longer differs between
  builds.
- **Scenarios that ship can be asked for by name** everywhere, as
  `scenario=NAME`, because a page reads no files. One with a start of its own
  needs no `play` option.

## Consequences

- A call into a script costs no hand-over between threads.
- The operation budget still ends a script that does not stop. It now ends it
  on the server's own thread, so the budget is what bounds a slow script.
- The storm run in WebAssembly text stays, as the proof of the second
  adapter.
- The page now holds Rhai's interpreter as well: its module is 33.0 MB, or
  10.1 MB compressed. How much of that is Rhai was not measured.
