# 1600: Soil and rock are those of the National Park Service's geologic map

Date: 2027-01-01. Status: accepted. The rules for what lies below are open-world 1800 to 1802.

## Decision

- A region may have a `geology` line that names a geologic map of the National Park Service's
  Geologic Resources Inventory. The first region takes the one of the Santa Monica Mountains National
  Recreation Area, dated 2022-07-12, drawn at 1:100,000. It is public, asks for credit, and is read
  from the archive of data.gov.
- The pipeline takes the map's unit under the middle of each of 32 by 32 squares of a detailed
  terrain tile and turns its name and its description into one of the formations of the framework.
  Water is taken for sand, which is what the sea floor and the beach are.
- Ground that the map leaves out is filled from its nearest edge, up to about 3 km. That is the south
  of Santa Monica. 87 in 100 of the region are mapped.
- The map's own limit holds: an edge may be out by some fifty metres. Nothing shows where it runs.

## Consequences

- Terrain tiles must be made again. They grow by 0.2 MB in 100.
- The map is older than the fire of January 2025 and shows nothing that it changed.
- Other data that we looked at, such as the soil survey, is on hosts that the network policy refuses.
- The other two regions have no `geology` line yet. The same map covers the north-west of Los Angeles.
