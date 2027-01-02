# Decision records

Decisions specific to this repository. Decisions about the core, the ports
and the runtime are in open-world's `docs/adr/`.

| Number | Decision |
| --- | --- |
| [0001](0001-bevy-adapter-shape.md) | One Bevy crate implements the render, platform and host ports; calls are queued and applied at the end of the frame |
| [0002](0002-adapter-boundaries.md) | Where third-party libraries may be named, and the two exceptions |
| [0003](0003-toolchain.md) | Both repositories pin the same stable Rust release |
| [0004](0004-terrain-pipeline-and-sources.md) | The terrain pipeline, its sources, and what the first tileset is not yet |
| [0005](0005-tiles-through-storage.md) | Tiles reach the client through a storage adapter; shared client options |
| [0006](0006-built-layer-sources-and-adapters.md) | The built layer comes from Overture Maps through a Parquet adapter; the Bevy adapter draws text and depth bias |
| [0007](0007-physics-audio-and-the-sea.md) | Rapier, Kira, play in the clients and a modelled sea floor |
| [0008](0008-places-doors-and-the-servers-log.md) | Places with doors from Overture Maps, invented shop names, and a log for the server half |
| [0009](0009-rhai-scripts-rules-and-replays.md) | Rhai runs scenario scripts on a thread of its own; rules, weather and recording from the command line; replays and a watched day on the server |
| [0010](0010-websocket-transport.md) | Sessions travel over WebSocket first, on the desktop and in the browser; UDP, WebTransport and TLS are owed |
| [0011](0011-a-pack-of-tiles-and-a-second-region.md) | A tileset packed into one file is a second geodata adapter; a second region is built from a region file alone |
| [0012](0012-a-second-physics-engine.md) | A second physics engine, Avian, chosen by an option; Bevy is named by its adapter too (an exception Steve approved) |
| [0013](0013-servers-that-share-a-map.md) | Servers that share a map are told their parts and neighbours at start; handovers go to the neighbour's own WebSocket door; clients follow |
| [0014](0014-a-region-the-size-of-a-city.md) | Greater Los Angeles is a third region from a region file; what it took and what it measures |
| [0015](0015-a-second-scripting-adapter-webassembly.md) | WebAssembly scripts on wasmi beside Rhai; each script runs on the adapter for its language; scripts in the browser |
| [0016](0016-a-second-renderer-thin-wgpu.md) | A thin second renderer on wgpu draws the world viewer off screen to a picture; the port needed no change |
| [0017](0017-datagrams-for-desktop-players.md) | Desktop players can come in over UDP, at the same port, with our own small adapter; WebTransport and TLS stay owed |
| [0018](0018-bridges-and-one-way-roads-from-the-map.md) | Bridges and one-way roads from the map |
| [0019](0019-street-things-from-the-map.md) | Bus stops, benches and the like from the map |
| [0020](0020-walls-fences-and-power-lines.md) | Walls, fences and power lines from the map |
| [0021](0021-packed-meshes-and-a-grain-shader.md) | Meshes are packed, and ground has a grain shader |
| [0022](0022-ground-is-graded-for-roads.md) | The ground is graded for its roads |
| [0023](0023-railways-cross-on-the-bridges-drawn-along-them.md) | Railways cross on the bridges drawn along them |
| [0024](0024-tracks-that-trams-run-on.md) | The map says which tracks trams run on, and which way |
| [0025](0025-helipads-lie-on-the-roof-under-them.md) | A landing place lies on the tallest building under it, or on the ground |
| [0026](0026-text-is-drawn-in-fira-mono.md) | Text is drawn in the whole of Fira Mono, not the engine's cut of it |
| [0027](0027-shining-things-mirror-the-sky.md) | Paint, glass and wet streets mirror a small picture of the sky, which is also the light from all around |
| [0028](0028-bright-things-have-a-glare.md) | Light brighter than white is kept and a small share of it is scattered, so that lamps and flames have a glare; the picture is developed with the ACES film curve |
| [0029](0029-streets-are-lined-with-trees.md) | Streets are lined with palms and shade trees that the pipeline makes up |
| [0030](0030-encrypted-sessions-over-webtransport-and-tls.md) | Sessions can be encrypted: WebTransport for browsers and desktops, TLS under WebSocket for the rest, and an address that holds the certificate it should have |
| [0030](0030-houses-have-yards.md) | The ground picture shows lawns, dry gardens and paving round buildings instead of blurred roofs |
| [0031](0031-speech-is-packed-with-opus-in-rust.md) | Speech between players is packed with Opus in Rust on every client; microphones on desktop and in the browser |
| [0032](0032-echo-is-taken-out-with-sonora.md) | The echo of a desktop's loudspeakers is taken out of what the microphone hears, with a port to Rust of what browsers use |
| [0033](0033-streets-for-people-on-foot-go-from-wall-to-wall.md) | Streets for people on foot, such as the Third Street Promenade, are paved from wall to wall, with trees and benches |
| [0034](0034-car-parks-and-the-airfield-come-from-infrastructure.md) | Car parks, aprons, the runway and the taxiways come from the infrastructure layer; which are kept and how wide they are |
| [0035](0035-sports-grounds-come-from-land-use.md) | Courts, fields, playgrounds and golf courses come from the land use layer; which are kept |
| [0036](0036-harbours-docks-and-berths.md) | The water of a harbour is the sea whatever a survey says; its docks and the boats at them |
| [0037](0037-lots-and-picnic-tables.md) | Bare ground near a building is painted as its lot, and parks have picnic tables |
| [0038](0038-fences-between-gardens.md) | Most neighbouring houses have a made-up fence, hedge or wall between their back gardens |
| [0039](0039-smoothing-where-the-processor-draws.md) | Where the processor draws, edges are smoothed in the finished picture and not with four samples a pixel |
| [0040](0040-joints-in-both-physics-engines.md) | Joints in Rapier and Avian for bodies that fall limb by limb; what each engine needs to keep to the limits |
| [0040](0040-steep-end-of-the-sea-floor.md) | The modelled sea floor falls away steeply where the detailed heights end, so that no shoal shows out at sea |
| [0041](0041-the-sea-mirrors-the-sky.md) | The sea mirrors the sky alone, and its waves come in groups with short crests |
| [0042](0042-a-picture-waits-for-its-tiles.md) | A run that ends in a picture waits for its tiles, so that it is the same on every machine |
| [0043](0043-the-world-has-the-colours-of-its-land.md) | The world has the colours of its land, from Natural Earth |
| [0044](0044-rocks-cast-shadows-and-tide-pools-are-laid-by-the-region.md) | Rocks cast shadows, and tide pools are laid by the region |
| [0050](0050-landmarks-of-the-first-region.md) | The landmarks of Santa Monica and Pacific Palisades are written in code, in a content crate |
| [0051](0051-piers-stand-on-piles.md) | Piers stand on piles and are open underneath |
| [0052](0052-landmarks-people-walk-into.md) | The carousel building, City Hall's lobby and the lifeguard cabins can be walked into |
| [0060](0060-kira-gives-each-voice-a-track.md) | Every voice has its own Kira track, with our filter, an echo and a limiter; a session can be recorded to a WAV file |
| [0070](0070-rhai-runs-in-a-browser-tab.md) | Scripts in Rhai run in a browser tab too, on the thread that calls them |
| [0071](0071-challenges-of-the-first-region.md) | Seven timed challenges, each shown to be possible by an automatic player on the real map |
| [0080](0080-jobs-run-on-a-few-threads.md) | Jobs run on a few threads of the standard library, and `--timings` says how long the parts of a frame take |
| [0081](0081-a-page-makes-tiles-between-its-frames.md) | A page makes its tiles between its frames, a step at a time |
| [0100](0100-leaves-sway-in-the-vertex-shader.md) | Leaves sway in the vertex shader of the Bevy adapter; the thin renderer draws them still |
| [0200](0200-rides-with-people-and-things-that-break.md) | The pier's rides have people on them, the drop tower moves, and steel and wooden landmarks break |
| [0210](0210-runs-beside-the-settings.md) | The apps keep runs of challenges beside the settings, and a short sprint ships |
| [0230](0230-a-page-has-helpers.md) | A page starts copies of the program in web workers, which do the heavy work of loading |
| [0250](0250-challenges-as-files.md) | Challenges go through a folder on the desktop and downloads in a browser, and a server keeps shared ones in a file |
| [0260](0260-arabic-letters-and-a-visitors-wishes.md) | Arabic is drawn in Noto Sans Arabic, and a page asks the browser about motion and contrast |
| [0270](0270-natural-earth-atlas.md) | The names and borders of the world come from Natural Earth |
| [0280](0280-mods-from-files-and-by-name.md) | Mods come from files or by name, a tool checks them, and scripts have smaller limits |
| [0300](0300-links-friends-come-in-by.md) | Friends come in by one link, to a private server or to a game a player hosts from the desktop client |
| [0320](0320-a-page-that-stops-says-so.md) | A page that stops says so, and saves as it goes |
| [0321](0321-the-apps-go-back-by-themselves.md) | The apps go back to a server they lost |
| [0322](0322-saves-reach-the-disk.md) | A saved game reaches the disk before it takes the old one's place |
| [0340](0340-relief-in-the-surface-shader.md) | Walls get their relief in a shader that extends the lit surface, from the red channel of the roughness picture |
| [0341](0341-the-scene-may-be-drawn-smaller.md) | The scene may be drawn into a smaller picture, enlarged under the interface |
| [0380](0380-gltf-behind-the-model-port.md) | glTF is read by the gltf library, and its numbers by us |
| [0381](0381-sounds-are-decoded-packet-by-packet.md) | Sounds are decoded a packet at a time, and Ogg Vorbis is one of them |
| [0382](0382-a-mod-with-files-is-a-folder.md) | A mod with files is read from its folder, and one ships |
| [0400](0400-missions-of-the-first-region.md) | Four missions ship, with invented people at real public places |
| [0430](0430-styles-come-from-the-neighbourhood.md) | The region file says how often each style of building is met in a neighbourhood |
| [0431](0431-medians-between-the-halves-of-wide-streets.md) | What lies between the two halves of a wide street is grass with trees |
| [0440](0440-the-page-watches-its-pointer.md) | The page looks whether the browser still holds the pointer, and says so when it does not |
| [0460](0460-waves-and-leaves-carry-on-by-the-shaders-clock.md) | Waves and leaves carry on by the shader's clock |
| [0461](0461-the-page-is-built-for-speed.md) | The page is built for speed, apart from what only starts it |
| [0470](0470-a-server-keeps-its-world-in-a-folder.md) | A server keeps its world in a folder, and ends in good order when it is asked to stop |
| [0510](0510-hospitals-police-and-lifeguard-posts.md) | Where the hospitals, the police station and the lifeguards are |
| [0520](0520-which-trees-stand-where.md) | The region file says which trees stand on which street, and which in gardens and parks |
| [0530](0530-bus-lines-of-santa-monica.md) | The bus lines are near enough to the real ones, and ours |
| [0540](0540-a-plain-start-welcomes-and-saves.md) | A plain start welcomes the player and keeps their game |
| [0550](0550-which-buildings-are-walked-into.md) | Which buildings are walked into comes from what the map says they are, with shops first |
| [0560](0560-shaders-move-what-lies-on-something.md) | The shaders move what lies on something toward the camera, not the graphics card |
| [0590](0590-timing-the-desktop-and-the-server-as-they-are-played.md) | The desktop game and the server can be timed as they are played, without a window |
| [0600](0600-where-the-yards-are.md) | Where dirt bikes, golf carts and kayaks wait |
| [0610](0610-the-net-of-light-is-in-the-ground-shader.md) | The net of light on the sea floor is worked out in the ground's shader |
| [0620](0620-pictures-are-read-back-once-a-frame.md) | A frame is read back once, and becomes a JPEG in the adapter |
| [0621](0621-the-browser-keeps-pictures-in-a-database.md) | The browser keeps pictures and moments in its own database |
| [0650](0650-real-stations.md) | Fire stations, the helicopter base and the harbour are the real ones |
| [0670](0670-packed-meshes-keep-their-box.md) | Meshes and ground pictures are packed, and the adapter keeps the box Bevy forgets |
| [0671](0671-a-check-of-a-tabs-memory.md) | The gate checks what busy streets take of a browser tab's memory |
| [0740](0740-hot-air-is-one-more-look-at-the-finished-scene.md) | Hot air over the ground is a pass over the finished scene in both renderers, only on hot days |
| [0750](0750-a-server-keeps-its-places.md) | A server keeps the places players put up in a file |
| [0760](0760-the-browsers-loudspeaker.md) | The page feeds the browser's loudspeaker itself, from the first press on |
| [0800](0800-pictures-go-by-their-own-names.md) | In a browser, pictures in shaders go by their own names |
| [0801](0801-the-page-says-why-it-cannot-start.md) | A page that cannot start says why, and asks again for what a press allows |
| [0810](0810-where-the-caves-and-leaning-rocks-are.md) | The region file says where caves and leaning rocks are; their shapes are ours |
| [0820](0820-udp-goes-by-how-long-answers-take.md) | The UDP transport goes by how long answers take |
| [0821](0821-webtransport-bears-losses-and-drops-what-is-old.md) | WebTransport bears losses, and drops what is old |
| [0822](0822-a-poor-line-inside-one-machine.md) | Poor lines are tried inside one machine |
| [0823](0823-letters-come-in-whole-sizes.md) | Letters are drawn in whole sizes |
| [0870](0870-bevy-meshes-are-packed-in-jobs.md) | The Bevy renderer's meshes are packed in jobs |
| [0871](0871-a-page-does-more-in-a-frame-until-its-world-is-there.md) | A page does more in each frame until its world is there |
| [0890](0890-which-trains-run-where-is-said-by-the-region.md) | The region file says which trains run on which railway |
| [0910](0910-signs-over-interstate-10.md) | Four sign bridges stand over Interstate 10 |
| [0930](0930-where-the-stalls-and-the-arcade-are.md) | Where the stalls and the arcade on the pier are; their look and names are ours |
| [0940](0940-where-the-air-show-flies.md) | The air show flies off the beach north of the pier, and its place is said here |
| [0960](0960-the-page-listens-to-how-it-is-tilted.md) | The page listens to how it is tilted |
| [0980](0980-roundabouts-and-slopes-are-worked-out.md) | Roundabouts and the slopes of roads are worked out from the shape of the streets |
| [0990](0990-the-region-names-its-fire-stations.md) | The region file names the fire stations |
| [1020](1020-fires-are-in-the-shimmer-pass.md) | The air over fires is drawn by the pass for hot air |
| [1050](1050-we-set-how-loud-a-sound-is.md) | We set how loud a sound is, not Kira |
| [1051](1051-meshes-are-packed-here-as-bevy-packs-them.md) | Meshes are packed here, to the same numbers as Bevy packs them |
| [1060](1060-ways-lead-onto-the-piers.md) | Ways lead onto the piers |
| [1080](1080-the-water-of-a-rip-is-sandy.md) | The water of a rip current is sandy and breaks less |
| [1090](1090-yards-and-parks-are-furnished-when-tiles-are-made.md) | Yards and parks are furnished when tiles are made |
| [1120](1120-a-page-takes-one-turn-of-jobs-a-frame.md) | A page takes one turn of its jobs a frame, and goes on between frames while it starts |
| [1121](1121-shaders-are-let-in-a-few-at-a-time.md) | Shaders are let in a few at a time |
| [1122](1122-the-world-begins-slowly-in-a-page.md) | The world begins slowly in a page |
| [1123](1123-shapes-and-meshes-are-sent-as-bytes.md) | Shapes and meshes are sent between copies of the program as bytes |
| [1150](1150-basisu-turns-ktx2-into-blocks.md) | The basisu library reads KTX2 |
| [1151](1151-packed-gltf-and-vrm-are-read.md) | Packed glTF files are unpacked first, and VRM is glTF with somebody in it |
| [1152](1152-bevy-bends-meshes.md) | Bevy bends meshes, with joints that hang on nothing but their instance |
| [1153](1153-adapters-for-files-of-other-programs.md) | Three crates read the files of other programs, for the tools only |
| [1160](1160-beaches-and-quays-are-furnished-when-tiles-are-made.md) | Beaches and quays are furnished when tiles are made |
| [1180](1180-what-is-known-of-the-place-has-its-own-crate.md) | What is known of southern California has a crate of its own |
| [1181](1181-a-page-lists-the-adapters-that-are-built.md) | A page lists the adapters that are built, and is checked |
| [1200](1200-the-sun-glitters-along-bent-ripples.md) | The sun glitters on the sea along bent ripples |
| [1230](1230-loaded-sounds-share-a-track-and-are-mixed-by-the-adapter.md) | Loaded sounds share a track and are played by the adapter's own player |
| [1240](1240-jets-and-heavy-helicopters-stand-on-the-south-apron.md) | Jets and heavy helicopters stand on the south apron of Santa Monica Airport |
| [1260](1260-a-crowd-without-screens-tries-a-server.md) | A crowd without screens tries a server |
| [1261](1261-a-server-can-take-fewer-steps-a-second.md) | A server can take fewer steps a second |
| [1270](1270-fixed-flights-are-gone-by-every-version.md) | Fixed flights are gone by every version, and two are held against each other |
| [1271](1271-a-run-of-hours.md) | A run of hours goes a flight again and again |
| [1272](1272-a-lock-tells-that-the-game-stopped.md) | A locked file tells that the game stopped by itself |
| [1273](1273-what-says-how-the-device-does.md) | Two small libraries say what memory the game takes and what the battery holds |
| [1280](1280-a-tool-for-those-who-make-mods.md) | A program of its own begins, checks and bundles mods, and writes reference pages |
| [1281](1281-a-region-anywhere.md) | A region can be begun anywhere, from 30 m heights where there are no finer ones |
| [1290](1290-kira-plays-round-a-head-of-our-own.md) | Kira plays each sound through a head of our own when headphones are worn |
| [1300](1300-sports-grounds-arenas-trails-and-roads-are-furnished.md) | Sports grounds, arenas, trails and roads are furnished when tiles are made |
| [1310](1310-fs4-says-how-much-room-a-disk-has.md) | `fs4` says how much room a disk has |
| [1340](1340-the-town-is-as-a-laser-measured-it.md) | Buildings, roofs and trees are as a laser measured them in autumn 2023 |
| [1341](1341-a-build-fails-when-too-much-is-guessed.md) | A build is compared with the real place, and fails when too much is guessed or out |
| [1360](1360-the-shade-of-corners-comes-from-the-depth.md) | The shade of corners comes from the depth of the finished picture |
| [1361](1361-bark-is-worked-out-in-the-shader.md) | Bark is worked out in the shader |
| [1362](1362-walls-throw-shadows-from-both-sides.md) | Walls and roofs throw shadows from both sides |
| [1370](1370-car-parks-freeways-and-wild-land-are-furnished.md) | Car parks, gas stations, freeways and wild land are furnished, and scenes are set in parks |
| [1410](1410-jolt-is-a-third-physics-engine.md) | Jolt, in C++, is a third physics engine for the desktop and the server, chosen by an option |
| [1430](1430-shaders-are-put-together-beside-the-page.md) | Shaders are put together by the helpers of a page, not in its frames |
| [1431](1431-two-long-steps-do-not-come-in-one-turn.md) | A turn of a page ends before a second long step |
| [1440](1440-the-machines-of-the-city-yards.md) | A forklift, a digger and a car carrier wait at the City Yards, and cranes turn over the sites of the map |
| [1460](1460-the-sea-floor-is-as-it-was-measured.md) | The floor of the sea is as it was measured, from the coastal model of the USGS |
| [1461](1461-heights-are-named-by-their-day.md) | Files of heights are named by their day, from before the fire; downtown is as a laser measured it |
| [1470](1470-gardens-have-fruit-trees-of-seven-kinds.md) | Gardens have fruit trees of seven kinds |
| [1520](1520-the-server-runs-experiments-on-several-cores.md) | The server runs experiments, each run on a core of its own |
| [1540](1540-schools-hospitals-cemeteries-and-the-airport-are-furnished.md) | Schools, hospitals, cemeteries and the airport are furnished |
| [1560](1560-trees-leave-walls-and-ways-free.md) | Trees leave walls and ways free |
| [1570](1570-a-large-survey-is-kept-on-disk-and-used-part-by-part.md) | A large survey is kept on disk and used part by part; greater Los Angeles is as a laser measured it |
| [1600](1600-soil-and-rock-are-those-of-the-park-service-map.md) | Soil and rock are those of the National Park Service's geologic map |
| [1650](1650-courtyards-get-a-way-in.md) | Courtyards come from the map and most get a way in |
| [1660](1660-the-practice-field-is-at-the-airport.md) | The practice field is at the airport |
| [1670](1670-eelgrass-beds-are-named-by-hand.md) | The beds of eelgrass are named by hand |
| [1680](1680-finishes-are-worked-out-in-one-shader.md) | Finishes are worked out in one shader |
| [1681](1681-leaves-let-light-through.md) | Leaves let light through, and foam is froth |
| [1690](1690-the-device-is-asked-once-what-it-can-do.md) | The graphics device is asked once what it can do |
| [1691](1691-a-sound-is-read-where-it-lies.md) | A run of a sound is read where it lies |
| [1700](1700-what-a-telephone-needs-of-the-page.md) | What a telephone needs of the page |
| [1701](1701-shade-in-corners-keeps-within-half-numbers.md) | Shade in corners keeps within half numbers |
| [1840](1840-rooms-and-streets-are-worked-out-in-shaders.md) | Rooms and streets are worked out in shaders |
