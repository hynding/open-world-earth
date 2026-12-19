# 0004: The terrain pipeline and its sources

Status: accepted, 2026-12-18.

## Context

Phase 1 needs real ground for Santa Monica and Pacific Palisades, set in a
whole globe, built by a repeatable program from open data. The Palisades
must appear as it was before the January 2025 fire.

## Decision

- **`pipeline/earth-pipeline` builds a tileset from a region file.** A region
  file (`regions/*.region`) lists the area, the snapshot date and the
  sources. `earth-pipeline build` downloads what is missing into
  `data/cache`, writes tiles to `data/tiles` and validates them;
  `earth-pipeline validate` checks an existing tileset. Neither folder is
  committed.
- **The pipeline follows the adapter rule.** It names no third-party
  library. Raster files are read through `earth-raster-tiff` and pictures
  through `earth-codec-image`. Downloads use the `curl` command, which
  honours the machine's proxy and certificates.
- **Levels.** The whole globe is built to level 5 (about 600 km tiles), the
  region's surroundings to level 10, and the region itself from level 11 to
  level 15 (about 600 m tiles, 2.4 m between picture pixels, 9.5 m between
  heights).
- **Heights.** USGS 3DEP 1/3 arc-second (about 10 m, bare earth) inside the
  region; Mapzen Terrarium tiles everywhere else. Sample positions come
  from one whole-number grid per level, so neighbouring tiles agree exactly
  along shared edges, and the validator checks every shared edge.
- **Ground colour.** One cloud-free Copernicus Sentinel-2 scene from 4
  September 2024 (10 m), blended in from level 8. Outside it, and at coarse
  levels, colour is drawn from height and slope with hill shading.
- **The snapshot date is enforced.** A dated source on or after
  `snapshot-before` (1 January 2025 for this region) stops the build.
- **The manifest records provenance.** `manifest.json` lists every source
  with its address, date, licence and attribution, and `ATTRIBUTION.txt`
  holds the credit line the client must show.

## What this is not, yet

- **The picture is 10 m, not the planned 0.6 m.** The plan names NAIP
  aerial imagery. Every NAIP host (USDA, Microsoft Planetary Computer, the
  public Azure mirror) was refused by this build machine's network policy,
  and the AWS copy charges the requester. Sentinel-2 was reachable and is
  honest about the date. From a few hundred metres up the ground is soft.
  Allowing one NAIP host, or building on another machine, replaces it with
  no code change beyond a new source module.
- **Sea-level heights are used as ellipsoid heights.** The geoid is about
  35 m below the ellipsoid near Los Angeles. Everything in the world shares
  the same offset, so nothing is misplaced relative to anything else; a
  geoid model arrives with the data that needs true ellipsoid heights.
- **The sea is drawn flat at height zero.** Depths are not used. Water
  arrives in phase 3.
- **The polar rows of the globe are stretched** because Terrarium stops at
  85 degrees. They are a few pixels at the poles.
- **The licence label on the tileset needs Steve's confirmation.** The
  decision log says baked map data is ODbL, which was written with
  OpenStreetMap in mind. These tiles hold no OpenStreetMap data yet: USGS
  data is public domain and Copernicus and Mapzen data need attribution
  only. The manifest carries the ODbL label for now.
