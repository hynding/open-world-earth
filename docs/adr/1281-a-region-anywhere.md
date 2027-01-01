# 1281: A region can be begun anywhere, and from 30 m heights where there are no finer ones

Date: 2027-01-01. Status: accepted. Adds to 0004 and 0011.

## Context

A region file is easy to read and was hard to begin: it names tiles of heights and a scene of
Sentinel-2 that somebody had to look for. The only ground heights were those of the USGS, so a region
had to be in the United States.

## Decision

- `earth-pipeline new-region` asks for a name, a place and a size. It works out which tiles and
  squares cover them, asks the public archives what is there, and writes the file.
- Of a year of pictures it takes the one that shows all of the place with the least cloud, and names
  two more in comments. A cloud over the place itself it cannot see.
- Ground heights may also be `copernicus-30m`, the Copernicus elevation model, which covers the world.
  It is taken where the USGS lacks land that it has. Its licence lets everybody use it with the credit
  that the manifest carries.
- Its tiles end where the next ones begin. Between the two the height of the edge counts.
- The map stays the release that the first regions are from, for that is the one known to read.

## Consequences

- The ground is rougher there, and large buildings and woods are low hills under themselves.
- What the program knows of Santa Monica (missions, bus lines, climate) stays there.
