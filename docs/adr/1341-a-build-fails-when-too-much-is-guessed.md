# 1341: A build fails when too much is guessed or is not as it is

Date: 2027-01-01. Status: accepted.

## Context

The plan wants the pipeline to compare its picture of a place with aerial imagery, and to fail when
too many attributes are guessed. It did neither, so nobody knew how far the town was from the
real one.

## Decision

- After the built layer is written it is read back and compared with the survey and the satellite
  picture: tops and roofs of buildings, buildings too many and too few, how much trees cover from
  one block of 50 m to the next, the ground, the shore, and the colours of large roofs.
- `at-most NAME SHARE` in a region file says how much may be guessed or out. A build over a limit
  fails and says which. What it wrote stays, to be looked at. A limit on something that was not
  measured fails too, so that taking the survey away does not pass.
- `earth-pipeline compare` does the same with tiles that are there, writes a list of what is out,
  and with `--around` draws a part of the town over the survey.
- The shares go into the manifest.

## Consequences

- The comparison of buildings is with the survey that they are made from. It shows mistakes of the
  pipeline and of the map, not of the survey. The roofs that mappers tagged agree with it in 19 of
  25 cases.
- A build takes about 10 seconds more.
- A region without `at-most` lines never fails for this.
