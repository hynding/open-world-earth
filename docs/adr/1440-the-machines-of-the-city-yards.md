# 1440: The machines of the City Yards

Date: 2027-01-01. Status: accepted. Builds on open-world 1640 to 1644.

## Decision

- **A forklift, a pallet truck, a small digger and a car carrier wait on the open ground beside the
  City Yards**, south of Olympic Boulevard, where Santa Monica keeps its own machines. The place is
  in `earth-places` and is level: on the bank beside the freeway a digger leaned.
- **Tower cranes stand where the map has building sites.** There are four in this region. The
  harbour's crane is the one that was there as a model.
- Nothing is added to the tiles: cranes are worked out of the building sites that they hold.

## Consequences

- The ground there is bare, and no fence or shed of the real yard is drawn beyond what the map has.
- `check_machines` and `check_machine_workers` run on Rapier and on Avian.
