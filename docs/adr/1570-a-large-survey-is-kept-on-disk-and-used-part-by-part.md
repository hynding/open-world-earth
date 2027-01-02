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
  own squares. What looks up a place, such as the roof of one building, reads pages, of which 160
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
  coarse tile holds 1,500, 900 or 600 buildings at the most, those that are seen best. Los Angeles
  has tens of thousands of pools and its blocks are dense: in Hollywood, Koreatown and Beverly Hills
  a browser tab was to hold 316 to 345 MB of tiles, and may hold 288.

## Consequences

@@
