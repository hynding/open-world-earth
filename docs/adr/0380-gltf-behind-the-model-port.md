# 0380: glTF is read by the gltf library, and its numbers by us

Date: 2026-12-30. Status: accepted. Builds on open-world 0580 and 0582.

## Context

Mods bring models from strangers as binary glTF. The plan (adapters and
formats) had a glTF adapter from the first phase, which was never written.

## Decision

- **`earth-models-gltf` uses `gltf` 1.4** for the text of a file: it reads it
  and checks that what one thing says of another is so. Its `import` feature
  is off, which would read other files and addresses and decode pictures by
  itself.
- **The numbers are read by the adapter**, each place in the file worked out
  with checked sums and looked at before it is gone to. Pictures go to the
  codec port, which has its own limits.
- **Two things are looked at before the library checks a file**, for it takes
  them on trust and stops the program: a mesh whose positions are numbers that
  are not there, and a picture that does not say where it is or of what kind.
  The conformance checks found the first. In a browser nothing can catch it.
- Only what is shown is read: meshes of triangles, base colour, metal,
  roughness, light given off and its strength, vertex colours, holes, and
  materials without light. Files that need an extension it does not know are
  refused, and with them Draco and meshopt.

## Consequences

- Both renderers draw what comes of it: it is plain meshes and textures.
- When `gltf` is brought up to date, every byte of the text of a test file is
  spoiled in ten ways again, and that has to pass.
