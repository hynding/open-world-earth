# 1151: Packed glTF files are unpacked first, and VRM is glTF with somebody in it

Date: 2027-01-01. Status: accepted. Builds on 0380 and open-world 1351.

## Context

Most models that are offered on the web are packed with Draco or meshopt, and
were refused. VRM files are glTF with notes on who is in them.

## Decision

- **A packed file is unpacked into a plain one**, which then goes the way of any
  other, past the same checks. `meshopt-pure` 1.3 (MIT) and `draco-core` 2.8
  (Apache-2.0) do it, both in Rust alone. How large each part may become is
  known from the text of the file and looked at before.
- Numbers may be in one or two bytes, as `KHR_mesh_quantization` allows, and a
  texture may be moved and turned with `KHR_texture_transform`.
- **VRM 0.x and 1.0 are read for three things:** which node is which human bone,
  which way the figure looks, and its maker's terms. A figure without the bones
  that the format demands is refused. Shading like a drawing, faces that move and
  hair that swings are left out.
- **A bone that points at another is hung on the limb before it**, once, as the
  file is read. VRM 1.0 files have such bones in sleeves, which would stay up
  when the arm goes down.
- The adapter also writes models, with numbers in few bytes. Only the tools use
  that.

## Consequences

- An extension that a file cannot do without and we do not know is named in the
  error.
- No crate for VRM is used: those there are bring a renderer or are weeks old, and
  what is read fits on two pages.
