# 0540: A plain start welcomes the player and keeps their game

Status: accepted. Builds on open-world 0740 and 0741.
Date: 2026-12-30

## Context

The client is started by new players, by returning ones, by links to a place, and by scripts
that take pictures. Only the first two want to be asked how to begin. On the desktop nothing
was kept unless `--saves` was given, so somebody who just started the game and played for an
hour lost it.

## Decision

- The game opens with the ways to begin when somebody plays who asked for nothing in
  particular: none of view, map, tour, state, play, scenario, aloft, carry and fixed-detail, no
  saved game, no script and no picture. `welcome on` or `welcome off` says otherwise. The page's
  address takes the same options.
- Such a start keeps the game in the folder `saves` unless `--saves` names another, beside
  `settings` and `pictures`. `--continue` looks there too.
- New players step in on the sand north of Santa Monica Pier: open ground without traffic, with
  a car, a motorcycle, the sea and the rides in sight. The first shop they are led to is the
  general store on the Third Street Promenade; the nearest ones by the map stand on the pier or
  under it.
- The things to do are the places of the four missions, the stables, the airport, the chess
  tables, the rings, the telescopes, the rides, the sea and the Promenade.

## Consequences

- The gate and other scripts are not asked anything: they all name a place or hold the detail.
- A new mission or attraction gets a line in `places::newcomers`, and its words go into the
  phrase books of open-world. A test holds the missions to it.
