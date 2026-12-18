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
| `crates/adapters/` | One crate per wrapped library or platform. `earth-render-bevy` (Bevy: rendering, window, input, frame loop), `earth-platform-native` (files, logs), `earth-platform-web` (fetches, console), `earth-codec-image` (JPEG and PNG), `earth-raster-tiff` (GeoTIFF). |
| `crates/composition/` | Assembles the application from adapters, shared by every app. |
| `apps/client-native/` | The desktop client, `earth-client`. |
| `apps/client-web/` | The browser client, drawn with WebGPU. |
| `apps/server/` | The dedicated server, `earth-server`. |
| `pipeline/earth-pipeline/` | Builds the tileset for a region from open data. |
| `regions/` | One file per region: its bounds, snapshot date and sources. |
| `ci/` | The checks. There are no hosted workflows. |
| `docs/plans/` | The approved plans. Start with `architecture-and-roadmap.md`. |
| `docs/adr/` | Decisions specific to this repository. |

## Building the world

The ground is streamed from a tileset that the pipeline builds from open
data. It is not committed; build it once (about 850 MB of downloads, then
five minutes on four cores):

```sh
cargo run --release -p earth-pipeline -- build --region regions/santa-monica-palisades.region
```

This writes 5,206 tiles (94 MB) to `data/tiles`: the whole globe coarsely,
and Santa Monica and Pacific Palisades down to 2.4 m per picture pixel, as
they were in September 2024.

## Running

```sh
cargo run -p earth-client                        # a window on Santa Monica Bay
cargo run -p earth-client -- --view globe        # start in space
cargo run -p earth-client -- --tour              # fly from space to the Palisades
cargo run -p earth-server                        # the world with no window
```

Fly with W, A, S and D; rise and sink with E and Q; hold a mouse button and
move it, or use the arrow keys, to look around; the wheel changes height;
Shift flies faster; Tab starts and stops the tour; Escape closes. Speed
grows with height, so the same keys cross a street or an ocean.

Options, as `--name value` on the desktop or `?name=value` in the browser:
`view` (a place name: `globe`, `california`, `bay`, `pier`, `palisades`,
`ridge`; or `LAT,LON,HEIGHT[,HEADING,PITCH]`), `time` (`2024-09-04T20:30Z`),
`time-rate`, `quality` (`low` to `ultra`), `fixed-detail` and `tour`.

For the browser, build the client and serve it with the tiles beside it:

```sh
ci/build-web.sh
ln -s "$PWD/data/tiles" apps/client-web/dist/tiles
python3 -m http.server -d apps/client-web/dist 8080
```

The browser client needs a browser with WebGPU. On Linux the desktop client
needs the X11 or Wayland, ALSA and udev development packages and a Vulkan
driver.

## Checks

```sh
ci/check.sh        # format, adapter boundaries, lints, tests, docs, browser build
ci/gate.sh         # runs the client, the browser client and the server for real
```

`ci/gate.sh` needs the tileset. It saves a screenshot of every named view
from the desktop client and of three from a browser tab into `ci/out/`, and
fails if any is blank or was taken before the terrain finished loading.

## Working on both repositories

The framework is pinned to one commit of open-world in `Cargo.toml`. To change
both together, check open-world out beside this folder and run
`ci/use-local-core.sh`; undo it with `ci/use-local-core.sh off` before
committing `Cargo.lock`.

## Licence

Code is MIT. Baked map data derived from OpenStreetMap is under the ODbL and
is kept apart from the code. A built tileset carries its own
`ATTRIBUTION.txt` and a manifest of every source and its licence.
