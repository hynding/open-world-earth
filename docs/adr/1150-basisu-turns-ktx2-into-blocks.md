# 1150: The basisu library reads KTX2

Date: 2027-01-01. Status: accepted. Builds on open-world 1352.

## Context

The reference library for Basis Universal is C++, which a browser build and our
rule on `unsafe` both speak against. `basisu` 0.1.1 is the same transcoder in
Rust, under Apache-2.0, with no code of others in it.

## Decision

- `earth-codec-image` reads KTX2 with `basisu`: pictures in ETC1S and in UASTC,
  with or without Zstandard.
- **Every size is worked out before anything is unpacked**, from the head of the
  file, with the largest side, the number of copies and the bytes of each level
  held against what is allowed.
- Blocks are BC1 or ETC2, as the port asks, which the game packs its own pictures
  in too. Pictures with holes come as plain dots, for neither holds them.
- WebP is not read: a mod has PNG, JPEG and KTX2, and a fourth wins nothing.
- The tables of the library make the browser build larger by 0.8 MB, 0.4 MB as it is
  sent.

## Consequences

- Pictures in KTX2 for high dynamic range are refused.
- The library is young. Its adapter is one file, and the tests spoil every part
  of four small files.
