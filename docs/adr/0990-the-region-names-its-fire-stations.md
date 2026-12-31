# 0990: The region file names the fire stations

Date: 2026-12-31. Status: accepted.

## Context

Fire stations are halls with two bays since core ADR 1190. The map tiles have to say which
buildings are stations. Overture's places have them, but of the ten in this region one is misspelled
beyond its number, one is listed as a government office, a museum of old engines is listed as a
station, and only one of the buildings has the class `fire_station`.

## Decision

- **The region file has a line for each**, `fire-station NUMBER LATITUDE LONGITUDE`, checked by hand
  against Overture's places of December 2024. A building with the class `fire_station` that no line
  names becomes one too.
- **A station takes its building before anything else does**, so no shop or office opens in it.
- **Its front is the wall nearest a street with room for two bays**, up to 30 m farther off than the
  nearest. Whether there is room is asked of `ow_built::station_bays`, so that the pipeline and the
  game never disagree.
- **Walls that are too low are raised** until an engine fits under them: the source has station 1 at
  4.6 m, and it becomes 6.9 m.
- Nothing is planted within 16 m before the bays and no fence or flagpole stands there.

## Consequences

- All ten stations of the region have two bays. Their walls and doors are not surveyed: the real
  ones may open elsewhere.
- Built tiles have to be made again; terrain and atlas stay.
- The list of stations that crews are sent from stays in `earth-composition`: it also has two beyond
  the detailed area. A station is matched to its building by where it is (80 m).

## Considered

Reading Overture's category `fire_department`: it misses one station and adds a museum.
