# Ports and adapters as they are built

The plan is in [adapters and formats](plans/adapters-and-formats.md). This page
says what there is: every port of open-world, every adapter for it here, and
where one is chosen. `ci/boundaries.sh` fails when an adapter crate is missing
from this page.

## Ports the runtime calls

Every one has a null adapter in `ow-null` and checks in `ow-conformance`.

| Port | Adapters | Which one runs |
| --- | --- | --- |
| Rendering (`RenderPort`, `HostPort`) | `earth-render-bevy` (Bevy), `earth-render-wgpu` (a thin one on wgpu, for pictures without a window) | Bevy; `--renderer wgpu --capture FILE` on the desktop |
| Window and input (`PlatformPort`) | `earth-render-bevy`; `earth-platform-web` adds rumble | the renderer's |
| Interface (`UiPort`) | `earth-render-bevy` | |
| Physics (`PhysicsPort`) | `earth-physics-rapier` (Rapier), `earth-physics-avian` (Avian), `earth-physics-jolt` (Jolt, a C++ library; not in the browser build) | Rapier; `--physics avian` or `--physics jolt` |
| Sound (`AudioPort`) | `earth-audio-kira` (Kira) | |
| Microphone (`MicrophonePort`) | `earth-microphone-cpal` (the desktop), `earth-platform-web` (the browser), a tone for trials in `earth-platform-native` | by the app |
| Voices (`VoiceCodecPort`, `EchoPort`) | `earth-voice-opus` (Opus), `earth-echo-sonora` (WebRTC's echo canceller) | `ClientAdapters::ports` |
| Reading aloud (`NarratorPort`) | `earth-platform-native` (the system's voice), `earth-platform-web` (the browser's) | by the app |
| Network (`NetPort`) | `earth-net-udp`, `earth-net-webtransport`, `earth-net-tungstenite` (WebSocket), `earth-platform-web` (WebTransport and WebSocket of the browser), and in one process `ow-null` | the address joined; the quick way first and WebSocket where it is closed (`FallbackNet`) |
| Map tiles (`GeodataPort`) | `ow-tile-store` over any storage, `earth-geodata-pack` (one file, read by ranges) | `--tiles` |
| Models (`ModelPort`) | `earth-models-gltf` (glTF 2.0) | `ClientAdapters::ports` |
| Files of other programs (`ImportPort`) | `earth-import-usd` (OpenUSD), `earth-import-maps` (CityGML, CityJSON, 3D Tiles, PMTiles), `earth-import-points` (LAS, LAZ) | the mod maker, by the kind of file; the pipeline reads surveys with `earth-import-points` |
| Pictures (`CodecPort`) | `earth-codec-image` (JPEG, PNG, KTX2) | `ClientAdapters::ports` |
| Scripts (`ScriptPort`) | `earth-script-rhai` (Rhai), `earth-script-wasm` (WebAssembly, by wasmi) | by what the script is written in (`Scripts`) |
| Background jobs (`TaskPort`) | `earth-platform-native` (threads), `earth-platform-web` (spare time of the page, and web workers); `earth-render-bevy` is given it in a page, and sends the helpers for its shaders | by the app |
| Logs and times (`TelemetryPort`) | `earth-platform-native`, `earth-platform-web` (the console) | both time the parts of a frame while the speed page is shown; `--timings` always |
| How the device does (`DevicePort`) | `earth-platform-native` (`memory-stats`, `starship-battery`, and a report of a stop), `earth-platform-web` (the browser) | by the app |
| Made-up talk (`DialoguePort`) | none but the null one: townspeople speak written lines | |

Storage (`StoragePort`, `FilePort`) has adapters in `earth-platform-native` and
`earth-platform-web`. They are handed to whoever keeps something (saves,
settings, pictures, runs), not put in a set of ports. Both say how much room is
left: the desktop asks the system through `fs4`, and a page counts what it keeps.

## Ports nothing calls yet

Navigation (`NavPort`) and skeletal animation (`AnimationPort`) have null
adapters and checks. People walk by the road and path graph in the core, and
bodies move by sums of the core. The runtime has no place for these two until
something calls them (open-world's decision record 1381).

## Adapters without a port

The data pipeline reads files with `earth-raster-tiff` (GeoTIFF) and
`earth-table-parquet` (Parquet). Nothing that runs the world uses them, so they
give plain grids and rows and have no port.

## To put in another library, a paid one included

1. Make a crate beside these, or in a private repository, that names the library
   and implements the port. No type of the library leaves it.
2. Run the port's `ow_conformance::check_*` in its tests. For physics, one
   line, `ow_runtime::play_checks!(Box::new(MyPhysics::new()));`, runs every
   check of play on it.
3. Say what it can do in its capabilities. The runtime asks those and never which
   adapter it has.
4. Choose it in `crates/composition/earth-composition`, and add it to the table
   above.

Not built, though the plan names them: lightyear (the network adapters are our
own protocol over each transport), egui, Tracy, and adapters for
engines, physics or sound that cost money.
