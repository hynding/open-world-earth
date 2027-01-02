//! The browser client.
//!
//! The page loads this module and it starts by itself: it checks for WebGPU,
//! finds out what the browser offers and runs the same application as the
//! desktop client inside the page's canvas. Tiles are fetched from the
//! `tiles` folder beside the page. The page address takes the same options
//! as the desktop command line, for example `?view=pier&quality=high`, and
//! `?scene=test` shows the phase 0 test scene.
//! A game that is played is saved in the browser, and `?continue` carries
//! on from the newest one.
//! `?connect=ws://HOST:PORT&name=NAME` joins a session a server keeps, and
//! `?servers=ws://A:PORT,ws://B:PORT&name=NAME` lets the player choose one.
//! A server that encrypts is given by the https address it prints; the part
//! after its `#` may be left at the end of the page's address. On other
//! targets the crate is empty apart from the constants, so the workspace
//! builds everywhere.

/// The CSS selector of the canvas the page provides.
pub const CANVAS_SELECTOR: &str = "#world";
/// The id of the page element that shows a message when the world cannot start.
pub const MESSAGE_ELEMENT_ID: &str = "message";
/// The id of the page's button that begins the page again after the world stopped.
pub const CARRY_ON_ELEMENT_ID: &str = "carry-on";
/// The parameter of the page's address that carries on from the newest saved game.
pub const CONTINUE_PARAMETER: &str = "continue";
/// Where tiles are fetched from, relative to the page, unless the page
/// address says otherwise with `?tiles=`.
pub const DEFAULT_TILES_URL: &str = "tiles";
/// Where this program's script is, as seen from the page.
pub const SCRIPT_URL: &str = "earth_client_web.js";
/// The most copies of the program that run errands beside the page, each on a
/// core of its own. Each takes some tens of megabytes. `?helpers=` asks for
/// another number, and with 0 the page does everything itself.
pub const MOST_HELPERS: u32 = 2;
/// The options the page address may carry.
pub const OPTION_NAMES: [&str; 24] = [
    "view",
    "time",
    "time-rate",
    "quality",
    "fixed-detail",
    "tour",
    "state",
    "map",
    "map-style",
    "no-city",
    "no-names",
    "play",
    "scenario",
    "mod",
    "arcade",
    "aloft",
    "carry",
    "voice",
    "headphones",
    "no-score",
    "weather",
    "weather-seed",
    "rule",
    "welcome",
];

#[cfg(target_arch = "wasm32")]
mod start {
    use super::{
        CANVAS_SELECTOR, CARRY_ON_ELEMENT_ID, CONTINUE_PARAMETER, DEFAULT_TILES_URL,
        MESSAGE_ELEMENT_ID, MOST_HELPERS, OPTION_NAMES, SCRIPT_URL,
    };
    use earth_audio_kira::KiraAudio;
    use earth_composition::{
        AUTOSAVE_EVERY_S, ClientAdapters, Connect, EarthOptions, FallbackNet, Following,
        INVITATION_GAP, NetPort, Reached, SaveAtHand, ServerBoard, StoragePort, address_of,
        come_by, keep_saves_at_hand, nowhere, parse_servers, read_aloud, remote_earth,
        single_player_earth, single_player_test_scene, speak, suit,
    };
    use earth_geodata_pack::open_tiles;
    use earth_platform_web::{
        ConsoleTelemetry, FetchStorage, KeptFiles, KeptStorage, TabTasks, WebDevice, WebFiles,
        WebMicrophone, WebNarrator, WebRumble, WebSocketNet, WebTransportNet, device_token,
        escaped, is_in_a_page, keep_awake, keep_stop_report, page_fragment, page_is_to_be_calm,
        page_is_to_stand_out, page_language, page_link, probe, query_parameter,
        report_fault_to_console, report_panics_to_console, require_webgpu, show_message,
        show_way_on, when_it_panics, when_the_page_leaves,
    };
    use earth_render_bevy::{BevyHostConfig, SHADER_ERRAND, bevy_adapters, compose_shader};
    use ow_port_net::ServerAddress;
    use ow_port_platform::{FrameHandler, HostPort};
    use ow_port_telemetry::Severity;
    use wasm_bindgen::prelude::wasm_bindgen;

    /// Connects to a server: over WebTransport where the address asks for
    /// it, and over WebSocket otherwise.
    fn connect(link: &str) -> Result<Box<dyn NetPort>, String> {
        let address = &address_of(link);
        let server = ServerAddress::parse(address)?;
        if server.scheme != "https" {
            return Ok(Box::new(WebSocketNet::connect(address)));
        }
        let first = Box::new(WebTransportNet::connect(&server));
        if server.certificate.is_some() {
            // A browser's WebSocket cannot be told which certificate to
            // expect, so there is no other way to such a server.
            return Ok(first);
        }
        let second = server.over("wss").to_string();
        Ok(Box::new(FallbackNet::new(
            first,
            Box::new(move || Ok(Box::new(WebSocketNet::connect(&second)))),
        )))
    }

    /// The server the page's address asks for. A page's address ends at its
    /// first `#`, so an address with the hash of a certificate pasted into it
    /// is in two parts.
    fn asked_for() -> Option<String> {
        let mut address = query_parameter("connect")?;
        if let Some(fragment) = page_fragment().filter(|text| text.starts_with("sha256="))
            && !address.contains('#')
        {
            address.push('#');
            address.push_str(&fragment);
        }
        Some(address)
    }

    /// Stores the save that is at hand, if there is one.
    fn store_what_is_at_hand(hand: &SaveAtHand) {
        let mut store = KeptStorage::new();
        for (name, bytes) in hand.take() {
            store.write(&name, bytes);
        }
    }

    /// Says on the page that the world stopped, and offers to begin again where there
    /// is something to go back to.
    fn say_it_stopped(words: &str, hand: &SaveAtHand) {
        show_message(MESSAGE_ELEMENT_ID, words);
        // Whoever plays on a server is put back in their place by it.
        let parameter = if hand.was_filled() {
            CONTINUE_PARAMETER
        } else {
            ""
        };
        show_way_on(CARRY_ON_ELEMENT_ID, parameter);
    }

    /// What of this page's address is the player's own and not for a friend.
    const OWN_PARAMETERS: [&str; 7] = [
        "connect",
        "servers",
        "invitation",
        "name",
        "language",
        "read-aloud",
        "continue",
    ];

    /// The link that opens this page for a friend and has them join the server at an
    /// address, with a gap for the invitation. What follows the last `#` stays with
    /// the browser of whoever opens it.
    fn way_in(address: &str) -> String {
        let server = address_of(address);
        let (server, hash) = server.split_once('#').unwrap_or((&server, ""));
        let server = escaped(server.trim_end_matches('/'));
        let joins = format!("connect={server}&invitation={INVITATION_GAP}");
        let mut link = page_link(&OWN_PARAMETERS, &joins).unwrap_or_default();
        if !hash.is_empty() {
            link.push('#');
            link.push_str(hash);
        }
        link
    }

    /// Called in a helper of the page for each errand it is sent.
    #[wasm_bindgen]
    pub fn run_errand(name: &str, input: &[u8]) -> Option<Vec<u8>> {
        if name == SHADER_ERRAND {
            return compose_shader(input);
        }
        earth_composition::run_errand(name, input, earth_render_bevy::meshes_to_send())
    }

    /// Called by the browser when the module has loaded, in the page and in
    /// each of its helpers.
    #[wasm_bindgen(start)]
    pub fn start() {
        report_panics_to_console();
        if !is_in_a_page() {
            return;
        }
        if let Err(problem) = require_webgpu() {
            show_message(
                MESSAGE_ELEMENT_ID,
                &format!(
                    "Open World Earth needs WebGPU. {problem}. Try a current version of Chrome, Edge, Firefox or Safari."
                ),
            );
            return;
        }
        let browser = probe();
        let cores = browser.worker_threads;
        if browser.touch {
            keep_awake();
        }
        let mut config = BevyHostConfig::new("Open World Earth", browser);
        config.canvas_selector = Some(CANVAS_SELECTOR.to_owned());
        let (mut host, render, platform, ui) = bevy_adapters(config);
        let mut following = false;
        // What is saved when the page is closed: nothing where a server keeps the game.
        let mut at_hand = SaveAtHand::default();
        // The servers the player is to choose from, if they are to.
        let mut servers = None;
        let mut simulation = if query_parameter("scene").as_deref() == Some("test") {
            single_player_test_scene(Box::new(render), Box::new(platform))
        } else {
            let mut options = EarthOptions::default();
            for name in OPTION_NAMES {
                let Some(value) = query_parameter(name) else {
                    continue;
                };
                if let Err(problem) = options.set(name, &value) {
                    show_message(MESSAGE_ELEMENT_ID, &problem);
                    return;
                }
            }
            options.receive_newcomers();
            let tiles = query_parameter("tiles").unwrap_or_else(|| DEFAULT_TILES_URL.to_owned());
            let tasks = TabTasks::new();
            tasks.starts();
            // The page and what draws it are on the other cores.
            let helpers = query_parameter("helpers")
                .and_then(|number| number.parse().ok())
                .unwrap_or_else(|| (cores / 2).clamp(1, MOST_HELPERS));
            tasks.start_helpers(SCRIPT_URL, helpers);
            host.make_shaders_beside(Box::new(tasks.beside()));
            let mut adapters = ClientAdapters {
                render: Box::new(render),
                platform: Box::new(WebRumble::new(Box::new(platform))),
                ui: Box::new(ui),
                audio: Box::new(KiraAudio::new()),
                microphone: Box::new(WebMicrophone::new()),
                narrator: Box::new(WebNarrator),
                tiles: open_tiles(&tiles, |base| Box::new(FetchStorage::new(base))),
                server_tiles: open_tiles(&tiles, |base| Box::new(FetchStorage::new(base))),
                // A page has one thread, so its tiles are made a few at a
                // time between the frames. The two halves share the turns.
                server_task: Box::new(tasks.beside()),
                task: Box::new(tasks),
                telemetry: Box::new(ConsoleTelemetry::new(Severity::Info)),
                server_telemetry: Box::new(ConsoleTelemetry::new(Severity::Info)),
                script: Box::new(earth_composition::Scripts::new()),
            };
            servers =
                query_parameter("servers").map(|list| parse_servers(&list.replace(',', "\n")));
            let address = asked_for();
            if address.is_some() || servers.is_some() {
                if options.starts_at().is_none()
                    && let Err(problem) = options.set("play", "street")
                {
                    show_message(MESSAGE_ELEMENT_ID, &problem);
                    return;
                }
                let name = query_parameter("name").unwrap_or_else(|| "Player".to_owned());
                let net: Box<dyn NetPort> = match &address {
                    Some(address) => match connect(address) {
                        Ok(net) => net,
                        Err(problem) => {
                            show_message(MESSAGE_ELEMENT_ID, &problem);
                            return;
                        }
                    },
                    // The player has yet to choose.
                    None => nowhere(),
                };
                following = true;
                let mut simulation = remote_earth(adapters, net, &options, &name, device_token());
                if let Some(address) = &address {
                    come_by(&mut simulation, address, &way_in(address));
                    if let Some(client) = simulation.client_mut() {
                        client.set_only_watches(query_parameter("watch").is_some());
                    }
                    // The invitation may be the page's and not the address's.
                    if let (Some(invitation), Some(client)) =
                        (query_parameter("invitation"), simulation.client_mut())
                    {
                        client.set_invitation(&invitation);
                    }
                }
                simulation
            } else {
                if query_parameter(CONTINUE_PARAMETER).is_some() {
                    match options.set_newest_save(&mut KeptStorage::new()) {
                        Ok(words) => adapters.telemetry.log(
                            Severity::Info,
                            "saves",
                            &format!("play: {words}"),
                        ),
                        Err(problem) => {
                            show_message(MESSAGE_ELEMENT_ID, &problem);
                            return;
                        }
                    }
                }
                // Whoever looks at the world may step into it later.
                let mut simulation = single_player_earth(adapters, &options);
                let store = Box::new(KeptStorage::new());
                at_hand = keep_saves_at_hand(&mut simulation, store, AUTOSAVE_EVERY_S);
                simulation
            }
        };
        if let Some(client) = simulation.client_mut() {
            // As the browser says the player likes it, unless they chose before.
            suit(client, page_is_to_be_calm(), page_is_to_stand_out());
            // The language of the browser, unless the player chose one before or
            // the page's address names one.
            if let Some(tag) = page_language() {
                speak(client, &tag);
            }
            client.keep_settings(Box::new(KeptStorage::new()));
            client.keep_runs(Box::new(KeptStorage::new()));
            client.keep_pictures(Box::new(KeptFiles::new()));
            client.share_files(Box::new(WebFiles::new()));
            client.watch_device(Box::new(WebDevice), earth_composition::BUILD);
            client.offer_report(Box::new(KeptStorage::new()));
            if let Some(tag) = query_parameter("language") {
                speak(client, &tag);
            }
            if query_parameter("read-aloud").is_some() {
                read_aloud(client);
            }
        }
        let session: Box<dyn FrameHandler> = if following {
            // The player may walk into another server's part of the map.
            let going_on: Connect = Box::new(connect);
            // A browser never waits for a connection.
            fn reach(address: &str) -> Reached {
                match connect(address) {
                    Ok(net) => Reached::Here(net),
                    Err(problem) => Reached::Down(problem),
                }
            }
            let address = asked_for();
            let following = match servers.filter(|_| address.is_none()) {
                Some(servers) => {
                    let board = ServerBoard::new(servers, Box::new(reach));
                    Following::choosing(simulation, board, going_on)
                }
                None => Following::new(simulation, going_on),
            };
            let following = following.with_way_in(way_in);
            Box::new(following.coming_back(address.as_deref(), Box::new(reach)))
        } else {
            Box::new(simulation)
        };
        let hand = at_hand.clone();
        when_the_page_leaves(Box::new(move || store_what_is_at_hand(&hand)));
        let hand = at_hand.clone();
        host.when_drawing_stops(Box::new(move |why| {
            let why = format!("drawing stopped: {why}");
            report_fault_to_console(&why);
            keep_stop_report(&why, earth_composition::BUILD);
            store_what_is_at_hand(&hand);
            say_it_stopped(
                "The browser stopped drawing the world. This can happen when the graphics \
                 card is short of memory or was started again.",
                &hand,
            );
        }));
        when_it_panics(Box::new(move |what| {
            keep_stop_report(what, earth_composition::BUILD);
            // Whatever went wrong may be in this save, so an older one is carried on from.
            at_hand.take();
            say_it_stopped("Open World Earth stopped at a fault of its own.", &at_hand);
        }));
        if let Err(problem) = Box::new(host).run(session) {
            show_message(MESSAGE_ELEMENT_ID, &problem.to_string());
        }
    }
}
