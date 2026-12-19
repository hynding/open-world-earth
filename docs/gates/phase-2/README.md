# Phase 2 gate: City and coast

Run on 2026-12-18 and 2026-12-19 with `ci/gate.sh`, on a cloud machine with
no graphics card (software Vulkan for the desktop client, software WebGPU in
Chromium), against the tilesets built by `earth-pipeline` from
`regions/santa-monica-palisades.region`:

- terrain: 5,206 tiles, 94 MB, validator clean (10,012 shared edges compared,
  no mismatches);
- built: 3,069 tiles at levels 11 to 15, from Overture Maps release
  2024-12-18-0, the last before the January 2025 fire. They hold 80,009 of
  the 80,467 buildings found (79,576 with a surveyed height), 20,067 of
  20,180 roads, 118,598 trees, 2,634 place names and 5 piers. The validator
  reports no problems.

The gate in the roadmap reads: every mapped building and road in the region
is present, street-level and aerial views hold the frame targets within the
memory budget of each tier, and the view from the coast reaches the
mountains and Catalina Island.

**The gate is passed in part.** Buildings, roads and the memory budget at
the default tier are shown below. Frame rate, the other tiers, the view to
Catalina and three of the phase's deliverables (an ocean surface, landmark
models and the detail chain for distant buildings) are not, and are listed
under "What was not shown". Phase 3 starts with these carried forward
rather than hidden.

## What passed

Memory is what the client reported for its tiles when the view settled,
against an allowance of 576 MB at the default detail tier.

| Evidence | View | Terrain tiles | City tiles | Tile memory |
| --- | --- | --- | --- | --- |
| `native-globe.jpg`, `web-globe.jpg` | The whole Earth from 14,000 km | 8, to level 1 | none asked for | 5 MB |
| `native-california.jpg` | Southern California from 450 km | 31, to level 6 | none asked for | 70 MB |
| `native-bay.jpg`, `web-bay.jpg` | Santa Monica Bay from 6 km | 90, to level 12 | 186, to level 14 | 204 MB |
| `native-street.jpg` | Standing on Wilshire Boulevard, eye height 1.7 m | 125, to level 15 | 239, to level 15 | 406 MB |
| `native-village.jpg` | Palisades Village from 420 m | 114, to level 15 | 247, to level 15 | 310 MB |
| `native-pier.jpg`, `web-pier.jpg` | Santa Monica Pier from 350 m | 125, to level 15 | 238, to level 15 | 437 MB |
| `native-palisades.jpg`, `web-palisades.jpg` | Pacific Palisades from 900 m | 116, to level 15 | 249, to level 15 | 253 MB |
| `native-ridge.jpg` | Back to the ocean from above the mountains | 127, to level 15 | 280, to level 15 | 350 MB |
| `native-map.jpg` | Map view, straight down from 1,500 m | 43, to level 15 | 37, to level 15 | 229 MB |
| `server.log` | The dedicated server at 60 ticks a second | | | |

- Every view was drawn by the real clients from streamed tiles: buildings
  at their surveyed heights with their roof shapes, roads by class, trees,
  the piers as decks over the water, and place names placed by the interface
  port.
- Buildings left out: 458 of 80,467, whose outlines are smaller than the
  smallest footprint kept (sheds and the like). Roads left out:
  113 of 20,180, which are tunnels and ferry routes.
- From orbit the client asks for no city tiles at all; they are requested
  only where a building would cover more than a pixel or so.
- The Palisades is shown from a data release dated 18 December 2024 and
  imagery dated 4 September 2024. The pipeline refuses a dated source from
  2025 or later, and the client falls back to the `base` state when asked
  for a state the tileset does not hold.
- The street view starts at eye height on the road rather than above the
  roofs: the client holds the start height until the fine terrain under the
  camera has arrived.
- The gate script fails a view whose log has a warning or error, whose city
  tiles are missing, or whose tile memory exceeds the allowance. The first
  run failed on the street view (746 MB of 576 MB); buildings, roads and
  trees now share vertices and the same view takes 406 MB.
- **In the browser**, the same four views were drawn from fetched tiles
  with the same tile counts as the desktop: globe (5 MB), bay (204 MB),
  Palisades (253 MB), all within the browser's 288 MB allowance. Without a
  graphics card a city view takes about ten minutes to load and draw in a
  browser tab, so the gate script now waits up to thirty.
- **The pier in the browser broke its budget**: 437 MB against 288 MB. The
  picture (`web-pier.jpg`) is right, but nothing stopped the tiles in view
  from taking more than the tier allows. The streamer in the core has since
  been changed to draw coarser until the tiles in use fit, and to give the
  detail back when there is room (open-world, `ow-world`, with a test). That
  change is not in the pinned revision these pictures were made with; it is
  re-shown in the browser at the phase 3 gate.
- The headless tests draw the city through the null adapters, check that
  orbit asks for no city tiles, that a missing state falls back, and that
  the map view looks straight down.

## What was not shown

- **Frame rate and smoothness in motion.** As in phase 1: this machine has
  no graphics card, so the targets (60 frames a second native, 30 on the
  web) are still unmeasured. A city view takes five to seven minutes to
  settle and capture here.
- **Other tiers.** Memory was measured at the default tier only, on the
  desktop (576 MB allowed) and in the browser (288 MB allowed).
- **The view to Catalina Island.** The mountains are in the bay, ridge and
  Palisades pictures. No capture looks out to sea toward Catalina, so that
  part is unchecked.
- **The detail chain for distant buildings.** City tiles thin out with
  distance (levels 11 to 15), but there is no merged far-distance stand-in
  for whole districts yet, so buildings stop being drawn beyond the reach of
  level 11.
- **Landmark models.** The piers are plain decks with the buildings Overture
  records on them. The Ferris wheel, the pier sign and other hand-made
  landmarks belong to the model library and are not made yet.
- **An ocean surface of its own.** Open water is still the terrain picture.
  A first attempt to restyle sea tiles looked patchy and was removed (core
  decision record 0010).
- **Surveyed trees.** Trees are planted by rule in parks, along residential
  streets and on wooded land, repeatably from the tile's position; they are
  not individual surveyed trees.
- **Wall and roof textures.** Buildings are flat colours by class and
  height, lit by the sun.
- **Name occlusion and scripts.** Names are not hidden behind buildings or
  hills, and the built-in font covers Latin letters only.
- **Picture sharpness close to the ground.** Still 10 m imagery, for the
  reason given in phase 1; the street view shows it most.
- **Licence position.** The city tiles now hold OpenStreetMap-derived data
  through Overture, so the "ODbL 1.0" label on the tiles describes real
  content. Steve has still to confirm it (decision records 0004 and 0006).
