# 0940: The air show flies off the beach north of the pier

Status: accepted.

## Context

open-world 1140 has an air show whose aeroplanes follow from the time everybody shares. It knows no
places: where the show is flown is for whoever puts a world together.

## Decision

`earth_composition::air_show_at` gives the middle of the near side of the show and which way out to
sea is. It lies about 500 m from the beach north of the Santa Monica Pier. That is close to the
450 m that real shows keep fast aeroplanes away from a crowd, and near enough to make out the
aeroplanes at 9 m of span. Both the desktop client and the page use it.

The real Pacific Airshow is at Huntington Beach, outside the region. This show is made up and bears
no name.

## Consequences

- The show is seen from the beach, the pier and Palisades Park, and heard up to 3.5 km away.
- The full game check plays the march, the bees and the road that falls in with a picture. It plays
  the missing walker and the aeroplane in trouble without one. What the air show looks like is not
  checked there, because its first pass begins 40 s into the play.
