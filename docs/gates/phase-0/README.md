# Phase 0 gate: Foundations

Passed on 2026-12-18 with `ci/gate.sh`, on a cloud machine with no graphics
card (software Vulkan for the desktop client, software WebGPU in Chromium).

| Evidence | What it shows |
| --- | --- |
| `native.png` | The test scene drawn by the desktop client through the Bevy adapter |
| `web.png` | The same scene drawn in a browser tab with WebGPU |
| `server.log` | The dedicated server advancing the same world at 60 ticks a second with no window |

The scene is built on the server half, sent to the client half as snapshots
through the network port, and drawn through the render port. The two
screenshots differ slightly because the camera orbits and the two captures are
taken at different moments.

Not yet measured: frame rate on real graphics hardware.
