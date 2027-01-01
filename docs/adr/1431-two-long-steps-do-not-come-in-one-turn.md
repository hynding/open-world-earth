# 1431: Two long steps do not come in one turn

Date: 2027-01-01. Status: accepted. Adds to 0230.

## Context

A page does its jobs in turns of a few milliseconds and looks at the clock after each step. A turn
with time left began another step however long the last had taken, so a step of 8 ms could follow
another of 8 ms in one frame.

## Decision

Once the game has started, a turn also ends when it would be over if the next step took as long as
the one before it. While the page loads, turns are as they were.

## Consequences

- The first step of a turn is always done, so that jobs never stand still.
- New ground comes a little later while many short steps follow a long one.
