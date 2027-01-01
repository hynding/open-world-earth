# 1340: The town is as a laser measured it

Date: 2027-01-01. Status: accepted. Adds to 0006 and 0029. The ground in the
hills was put right in 1461.

## Context

The map has an outline for nearly every building and a height for most, hardly any roof shapes,
and no trees. The pipeline guessed the rest. Set beside a survey, 22.8 in 100 buildings were more
than 2 m too high or too low, half of the flat roofs were pitched and a quarter of the pitched ones
flat, 1,173 buildings stood where there was nothing, and trees covered 6 in 100 of the town's open
ground where they cover 40.

## Decision

- A region may name a survey: `survey usgs-lidar NAME DATE LEVELS`. It is a point cloud of the USGS
  3D Elevation Program, in the public domain, read from its public archive. `earth-import-points`
  reads the files, as it does for the mod maker.
- The survey of Los Angeles was flown over this area from 15 October to 8 December 2023, a year
  before the Palisades fire. The rule of `snapshot-before` holds for it, and a point measured after
  the day that the region names is refused.
- It is kept as a grid of 1.5 m: the highest point, the ground, and how soft the square is, which
  is the share of flashes with several echoes. Leaves are soft and roofs are not.
- A building is as high as it was measured, and its roof is flat, hipped or gabled as it was. What
  the map says of a roof's shape still wins. Where trees hide a roof the map's height stays.
- A building is left out if the ground inside its outline is bare, unless somebody changed it on
  the map after the survey: then it may be new. One is added where a roof was
  measured, the map has none, and a rectangle or an L fits it.
- Trees stand where one was measured, as high and as wide. Streets still choose the species, by
  what fits the height and width best, and `slender-trees` says what stands where a tree is six
  times as high as its crown reaches, which here is a fan palm. `most-trees` bounds how many a hectare has beside the
  streets, because a browser's memory does.
- Flat roofs of 400 square metres and more lean further to the colour in the picture.

## Left out

- The ground itself. In the town it agrees with the survey to a few centimetres. In the hills half
  of it is within 0.8 m and a quarter is more than 2 m out, and new ground would move every road.
- A region without a survey is built as before. Its guesses are the same.
- Species, colours of walls, and what is under trees: no laser sees those.
- No building is named and nothing is added to what the map says of whose it is.

## Consequences

- Built tiles must be made again. Their format is the same. The first build fetches about 2 GB
  and keeps 0.5 GB of it; later ones take half a minute longer than before.
- There are 644,000 trees where 182,000 were, and the finest built tiles take 18 MB and not 13.
