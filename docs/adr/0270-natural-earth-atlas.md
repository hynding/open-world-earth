# 0270: The names and borders of the world come from Natural Earth

Status: accepted
Date: 2026-12-29

## Context

The viewer names countries, states, cities, seas and mountains and draws borders (open-world 0472).
That needs a source for the whole world that may be passed on, and that the build can reach.

## Decision

- Natural Earth 5.1.2 at 1:10 million, from its S3 bucket, named in each region file as
  `world natural-earth v5.1.2`. It is in the public domain and asks for no credit; the manifest names
  it all the same.
- The pipeline reads its shapes and tables with a reader of its own, straightens lines that a map
  cannot show the bends of, and adds the names on the finest built tiles of the region. A street that
  has its name written many times comes before others.
- `--only atlas` builds it alone, in a few seconds.
- Borders are those of the source, which draws who holds the ground. Lines that countries do not
  agree on are broken.

## Consequences

- Tilesets have to be built once more with `--only atlas` to have names; without it all else works.
- The atlas is built after the built layer, whose names it takes.
