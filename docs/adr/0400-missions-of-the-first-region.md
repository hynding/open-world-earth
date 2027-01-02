# 0400: Four missions, with invented people at real places

Date: 2026-12-30. Status: accepted. Follows open-world 0600 to 0602.

## Context

The first region needs missions. Its places are real, and people live there.

## Decision

- **Four ship**, in the `missions` folder, built in like the scenarios: a ring
  lost in the sand, a brother who slips away every afternoon, an actor with two
  places to be at once, and a hiker with a turned ankle. Each has three or four
  endings, and none is the right one.
- **Everybody in them is invented, and so is what happens.** They keep to public
  places: the beach, a park, a street, a trail. No home, business or person that
  exists has a part.
- **Nobody calls out near a place where players start**, so that whoever comes to
  look about is left alone.
- `earth-server --attempt MISSION --ending NAME` plays one through, and
  `ci/scenarios.sh` plays every ending of every mission.

## Consequences

- A mission that ships can be tried from its own start with `--scenario NAME`.
- Traffic is thinner while they are checked, since the automatic player has no
  patience with it.
