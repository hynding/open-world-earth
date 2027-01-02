//! Assembling the application from its adapters.
//!
//! The apps differ only in which adapters they hand over; what is built from
//! them is decided here, once, so the native client, the browser client and
//! the server stay the same application.

mod delayed;
#[cfg(not(target_arch = "wasm32"))]
mod doors;
#[cfg(not(target_arch = "wasm32"))]
pub mod experiments;
mod fallback;
mod friends;
pub mod mods;
mod options;
mod scripts;
mod together;

pub use delayed::DelayedNet;
#[cfg(not(target_arch = "wasm32"))]
pub use doors::{Doors, Encryption, between_servers, is_encrypted, open_doors};
pub use earth_places::{missions, places, scenarios, transit};
pub use fallback::{FallbackNet, OpenNet};
pub use friends::{
    DrawSecret, address_of, come_by, invite_friends, keep_secrets, set_invitation, way_in,
    with_invitation,
};
pub use options::{EarthOptions, PhysicsChoice, PlayStart, parse_view};
pub use ow_null::InlineTasks;
pub use ow_port_net::NetPort;
pub use ow_port_storage::StoragePort;
pub use ow_runtime::AUTOSAVE_EVERY_S;
pub use ow_runtime::play::ReplayOutcome as SessionReplay;
pub use ow_runtime::play::check::{
    Attempt, DaySeen as DayOnTheStreets, HourSeen, MissionAttempt, MissionTogether,
};
pub use ow_runtime::{AdminRequest, INVITATION_GAP, Reach, Reached, SaveAtHand, ServerBoard};
pub use ow_session::{
    BanList, ChallengeList, ModeratorList, PlaceList, ReportList, SafePlaces, parse_servers,
};
pub use scripts::{Scripts, is_webassembly_text};
pub use together::Together;

use earth_codec_image::ImageCodec;
use earth_echo_sonora::SonoraEcho;
use earth_models_gltf::GltfModels;
use earth_voice_opus::OpusVoice;
use ow_port_audio::AudioPort;
use ow_port_geodata::GeodataPort;
use ow_port_physics::PhysicsPort;
use ow_port_platform::PlatformPort;
use ow_port_render::RenderPort;
use ow_port_script::ScriptPort;
use ow_port_task::TaskPort;
use ow_port_telemetry::{Severity, TelemetryPort};
use ow_port_ui::UiPort;
use ow_port_voice::{MicrophonePort, NarratorPort};
use ow_runtime::earth::EarthViewer;
use ow_runtime::play::check::{
    DaySeen, attempt_mission, attempt_mission_together, attempt_scenario, observe_day,
};
use ow_runtime::play::{Lasting, PlayServer, Recording, ReplayOutcome};
use ow_runtime::test_scene::{TestSceneClient, TestSceneServer};
use ow_runtime::{
    AdminRequests, Bans, Client, ClientPorts, Handovers, Members, Moderators, PutUpPlaces, Rejoin,
    Reports, SafeHere, Server, ServerKey, ServerName, ServerPorts, SharedChallenges, Simulation,
    WallClock, WorldMaker,
};
use std::sync::Arc;

/// What this program was built from and for: the revision of the source,
/// with a plus where work was not committed, the kind of computer and the
/// profile. A recording made by an equal build plays back exactly.
pub const BUILD: &str = env!("EARTH_BUILD");
/// How many times a second the server advances the world, unless it is told otherwise.
pub const TICK_RATE_HZ: f64 = 60.0;

/// The adapters a client app supplies. Every other port has its null adapter.
pub struct ClientAdapters {
    /// Drawing.
    pub render: Box<dyn RenderPort>,
    /// The window and input devices.
    pub platform: Box<dyn PlatformPort>,
    /// Text drawn over the scene: place names and the data credit.
    pub ui: Box<dyn UiPort>,
    /// Sound.
    pub audio: Box<dyn AudioPort>,
    /// What the player says to others in a shared session.
    pub microphone: Box<dyn MicrophonePort>,
    /// What reads aloud to a player who asks for it.
    pub narrator: Box<dyn NarratorPort>,
    /// Where tiles come from: a folder, a web address or a pack.
    pub tiles: Box<dyn GeodataPort>,
    /// The same tileset again, for the server half: it reads the ground
    /// players stand on by itself, as a server on another machine would.
    pub server_tiles: Box<dyn GeodataPort>,
    /// What runs jobs such as making tiles: threads beside the frame where
    /// there are any, or [`InlineTasks`].
    pub task: Box<dyn TaskPort>,
    /// The same for the server half, which makes the ground players stand on.
    pub server_task: Box<dyn TaskPort>,
    /// Where log lines go.
    pub telemetry: Box<dyn TelemetryPort>,
    /// Where the server half's log lines go.
    pub server_telemetry: Box<dyn TelemetryPort>,
    /// What runs a scenario's script. An app that cannot run scripts
    /// hands over the null adapter, and scripted scenarios say so.
    pub script: Box<dyn ScriptPort>,
}

impl ClientAdapters {
    /// The ports of both halves with these adapters in them. What every client app uses
    /// alike, such as the decoders of pictures and models, is chosen here and nowhere else.
    fn ports(self) -> (ClientPorts, ServerPorts) {
        let client = ClientPorts {
            render: self.render,
            platform: self.platform,
            ui: self.ui,
            audio: self.audio,
            microphone: self.microphone,
            narrator: self.narrator,
            echo: Box::new(SonoraEcho::new()),
            voice_codec: Box::new(OpusVoice),
            telemetry: self.telemetry,
            geodata: self.tiles,
            codec: Arc::new(ImageCodec),
            models: Arc::new(GltfModels::new(Arc::new(ImageCodec))),
            task: self.task,
            ..ClientPorts::null()
        };
        let server = ServerPorts {
            telemetry: self.server_telemetry,
            script: self.script,
            geodata: self.server_tiles,
            task: self.server_task,
            ..ServerPorts::null()
        };
        (client, server)
    }
}

/// Adds the viewer of the Earth to a client, and the words of its places to the books the
/// player reads by.
fn show_earth(client: &mut Client, options: &EarthOptions) {
    for (language, phrases) in earth_places::phrases::PHRASES {
        client.add_phrases(language, phrases);
    }
    client.add_module(Box::new(EarthViewer::new(options.viewer_config())));
}

/// Runs an errand that a page sent to one of its helpers. `None` when there is
/// none of that name or its bytes make no sense. `meshes` is how meshes are made ready for the
/// renderer of the page and sent.
pub fn run_errand(name: &str, input: &[u8], meshes: ow_runtime::Meshes) -> Option<Vec<u8>> {
    let tools = ow_runtime::Tools {
        codec: &ImageCodec,
        shapes: Some(earth_physics_rapier::shapes_to_send()),
        meshes: Some(meshes),
    };
    ow_runtime::run_errand(name, input, &tools)
}

/// Has a client read aloud from the start, at the speed the player chose
/// before or at the usual one.
pub fn read_aloud(client: &mut Client) {
    let mut settings = client.settings().clone();
    if settings.narration_percent == 0 {
        settings.narration_percent = 100;
        client.set_settings(settings);
    }
}

/// Has a client show the game in the language with a tag such as "es" or "es-MX".
/// Returns whether the game has that language; nothing changes when it has not.
pub fn speak(client: &mut Client, tag: &str) -> bool {
    let Some(language) = ow_runtime::Language::of_tag(tag) else {
        return false;
    };
    let mut settings = client.settings().clone();
    settings.language = language;
    client.set_settings(settings);
    true
}

/// Has a client begin as the player's computer says they like it: `calm`, without
/// flashing lights and with a camera that keeps still, and with a dark ground behind
/// letters that are to `stand_out`. What they do not ask for is left as it is.
pub fn suit(client: &mut Client, calm: bool, stand_out: bool) {
    let mut settings = client.settings().clone();
    settings.calm_lights |= calm;
    if calm && !settings.steady.is_level() {
        settings.steady = ow_runtime::Steadiness::Level;
    }
    settings.contrast |= stand_out;
    client.set_settings(settings);
}

/// The adapters a headless play session needs: one played back from a
/// recording, or one watched for a day.
pub struct HeadlessAdapters {
    /// Where tiles come from.
    pub tiles: Box<dyn GeodataPort>,
    /// Where log lines go.
    pub telemetry: Box<dyn TelemetryPort>,
    /// What runs a scenario's script.
    pub script: Box<dyn ScriptPort>,
    /// What runs jobs such as making the ground, or [`InlineTasks`]. A run
    /// that is to come out the same every time makes it at once, whatever
    /// this is.
    pub task: Box<dyn TaskPort>,
}

impl HeadlessAdapters {
    /// The server's adapters: these, the chosen physics, and the null
    /// adapter for the rest.
    fn server_ports(self, physics: PhysicsChoice) -> ServerPorts {
        let mut ports = ServerPorts::null();
        ports.telemetry = self.telemetry;
        ports.script = self.script;
        ports.physics = physics_of(physics, ports.telemetry.as_mut());
        ports.geodata = self.tiles;
        ports.task = self.task;
        ports
    }
}

/// A new, empty world of bodies on the chosen engine, or on the default one if that cannot be
/// started. The log is told which.
fn physics_of(choice: PhysicsChoice, telemetry: &mut dyn TelemetryPort) -> Box<dyn PhysicsPort> {
    let mut say = |severity, words: &str| telemetry.log(severity, "earth", words);
    match choice.world() {
        Ok(world) => {
            say(
                Severity::Info,
                &format!("bodies are simulated by {}", choice.name()),
            );
            world
        }
        Err(error) => {
            say(
                Severity::Warning,
                &format!(
                    "{} did not start ({error}): bodies are simulated by rapier",
                    choice.name()
                ),
            );
            Box::new(earth_physics_rapier::RapierPhysics::new())
        }
    }
}

/// Makes the server of the world somebody steps into from the viewer, by the same options
/// as a session that starts in it.
fn world_maker(options: &EarthOptions) -> WorldMaker {
    let options = options.clone();
    Box::new(move |mut ports, entry, left| {
        let options = options.entered(&entry, left);
        ports.physics = physics_of(options.physics, ports.telemetry.as_mut());
        let mut server = Server::new(ports, TICK_RATE_HZ);
        if let Some(play) = options.play_config() {
            server.add_module(Box::new(PlayServer::new(play)));
        }
        server
    })
}

/// A single-player session showing the Earth: terrain streamed from
/// `adapters.tiles`, a camera that flies from orbit to eye height, and the
/// sun and sky for the chosen moment.
///
/// When the options ask to play, the server half simulates a person and a
/// car with the chosen physics on the ground it reads from `adapters.server_tiles`, and
/// the camera follows the player. Otherwise there is no server until the
/// player steps into the world from the viewer.
pub fn single_player_earth(adapters: ClientAdapters, options: &EarthOptions) -> Simulation {
    earth_here(adapters, options, None)
}

/// The same with others let in: whoever comes in by `net` plays in the same world.
/// The player goes by `name` there, and `token` is their private number, as in
/// [`remote_earth`]. They come with `invitation`, the session's own. The session
/// ends with this program.
pub fn hosted_earth(
    adapters: ClientAdapters,
    net: Box<dyn NetPort>,
    options: &EarthOptions,
    name: &str,
    token: u64,
) -> Simulation {
    let mut simulation = earth_here(adapters, options, Some(net));
    if let Some(server) = simulation.server_mut() {
        let world = server.world_mut();
        world.insert_resource(ServerName(format!("The game of {name}")));
    }
    if let Some(client) = simulation.client_mut() {
        client.set_identity(name, token);
    }
    simulation
}

/// Both halves of a session in this process, and with `others` a way in for more
/// players.
fn earth_here(
    adapters: ClientAdapters,
    options: &EarthOptions,
    others: Option<Box<dyn NetPort>>,
) -> Simulation {
    let (client_ports, mut server_ports) = adapters.ports();
    let mut simulation = if let Some(play) = options.play_config() {
        server_ports.physics = physics_of(options.physics, server_ports.telemetry.as_mut());
        let is_shared = others.is_some();
        let mut simulation = match others {
            None => Simulation::single_player(server_ports, client_ports, TICK_RATE_HZ),
            Some(others) => Simulation::hosting(server_ports, client_ports, TICK_RATE_HZ, |own| {
                Box::new(Together::new(vec![own, others]))
            }),
        };
        if let Some(server) = simulation.server_mut() {
            server.add_module(Box::new(PlayServer::new(play)));
        }
        // Whoever plays can step out, unless others are in the world, which would end
        // for them.
        if !is_shared {
            simulation.open_door(world_maker(options));
        }
        simulation
    } else {
        // Whoever looks at the world can step into it.
        let maker = world_maker(options);
        Simulation::from_outside(server_ports, client_ports, TICK_RATE_HZ, maker)
    };
    if let Some(client) = simulation.client_mut() {
        show_earth(client, options);
        if let Some(words) = options.opening_words() {
            client.tell(words);
        }
    }
    simulation
}

/// A dedicated server for a shared session: the play world of the
/// options, simulated with Rapier on the tiles of `adapters`, with no
/// window, serving whoever connects through `net`. `name` is what the
/// server calls itself to those who join.
pub fn dedicated_earth(
    adapters: HeadlessAdapters,
    net: Box<dyn NetPort>,
    options: &EarthOptions,
    name: &str,
) -> Result<Simulation, String> {
    let mut play = options
        .play_config()
        .ok_or("a server needs a place for players to start: give the play option")?;
    if play.lasting == Lasting::WithFriends {
        // It is nobody's own.
        play.lasting = Lasting::ForAll;
    }
    let mut ports = adapters.server_ports(options.physics);
    ports.net = net;
    let mut simulation = Simulation::dedicated_server(ports, options.tick_rate_hz);
    if let Some(server) = simulation.server_mut() {
        server
            .world_mut()
            .insert_resource(ServerName(name.to_owned()));
        if options.server_key != 0 {
            server
                .world_mut()
                .insert_resource(ServerKey(options.server_key));
        }
        server.add_module(Box::new(PlayServer::new(play)));
    }
    Ok(simulation)
}

/// A player on the way from a dedicated server to one of its
/// neighbours: where the neighbour is reached, and the message to give
/// it there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoverToCarry {
    /// What the neighbour calls itself.
    pub to: String,
    /// The neighbour's address, as given in the `neighbour` option.
    pub address: String,
    /// The message, to be sent as it is.
    pub bytes: Vec<u8>,
}

/// Takes the players a dedicated server has handed to its neighbours
/// since this was last asked. The app gives each to its neighbour over
/// a connection to the neighbour's address.
pub fn handovers_from(simulation: &mut Simulation) -> Vec<HandoverToCarry> {
    simulation
        .server_mut()
        .and_then(|server| server.world_mut().resource_mut::<Handovers>())
        .map(|handovers| std::mem::take(&mut handovers.outgoing))
        .unwrap_or_default()
        .into_iter()
        .map(|handover| HandoverToCarry {
            to: handover.to,
            address: handover.address,
            bytes: handover.bytes,
        })
        .collect()
}

/// Takes what a dedicated server shows each neighbour of its side of
/// the edge between them: the newest for each, a few times a second.
/// The app gives each to its neighbour as it does a handover.
pub fn shown_across_from(simulation: &mut Simulation) -> Vec<HandoverToCarry> {
    simulation
        .server_mut()
        .and_then(|server| server.world_mut().resource_mut::<Handovers>())
        .map(|handovers| std::mem::take(&mut handovers.across))
        .unwrap_or_default()
        .into_iter()
        .map(|shown| HandoverToCarry {
            to: shown.to,
            address: shown.address,
            bytes: shown.bytes,
        })
        .collect()
}

/// Takes what players near an edge have said aloud since this was last
/// asked, for the neighbour there. The app gives every message to its
/// neighbour at once, or not at all: a late one is of no use.
pub fn said_across_from(simulation: &mut Simulation) -> Vec<HandoverToCarry> {
    simulation
        .server_mut()
        .and_then(|server| server.world_mut().resource_mut::<Handovers>())
        .map(|handovers| std::mem::take(&mut handovers.speech))
        .unwrap_or_default()
        .into_iter()
        .map(|said| HandoverToCarry {
            to: said.to,
            address: said.address,
            bytes: said.bytes,
        })
        .collect()
}

/// The address of the server a client has been told to move to, once,
/// when the server it was on has handed its player to another. The app
/// connects there and gives the connection to [`follow_move`].
pub fn told_to_move(simulation: &Simulation) -> Option<String> {
    simulation
        .client()
        .and_then(|client| client.session().move_to.as_ref())
        .map(|to| to.address.clone())
}

/// Moves a client to the server at the other end of `net`, after
/// [`told_to_move`] gave its address.
pub fn follow_move(simulation: &mut Simulation, net: Box<dyn NetPort>) {
    if let Some(client) = simulation.client_mut() {
        client.move_to_server(net);
    }
}

/// Makes a connection to the server at an address, for a client that
/// has been told to move there.
pub type Connect = Box<dyn FnMut(&str) -> Result<Box<dyn NetPort>, String> + Send>;

/// A client's session that follows its player from server to server of
/// one map: when the server says another has the player now, it
/// connects there with `connect` and carries on.
pub struct Following {
    simulation: Simulation,
    connect: Connect,
    /// The servers to choose from, when the player chooses.
    board: Option<ServerBoard>,
    /// Whether a server has been joined and has not sent the player off.
    joined: bool,
    /// Brings the player back when the connection is lost, if it can be.
    rejoin: Option<Rejoin>,
    /// Makes the link that leads to the server at an address, with a gap for an
    /// invitation.
    way_in: fn(&str) -> String,
}

impl Following {
    /// Follows the player of `simulation`, a client made by
    /// [`remote_earth`], making connections with `connect`.
    pub fn new(simulation: Simulation, connect: Connect) -> Self {
        Self {
            simulation,
            connect,
            board: None,
            joined: true,
            rejoin: None,
            way_in,
        }
    }

    /// Goes back to the server by itself when the connection to it is lost, making
    /// connections with `reach`. `address` is the server `simulation` is connected
    /// to, or `None` while the player has yet to choose one.
    #[must_use]
    pub fn coming_back(mut self, address: Option<&str>, reach: Reach) -> Self {
        let mut rejoin = Rejoin::new(reach);
        if let Some(address) = address {
            rejoin.set_address(address);
        }
        self.rejoin = Some(rejoin);
        self
    }

    /// Sees to a connection that was lost.
    fn come_back(&mut self, elapsed_seconds: f64) {
        let (Some(rejoin), Some(client)) = (&mut self.rejoin, self.simulation.client_mut()) else {
            return;
        };
        let was_trying = rejoin.is_trying();
        rejoin.poll(client, elapsed_seconds);
        if was_trying
            && client.is_joining_or_in()
            && !rejoin.is_trying()
            && let Some(board) = &mut self.board
        {
            // Back where they were: there is nothing to choose.
            board.rest();
            client.show_board(Vec::new());
            self.joined = true;
        }
    }

    /// Has friends of the player be given the links that `way_in` makes from the
    /// addresses of servers, in place of those addresses with an invitation in them.
    pub fn with_way_in(mut self, way_in: fn(&str) -> String) -> Self {
        self.way_in = way_in;
        self
    }

    /// As [`Following::new`] for a player who has yet to choose a server
    /// from `board`. `simulation` is a client made by [`remote_earth`] with
    /// [`nowhere`] to connect to. The board comes back when the server
    /// chosen refuses the player, puts them out or is lost.
    pub fn choosing(simulation: Simulation, board: ServerBoard, connect: Connect) -> Self {
        Self {
            board: Some(board),
            joined: false,
            ..Self::new(simulation, connect)
        }
    }

    /// Shows the board while the player is in no session, and joins what
    /// they choose from it.
    fn choose(&mut self, elapsed_seconds: f64) {
        let (Some(board), Some(client)) = (&mut self.board, self.simulation.client_mut()) else {
            return;
        };
        self.joined = self.joined && client.is_joining_or_in();
        let chosen = client.take_server_choice();
        if self.joined {
            return;
        }
        board.poll(elapsed_seconds);
        client.show_board(board.lines());
        let Some(address) = chosen.and_then(|number| board.choose(number)) else {
            return;
        };
        match (self.connect)(address) {
            Ok(net) => {
                client.join_server(net);
                if let Some(rejoin) = &mut self.rejoin {
                    rejoin.set_address(address);
                }
                come_by(&mut self.simulation, address, &(self.way_in)(address));
                board.rest();
                self.joined = true;
            }
            Err(problem) => client.tell(&problem),
        }
    }
}

/// A connection to no server, for a client that has yet to choose one.
pub fn nowhere() -> Box<dyn NetPort> {
    ClientPorts::null().net
}

impl ow_port_platform::FrameHandler for Following {
    fn frame(&mut self, elapsed_seconds: f64) -> ow_port_platform::FrameControl {
        let control = self.simulation.frame(elapsed_seconds);
        self.come_back(elapsed_seconds);
        self.choose(elapsed_seconds);
        if let Some(address) = told_to_move(&self.simulation) {
            match (self.connect)(&address) {
                Ok(net) => {
                    if let Some(rejoin) = &mut self.rejoin {
                        rejoin.follow_to(&address);
                    }
                    follow_move(&mut self.simulation, net);
                    if let Some(client) = self.simulation.client_mut() {
                        client.set_way_in(&(self.way_in)(&address));
                    }
                }
                // It stays where it is; if that server has let go of it, it comes back there.
                Err(_) => {
                    if let Some(client) = self.simulation.client_mut() {
                        client.stay();
                    }
                }
            }
        }
        control
    }
}

/// Asks the server of a dedicated session to do something for whoever
/// runs it: put someone out, keep them out, or speak to everyone.
pub fn ask_server(simulation: &mut Simulation, request: AdminRequest) {
    if let Some(server) = simulation.server_mut() {
        let mut requests = server
            .world_mut()
            .remove_resource::<AdminRequests>()
            .unwrap_or_default();
        requests.0.push(request);
        server.world_mut().insert_resource(requests);
    }
}

/// Who may not come into a dedicated session, as it stands now.
pub fn bans_of(simulation: &Simulation) -> BanList {
    simulation
        .server()
        .and_then(|server| server.world().resource::<Bans>())
        .map(|bans| bans.0.clone())
        .unwrap_or_default()
}

/// What players have told of each other in a dedicated session, as it stands now.
pub fn reports_of(simulation: &Simulation) -> Option<&ReportList> {
    let reports = simulation.server()?.world().resource::<Reports>()?;
    Some(&reports.0)
}

/// Gives a dedicated session what players told of each other before.
pub fn set_reports(simulation: &mut Simulation, reports: ReportList) {
    if let Some(server) = simulation.server_mut() {
        server.world_mut().insert_resource(Reports(reports));
    }
}

/// Where nobody can be harmed in a dedicated session, as it stands now.
pub fn safe_places_of(simulation: &Simulation) -> Option<&SafePlaces> {
    let places = simulation.server()?.world().resource::<SafeHere>()?;
    Some(&places.0)
}

/// Gives a dedicated session the places where nobody can be harmed.
pub fn set_safe_places(simulation: &mut Simulation, places: SafePlaces) {
    if let Some(server) = simulation.server_mut() {
        server.world_mut().insert_resource(SafeHere(places));
    }
}

/// Tells a dedicated session what the clock on the wall says, in seconds since the start of
/// 1970, to date reports by.
pub fn set_wall_clock(simulation: &mut Simulation, unix_s: u64) {
    if let Some(server) = simulation.server_mut() {
        server.world_mut().insert_resource(WallClock(unix_s));
    }
}

/// Gives a dedicated session the list of who may not come in.
pub fn set_bans(simulation: &mut Simulation, bans: BanList) {
    if let Some(server) = simulation.server_mut() {
        server.world_mut().insert_resource(Bans(bans));
    }
}

/// Who may put others out of a dedicated session, as it stands now.
pub fn moderators_of(simulation: &Simulation) -> ModeratorList {
    simulation
        .server()
        .and_then(|server| server.world().resource::<Moderators>())
        .map(|moderators| moderators.0.clone())
        .unwrap_or_default()
}

/// Gives a dedicated session the list of who may put others out.
pub fn set_moderators(simulation: &mut Simulation, moderators: ModeratorList) {
    if let Some(server) = simulation.server_mut() {
        server.world_mut().insert_resource(Moderators(moderators));
    }
}

/// The challenges that players share in a dedicated session, as they stand
/// now. There may be a good deal of them, so they are only lent.
pub fn challenges_of(simulation: &Simulation) -> Option<&ChallengeList> {
    let shared = simulation
        .server()?
        .world()
        .resource::<SharedChallenges>()?;
    Some(&shared.0)
}

/// Gives a dedicated session the challenges that players shared before.
pub fn set_challenges(simulation: &mut Simulation, challenges: ChallengeList) {
    if let Some(server) = simulation.server_mut() {
        server
            .world_mut()
            .insert_resource(SharedChallenges(challenges));
    }
}

/// The places that players put up in a dedicated session, as they stand now. They are only
/// lent, as the challenges are.
pub fn places_of(simulation: &Simulation) -> Option<&PlaceList> {
    let places = simulation.server()?.world().resource::<PutUpPlaces>()?;
    Some(&places.0)
}

/// Gives a dedicated session the places that players put up before.
pub fn set_places(simulation: &mut Simulation, places: PlaceList) {
    if let Some(server) = simulation.server_mut() {
        server.world_mut().insert_resource(PutUpPlaces(places));
    }
}

/// How many players are in a dedicated session now.
pub fn players_in(simulation: &Simulation) -> usize {
    simulation
        .server()
        .and_then(|server| server.world().resource::<Members>())
        .map_or(0, Members::len)
}

/// A client of a session run elsewhere: it draws the Earth from its own
/// tiles and plays in the world the server at the other end of `net`
/// keeps. `name` is what the player asks to be called, and `token` the
/// private number that lets the server know this device again. The
/// server and script adapters in `adapters` are not used.
pub fn remote_earth(
    adapters: ClientAdapters,
    net: Box<dyn NetPort>,
    options: &EarthOptions,
    name: &str,
    token: u64,
) -> Simulation {
    let (mut client_ports, _) = adapters.ports();
    client_ports.net = net;
    let mut simulation = Simulation::remote_client(client_ports);
    if let Some(client) = simulation.client_mut() {
        client.set_identity(name, token);
        show_earth(client, options);
    }
    simulation
}

/// Has `simulation` save itself into `store`: when the player presses F9,
/// every `every_s` seconds of real time, and as it ends. Zero seconds
/// leaves out the second of these.
pub fn keep_saves(simulation: &mut Simulation, store: Box<dyn StoragePort>, every_s: f64) {
    simulation.keep_saves(ow_runtime::SaveKeeper::new(store, every_s));
}

/// As [`keep_saves`], and keeps a save ready besides, a few seconds old at most, for
/// a program that may be ended without another turn, as a browser ends a page.
pub fn keep_saves_at_hand(
    simulation: &mut Simulation,
    store: Box<dyn StoragePort>,
    every_s: f64,
) -> SaveAtHand {
    let mut keeper = ow_runtime::SaveKeeper::new(store, every_s);
    let hand = keeper.keep_at_hand();
    simulation.keep_saves(keeper);
    hand
}

/// The session as it would be saved now, as the bytes of a save file,
/// once a player is in it. The server brings it up to date once a second.
pub fn save_of(simulation: &Simulation) -> Option<Vec<u8>> {
    simulation
        .server()
        .and_then(|server| server.world().resource::<ow_session::SaveGame>())
        .map(ow_session::SaveGame::encode)
}

/// The recording a session made so far, as the bytes of a recording file,
/// when the session was started with the `record` option.
pub fn recording_of(simulation: &Simulation) -> Option<Vec<u8>> {
    simulation
        .server()
        .and_then(|server| server.world().resource::<Recording>())
        .map(Recording::encode)
}

/// Plays the recording file `bytes` back on a headless server on the tiles
/// the session was recorded on, as fast as it will go, and says whether the
/// world came out the same at every digest, and whether the players were
/// kept on the recorded course where it did not. It is simulated by the
/// engine it was recorded with unless `physics` names one.
pub fn replay_session(
    bytes: &[u8],
    adapters: HeadlessAdapters,
    physics: Option<PhysicsChoice>,
) -> Result<ReplayOutcome, String> {
    let recording = Recording::decode(bytes)
        .map_err(|error| format!("the recording does not read: {error}"))?;
    let physics = physics
        .or_else(|| PhysicsChoice::named(&recording.maker.physics))
        .unwrap_or_default();
    let mut simulation =
        Simulation::dedicated_server(adapters.server_ports(physics), recording.tick_rate_hz);
    let server = simulation.server_mut().ok_or("no server half")?;
    server.add_module(Box::new(PlayServer::replaying(
        &recording,
        BUILD,
        |config| options::place_world(config, true),
    )?));
    for _ in 0..recording.ticks.len() {
        server.tick();
    }
    server
        .world()
        .resource::<ReplayOutcome>()
        .cloned()
        .ok_or_else(|| "the replay left no outcome".to_owned())
}

/// Lets 24 hours pass, from the moment the options give, for one player
/// standing at the options' start, on a headless server with Rapier and
/// real tiles, and says what was there to see each hour. `speed` is the
/// world seconds that pass in each second simulated.
pub fn day_on_the_streets(
    options: &EarthOptions,
    adapters: HeadlessAdapters,
    speed: f64,
) -> Result<DaySeen, String> {
    let config = options
        .play_config()
        .ok_or("a day needs a place to stand: give the play option")?;
    observe_day(adapters.server_ports(options.physics), config, speed)
}

/// Has the automatic player attempt the options' scenario from its start,
/// on a headless server with real tiles, for at most `most_s` seconds of
/// play. Gives how it went and the session's recording file.
pub fn attempt(
    options: &EarthOptions,
    adapters: HeadlessAdapters,
    most_s: f64,
) -> Result<(Attempt, Vec<u8>), String> {
    let mut config = options
        .play_config()
        .ok_or("the scenario has no start of its own: give the play option")?;
    config.record = true;
    let ports = adapters.server_ports(options.physics);
    let (seen, recording) = attempt_scenario(ports, config, most_s)?;
    let recording = recording.ok_or("the attempt was not recorded")?;
    Ok((seen, recording.encode()))
}

/// Has the automatic player go through the options' mission to the ending
/// known by a word, on a headless server with real tiles, for at most
/// `most_s` seconds of play. Gives how it went and the session's recording
/// file.
pub fn attempt_ending(
    options: &EarthOptions,
    adapters: HeadlessAdapters,
    ending: &str,
    most_s: f64,
) -> Result<(MissionAttempt, Vec<u8>), String> {
    let mut config = options
        .play_config()
        .ok_or("the mission has no start of its own: give the play option")?;
    config.record = true;
    let ports = adapters.server_ports(options.physics);
    let (seen, recording) = attempt_mission(ports, config, ending, most_s)?;
    let recording = recording.ok_or("the attempt was not recorded")?;
    Ok((seen, recording.encode()))
}

/// The same for several automatic players in one group, who share the
/// mission's tasks.
pub fn attempt_together(
    options: &EarthOptions,
    adapters: HeadlessAdapters,
    ending: &str,
    players: usize,
    most_s: f64,
) -> Result<MissionTogether, String> {
    let config = options
        .play_config()
        .ok_or("the mission has no start of its own: give the play option")?;
    let ports = adapters.server_ports(options.physics);
    attempt_mission_together(ports, config, ending, players, most_s)
}

/// A single-player session showing the phase 0 test scene, drawn and driven
/// through the given adapters. Every other port has its null adapter.
pub fn single_player_test_scene(
    render: Box<dyn RenderPort>,
    platform: Box<dyn PlatformPort>,
) -> Simulation {
    let mut client_ports = ClientPorts::null();
    client_ports.render = render;
    client_ports.platform = platform;
    let mut simulation = Simulation::single_player(ServerPorts::null(), client_ports, TICK_RATE_HZ);
    if let Some(server) = simulation.server_mut() {
        server.add_module(Box::new(TestSceneServer::new()));
    }
    if let Some(client) = simulation.client_mut() {
        client.add_module(Box::new(TestSceneClient::new()));
    }
    simulation
}

/// A dedicated server running the phase 0 test scene with null adapters.
pub fn dedicated_test_scene() -> Simulation {
    let mut simulation = Simulation::dedicated_server(ServerPorts::null(), TICK_RATE_HZ);
    if let Some(server) = simulation.server_mut() {
        server.add_module(Box::new(TestSceneServer::new()));
    }
    simulation
}

#[cfg(test)]
mod tests {
    use super::*;
    use ow_null::{MemoryStorage, NullPlatform, NullRender, NullTelemetry};
    use ow_runtime::earth::CameraPose;
    use ow_tile_store::TileStore;

    #[test]
    fn the_dedicated_server_ticks_the_test_scene() {
        let mut simulation = dedicated_test_scene();
        for _ in 0..60 {
            simulation.advance(1.0 / TICK_RATE_HZ);
        }
        let server = simulation.server().unwrap();
        assert!(server.clock().tick().0 >= 59);
        assert_eq!(server.world().entity_count(), 3);
        assert!(simulation.client().is_none());
    }

    #[test]
    fn a_scripted_session_replays_to_the_same_world_on_rapier_and_rhai() {
        let report = ow_runtime::play::check::check_replay(
            || Box::new(earth_physics_rapier::RapierPhysics::new()),
            || Box::new(earth_script_rhai::RhaiScript::new()),
        )
        .unwrap();
        assert!(report.ticks > 300 && report.digests >= 5, "{report:?}");
        assert!(report.money_cents >= 28_000, "{report:?}");
        assert!(report.change_noticed_after > 0, "{report:?}");
    }

    #[test]
    fn a_recording_keeps_to_its_course_on_another_physics_engine() {
        use earth_physics_avian::AvianPhysics;
        use earth_physics_rapier::RapierPhysics;
        use ow_runtime::play::check::check_course;
        let there = check_course(
            || Box::new(RapierPhysics::new()),
            || Box::new(AvianPhysics::new()),
            |_| {},
        )
        .unwrap();
        // The sums differ, though too little here to be put right.
        assert!(there.on_the_ground.strayed_m > 0.01, "{there:?}");
        check_course(
            || Box::new(AvianPhysics::new()),
            || Box::new(RapierPhysics::new()),
            |_| {},
        )
        .unwrap();
        let jolt = || PhysicsChoice::Jolt.world().unwrap();
        check_course(|| Box::new(RapierPhysics::new()), jolt, |_| {}).unwrap();
        check_course(jolt, || Box::new(RapierPhysics::new()), |_| {}).unwrap();
    }

    #[test]
    fn a_challenge_can_be_lost_tried_again_and_won_on_every_engine() {
        use ow_runtime::play::check::check_challenge;
        for engine in PhysicsChoice::ALL {
            check_challenge(engine.world().unwrap()).unwrap();
        }
    }

    #[test]
    fn a_player_plays_a_challenge_of_their_own_on_every_engine() {
        use ow_runtime::play::check::{check_chosen, check_passed_on};
        for engine in PhysicsChoice::ALL {
            check_chosen(|| engine.world().unwrap()).unwrap();
        }
        for engine in PhysicsChoice::ALL {
            check_passed_on(engine.world().unwrap()).unwrap();
        }
    }

    #[test]
    fn the_missions_in_the_guide_can_be_passed_on() {
        use ow_scenario::{Happening, Scenario};
        let guide = include_str!("../../../../docs/missions.md");
        let texts: Vec<&str> = guide.split("```text\n").skip(1).collect();
        assert_eq!(texts.len(), 3);
        let mut story = Vec::new();
        for text in texts {
            let text = text.split("```").next().unwrap();
            let scenario = Scenario::from_player(text).unwrap();
            let again = Scenario::from_player(&scenario.to_text()).unwrap();
            assert_eq!(again, scenario);
            story.push(scenario);
        }
        assert_eq!(ow_scenario::story_problems(&story), [""; 0]);
        for kind in Happening::ALL {
            assert!(guide.contains(&format!("`{}`", kind.word())), "{kind:?}");
        }
    }

    #[test]
    fn a_player_plays_a_mission_of_their_own_on_every_engine() {
        use ow_runtime::play::check::{check_made_mission, check_made_together};
        for engine in PhysicsChoice::ALL {
            check_made_mission(|| engine.world().unwrap()).unwrap();
        }
        for engine in PhysicsChoice::ALL {
            check_made_together(engine.world().unwrap()).unwrap();
        }
    }

    #[test]
    fn places_are_put_up_while_people_play_on_every_engine() {
        use ow_runtime::play::check::{check_built, check_built_together};
        for engine in PhysicsChoice::ALL {
            check_built(|| engine.world().unwrap()).unwrap();
        }
        for engine in PhysicsChoice::ALL {
            check_built_together(engine.world().unwrap()).unwrap();
        }
    }

    #[test]
    fn a_house_of_the_map_is_moved_while_people_play_on_every_engine() {
        use ow_runtime::play::check::check_map_changed;
        for engine in PhysicsChoice::ALL {
            check_map_changed(|| engine.world().unwrap()).unwrap();
        }
    }

    #[test]
    fn a_script_remembers_and_fails_an_attempt() {
        ow_runtime::play::check::check_keeper(Box::new(Scripts::new())).unwrap();
    }

    #[test]
    fn a_recording_that_does_not_read_is_refused() {
        let adapters = HeadlessAdapters {
            tiles: Box::new(TileStore::new(Box::new(MemoryStorage::new()))),
            telemetry: Box::new(NullTelemetry::new()),
            script: Box::new(ow_null::NullScript::new()),
            task: Box::new(InlineTasks::new()),
        };
        assert!(replay_session(b"not a recording", adapters, None).is_err());
    }

    #[test]
    fn the_earth_runs_and_lights_the_sky_even_with_no_tiles() {
        let adapters = ClientAdapters {
            render: Box::new(NullRender::new()),
            platform: Box::new(NullPlatform::new()),
            ui: Box::new(ow_null::NullUi::new()),
            audio: Box::new(ow_null::NullAudio::new()),
            microphone: Box::new(ow_null::NullMicrophone::new()),
            narrator: Box::new(ow_null::NullNarrator),
            tiles: Box::new(TileStore::new(Box::new(MemoryStorage::new()))),
            server_tiles: Box::new(TileStore::new(Box::new(MemoryStorage::new()))),
            server_task: Box::new(InlineTasks::new()),
            task: Box::new(InlineTasks::new()),
            telemetry: Box::new(NullTelemetry::new()),
            server_telemetry: Box::new(NullTelemetry::new()),
            script: Box::new(ow_null::NullScript::new()),
        };
        // Over the open sea, farther out than any landmark is shown from.
        let mut options = EarthOptions::default();
        options.view = CameraPose::from_degrees(33.9, -118.7, 6_000.0, 0.0, -22.0);
        let mut simulation = single_player_earth(adapters, &options);
        for _ in 0..30 {
            simulation.advance(1.0 / TICK_RATE_HZ);
        }
        let stats = simulation.client().unwrap().ports().render.stats();
        // The one light, and nothing drawn but the sky itself: its dome, the
        // lights in it and the blue rim of the Earth.
        assert_eq!((stats.lights, stats.instances), (1, 3));
    }
}
