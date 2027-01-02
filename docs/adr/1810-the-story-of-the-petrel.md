# 1810: The story of the Petrel

Status: accepted
Date: 2027-01-02

## Context

Every mission here stood by itself. The framework now lets missions follow from each other and ring
the player up (its decisions 2010 and 2011).

## Decision

- **Six missions are one story**, about a small boat that was cut loose: `the-petrel`,
  `who-cut-the-rope`, `low-in-the-water`, `a-ride-for-dex` or `an-empty-chair`, and `high-water`.
- **It begins face to face.** Marisol stands on the beach north of the pier. Everything after that
  comes by phone.
- **What the player does to people decides it.** How Dex is treated in the second mission decides
  which of two is the fourth, and that decides who is there at the end. What is said to Tamsin in the
  third decides whether she can be called in the last.
- **It uses what the place has:** the bay by launch, the park on the bluff on foot and unseen, the sky by
  helicopter, the streets of the Palisades and the coast road by car, and a storm.
- **Nobody is real**, neither people nor boats nor trade, and nobody dies where a player can see it.

## Consequences

- `ci/scenarios.sh` comes to each of the 22 endings, and a test finds what could never be come to.
- The fire of January 2025 has no part in it, and no fire does.
