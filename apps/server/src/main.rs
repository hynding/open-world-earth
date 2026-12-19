//! The dedicated server.
//!
//! `earth-server [--frames N]` runs the world at its tick rate with no window
//! and writes one status line a second. With `--frames` it stops after that
//! many frames, for automated checks.

use earth_composition::{TICK_RATE_HZ, dedicated_test_scene};
use earth_platform_native::{PacedHost, probe};
use ow_port_platform::{FrameControl, FrameHandler, HostPort};
use ow_runtime::Simulation;
use std::io::Write;
use std::process::ExitCode;

/// The time between status lines, in seconds.
const REPORT_INTERVAL_SECONDS: f64 = 1.0;

/// The simulation plus a status line now and then.
struct ServerLoop {
    simulation: Simulation,
    since_report_seconds: f64,
}

impl ServerLoop {
    fn report(&self) {
        if let Some(server) = self.simulation.server() {
            let line = format!(
                "tick {} entities {} time {:.2} s",
                server.clock().tick().0,
                server.world().entity_count(),
                server.clock().simulated_seconds(),
            );
            // A closed output is no reason to stop the world.
            let _ = writeln!(std::io::stdout(), "{line}");
        }
    }
}

impl FrameHandler for ServerLoop {
    fn frame(&mut self, elapsed_seconds: f64) -> FrameControl {
        let control = self.simulation.advance(elapsed_seconds);
        self.since_report_seconds += elapsed_seconds;
        if self.since_report_seconds >= REPORT_INTERVAL_SECONDS {
            self.since_report_seconds = 0.0;
            self.report();
        }
        control
    }
}

impl Drop for ServerLoop {
    fn drop(&mut self) {
        self.report();
    }
}

/// Reads `--frames N` from the command line.
fn frame_limit(arguments: &[String]) -> Result<Option<u64>, String> {
    let mut limit = None;
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        match argument.as_str() {
            "--frames" => {
                let value = rest.next().ok_or("--frames needs a number")?;
                limit = Some(
                    value
                        .parse()
                        .map_err(|_| format!("--frames: {value} is not a whole number"))?,
                );
            }
            other => {
                return Err(format!(
                    "unknown option {other}; usage: earth-server [--frames N]"
                ));
            }
        }
    }
    Ok(limit)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let limit = match frame_limit(&arguments) {
        Ok(limit) => limit,
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}");
            return ExitCode::FAILURE;
        }
    };
    let device = probe();
    let _ = writeln!(
        std::io::stdout(),
        "earth-server on {} with {} threads, {} ticks a second",
        device.adapter_name,
        device.worker_threads,
        TICK_RATE_HZ
    );
    let mut host = PacedHost::new(TICK_RATE_HZ);
    if let Some(frames) = limit {
        host = host.with_max_frames(frames);
    }
    let handler = ServerLoop {
        simulation: dedicated_test_scene(),
        since_report_seconds: 0.0,
    };
    match Box::new(host).run(Box::new(handler)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_limit_is_read_from_the_command_line() {
        let arguments = |list: &[&str]| {
            list.iter()
                .map(|text| (*text).to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(frame_limit(&arguments(&[])), Ok(None));
        assert_eq!(frame_limit(&arguments(&["--frames", "120"])), Ok(Some(120)));
        assert!(frame_limit(&arguments(&["--frames"])).is_err());
        assert!(frame_limit(&arguments(&["--frames", "many"])).is_err());
        assert!(frame_limit(&arguments(&["--other"])).is_err());
    }
}
