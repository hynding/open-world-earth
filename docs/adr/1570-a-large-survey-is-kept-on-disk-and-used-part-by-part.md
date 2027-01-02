# 1570: A large survey is kept on disk and used part by part

Date: 2027-01-01. Status: accepted. Follows 1340 and 1461.

## Context

Santa Monica and downtown Los Angeles are as a laser survey of autumn 2023 found them. The same
survey covers greater Los Angeles, but there it has 4.5 thousand million squares of 1.5 m, 22 GB,
and the pipeline held a survey in memory as a whole. So that region had guessed heights, roofs and
trees. It also had not been built at all since many things began to keep clear of roads and walls:
each of them went through all of the city's roads and buildings, which are millions.

## Decision

- A survey of more than 12,288 squares to a side is measured part by part and kept in one file, in
  pages of 1,024 by 1,024 squares. A page that nothing was measured in, such as the open sea, takes
  no room. Each finished part is noted, so a fetch that was broken off goes on where it was.
- What goes through all of a survey (looking for trees, for buildings the map lacks, and comparing)
  does so a part at a time, with 128 squares more on each side, and keeps what stands on the part's
  own squares. What looks up a place, such as the roof of one building, reads pages, of which 100
  are kept. Trees and added buildings are put in the order of where they are, so the tiles do not
  hang on how the survey was cut.
- The share of a square's points that are soft is of all its points, and no longer of the first
  seven to arrive. Files arrive in another order each time, so two builds of the same region could
  differ in a few trees. Surveys that were kept are fetched once more for this.
- Heights are kept in two bytes, in steps of 2 cm up to 1,000 m and of 20 cm above that, up to some
  3,600 m. Steps of 2 cm alone ended at 1,260 m, and cut off the San Gabriel Mountains.
- What asks for roads, walls, grounds, water and street things near a place looks them up by cells
  of the map.
- Greater Los Angeles is built from the survey, with limits of its own.
- Swimming pools narrower than 1 in 100 of a tile are left out of all but the finest tiles, and a
  coarse tile holds 2,200, 1,200, 900 or 600 buildings at the most, those that are seen best. Los Angeles
  has tens of thousands of pools and its blocks are dense: in Hollywood, Koreatown and Beverly Hills
  a browser tab was to hold 316 to 345 MB of tiles, and may hold 288.

## Consequences

- Greater Los Angeles has 3.6 million buildings, 2.7 million of them measured, and 15.6 million
  trees, nearly all where they stand. Of the buildings the survey saw, 1.6 in 100 have tops more
  than 2 m out, and 2.4 in 100 of the ground is.
- The survey ends at the line of Los Angeles County. In Orange County and the edges of Ventura and
  San Bernardino Counties, heights, roofs and trees are still the map's or guessed. The only laser
  survey of Orange County in the same archive is of 2011.
- Building the region anew fetches about 80 GB and keeps 14 GB. The survey takes about two hours to
  fetch, and the tiles two hours and a half to build, on 4 cores with 16 GB, of which 12 GB are used
  at the most. The tiles take 2 GB.
- Every region's survey is fetched again once, and terrain and built tiles are made again, for
  the pools, the houses far off and the order of trees. No format of tiles changed.
- A tab holds 250 to 284 of its 288 MB in the nine places tried, among them those with the most
  buildings of the whole region, in South Los Angeles.
- What is added to the town and must keep clear of something, or stand near it, asks `near()` or
  `Whereabouts`. Going through all of it works in Santa Monica and never ends in Los Angeles.
