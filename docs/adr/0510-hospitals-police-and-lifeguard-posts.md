# 0510: Where the hospitals, the police station and the lifeguards are

Date: 2026-12-30. Status: accepted. Follows open-world 0711 to 0713.

## Context

The simulation asks a world where badly hurt players are brought to, where the
police take somebody, and where lifeguards keep watch.

## Decision

- **Hospitals**: the two in Santa Monica, on 16th Street and on Santa Monica
  Boulevard, and the one in Westwood. They are named by their street and not by
  who runs them, since what happens there is made up.
- **Police station**: the one of Santa Monica on Olympic Drive.
- **Lifeguards**: on the sand 4.5 m before each lifeguard tower of the landmarks,
  facing the sea.
- The places are written down in `places.rs`, on the pavement before the entrance,
  and tried in the game.

## Consequences

- From the Palisades a hospital is 6 km away or more: whoever is hurt there has
  some way back.
- Ambulances and police cars still come from the nearest lane out of sight and not
  from these places, so that help comes in a minute or two.
