# 0008: Places with doors, and a log for the server half

Status: accepted, 2026-12-19.

## Context

Stage 2 of phase 4 in open-world (its decision record 0013) puts shops in
buildings, with a door a player walks in through. Built tiles gained
`places` for this. This repository has to say where the places are and
which wall each door is in, and the clients have to let a scripted player
shop.

## Decision

- **Places come from the Overture Maps places theme**, release
  2024-12-18-0, the same release and the same Parquet adapter as the
  buildings. It is the last release before the Palisades fire, so the
  shops shown are those that stood then. Only two things are kept from
  each row: where it is, and its primary category. The category is turned
  into one of eight kinds of shop; a row that sells nothing a player can
  buy (an office, a school, a clinic) is left out.
- **No real business is named.** A shop's name is invented from its kind
  and a number made from its position. The number is the place's `seed`
  in the tile. Nothing else about the business is stored.
- **One place to a building.** A place is put in the building its point is
  in, or the nearest within 12 m, if that building is at least 20 square
  metres and has walls 2.6 m high. The first place to claim a building
  keeps it. Of 3,824 places that sell something, 2,236 get a door.
- **The door is in the wall nearest a street**, at the point of that wall
  nearest the place. A service road counts as 40 m farther off than it
  is, so a shop opens on its street or its promenade and not on the lane
  behind, unless a lane is all there is. The floor is the higher of the
  ground at the door and the building's base.
- **The local hour comes from the clock option.** The server is told the
  hour by the sun at the player's start, from the `time` option. Shops
  keep their hours by it and the streets are busier by day.
- **The server half has its own log.** `ClientAdapters` gains
  `server_telemetry`. The desktop client writes it to the terminal and
  the browser client to the console, so what the in-process server
  reports, a sale included, is seen and a warning from it fails the gate.
- **A start named `shop`** stands the player five metres outside a
  general store on the Third Street Promenade, facing its door. The
  script option of the desktop client takes every letter and digit and
  `enter`, `escape` and `backspace`, so a script can choose from a list
  and type a name to search for.
- **`start_peek` lists the nearest shops** with a start outside each door
  and the road it opens on; `door_check` counts, over every tile, the
  doors that lead into their building.

## Consequences

- A building with several real businesses shows one shop, and a business
  whose point is outside any building, as on a pier or in a car park,
  shows none.
- Kinds come from one category word. A place the word misdescribes is
  the wrong kind of shop.
- The places theme is under CDLA Permissive 2.0, which the source licence
  record already carries for this release. Steve still has to confirm
  the licence label on the baked tiles (decision records 0004 and 0006).
- Tiles must be rebuilt after this change: `--only built` takes about
  half a minute once the downloads are cached.

## Alternatives considered

- **Keeping the real names.** They are other people's marks, they date,
  and the plan's decision log already chose invented names for shops.
- **A door on every wall facing a street.** One door is enough to walk in
  by and keeps the format small; more can be added as more places.
