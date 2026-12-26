# 0009: Rhai for scenario scripts, rules from the command line, and replays on the server

Status: accepted, 2026-12-19.

## Context

Stage 3 of phase 4 in open-world (its decision record 0014) gives the play
session a clock, weather, traffic, wildlife, scenario scripts and
recordings. The scripting port had only its null adapter. This repository
has to run scripts, let a person choose the time, the weather and the rules
when starting a client, and show a recorded session coming out the same on
the headless server.

## Decision

- **Scripts are Rhai**, in the new adapter crate `earth-script-rhai`, the
  language the plan named. Rhai is built without modules, without a clock
  and without custom syntax, and `eval` is switched off, so a script can
  reach nothing but the host functions the server offers. Every call has
  the operation budget the port passes; text, lists, nesting and call
  depth have fixed limits in the adapter.
- **A call the script does not define goes to the host.** Rhai's
  `on_missing_function` hook hands the adapter every call to a function
  that neither the script nor Rhai defines; the adapter passes it to the
  host the server lent with the call. The adapter therefore knows none of
  the host's names and the port did not have to change. A Rhai built-in
  with the same name and argument types wins: `log(2.0)` is a logarithm,
  `log("text")` is the host's log. The hook is behind Rhai's `internals`
  feature, whose shape may change between releases, so the version is
  held to 1.27.
- **The interpreter runs on a thread of its own, and no `unsafe` is
  used.** (No longer: see 0070.) Rhai's callbacks must own what they use, but the host is only
  lent for the length of one call. Rather than smuggle a pointer, the
  adapter keeps the interpreter on a worker thread: a call sends the
  worker an order, and the calling thread serves the script's host calls
  until the worker reports the result. The host is touched only by the
  thread that lent it. Nothing runs between calls, so the order of
  events is the same every run. The cost is two thread hand-overs for
  each call and each host call, a few microseconds each.
- **The browser client cannot run scripts yet.** (It can: see 0070.) A page has no thread to
  give the interpreter. The browser client hands over the null adapter
  and a scripted scenario says it cannot run. The built-in scenarios
  have no scripts and play as before.
- **Options.** `time` now sets the session's clock, not only the hour;
  `time-rate` sets the rule `time.speed` when playing; `weather NAME`
  holds one kind of weather; `weather-seed N` picks the run of weather;
  `rule NAME=VALUE` sets any rule and may be given many times. The
  desktop client adds `--rules FILE`, `--scenario-file FILE` and
  `--record FILE`, which read and write files and so do not belong in the
  shared options.
- **A recording is saved when the desktop client closes**, from the
  server half's world, to the file named by `--record`.
- **`earth-server --replay FILE` plays it back** on a headless server
  with Rapier, the Rhai adapter and the same tiles, as fast as it will
  go, and exits with a failure if any digest differs.
- **`earth-server --day START` watches a day** pass around one player on
  the real tiles and writes what each hour held. It is how the gate
  shows a 24-hour day: a day at 240 times real speed takes eight seconds
  headless, and would take most of an hour drawn in software.
- **`FileStorage` can settle**: it counts the requests its worker threads
  hold and `settle` waits for them, then hands the answers on in the
  order they were asked for. A recorded or replayed session waits for
  its tiles each tick, so the ground arrives on the same tick each run.

## Consequences

- A session recorded in the desktop client replays exactly on the server
  only when both are the same build, with the same tiles. A recording
  carries no fingerprint of either; one is owed before recordings are
  kept or shared.
- Scripted scenarios do not run in the browser until the interpreter can
  run without a thread there.
- Rain and cloud are told to the player (the line under the money shows
  the clock and the weather) and dim the light, but are not drawn.
- `scenarios/storm-run.scenario` is the first scenario kept in this
  repository rather than built into the core, because its script is in
  this repository's script language.

## Alternatives considered

- **Registering each host function with Rhai by name.** It needs the
  list of names and argument counts to cross the port, and a second
  place to keep in step with the server. The hook needs neither.
- **A pointer to the host kept for the length of the call, behind one
  `unsafe` block.** Faster by a few microseconds a call and it would
  work in the browser. Refused for now: the thread costs nothing that
  can be measured at sixty calls a second, and the rule against `unsafe`
  is worth more than the browser running scripts this month.
- **Recording a day in the drawn client for the gate.** Slow in software
  rendering and it shows nothing the headless day does not, except the
  light, which one capture in the rain shows.
