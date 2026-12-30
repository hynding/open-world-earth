# 0322: A saved game reaches the disk before it takes the old one's place

Date: 2026-12-29. Status: accepted.

## Decision

The desktop's store writes a file beside the old one, has the system put it on the disk, and only
then gives it the name. Without the second step, losing power could leave the new name on an empty
file.

## Consequences

- A save waits for the disk, on the thread that stores it.
