# 1731: The far parts of the city have what home has

Date: 2027-01-02. Status: accepted.

## Context

All of greater Los Angeles can be walked and driven, but a player who was hurt in Long Beach woke
up in Santa Monica, its fires were fought by nobody, trams stopped at places without names, no cab
went there, and nothing was said to be done there.

## Decision

- **`far_places.txt`** of the content crate lists 85 hospitals, 90 police stations and 281 fire
  stations from Overture Maps' places, and 34 places for cabs chosen by hand. Those near home
  stay in `places.rs`, with the names of their streets.
- **A hospital or a police station is called after its part of the city**: `the hospital in {}` is one
  phrase in every language.
- **The 83 other stations of the trams have their names**, from the same map.
- **Of things to do that are called the same only the nearest is offered.** So aeroplanes, trains,
  trams and beaches are listed wherever they are, and the list at home is no longer for it.

## Consequences

- A new kind of place for the whole city is a kind in the file and a line of code.
