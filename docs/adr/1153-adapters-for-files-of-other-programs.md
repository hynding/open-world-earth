# 1153: Three crates read the files of other programs, for the tools only

Date: 2027-01-01. Status: accepted. Builds on open-world 1353 and 1354.

## Decision

`earth-pipeline import FILE --out DIR` makes a mod of a file, offline. Behind it
are three adapters, which no app has:

| Crate | Formats | Libraries |
| --- | --- | --- |
| `earth-import-maps` | CityGML 1 to 3, CityJSON, 3D Tiles 1.0 and 1.1, PMTiles 3 | `quick-xml` (MIT), `flate2` (MIT or Apache-2.0) |
| `earth-import-points` | LAS and LAZ | `las` (MIT) with `laz` (Apache-2.0) |
| `earth-import-usd` | OpenUSD: usda, usdc, usdz | `openusd` (MIT) |

- **The maps are read by us.** The crates for CityGML were weeks old, those for
  PMTiles bring a web client and an async runtime, and there is none for 3D Tiles.
  What is read of each is small, and each list and size in it is checked.
- **Point clouds and OpenUSD are not for writing by hand**, and the two libraries
  are in Rust alone. They were not made for hostile files, so what stops them with
  a panic is caught and is an error. That is another reason why they are in no app.
- `openusd` has one file under the Tomorrow Open Source Technology License 1.0,
  which is the Apache licence with other words on trademarks. It is in no build
  that is given to players.
- Buildings of a PMTiles map get flat roofs at the height the map gives. Points
  make a surface of the highest in each square metre; where they say what is a
  building, each is a thing with walls down to the ground.

## Left out

- **3D Tiles**: implicit tiling, points, and things that stand in many places.
- **CityGML**: rooms, pictures on walls, and things that stand for a library of
  others. Trees and ground are in the game.
- **OpenUSD**: what moves, skeletons, instancers, curves, and materials other than
  the preview surface.
- **Points**: trees and cars.
- **VRM**: see 1151.
