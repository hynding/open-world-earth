//! Assembling the application from its adapters.
//!
//! The apps differ only in which adapters they hand over; what is built from
//! them is decided here, once, so the native client, the browser client and
//! the server stay the same application.

use ow_port_platform::PlatformPort;
use ow_port_render::RenderPort;
use ow_runtime::test_scene::{TestSceneClient, TestSceneServer};
use ow_runtime::{ClientPorts, ServerPorts, Simulation};

/// How many times a second the server advances the world.
pub const TICK_RATE_HZ: f64 = 60.0;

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
}
