# 0014: A region the size of a city

Status: accepted (2026-12-19). Decided by Claude on Steve's behalf; he can
reverse it.

## Context

Phase 7 names greater Los Angeles. The first two regions are 245 km² and
39 km². Nothing had shown that the pipeline, the tile format or the
clients hold up when a region is twenty times that.

## Decision

- **`regions/greater-los-angeles.region` is the third region**, and like
  the second it is a region file and nothing else. Its bounds are
  -118.95, 33.70 to -117.65, 34.45: Malibu to Pomona, Santa Clarita and
  the San Gabriel Mountains to San Pedro, Long Beach and Anaheim, about
  10,000 km². It takes in both earlier regions.
- **A region file may name several imagery scenes**, one `imagery` line
  each. Neighbouring Sentinel-2 scenes overlap by some kilometres and
  each already fades out over its last 6 km, so where two cover a place
  their colours are mixed by how far each is trusted there. This region
  names four scenes from one pass on 4 September 2024, so no seam of
  season or light shows between them. A region with one scene builds
  byte for byte as before. Scenes of one kind are credited once.
  The region was first built on one scene (5,400 km², ending near
  118.10° W and 34.32° N) and widened once this was in.
- **Tree planting keeps one bit for each 3 m cell of the region** in
  place of a table entry for each cell under a roof or a road. The first
  build of this region was stopped by the machine for want of memory
  while planting trees.
- **Buildings are read from the archive one row group at a time** and
  each group is dropped once its buildings are sited. Reading all the
  rows of the region at once was where the memory went: 1.7 GB before
  reading buildings and 6.3 GB after, for the 5,400 km² region. Read by
  the group, that region's built layer peaks at 3.4 GB and comes out
  byte for byte the same. Roads are still read whole, because a road's
  name goes on its longest stretch.
- **The city is built and let go before the ground's own sources are
  loaded** (2026-12-24). It loads the heights, and of each imagery scene
  only the full-size pixels inside the region, which is all that planting
  trees reads. Tiles are cut and written a band of rows at a time, 2,048
  tiles at most. The city of greater Los Angeles now peaks at 3.9 GB
  where it took 6.3 GB, and comes out byte for byte the same.

The first region's built layer comes out byte for byte as it did before
each of these changes.

Measured on this machine (4 cores, 15 GB, software rendering):

| | Santa Monica and Palisades | Greater Los Angeles |
|---|---|---|
| Area | 245 km² | 10,000 km² |
| Imagery scenes | 1 | 4 |
| Terrain tiles | 5,206 (94 MB) | 51,038 (992 MB) |
| Built tiles | 3,069 (15 MB) | 49,104 (612 MB) |
| Buildings | 80,009 | 3,603,034 |
| Roads | 20,067 | 743,873 |
| Trees | 118,598 | 2,682,341 |
| Build time | about 6 minutes | 30 minutes, with 3 GB of sources to fetch |
| Most memory | 1.4 GB (city) | 3.9 GB for the city, then 3.8 GB for the ground (its first 1,500 tiles) |

`ci/gate.sh greater` builds the region if it is not there, validates it
and plays on foot in four places that are in neither earlier region:
Hollywood Boulevard, East Broadway in Long Beach, the middle of Pomona
and Valencia in Santa Clarita. The last two are each coloured from a
different scene than the first two.

## Consequences and what is owed

- The build still holds every sited building, road and tree of the
  region until the tiles are written, and reads the roads whole. A region
  several times larger needs its features read a piece at a time too.
- A scene is chosen by hand and named in the region file. Scenes from
  different days would show a change of light where they meet.
- The tiles are built here and hosted nowhere (1.7 GB on disk). A
  browser cannot reach them until Steve has a place to put them.
- Nothing was measured on a real graphics card.
- The two servers of decision 0013 were not run on this region.
