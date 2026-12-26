# Phase 6 gate: Multiplayer

The gate in the roadmap reads: eight players on native and web share one
session with 150 ms of simulated latency.

**The gate is passed as written** as of 2026-12-19, on software rendering.
Two of the means the roadmap named were not used, by decisions recorded
here and in open-world, and Steve can reverse either:

- **Not lightyear.** Replication (who is sent what, how often, and how a
  client smooths it) is in the core, because lightyear replicates Bevy
  entities and the core has none (open-world decision 0027).
- **WebSocket, not WebTransport.** One transport serves the desktop and the
  browser first (decision 0010 here). UDP, WebTransport and TLS are owed.

The phase is not finished: see "Not shown, and owed" below.

## The run

`ci/gate.sh together`, on a cloud machine with no graphics card (software
Vulkan), against the tilesets of phase 4 stage 2, with open-world pinned at
5bbc84e.

The dedicated server listened on a WebSocket on this machine with 150 ms
of delay added to everything it sent and everything it received
(`earth-server --listen 127.0.0.1:0 --play street --name "The gate"
--lag-ms 150`). Eight players joined it:

| Player | Client |
| --- | --- |
| Ada, Ben, Cy, Dee, Eli, Fay | The desktop client with nothing drawn (`--headless --connect`), each walking its own way |
| Gil | The desktop client, drawn (`native-together.jpg`) |
| Hal | The browser client in a WebGPU tab (`?connect=ws://...&name=Hal`, `web-together.jpg`) |

| What was checked | Result |
| --- | --- |
| The server counts eight | "lobby: Gil joined; 8 in the session"; its status lines read "players 8" for 242 seconds of the run, at 60 ticks a second throughout |
| The drawn desktop client is welcomed and told of eight | "session: welcomed to "The gate" as Gil; it holds 32", "session: 8 here: Dee, Eli, Ben, Ada, Cy, Fay, Hal, Gil" |
| The browser tab is welcomed and told of eight | "session: welcomed to "The gate" as Hal; it holds 32", then eight named |
| What the server's operator types reaches a player | `say Welcome, all eight` on the server's console; Ada's log reads "session: the server said: Welcome, all eight" |
| Each drawn client shows the street with the others on it | Both pictures show Wilshire Boulevard at 4th Street with the other players standing and walking on it (blue; the player's own figure is olive) |
| Nobody reports a problem | No warning or error in the server's log or any desktop client's |

## The headless checks on both adapters

Each passes on the null adapter in open-world and on Rapier here, over an
in-process link with delay and seeded loss.

| Check | What it does | On Rapier |
| --- | --- | --- |
| `check_together` | Eight players join over a link with 150 ms each way and 2% loss; each sees the other seven; one walks and the rest see it within a step of 0.12 m; a client is sent about 19 kB a second; someone who walks out of reach is no longer sent | `eight_players_share_a_session_over_a_poor_link_on_rapier` |
| `check_session` | A second "Ada" is named "Ada 2"; a client of another version is told why it cannot join; a full session refuses; chat is passed on and limited; a player who leaves and comes back within two minutes is put back where they were with what they had; a kicked player is put out | `players_join_talk_leave_and_come_back_on_rapier` |

The transport has its own tests: the server and client pass the network
port's conformance checks over a real socket, a delay is honoured, and
eight clients are served at once.

## Faults found

- Players who join at the same start are stood side by side, and the row
  reaches the car parked there: in `web-together.jpg` one player stands in
  the car's bonnet. Starts need to look for clear ground.
- The first browser picture was taken before the tab had drawn its street
  (it waited only to be told of eight). The capture now waits for both.

## Not shown, and owed

- **Your own player answers late.** With 150 ms each way a key press shows
  about 0.4 s later, because a client does not yet predict its own player.
  Others are smooth; you are not. This is the largest thing owed.
- Lag compensation for strikes and shots, names over heads, voice, mute,
  bans that outlast the server, rejoining into a vehicle, and the server
  telling clients where and when the session is (clients are started with
  the same `--play` start as the server by hand).
- The delay is added by the adapter on one machine. No run crossed a real
  network, and none was over TLS.
- The clients ran for minutes, not hours; nothing here shows a long
  session, a server restart or a full house of 32.
- Frame rate with others in view is unmeasured on a real graphics card.

## Since the gate

- **Your own steps show at once** (open-world decision 0029, then 0030):
  with 150 ms each way a key press shows in 0.13 s, not 0.40 s, and the
  lead stops at crates and people the client is shown.
- Names stand over other players within 80 m, joiners stand in rows of
  four behind the start, and a driver who is cut off comes back at the
  wheel.
- `ci/gate.sh together` was run again with these on 2026-12-19 at
  f324549 and passed; the pictures here are from that run, and show the
  names. The browser tab took about 13 minutes to draw its street this
  time against about 4 before, on the same software rendering. Why is
  not known: its tiles do arrive, two or three a second.
