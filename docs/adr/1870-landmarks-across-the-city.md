# 1870: Landmarks across the whole city

Date: 2027-01-02. Status: accepted.

## Context

The world reaches from Santa Monica over all of greater Los Angeles, but the landmarks with a model of
their own stood only by the western shore. Everywhere else a famous building was the block that its outline on the
map gives.

## Decision

- 18 more, each where it stands and as high as it is: the Venice sign, the Santa Monica Civic Auditorium, the
  Annenberg Community Beach House, Griffith Observatory, Los Angeles City Hall, Union Station, the Central
  Library, the Theme Building, the Watts Towers, the Memorial Coliseum, the Rose Bowl, Royce Hall, Pasadena City
  Hall, the Queen Mary, the lighthouses of Point Fermin and Point Vicente, the Korean Bell of Friendship and
  the roundhouse on Manhattan Beach Pier.
- All are public buildings or public monuments, or stand where everybody sees them.
- Left out: the Hollywood Sign, because rights in its likeness are claimed; private buildings,
  whose owners have to be looked into first, as the plan asks; the Vincent Thomas Bridge, whose deck is at the
  wrong height in the tiles; the Hollywood Bowl and Beverly Hills City Hall.
- The parts they share, such as rows of arches, storeys of windows and roofs of tiles, are in `kit.rs`.

## Consequences

- No tiles are made anew. The blocks of the map are cleared where a landmark stands, as for the older ones.
- What stands in tiles that a region does not hold is not drawn.
