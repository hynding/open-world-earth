# 0002: Where third-party libraries may be named

Status: accepted, 2026-12-18.

## Decision

A third-party library is named in the manifest of exactly one crate under
`crates/adapters/`. Apps and composition crates depend only on `ow-*` and
`earth-*` crates. `ci/boundaries.sh` enforces this.

Two exceptions:

1. `wasm-bindgen`, `web-sys` and `js-sys` may be named by any adapter that
   talks to the browser. They are the browser's own interface, not a library
   that could be swapped for another.
2. `apps/client-web` names `wasm-bindgen`, because the function the browser
   calls on load must be exported from the crate that is built as the
   module.

## Consequences

Replacing a library means writing one new adapter crate and changing one
line in a composition crate.
