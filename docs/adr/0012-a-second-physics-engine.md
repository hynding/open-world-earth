# 0012: A second physics engine, and Bevy named twice

Status: proposed, 2026-12-19. The exception below is Steve's to approve.

## Context

Phase 7 asks for a second physics adapter, Avian, to show that swapping
the engine needs no change to the core. Avian is not a library that
stands alone: its bodies and colliders are entities and components in
Bevy's entity store, and it runs as Bevy plugins. An adapter for it has
to name `bevy` as well as `avian3d`. The rule here is that one library is
named by exactly one adapter crate, and Bevy is already named by the
renderer.

## Decision

- **`earth-physics-avian` implements the physics port on Avian 0.8.** It
  builds a Bevy app with only the task pool, time, transform and Avian's
  own plugins, takes the entity store out of it, and steps it by hand:
  no window, no renderer, no main loop. The store is private. Nothing of
  Avian or Bevy is in the crate's interface, and the renderer's Bevy app
  never sees it.
- **Bevy may be named by this one further crate.** `ci/boundaries.sh`
  lets `bevy` through for `earth-physics-avian` only. The spirit of the
  rule holds: each engine is still behind one port in one crate, and
  either can be taken out without the other noticing.
- **The engine is chosen by an option.** `--physics rapier|avian` on the
  desktop client and the server, `physics` in the shared options. Rapier
  stays the default. The browser build has Rapier only: Avian's plugins
  start a thread pool, which a page does not have. Recordings are played
  back on Rapier, the engine they were made with.
- **Queries see what was added since the last step.** The adapter keeps
  colliders' places itself when a body is added or moved and brings
  Avian's search tree up to date before the next ray or sweep. A move of
  the origin is taken up at the next step, so rays asked before it are
  still right.

## What the swap needed

No method or type of the physics port changed. The adapter passed the
port's conformance checks and 21 of the 23 play checks as first written.
The other two showed two faults in the core that the first adapter had
hidden or shared, fixed there in decision 0030 of open-world: where a
player is first stood indoors, and the client's lead of its own player
walking into a crate. So the honest count against the gate's "no change
to the core" is: no change to any interface, two fixes to behaviour.

## Consequences

- All 23 play checks and the conformance checks pass on both engines.
- Not yet shown on Avian: height fields (neither adapter has them), a
  drawn session, a shared session over a socket, and speed against
  Rapier. The gate runs one played step on Avian.
- If the exception is refused, the choice is a physics library that does
  not need Bevy, or no second adapter; the crate and this record come out
  and nothing else changes.
