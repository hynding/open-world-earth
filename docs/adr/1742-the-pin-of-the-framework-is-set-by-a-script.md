# 1742: The pin of the framework is set by a script

Status: accepted
Date: 2027-01-02

## Context

Every branch pins open-world to a commit of its own, in some forty lines of `Cargo.toml` and as
many of `Cargo.lock`. So nearly every merge clashed in both files: 69 and 61 of the last 120 or so.
Settling it by hand takes minutes each time, and a slip in `Cargo.lock` lets a library change its
version unseen.

## Decision

`ci/pin-core.sh COMMIT` writes the pin in both files. In the middle of a merge it also settles the
clashes that are about the pin alone, and begins `Cargo.lock` from this side's, so that no other
library moves. Whatever else clashes in `Cargo.toml` it leaves, and says so. It refuses to run
while the sibling checkout is in use.

The three physics adapters run their checks from one list in open-world (its record 1941), and
lists here follow its record 1940: slices, one entry on each line, no counts, no table of records.

## Consequences

- Tried on four merges of the past, it gave the same `Cargo.toml` as was settled by hand, and a
  `Cargo.lock` that differs in one line at most.
- A branch that needs another version of a library has to ask for it again after such a merge.
