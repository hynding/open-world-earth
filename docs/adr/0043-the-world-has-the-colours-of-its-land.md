# 0043: The world has the colours of its land

Status: accepted, 2026-12-31. Goes on from 0270.

## Context

Away from the region's satellite scenes the globe was coloured by height and latitude alone: the
Sahara was as green as France, and there were no forests, no lakes and hardly any deserts. It is
the first picture whoever opens the world viewer sees.

## Decision

- **The colours come from Natural Earth I** at 1:10 million (`NE1_LR_LC`, 75 MB, from the same S3
  bucket as its names), which shows the cover of the land with no shading and no sea. It is in the
  public domain. A region file asks for it with the line `land-cover natural-earth`; without the
  line the world is coloured as before.
- **Its pale tints are turned into what is seen from space** by a table of 13 pairs
  (`sources/land_cover.rs`), and shaded with our own heights. A tint between two gives a colour
  between theirs.
- The edge of the land, whose tint is mixed with the white of the sea, is left out: there the
  colour is that of the nearest land.
- **Lakes** are laid in from the outlines of Natural Earth's lakes.
- What the coarsest heights show as land far from any land on the map is a shoal, and coloured so.
- The picture is taken out of its archive with the `unzip` command, as files are fetched with
  `curl`.

## Consequences

- The terrain tiles have to be built anew (`--only terrain`); their format does not change.
- Round the region's own scenes, up to downtown and Catalina, the ground also takes these colours.
- The pipeline needs about 0.5 GB more memory while it makes the terrain.
