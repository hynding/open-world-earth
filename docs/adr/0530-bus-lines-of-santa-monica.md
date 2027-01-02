# 0530: The bus lines are near enough to the real ones, and ours

Date: 2026-12-30. Status: accepted.

## Context

Buses can run on lines that are given to the server (open-world ADR 0730). The stops in the map
data have no lines and no names. The timetable files that transit agencies publish hold both, but
each has its own licence and would be one more source to fetch, check and credit.

## Decision

- Eleven lines are written down by the corners they pass, near enough to where buses run in Santa
  Monica and the Palisades: `crates/composition/earth-composition/src/bus_lines.txt`. Their
  numbers and ends are ours, and no agency is named.
- The way between the corners is found on the streets of our own tiles by a tool,
  `cargo run --release -p earth-pipeline --example bus_routes`, so the file is made again when the
  tiles change much.
- Stops are named by the streets that cross there. The five tram stations carry the names of
  the places they are at.

## Consequences

- A line ends where our tiles do: lines 1 and 7 at Sawtelle and Bundy and not in Westwood.
- A player who knows the real lines will find that some stops are missing and some turns differ.
- If timetables are wanted one day, the agencies' files can take the place of this one.
