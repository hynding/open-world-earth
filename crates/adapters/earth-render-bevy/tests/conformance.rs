#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! The Bevy adapters must pass the same checks as every other adapter of
//! their ports. Handles are checked and issued before Bevy starts, so these
//! run without a window.

use earth_render_bevy::{BevyHostConfig, bevy_adapters};
use ow_conformance::{check_platform, check_render, check_ui};
use ow_port_platform::PlatformCapabilities;

fn config() -> BevyHostConfig {
    BevyHostConfig::new(
        "conformance",
        PlatformCapabilities {
            adapter_name: "test device".to_owned(),
            worker_threads: 4,
            memory_bytes: Some(8 << 30),
            local_files: true,
            touch: false,
            tilt: false,
            browser: false,
        },
    )
}

#[test]
fn the_render_port_conforms() {
    let (_host, mut render, _platform, _ui) = bevy_adapters(config());
    check_render(&mut render).into_result().unwrap();
}

#[test]
fn the_platform_port_conforms() {
    let (_host, _render, mut platform, _ui) = bevy_adapters(config());
    check_platform(&mut platform).into_result().unwrap();
}

#[test]
fn the_interface_port_conforms() {
    let (_host, _render, _platform, mut ui) = bevy_adapters(config());
    check_ui(&mut ui).into_result().unwrap();
}
