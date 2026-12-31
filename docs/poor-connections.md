# Playing over poor connections

How the game holds up over a slow, distant, lossy or dropped connection, how to try it, and what was
found on 2026-12-31. The decisions are in open-world's records 1020 to 1024 and 0820 to 0822 here.

## Trying it

`ci/poor-line/play.sh` runs a real server and two real desktop clients with such a line between
them, inside one machine. `ci/poor-line/line.py` is the line: it carries whole packets between two
network namespaces, so UDP, WebSocket and WebTransport all meet it as they would a real one.

    ci/poor-line/play.sh udp "delay=120 jitter=30 loss=2 burst=2"
    ci/poor-line/play.sh https "delay=40 jitter=10 loss=0.5 rate=400 queue=800"
    ci/poor-line/play.sh ws "delay=40" 60 "10:cut=1" "18:delay=40"

Open-world's `check_poor_lines` plays over four simulated lines in the ordinary tests, on both physics
engines.

A client on a network writes a line to its log every ten seconds: how late others are shown, in how
many frames they did not move evenly, and how many frames of speech were made up.

## What was found

Once settled, on 2026-12-31. "Late" is how long ago what is seen of others happened; "uneven" the share of
frames in which someone walking evenly did not seem to; "heard" the share of the speech that was
played as it was said.

| Line, there and back alike | Player | late | uneven | heard |
|---|---|---|---|---|
| Distant: 120 ms, 2% lost | desktop, UDP | 0.10 s | 0% | 98% and more |
| | desktop, encrypted | 0.11 s | 0% | 98% and more |
| | desktop, WebSocket | 0.41 to 0.51 s | 2% | 89 to 98% |
| | Chromium, encrypted | 0.22 s | 0% | 96% |
| | Chromium, WebSocket | 0.29 to 0.48 s | 1 to 3% | 87 to 97% |
| | Firefox, encrypted | 0.19 s | 0% | 98% |
| Bad wireless: 40 to 120 ms, 6% lost | desktop, UDP or encrypted | 0.11 s | 0% | 98% and more |
| | Chromium, encrypted | 0.13 s | 0% | 93%, 87% at first |
| Slow: 400 kbit/s for two players | desktop, any | 0.2 to 0.43 s | 0% | 94% and more |
| | Chromium, encrypted | 0.32 to 0.39 s | 0% | 97% |

At 200 kbit/s for two, UDP and encrypted play still go; WebSocket does not go well. For its first ten to
twenty seconds a page that is still loading its street shows others 0.6 s late and unevenly.

Everyone goes on by themselves after a drop of 3 s. After one of 8 s a player on WebSocket, and a page
on either way, joins again by itself within 2 s of the line's return; a desktop player on UDP or an
encrypted line just goes on. Whoever is cut off comes to a stand meanwhile.

## Not tried

A real network, Safari, real loudspeakers and microphones, and a change of address in the middle of
play, such as from wireless to mobile.
