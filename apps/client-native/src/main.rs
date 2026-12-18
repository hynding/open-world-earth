//! The desktop client.
//!
//! `earth-client` opens a window on the world. For automated checks,
//! `earth-client --capture out.png [--frames N] [--size WxH]` draws N frames
//! of fixed length, saves the last as a PNG and closes.

mod options;

use earth_composition::{TICK_RATE_HZ, single_player_test_scene};
use earth_platform_native::probe;
use earth_render_bevy::{BevyHostConfig, Capture, bevy_adapters};
use options::Options;
use ow_port_platform::HostPort;
use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let options = match Options::parse(&arguments) {
        Ok(options) => options,
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}\n{}", Options::USAGE);
            return ExitCode::FAILURE;
        }
    };
    let mut config = BevyHostConfig::new("Open World Earth", probe());
    config.width_px = options.width_px;
    config.height_px = options.height_px;
    if let Some(path) = options.capture_path {
        config.fixed_frame_seconds = Some(1.0 / TICK_RATE_HZ);
        config.capture = Some(Capture {
            after_frames: options.frames,
            path,
        });
    }
    let (host, render, platform) = bevy_adapters(config);
    let simulation = single_player_test_scene(Box::new(render), Box::new(platform));
    match Box::new(host).run(Box::new(simulation)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}");
            ExitCode::FAILURE
        }
    }
}
