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
  -118.95, 33.70 to -118.10, 34.32: Malibu to East Los Angeles, the San
  Fernando Valley to San Pedro and Long Beach, about 5,400 km². It takes
  in both earlier regions.
- **Its east and north edges are where one imagery scene ends.** A region
  file names one Sentinel-2 scene, and scene 11SLT stops near 118.08° W
  and 34.33° N. Pasadena and Long Beach are in; Anaheim, Santa Clarita
  and everything east are not. A region across several scenes needs the
  pipeline to take several, which is owed.
- **Tree planting keeps one bit for each 3 m cell of the region** in
  place of a table entry for each cell under a roof or a road. The first
  build of this region was stopped by the machine for want of memory
  while planting trees. The first region's built layer comes out byte
  for byte as it did before the change.

Measured on this machine (4 cores, 15 GB, software rendering), sources
already downloaded but for the buildings:

| | Santa Monica and Palisades | Greater Los Angeles |
|---|---|---|
| Area | 245 km² | 5,400 km² |
| Terrain tiles | 5,206 (94 MB) | 30,118 (523 MB) |
| Built tiles | 3,069 (15 MB) | 30,008 (295 MB) |
| Buildings | 80,009 | 2,292,532 |
| Roads | 20,067 | 423,524 |
| Trees | 118,598 | 1,496,705 |
| Build time | about 6 minutes | 13 minutes |
| Most memory | not measured | 6.5 GB |

`ci/gate.sh greater` builds the region if it is not there, validates it
and plays in two places that are in neither earlier region: on foot on
Hollywood Boulevard and on foot by East Broadway in Long Beach.

## Consequences and what is owed

- The build holds every building and road of the region in memory at
  once: 6.5 GB for this one. A region much larger, or a machine with
  8 GB, needs the built layer made a piece at a time.
- One imagery scene to a region, as above.
- The tiles are built here and hosted nowhere (941 MB on disk). A
  browser cannot reach them until Steve has a place to put them.
- Nothing was measured on a real graphics card.
- The two servers of decision 0013 were not run on this region.
