# 0015: A second scripting adapter, WebAssembly

Status: accepted (2026-12-20). Decided by Claude on Steve's behalf; he can
reverse it. It departs from the plan in one named way, below.

## Context

The plan has a second adapter built for each of the ports most at risk,
to show the seam can be swapped: physics (Avian, decision 0012),
scripting (WebAssembly) and a viewer-only renderer. Scripts ran on Rhai
alone. The Rhai adapter runs a script on a thread of its own, so a
browser tab, which has none to give, ran no scripts at all.

## Decision

- **`earth-script-wasm` is the second scripting adapter.** A script is a
  WebAssembly module in the text format. The functions the core may call
  are its exports that take and give `i32` handles. Values cross as
  handles the adapter holds for one call, made and read through seventeen
  imports from a module named `ow`; text goes through the script's own
  memory. The crate's documentation is the reference.
- **The interpreter is wasmi, not wasmtime.** The plan named wasmtime,
  with the browser's own engine on the web. wasmi is one library that
  builds for the desktop, the server and a browser tab alike, so there is
  one adapter and not two, and no bridge to the page's engine. It counts
  fuel, which is the port's operation budget; it bounds memory; and a
  call into it can be paused at a host function and resumed with the
  answer. It is an interpreter: slower than wasmtime's compiled code by
  an order of magnitude, which a scenario's few calls a second do not
  feel.
- **No thread.** A host function is reached by pausing the script,
  asking the host on the caller's stack, and resuming. That is why this
  adapter runs in a browser tab and the Rhai one does not.
- **Limits.** Eight units of fuel for each operation of the budget; 16 MB
  of memory; 4 MB of values held in one call; one fresh copy of the
  script after any call that fails. What a script keeps in its memory
  and globals lasts between calls that end well.
- **Each script runs on the adapter for its language.** `Scripts` in
  `earth-composition` is one scripting port over both adapters. A script
  that begins `(module` is WebAssembly text; anything else is Rhai. The
  apps hand over `Scripts` and never name an adapter, so a scenario file
  needs no word about its language and a recording replays on whichever
  adapter its script wants. A browser tab has only the WebAssembly one
  (both, since 0070).
- **`scenarios/storm-run-wasm.scenario`** is the storm run with its
  script in WebAssembly text, and `scenario=storm-run` asks for it by
  name, which is how a browser tab, which reads no scenario files, gets
  a scripted scenario.

Nothing in open-world changed for the adapter. One check gained a way to
be given its scenario as text (`check_replay_of`), because the core's
storm run is written in Rhai.

Shown: the port's conformance checks and the adapter's own limits in
`ci/check.sh`; the storm run recorded and replayed to the same world on
this adapter, headless in a test and on the street in `ci/gate.sh
scale`; and the same script bringing on the storm in a browser tab.

## Consequences and what is owed

- WebAssembly text is written by hand here. A real author would compile
  from a language of their choice; the adapter takes text only, because
  the port takes a script as text. Binary modules need the port to take
  bytes.
- Fuel is not the same measure as Rhai's operations. Eight to one is a
  guess that lets the same budget serve both.
- The two adapters do not share a script's state, and a scenario has one
  script, so nothing mixes languages.
- No speed was measured.
- The viewer-only renderer, the third of the planned second adapters, is
  not built.
