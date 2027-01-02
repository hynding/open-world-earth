# 1123: Shapes and meshes are sent between copies of the program as bytes

Status: accepted
Date: 2027-01-01

## Context

The ports can now send a ready collision shape and a ready mesh to another copy of the program
(open-world records 1320 and 1321).

## Decision

- The Rapier adapter writes Parry's triangle mesh, with the tree it is searched by, through Parry's own
  `serde` support and `postcard`. Those bring four small crates
  with them (`postcard`, `cobs`, `embedded-io`, `serde_arrays`), all named in this adapter alone.
- The Bevy adapter writes what its meshes hold in an order of its own (`sending.rs`). Meshes brighter
  than white are few and go unpacked.
- The browser client hands both to the errands, since the crate that puts the pieces together is also
  part of the server, which knows no renderer.

## Consequences

- A test packs meshes of every layout, sends them and compares all that Bevy holds of them.
- The Avian adapter sends nothing, so with it a page works its shapes out itself.
