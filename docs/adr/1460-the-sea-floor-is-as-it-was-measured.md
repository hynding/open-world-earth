# 1460: The floor of the sea is as it was measured

Date: 2027-01-01. Status: accepted. Takes the place of the modelled floor of 0007
where a region names a measured one.

## Context

The sea floor of the bay was modelled: a slope that grew deeper with the distance from the shore,
made when no host with soundings could be reached. NOAA publishes its models of land and sea floor
on AWS, which can be.

## Decision

- A region may name a measured floor: `sea-floor usgs-coned MODEL DATE PIXEL_M PREFIX TILE...`. The
  kind there is so far is the USGS Coastal National Elevation Database, which puts many surveys of
  the land and of the water together at 1 m. Southern California's is of 2016, from surveys of 1930
  to 2014. It is a work of the United States government: in the public domain, with no limits on
  its use but that nothing critical may rest on it. NOAA's Office for Coastal Management serves it, and
  both are credited.
- Its files hold smaller copies of themselves. Only the copy with a height for every so many metres
  is fetched, by byte ranges: 8 m for Santa Monica, about 200 MB, and 16 m for greater Los Angeles.
- It is used for the sea alone. The land stays that of the 3D Elevation Program, and both are in
  NAVD88, so the shore has no step.
- Where the model has no height the floor is modelled as before. `at-most floor-guessed` bounds how
  much that may be; of this bay it is less than 1 in 1,000.
- Boats' harbours are still dug to their depth where the model has them too shallow.

## Left out

- The game's sea stands at zero in NAVD88. The mean level of the real sea there is about 0.8 m
  higher, so the water is that much shallower than on a chart, and the beach that much wider. To
  put it right the sea of every region has to have a height of its own.
- Sand moves: the beach of 2014 is not that of 2024.
- What lies on the floor, sand, rock or kelp, is still our own draw.

## Consequences

- Terrain tiles must be made again. Their format is the same.
- The shore is about 25 m farther out by the pier. The floor falls more slowly there: 1.2 m
  deep 100 m out where it was 2.5 m, and 12 m deep by 1,150 m where it was 15 m. The breakwater is
  there, and a shoal in the south-west corner that was none is gone. Scripted steps of the gate
  that begin in the water were aimed anew.
