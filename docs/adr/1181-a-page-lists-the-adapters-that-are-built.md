# 1181: A page lists the adapters that are built, and is checked

Status: accepted
Date: 2027-01-01

## Context

The matrix of ports and adapters in the plans is from before the first line of code. It names
libraries that were never taken and leaves out a dozen adapters that were written. The README knew
of seven of twenty.

## Decision

`docs/ports-and-adapters.md` says which adapters there are for each port, where one is chosen and how
another is put in. `ci/boundaries.sh` fails when a crate under `crates/adapters` is not named there.
The plans stay as they are: they are copies of documents that are kept elsewhere.

## Consequences

- An adapter is not finished until it is in the table.
