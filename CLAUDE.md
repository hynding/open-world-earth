# Working in open-world-earth

Read `docs/plans/architecture-and-roadmap.md` first, then the one area plan for
your task. Decisions are in `docs/adr/` here and in open-world.

## Rules that are enforced

- **One library, one adapter crate.** A third-party library is named in
  exactly one crate under `crates/adapters/`, and never in an app or a
  composition or content crate. `ci/boundaries.sh` fails otherwise.
- **No library type leaves an adapter.** The public interface of an adapter
  crate uses only standard library and `ow-*` types.
- **Facts of the place live in `crates/content/`**, never in open-world or in
  the composition: climate, places, bus lines, missions, phrases.
- **Every adapter is listed** in `docs/ports-and-adapters.md`.
- **Interfaces live in open-world.** If an adapter needs something a port
  does not offer, change the port there (with its null adapter and
  conformance check), then bump the pinned revision here.
- **Every adapter passes its port's conformance checks** from
  `ow-conformance`, in a test.
- **No panics.** `unwrap`, `expect`, `panic!`, `todo!` and `dbg!` are denied
  outside tests. `unsafe` is denied; an adapter that truly needs it allows it
  on one item with a comment saying why it is sound.
- **Everything public is documented**, with units for every number.

## Before you finish

Run `ci/check.sh`, and `ci/gate.sh` when you changed anything that draws or
starts an app. There are no hosted workflows, by Steve's instruction. Do not
skip or weaken a failing test.

## Conventions

- Commit `Cargo.lock` only with `ci/use-local-core.sh off`.
- Change the pinned framework with `ci/pin-core.sh COMMIT`, in a merge too.
- A list that grows is a slice with one entry on each line, never an array with
  its length in the type. A scenario is one line in `SHIPPED`.
- A new check of play goes into open-world's `play/check/on_engines.rs` and
  nowhere here. Checks wait for what they wait for, never for a fixed time.
- Decision records have no table: `ci/records.sh` lists them and finds doubles.
- The Palisades is shown as it was before January 2025. The fire scenario is
  built only on Steve's explicit request.
- Tunable values live in rule sets or named constants with units.
- Commit messages say what changed and why, in the imperative.
