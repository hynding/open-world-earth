//! Assembling the application from its adapters.
//!
//! The apps differ only in which adapters they hand over; what is built from
//! them is decided here, once, so the native client, the browser client and
//! the server stay the same application.

mod options;
pub mod places;

pub use options::{EarthOptions, PlayStart};

use earth_codec_image::ImageCodec;
use earth_physics_rapier::RapierPhysics;
use ow_port_audio::AudioPort;
use ow_port_platform::PlatformPort;
use ow_port_render::RenderPort;
use ow_port_storage::StoragePort;
use ow_port_telemetry::TelemetryPort;
use ow_port_ui::UiPort;
use ow_runtime::earth::EarthViewer;
use ow_runtime::play::PlayServer;
use ow_runtime::test_scene::{TestSceneClient, TestSceneServer};
use ow_runtime::{ClientPorts, ServerPorts, Simulation};
use ow_tile_store::TileStore;

/// How many times a second the server advances the world.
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
    /// Where the tileset is read from: a folder, or a web address.
    pub tiles: Box<dyn StoragePort>,
    /// The same tileset again, for the server half: it reads the ground
    /// players stand on by itself, as a server on another machine would.
    pub server_tiles: Box<dyn StoragePort>,
    /// Where log lines go.
    pub telemetry: Box<dyn TelemetryPort>,
    /// Where the server half's log lines go.
    pub server_telemetry: Box<dyn TelemetryPort>,
}

/// A single-player session showing the Earth: terrain streamed from
/// `adapters.tiles`, a camera that flies from orbit to eye height, and the
/// sun and sky for the chosen moment.
///
/// When the options ask to play, the server half simulates a person and a
/// car with Rapier on the ground it reads from `adapters.server_tiles`, and
/// the camera follows the player.
pub fn single_player_earth(adapters: ClientAdapters, options: &EarthOptions) -> Simulation {
    let mut client_ports = ClientPorts::null();
    client_ports.render = adapters.render;
    client_ports.platform = adapters.platform;
    client_ports.ui = adapters.ui;
    client_ports.audio = adapters.audio;
    client_ports.telemetry = adapters.telemetry;
    client_ports.geodata = Box::new(TileStore::new(adapters.tiles));
    client_ports.codec = Box::new(ImageCodec);
    let mut server_ports = ServerPorts::null();
    server_ports.telemetry = adapters.server_telemetry;
    let play = options.play_config();
    if play.is_some() {
        server_ports.physics = Box::new(RapierPhysics::new());
        server_ports.geodata = Box::new(TileStore::new(adapters.server_tiles));
    }
    let mut simulation = Simulation::single_player(server_ports, client_ports, TICK_RATE_HZ);
    if let (Some(server), Some(play)) = (simulation.server_mut(), play) {
        server.add_module(Box::new(PlayServer::new(play)));
    }
    if let Some(client) = simulation.client_mut() {
        client.add_module(Box::new(EarthViewer::new(options.viewer_config())));
    }
    simulation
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
    fn the_earth_runs_and_lights_the_sky_even_with_no_tiles() {
        let adapters = ClientAdapters {
            render: Box::new(NullRender::new()),
            platform: Box::new(NullPlatform::new()),
            ui: Box::new(ow_null::NullUi::new()),
            audio: Box::new(ow_null::NullAudio::new()),
            tiles: Box::new(MemoryStorage::new()),
            server_tiles: Box::new(MemoryStorage::new()),
            telemetry: Box::new(NullTelemetry::new()),
            server_telemetry: Box::new(NullTelemetry::new()),
        };
        let mut simulation = single_player_earth(adapters, &EarthOptions::default());
        for _ in 0..30 {
            simulation.advance(1.0 / TICK_RATE_HZ);
        }
        let stats = simulation.client().unwrap().ports().render.stats();
        assert_eq!((stats.lights, stats.instances), (1, 0));
    }
}
