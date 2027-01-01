# 1410: Jolt is a third physics engine

Status: accepted
Date: 2027-01-01

## Context

Rapier simulates bodies, and Avian shows that it can be swapped (decision 0012). Both are Rust and
both find what collides with the same library, Parry, so they say little of whether the physics
port leans on it. Jolt Physics is an engine of its own, in C++, free under the MIT licence and
used in large games.

Rust reaches it through one of these:

| Crate | Jolt | State on 1 January 2027 |
| --- | --- | --- |
| `oxijolt` 2.0.1 | 5.7.0, the newest | December 2026, a safe interface, MIT or Apache-2.0 |
| `joltphysics-rs` 0.3.3 | 5.7.0 | wants libclang for the browser's target |
| `rolt` on `joltc-sys` | 5.0.0 | not released since 2024 |

## Decision

- **`earth-physics-jolt` puts Jolt behind the physics port** through `oxijolt`, which no other crate
  names. `--physics jolt` chooses it in the desktop game and on the server. Rapier stays the
  default.
- **It is built from source.** `oxijolt` can fetch a library built by its maker instead. That is
  turned off: a build runs nothing that came ready made. So building this repository now takes
  CMake and a C++ compiler.
- **Places are kept in 64 bits**, which Jolt can be built for. Bodies are where the world says,
  Earth-centred, and the port's movable origin has nothing to do.
- **The browser build has no Jolt.** It can have: 500 boxes ran in Node with nothing but the module.
  It would take the WASI SDK to build (635 MB on disk) and add 545 KB to the 15 MB a page fetches,
  for an engine no player would choose there. If a page needs it, the line to change is the
  target in `earth-composition`'s `Cargo.toml`.
- **An engine that does not start is said in the log, and Rapier takes its place.**

What Jolt does otherwise than the port asks, the adapter makes good:

- A body gets its shape, mass and balance once and for all. The adapter keeps a body back until
  it is first needed, and hands it over again when its colliders change.
- Friction and bounce where two surfaces meet are the port's halfway, not Jolt's own.
- Contacts are told for each pair of colliders, not for each triangle, and not again after sleep.
- Joined bodies do not collide, and a hinge's limits may lie to one side of its rest.
- Bodies may be 6 mm into each other, not Jolt's 2 cm, or people push nothing out of their way.
- It runs on the caller's thread.

What was missing in the port itself is in decision 1610 of open-world.

## How it compares

One core at 2.8 GHz, an optimised build, each engine given the same work through the port:

| Work | Rapier | Avian | Jolt |
| --- | --- | --- | --- |
| A step while 500 boxes fall in heaps | 0.7 ms | 2.2 ms | 2.2 ms |
| A step with 300 loose things on a mesh of 20,000 triangles | 1.1 ms | 2.6 ms | 0.7 ms |
| A step with 2,000 standing bodies beside them | 1.1 ms | 3.3 ms | 0.7 ms |
| A step in which 20 bodies come and go | 1.3 ms | 2.3 ms | 1.3 ms |
| A ray | 1.6 µs | 2.7 µs | 1.6 µs |
| A step's sweep of someone walking | 12 µs | 14 µs | 11 µs |
| Working out that mesh, away from the world | 14 ms | 14 ms | 14 ms |
| A box pushed at 8 m/s slides, at the usual friction | 4.64 m | 4.65 m | 4.59 m |
| A ball let fall 4 m comes back | 0.63 m | 0.63 m | 0.62 m |
| The top of a tower of 12 boxes moves aside in 10 s | 11 mm | 3 mm | 84 mm |

On the real map the automatic player drives the coast for gold in 409.7 s on Jolt and 409.9 s on
Rapier. A recording of that made on Rapier and played back on another engine is put right 50 times
in its 821 marks on Jolt and is never more than 0.33 m off; on Avian 30 times and 0.29 m. One made
on Jolt and played back on it is the same throughout.

## Consequences

- All 223 checks of play and the port's conformance checks pass on all three engines.
- Rapier stays the one to use. Jolt is quicker with many things about on meshes, as in a town,
  slower with heaps of boxes, and its tall stacks lean. Neither is enough to change for.
- Jolt is compiled for processors with AVX2, as all are that meet the game's least hardware. A
  server on one without must be built with that turned off.
- `ci/check.sh` takes longer and more room: on four cores a minute for building Jolt once and four
  for its 223 checks, and 250 MB of disk.
- A check of play written for one engine's adapter goes into all three.
- Not tried: the whole drawn game check on Jolt, Windows and macOS, and Jolt's own worker threads.
