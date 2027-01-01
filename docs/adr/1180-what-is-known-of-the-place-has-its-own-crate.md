# 1180: What is known of southern California has a crate of its own

Status: accepted
Date: 2027-01-01

## Context

The bus lines, missions, scenarios, start places and shops of Santa Monica lay in
`earth-composition`, which puts adapters together. The climate, the coast, the lines of tour guides
and 209 translated phrases lay in open-world, which is to serve any world (open-world's decision
record 1380). To change a bus stop meant to touch the crate that chooses a renderer, and whoever
wanted the places without the adapters could not have them.

## Decision

`crates/content/earth-places` holds all of it: `places`, `transit`, `missions`, `scenarios`,
`climate`, `lore` and `phrases`. It is made from the types of the core and depends on no adapter.
`earth-composition` hands its facts to the server and the client, and gives on the four modules that
were its own under their old names.

The client ports are put together in one function, `ClientAdapters::ports`, for the world in one
process and for a client of a server alike.

## Consequences

- A new mission, bus line, place or phrase goes into `earth-places`. A phrase that any world would
  say goes into open-world's own books.
- The world, its numbers and its words are the same as before.
