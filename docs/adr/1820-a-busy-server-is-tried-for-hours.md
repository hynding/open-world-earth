# 1820: A busy server is tried for hours

Status: accepted
Date: 2027-01-02

## Context

`earth-crowd` (record 1260) had players walk, drive and fly for half a minute, to see what a machine
holds. What breaks only with many players, or only after an hour, was never looked for.

## Decision

- **`earth-crowd ADDRESS --hours H --log FILE`** has players come and go, leave without a word, go
  from place to place and try whatever the server offers them: they press the keys that a prompt
  names, choose from lists, answer, buy, take on missions and call each other. Every few seconds
  something happens near one of them, from a list of what a moderator can type.
- **What the players hold is compared.** Of every kind of message that is the same for everybody,
  such as weather, damage and clock, whoever holds something else than most do, several looks in a
  row, is reported, and so is a thing that two players were told of in different places.
- **`earth-server --soak-file FILE`** writes each minute what the server holds, in the form that
  `earth-client --soak-file` writes, by one adapter for both. `earth-speed soak FILE` judges it.
- **`ci/busy.sh HOURS`** runs the two together on this machine, starts the server again in the
  middle, and fails if somebody was lost or told otherwise, or if something grew.

## Consequences

- It is not in `ci/check.sh`, as it takes hours and the tileset. A tenth of an hour shows that it runs.
- The network is that of one machine. Delay and loss are tried elsewhere (records of poor
  connections), and a real network not at all.
- How long a step takes depends on what else the machine does, the players among it. Whether the
  server keeps up is read from `server.ticks`.
