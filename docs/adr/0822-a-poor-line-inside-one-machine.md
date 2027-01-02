# 0822: Poor lines are tried inside one machine

Date: 2026-12-31. Status: accepted.

## Context

The clients' `--lag-ms` and `--loss-percent` hold back messages of the game over UDP alone. They say nothing of
what TCP and QUIC do over a poor line, and no line of theirs ever fills up or drops.

## Decision

`ci/poor-line/line.py` joins two network namespaces by a line with the delay, jitter, losses, speed,
queue and cuts it is told, which can change while it runs. `ci/poor-line/play.sh` plays over it. They need
root and Linux, so they are not part of the gate; `check_poor_lines` in the ordinary tests is.

## Consequences

No server is opened to a network and no outside service is used. What only a real network shows, such as
routers that change a player's address, is still untried.
