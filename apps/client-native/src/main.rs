//! The desktop client.
//!
//! `earth-client` opens a window on the Earth, drawn from the tileset in
//! `data/tiles` (or `--tiles FOLDER`). For automated checks,
//! `earth-client --capture out.png [--frames N] [--size WxH]` draws N frames
//! of fixed length, saves the last as a PNG and closes.

mod options;

use earth_composition::{
    ClientAdapters, EarthOptions, TICK_RATE_HZ, single_player_earth, single_player_test_scene,
};
use earth_platform_native::{FileStorage, StderrTelemetry, probe};
use earth_render_bevy::{BevyHostConfig, Capture, bevy_adapters};
use options::Options;
use ow_port_platform::HostPort;
use ow_port_telemetry::Severity;
use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let options = match Options::parse(&arguments) {
        Ok(options) => options,
        Err(problem) => {
            let _ = writeln!(
                std::io::stderr(),
                "{problem}\n{}\n{}",
                Options::USAGE,
                EarthOptions::HELP
            );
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
    let (host, render, platform, ui) = bevy_adapters(config);
    let simulation = if options.test_scene {
        single_player_test_scene(Box::new(render), Box::new(platform))
    } else {
        let adapters = ClientAdapters {
            render: Box::new(render),
            platform: Box::new(platform),
            ui: Box::new(ui),
            tiles: Box::new(FileStorage::read_only(&options.tiles)),
            telemetry: Box::new(StderrTelemetry::new(Severity::Info)),
        };
        single_player_earth(adapters, &options.earth)
    };
    match Box::new(host).run(Box::new(simulation)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}");
            ExitCode::FAILURE
        }
    }
}
