# 0011: A tileset in one file, and a second region

Status: accepted (2026-12-19). Decided by Claude on Steve's behalf; he can
reverse it. The paid geodata adapter the roadmap names for phase 7 is not
built: it needs an account and money, which are his to approve.

## Context

Phase 7's gate reads: both adapter swaps need no change to the core, and a
second region builds from configuration alone. The swaps the roadmap names
are Avian for physics and one paid source of geodata.

Until now the geodata port had one real adapter, the tile store over a
folder of files (open-world's `ow-tile-store`). A seam with one adapter is
a hope. And a folder of 8,279 small files is awkward to host: each tile is
a request, and putting a region on an object store is thousands of uploads.

## Decision

- **`earth-geodata-pack`** is a second adapter for the geodata port. A
  pack (`.owpk`) is a whole tileset in one file: a head, a table of
  contents giving each file's offset and length, then the files end to
  end in path order. `PackedTiles` reads the head and the contents once,
  then each tile as one range of the file, through any storage adapter:
  a disk, or a web address that answers range requests, which an object
  store does. A store that cannot read ranges is asked for the whole pack
  once. It queues, orders by urgency and cancels as the tile store does,
  and passes the port's conformance checks. It names no third-party
  library.
- **The composition takes a tile source, not a folder.** `ClientAdapters`
  and `HeadlessAdapters` hold `Box<dyn GeodataPort>`. Each app picks one
  with `open_tiles(location, ..)`: a location ending in `.owpk` is a
  pack, anything else a folder. `--tiles data/region.owpk` works on the
  desktop client and the server, and `?tiles=URL.owpk` on the web page.
  Nothing in open-world changed.
- **`earth-pipeline pack --out DIR --pack FILE.owpk`** writes a pack from
  a built tileset.
- **A second region is a file.** `regions/downtown-los-angeles.region`
  names bounds, a date and the same public sources as the first region.
  `earth-pipeline build --region` built it with no change to any code:
  3,806 terrain tiles and 24,664 buildings, validated with no problems.
  Shops, people, traffic and wildlife appear there as they do in Santa
  Monica, because none of that code names a place.

## Consequences

- The geodata seam is proven by swapping the adapter under every app.
  It is not proven against someone else's tile format: a paid source
  (Google's photorealistic tiles, Cesium ion) would need its own reader
  and a way to stand players on it. That adapter is still owed and needs
  Steve's account.
- A pack is written whole. Changing one tile means writing the pack
  again; that suits a published region and not a tileset being edited.
- The pack is not compressed beyond what each tile already is.
- The second region shares the first's elevation and imagery sources, so
  it does not show that a region with other sources builds from
  configuration. A region outside the United States needs another
  elevation source than 3DEP, which the region file can name but the
  pipeline does not yet read.
