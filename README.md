# open-world-earth

An open-world simulator of the real Earth, written in Rust for desktop and
the browser, starting with Santa Monica and Pacific Palisades.

This repository holds everything that touches a third-party library: the
adapters, the apps and the data pipeline. The engine-free core, the port
interfaces and the runtime live in
[open-world](https://github.com/hynding/open-world), which uses only the Rust
standard library.

## Layout

| Folder | What is in it |
| --- | --- |
| `crates/adapters/` | One crate per wrapped library or platform. `earth-render-bevy` (Bevy: rendering, window, input, frame loop), `earth-platform-native`, `earth-platform-web`. |
| `crates/composition/` | Assembles the application from adapters, shared by every app. |
| `apps/client-native/` | The desktop client, `earth-client`. |
| `apps/client-web/` | The browser client, drawn with WebGPU. |
| `apps/server/` | The dedicated server, `earth-server`. |
| `ci/` | The checks. There are no hosted workflows. |
| `docs/plans/` | The approved plans. Start with `architecture-and-roadmap.md`. |
| `docs/adr/` | Decisions specific to this repository. |

## Running

```sh
cargo run -p earth-client                  # a window
cargo run -p earth-server                  # the world with no window
ci/build-web.sh && python3 -m http.server -d apps/client-web/dist 8080
```

The browser client needs a browser with WebGPU. On Linux the desktop client
needs the X11 or Wayland, ALSA and udev development packages and a Vulkan
driver.

## Checks

```sh
ci/check.sh        # format, adapter boundaries, lints, tests, docs, browser build
ci/gate.sh         # runs the client, the browser client and the server for real
```

`ci/gate.sh` saves a screenshot from the desktop client and from a browser
tab into `ci/out/` and fails if either is blank.

## Working on both repositories

The framework is pinned to one commit of open-world in `Cargo.toml`. To change
both together, check open-world out beside this folder and run
`ci/use-local-core.sh`; undo it with `ci/use-local-core.sh off` before
committing `Cargo.lock`.

## Licence

Code is MIT. Baked map data derived from OpenStreetMap is under the ODbL and
is kept apart from the code.
