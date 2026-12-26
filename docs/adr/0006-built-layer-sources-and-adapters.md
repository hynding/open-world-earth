# 0006: The built layer: Overture Maps, a Parquet adapter and drawn text

Status: accepted, 2026-12-18.

## Context

Phase 2 needs every mapped building and road in the region, as they stood
before the January 2025 fire, and place names on screen. The data has to
come from a host the build machine can reach and under a licence the
project can publish.

## Decision

- **Buildings, roads, piers, peaks and names come from Overture Maps,
  release 2024-12-18.0**, the last release before the fire. Overture keeps
  only its most recent releases, so the release is read from the archive
  kept by Fused on Source Cooperative (an AWS open-data bucket). The region
  file names the release, and the manifest's snapshot rule now checks the
  built layer's date as well as the imagery's.
- **Only the parts of each table that touch the region are fetched.** Each
  collection is a folder of Parquet files of one to two gigabytes with a
  `_metadata` file that gives every row group's place. The pipeline reads
  that, then fetches the matching row groups by range request in 4 MB
  blocks that are kept in the cache. The first region needs about 330 MB of
  downloads and builds its city in under a minute.
- **`earth-table-parquet` is the one crate that names the `parquet`
  library.** It reads a table through any source of byte ranges and returns
  rows as plain values. The pipeline supplies the range source (it shells
  out to `curl`, as its other downloads do) and its own reader for shapes
  in well-known binary.
- **What the data lacks is estimated, and the manifest says so.** In this
  region 99 % of buildings carry a surveyed height. The rest get a height
  from their outline's area. Roof shapes are rarely recorded, so small
  rectangular houses get a hipped or gabled roof and everything else a flat
  one. Wall colours come from a small palette; roof colours lean on the
  ground picture. Trees are placed where the picture is dark green near
  buildings and clear of roofs and roads: they are plausible, not surveyed.
- **Piers get a deck.** A pier outline becomes a low block 7.5 m above the
  sea, and the roads and buildings on it stand on the deck. This is the
  placeholder for landmark structures until the model library has them.
- **Tunnels and ferries are left out**, and counted in the manifest.
- **The detail chain is levels 11 to 15.** Level 15 holds everything;
  level 14 drops paths, service roads and trees; levels 13 to 11 keep only
  larger or taller buildings with simplified outlines and the main roads.
  Names are carried by the levels they can be read from.
- **The Bevy adapter draws the interface port's text.** Widgets are kept in
  a pool of text nodes. Buttons and progress bars are drawn as text only
  and report no presses yet; that comes with the menus in a later phase.
  The font is Bevy's built-in one, which covers Latin letters only.
- **The Bevy adapter turns a depth bias fraction into depth steps.** With a
  32-bit float depth buffer a constant bias is measured in steps of the
  stored value's last place, so `fraction × 2^23` moves a surface by that
  fraction of its own distance.

## Consequences

- Tiles hold OpenStreetMap-derived data from this phase on, so the ODbL
  licence label on the tileset now describes real content, and the credit
  line names Overture and OpenStreetMap. Steve still confirms the licence
  position (decision 0004).
- The archive is a third party's copy. If it goes away, a region's built
  layer can be rebuilt only from the pipeline cache or another copy of the
  same release.
- A city seen from far away shows fewer buildings than exist. The gate's
  count of "every mapped building" is made at the finest level.
- Names in scripts other than Latin will not draw until a wider font is
  bundled.
