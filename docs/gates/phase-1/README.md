# Phase 1 gate: Streamed terrain

Run on 2026-12-18 with `ci/gate.sh`, on a cloud machine with no graphics
card (software Vulkan for the desktop client, software WebGPU in Chromium),
against the tileset built by `earth-pipeline` from
`regions/santa-monica-palisades.region` (5,206 tiles, 94 MB, validator clean:
10,012 shared edges compared, no mismatches).

The gate in the roadmap reads: a continuous zoom from the whole globe down
to Santa Monica Pier and a flight to the Palisades hills show no seams or
jitter, at 60 frames per second native and 30 on web.

## What passed

| Evidence | View | Tiles drawn when settled |
| --- | --- | --- |
| `native-globe.jpg`, `web-globe.jpg` | The whole Earth from 14,000 km | 8, to level 1 |
| `native-california.jpg` | Southern California from 450 km | 31, to level 6 |
| `native-bay.jpg`, `web-bay.jpg` | Santa Monica Bay from 6 km | 90, to level 12 |
| `native-pier.jpg` | Santa Monica Pier from 350 m | 125, to level 15 |
| `native-palisades.jpg`, `web-palisades.jpg` | Pacific Palisades from 900 m | 116, to level 15 |
| `native-ridge.jpg` | Back to the ocean from above the mountains | 127, to level 15 |
| `server.log` | The dedicated server at 60 ticks a second | |

- Every view was drawn by the real clients from streamed tiles, on the
  desktop from files and in the browser from fetched tiles, with the same
  tile counts on both.
- Each capture was taken after the client reported the terrain settled,
  with no warnings or errors in its log.
- No seams are visible in any capture, between tiles of the same level or
  of different levels.
- The Palisades is shown from imagery dated 4 September 2024, before the
  fire. The pipeline refuses a dated source from 2025 or later.
- The headless tests fly the tour from orbit to the ground through the null
  adapters and check that the finest tiles load and the camera stands on the
  ground.

The desktop captures here were taken on frame 400; the gate script now uses
frame 300, still well after the terrain settles (frame 87 at most). The
browser part was rerun after its screenshot timed out on the heaviest view;
the capture tool now allows a slow software renderer more time.

## What was not shown

- **Frame rate.** The targets are 60 frames a second native and 30 on the
  web on real graphics hardware. This machine has none: the software
  renderer draws a few frames a second, which says nothing about the
  targets. This part of the gate is open until the client is run on a
  machine with a graphics card.
- **Jitter in motion.** Positions are kept in 64 bits and narrowed only
  after subtracting an origin near the camera, and the captures are sharp at
  eye height 6,400 km from the Earth's centre. Smoothness of a moving view
  has not been judged by eye, for the same reason as the frame rate.
- **Picture sharpness close to the ground.** The imagery is 10 m per pixel
  (Sentinel-2), not the planned 0.6 m (NAIP), because this machine's network
  policy refused every NAIP host. See decision record 0004.
