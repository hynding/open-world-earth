//! The dedicated server.
//!
//! `earth-server [--frames N]` runs the test scene at its tick rate with no
//! window and writes one status line a second. With `--frames` it stops
//! after that many frames, for automated checks.
//!
//! `earth-server --replay FILE` plays a recorded session back as fast as it
//! will go and says whether the world came out the same.
//!
//! `earth-server --day START` lets a day pass around one player standing
//! at a start and writes what each hour held.

use earth_composition::{
    DayOnTheStreets, EarthOptions, HeadlessAdapters, TICK_RATE_HZ, day_on_the_streets,
    dedicated_test_scene, replay_session,
};
use earth_platform_native::{FileStorage, PacedHost, StderrTelemetry, probe};
use earth_script_rhai::RhaiScript;
use ow_port_platform::{FrameControl, FrameHandler, HostPort};
use ow_port_telemetry::Severity;
use ow_runtime::Simulation;
use std::io::Write;
use std::process::ExitCode;

/// The time between status lines, in seconds.
const REPORT_INTERVAL_SECONDS: f64 = 1.0;
/// The folder tiles are read from unless `--tiles` says otherwise.
const DEFAULT_TILES: &str = "data/tiles";
/// World seconds that pass in each second simulated while a day is
/// watched, unless `--speed` says otherwise: a day in six minutes.
const DEFAULT_DAY_SPEED: f64 = 240.0;
/// How to call the program.
const USAGE: &str = "\
usage: earth-server [--frames N]
       earth-server --replay FILE [--tiles FOLDER]
       earth-server --day START [--speed N] [--tiles FOLDER] [--rules FILE]
                    [--time T] [--weather NAME] [--weather-seed N]
                    [--rule NAME=VALUE]...
  --frames N       stop the test scene after N frames
  --replay FILE    play a recording made with the client's --record back and
                   say whether the world came out the same
  --day START      let 24 hours pass around a player standing at a start
                   (street, beach, village, bluff, airport, shop) or LAT,LON
  --speed N        world seconds per second simulated while the day passes
                   (240)
  --tiles FOLDER   the tileset to stand on (data/tiles)
  --rules FILE     rules of the simulation, one `name value` to a line";

/// What the command line asked for.
#[derive(Debug, Clone, PartialEq)]
enum Mode {
    /// Run the test scene, for this many frames or until stopped.
    Scene {
        /// The number of frames to run, or `None` to run until stopped.
        frames: Option<u64>,
    },
    /// Play a recording back.
    Replay {
        /// The recording file.
        file: String,
        /// The folder the tileset is read from.
        tiles: String,
    },
    /// Watch a day pass.
    Day {
        /// Where, when and under which rules.
        earth: Box<EarthOptions>,
        /// The folder the tileset is read from.
        tiles: String,
        /// World seconds per second simulated.
        speed: f64,
    },
}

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

/// Reads the command line.
fn mode(arguments: &[String]) -> Result<Mode, String> {
    let mut frames = None;
    let mut replay = None;
    let mut day = false;
    let mut tiles = DEFAULT_TILES.to_owned();
    let mut speed = DEFAULT_DAY_SPEED;
    let mut earth = EarthOptions::default();
    let mut rest = arguments.iter();
    while let Some(argument) = rest.next() {
        let mut value = || {
            rest.next()
                .ok_or_else(|| format!("{argument} needs a value"))
        };
        match argument.as_str() {
            "--frames" => {
                let text = value()?;
                frames = Some(
                    text.parse()
                        .map_err(|_| format!("--frames: {text} is not a whole number"))?,
                );
            }
            "--replay" => replay = Some(value()?.clone()),
            "--tiles" => tiles = value()?.clone(),
            "--day" => {
                earth
                    .set("play", value()?)
                    .map_err(|problem| format!("--day: {problem}"))?;
                day = true;
            }
            "--speed" => {
                let text = value()?;
                speed = text
                    .parse::<f64>()
                    .ok()
                    .filter(|speed| (1.0..=3_600.0).contains(speed))
                    .ok_or_else(|| format!("--speed: {text} is not between 1 and 3600"))?;
            }
            "--rules" => {
                let file = value()?;
                let text = std::fs::read_to_string(file)
                    .map_err(|error| format!("--rules: {file}: {error}"))?;
                earth
                    .add_rules_text(&text)
                    .map_err(|problem| format!("--rules: {file}: {problem}"))?;
            }
            name @ ("--time" | "--weather" | "--weather-seed" | "--rule") => {
                earth
                    .set(name.trim_start_matches('-'), value()?)
                    .map_err(|problem| format!("{name}: {problem}"))?;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    match (replay, day) {
        (Some(_), true) => Err("--replay and --day cannot both be given".to_owned()),
        (Some(file), false) => Ok(Mode::Replay { file, tiles }),
        (None, true) => Ok(Mode::Day {
            earth: Box::new(earth),
            tiles,
            speed,
        }),
        (None, false) => Ok(Mode::Scene { frames }),
    }
}

/// The adapters of a headless session on the tiles in a folder.
fn headless(tiles: &str) -> HeadlessAdapters {
    HeadlessAdapters {
        tiles: Box::new(FileStorage::read_only(tiles)),
        telemetry: Box::new(StderrTelemetry::new(Severity::Info)),
        script: Box::new(RhaiScript::new()),
    }
}

/// Plays a recording back and says how it went.
fn replay(file: &str, tiles: &str) -> Result<(), String> {
    let bytes = std::fs::read(file).map_err(|error| format!("{file}: {error}"))?;
    let outcome = replay_session(&bytes, headless(tiles))?;
    let line = format!(
        "replay of {file}: {} ticks played, {} digests compared",
        outcome.ticks, outcome.compared
    );
    let _ = writeln!(std::io::stdout(), "{line}");
    if outcome.matched() {
        let _ = writeln!(std::io::stdout(), "the replay matched the recording");
        Ok(())
    } else {
        Err(match outcome.first_difference {
            Some((tick, recorded, played)) => format!(
                "the replay differs from the recording by tick {tick}: \
                 the recording's digest is {recorded:016x} and this run's {played:016x}"
            ),
            None => "the replay did not reach the end of the recording".to_owned(),
        })
    }
}

/// The lines that tell what a day held.
fn day_lines(seen: &DayOnTheStreets) -> Vec<String> {
    let mut lines =
        vec!["hour  weather                  rain mm/h  people  cars  birds  dolphins".to_owned()];
    for hour in &seen.hours {
        lines.push(format!(
            "{:>4}  {:<23}  {:>9.1}  {:>6}  {:>4}  {:>5}  {:>8}",
            hour.hour,
            hour.weather.words(),
            hour.rain_mm_h,
            hour.people,
            hour.cars,
            hour.birds,
            hour.dolphins
        ));
    }
    let kinds: Vec<&str> = seen.weather.iter().map(|kind| kind.words()).collect();
    lines.push(format!("the weather went: {}", kinds.join(", ")));
    lines.push(format!(
        "traffic: at most {} cars at once, {:.0} m driven, never nearer than {:.1} m to each other",
        seen.most_cars, seen.traffic_drove_m, seen.nearest_cars_m
    ));
    lines.push(format!(
        "a day passed in {} frames; the player ended {:?}",
        seen.frames, seen.ended
    ));
    lines
}

/// Watches a day pass and writes what it held.
fn day(earth: &EarthOptions, tiles: &str, speed: f64) -> Result<(), String> {
    let seen = day_on_the_streets(earth, headless(tiles), speed)?;
    for line in day_lines(&seen) {
        let _ = writeln!(std::io::stdout(), "{line}");
    }
    Ok(())
}

/// Runs the test scene.
fn scene(frames: Option<u64>) -> Result<(), String> {
    let device = probe();
    let _ = writeln!(
        std::io::stdout(),
        "earth-server on {} with {} threads, {} ticks a second",
        device.adapter_name,
        device.worker_threads,
        TICK_RATE_HZ
    );
    let mut host = PacedHost::new(TICK_RATE_HZ);
    if let Some(frames) = frames {
        host = host.with_max_frames(frames);
    }
    let handler = ServerLoop {
        simulation: dedicated_test_scene(),
        since_report_seconds: 0.0,
    };
    Box::new(host)
        .run(Box::new(handler))
        .map_err(|problem| problem.to_string())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let done = match mode(&arguments) {
        Ok(Mode::Scene { frames }) => scene(frames),
        Ok(Mode::Replay { file, tiles }) => replay(&file, &tiles),
        Ok(Mode::Day {
            earth,
            tiles,
            speed,
        }) => day(&earth, &tiles, speed),
        Err(problem) => Err(format!("{problem}\n{USAGE}")),
    };
    match done {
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

    fn read(list: &[&str]) -> Result<Mode, String> {
        mode(
            &list
                .iter()
                .map(|text| (*text).to_owned())
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn the_frame_limit_is_read_from_the_command_line() {
        assert_eq!(read(&[]), Ok(Mode::Scene { frames: None }));
        assert_eq!(
            read(&["--frames", "120"]),
            Ok(Mode::Scene { frames: Some(120) })
        );
        assert!(read(&["--frames"]).is_err());
        assert!(read(&["--frames", "many"]).is_err());
        assert!(read(&["--other"]).is_err());
    }

    #[test]
    fn a_replay_and_a_day_are_read() {
        assert_eq!(
            read(&["--replay", "run.owrp", "--tiles", "/srv/tiles"]),
            Ok(Mode::Replay {
                file: "run.owrp".to_owned(),
                tiles: "/srv/tiles".to_owned()
            })
        );
        let Ok(Mode::Day {
            earth,
            tiles,
            speed,
        }) = read(&[
            "--day",
            "street",
            "--speed",
            "480",
            "--weather-seed",
            "2024",
            "--rule",
            "traffic.density=2",
        ])
        else {
            panic!("a day was not read");
        };
        assert_eq!((tiles.as_str(), speed), (DEFAULT_TILES, 480.0));
        assert!(earth.play.is_some());
        assert_eq!(earth.weather_seed, 2024);
        assert_eq!(earth.rules.get("traffic.density"), Some(2.0));
        assert!(read(&["--day", "nowhere"]).is_err());
        assert!(read(&["--day", "street", "--speed", "0"]).is_err());
        assert!(read(&["--day", "street", "--replay", "a"]).is_err());
        assert!(read(&["--rules", "/no/such/file"]).is_err());
    }

    #[test]
    fn a_days_lines_name_every_hour() {
        let seen = DayOnTheStreets {
            started: EarthOptions::default().time,
            hours: Vec::new(),
            weather: Vec::new(),
            most_cars: 3,
            traffic_drove_m: 1234.0,
            nearest_cars_m: 6.5,
            ended: Default::default(),
            frames: 21_600,
        };
        let lines = day_lines(&seen);
        assert_eq!(lines.len(), 4);
        assert!(lines[2].contains("at most 3 cars"));
    }
}
