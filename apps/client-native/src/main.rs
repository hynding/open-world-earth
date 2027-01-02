//! The desktop client.
//!
//! `earth-client` opens a window on the Earth, drawn from the tileset in
//! `data/tiles` (or `--tiles FOLDER`). For automated checks,
//! `earth-client --capture out.png [--frames N] [--size WxH]` draws N frames
//! of fixed length, saves the last as a PNG and closes.
//! `earth-client --headless --frames N` runs the same session with nothing
//! drawn and no sound, as fast as it will go, to try a scripted run quickly.
//! `--sound-file FILE.wav` saves what is heard, headless too.

mod flight;
mod measuring;
mod options;
mod script;
mod servers;
mod still;
mod tape;

use earth_audio_kira::KiraAudio;
use earth_composition::{
    ClientAdapters, Connect, Doors, EarthOptions, Encryption, Following, NetPort, Reach,
    ServerBoard, come_by, hosted_earth, invite_friends, keep_saves, keep_secrets, nowhere,
    open_doors, read_aloud, recording_of, remote_earth, save_of, single_player_earth,
    single_player_test_scene, speak, way_in, with_invitation,
};
use earth_geodata_pack::open_tiles;
use earth_microphone_cpal::DeviceMicrophone;
use earth_platform_native::{
    DeviceWatch, FileStorage, FolderFiles, PacedHost, StderrTelemetry, StopWatch, SystemNarrator,
    TimedTelemetry, Timings, ToneMicrophone, WorkerTasks, device_token, print_timings, probe,
    secret_number,
};
use earth_render_bevy::{BevyHostConfig, Capture, bevy_adapters};
use earth_render_wgpu::{WgpuHostConfig, wgpu_adapters};
use measuring::Measuring;
use options::Options;
use ow_null::{HeadlessHost, InlineTasks, NullAudio, NullPlatform, NullRender, NullUi};
use ow_port_audio::AudioPort;
use ow_port_geodata::GeodataPort;
use ow_port_platform::{FrameControl, FrameHandler, HostPort, PlatformCapabilities, PlatformPort};
use ow_port_render::RenderPort;
use ow_port_task::TaskPort;
use ow_port_telemetry::{Severity, TelemetryPort};
use ow_port_ui::UiPort;
use ow_port_voice::MicrophonePort;
use ow_runtime::Simulation;
use script::ScriptedPlatform;
use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use still::{StillPlatform, save_png};
use tape::Taped;

/// The tiles at a location: a folder of them, or a pack file.
fn tiles_at(location: &str, in_step: bool) -> Box<dyn GeodataPort> {
    open_tiles(location, |folder| {
        let files = FileStorage::read_only(folder);
        Box::new(if in_step { files.in_step() } else { files })
    })
}

/// Where one half of the session's log lines go, and with `timed` what
/// measures it, kept with its `name` in `measured` for the end.
fn telemetry(
    timed: bool,
    name: &'static str,
    measured: &mut Vec<(&'static str, Timings)>,
) -> Box<dyn TelemetryPort> {
    let log = Box::new(StderrTelemetry::new(Severity::Info));
    if !timed {
        return Box::new(TimedTelemetry::when_watched(log));
    }
    let telemetry = TimedTelemetry::new(log);
    measured.extend(telemetry.timings().map(|timings| (name, timings)));
    Box::new(telemetry)
}

/// Where the tiles of a run are made.
#[derive(Clone, Copy)]
enum Making {
    /// On threads beside the frames, which do not wait for them.
    Beside,
    /// On threads, with each frame waiting for what was asked for before it.
    InStep,
    /// In the frame itself.
    InFrame,
}

/// What makes the tiles. A run that draws nothing, or one picture at its end,
/// makes them in the frame: its frames would be over before threads were done.
fn tasks(making: Making, workers: fn() -> WorkerTasks) -> Box<dyn TaskPort> {
    match making {
        Making::Beside => Box::new(workers()),
        Making::InStep => Box::new(workers().in_step()),
        Making::InFrame => Box::new(InlineTasks::new()),
    }
}

/// How many threads make the ground that players stand on. It is little work
/// next to what is drawn, but must not wait for that.
const GROUND_THREADS: usize = 2;

fn ground_tasks() -> WorkerTasks {
    WorkerTasks::with_threads(GROUND_THREADS)
}

/// A session that saves its recording, its game or both to files when
/// it ends.
struct Recorded {
    /// The session.
    simulation: Simulation,
    /// Where the recording goes.
    path: Option<String>,
    /// Where the saved game goes.
    save_path: Option<String>,
}

impl FrameHandler for Recorded {
    fn frame(&mut self, elapsed_seconds: f64) -> FrameControl {
        self.simulation.frame(elapsed_seconds)
    }
}

impl Drop for Recorded {
    fn drop(&mut self) {
        let mut lines = Vec::new();
        if let Some(path) = &self.path {
            lines.push(match recording_of(&self.simulation) {
                Some(bytes) => match std::fs::write(path, &bytes) {
                    Ok(()) => format!(
                        "play: recorded the session to {path} ({} bytes)",
                        bytes.len()
                    ),
                    Err(error) => format!("the recording was not saved to {path}: {error}"),
                },
                None => {
                    format!("there is no recording to save to {path}: nothing was played")
                }
            });
        }
        if let Some(path) = &self.save_path {
            lines.push(match save_of(&self.simulation) {
                Some(bytes) => match std::fs::write(path, &bytes) {
                    Ok(()) => format!("play: saved the game to {path} ({} bytes)", bytes.len()),
                    Err(error) => format!("the game was not saved to {path}: {error}"),
                },
                None => format!("there is no game to save to {path}: nothing was played"),
            });
        }
        // A closed output is no reason to fail on the way out.
        for line in lines {
            let _ = writeln!(std::io::stderr(), "{line}");
        }
    }
}

/// A game its player lets others into.
struct Hosted {
    /// The session.
    simulation: Simulation,
}

impl FrameHandler for Hosted {
    fn frame(&mut self, elapsed_seconds: f64) -> FrameControl {
        keep_secrets(&mut self.simulation, secret_number);
        self.simulation.frame(elapsed_seconds)
    }
}

/// Starts a game that others are let into, and prints the link they come in by.
fn host_game(
    adapters: ClientAdapters,
    doors: Doors,
    earth: &EarthOptions,
    (name, token): (&str, u64),
) -> Result<Simulation, String> {
    let mut simulation = hosted_earth(adapters, doors.net, earth, name, token);
    keep_secrets(&mut simulation, secret_number);
    let invitation = invite_friends(&mut simulation, secret_number)?;
    let link = with_invitation(&doors.way_in, &invitation);
    let _ = writeln!(std::io::stderr(), "friends come in by {link}");
    come_by(&mut simulation, &link, &doors.way_in);
    if let Some(client) = simulation.client_mut() {
        client.tell("Your game is open: the list of friends has the invitation");
    }
    Ok(simulation)
}

/// What draws, listens to the keys and makes sound: Bevy and Kira in a
/// window, or nothing at all.
struct Front {
    /// Runs the frames.
    host: Box<dyn HostPort>,
    /// Drawing.
    render: Box<dyn RenderPort>,
    /// The window and the keys.
    platform: Box<dyn PlatformPort>,
    /// Text over the scene.
    ui: Box<dyn UiPort>,
    /// Sound.
    audio: Box<dyn AudioPort>,
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let mut options = match Options::parse(&arguments) {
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
    if let Some(file) = &options.check_mod {
        let mut audio = KiraAudio::new();
        let (about, outcome) = earth_composition::mods::tell_of_mod(
            file,
            |file| std::fs::read(file),
            Some(&mut audio),
        );
        let _ = writeln!(std::io::stdout(), "{about}");
        return match outcome {
            Ok(()) => ExitCode::SUCCESS,
            Err(problem) => {
                let _ = writeln!(std::io::stderr(), "{problem}");
                ExitCode::FAILURE
            }
        };
    }
    if let (true, Some(folder)) = (options.carry_on, &options.saves) {
        let words = options
            .earth
            .set_newest_save(&mut FileStorage::read_only(folder));
        match words {
            Ok(words) => {
                let _ = writeln!(std::io::stderr(), "play: {words}");
            }
            Err(problem) => {
                let _ = writeln!(std::io::stderr(), "--continue: {problem}");
                return ExitCode::FAILURE;
            }
        }
    }
    let weather = options.weather();
    let elsewhere = options.plays_elsewhere();
    let is_shared = elsewhere || options.host.is_some();
    // A picture is taken after so many frames of a set length each.
    // With nothing drawn, a session with others keeps their time, and so does one that is timed
    // as a player would meet it.
    let keeps_time = is_shared || (options.headless && options.real_time);
    let in_step = !keeps_time
        && (options.headless || options.thin_renderer || options.capture_path.is_some());
    let settings = options.settings_folder();
    let timed = options.timings || options.is_measured();
    // Whoever plays is told of it at the next start if the game stops by itself.
    let stops = settings
        .as_ref()
        .filter(|_| options.is_played())
        .and_then(|folder| watch_for_stops(folder));
    let device = PlatformCapabilities {
        browser: options.as_a_tab,
        ..probe()
    };
    // One that is measured ends by the time that passed.
    let frames = match options.ends_s() {
        Some(_) => u64::MAX,
        None => u64::from(options.frames),
    };
    let plan = measuring::Plan {
        name: match &options.flight {
            Some(flight) => flight.name.clone(),
            None => "played".to_owned(),
        },
        machine: format!(
            "{}, {} threads, {}",
            device.adapter_name,
            device.worker_threads,
            if options.headless {
                "nothing drawn"
            } else {
                "drawn"
            }
        ),
        from_s: options
            .flight
            .as_ref()
            .map_or(0.0, |flight| flight.measured_from_s),
        ends_s: options.ends_s(),
        speed_path: options.speed_path.clone(),
        soak_path: options.soak_path.clone(),
    };
    let is_measured = options.is_measured() || options.soak_hours.is_some();
    let Front {
        host,
        render,
        platform,
        ui,
        audio,
    } = if options.headless {
        // By itself a headless client runs as fast as it will go. With
        // a server it keeps the server's time.
        let host: Box<dyn HostPort> = if keeps_time {
            Box::new(PacedHost::new(earth_composition::TICK_RATE_HZ).with_max_frames(frames))
        } else {
            Box::new(HeadlessHost::new(frames, options.frame_seconds))
        };
        Front {
            host,
            render: Box::new(NullRender::new()),
            platform: if options.as_a_tab {
                let (width_px, height_px) = (options.width_px, options.height_px);
                Box::new(StillPlatform::new(device, width_px, height_px))
            } else {
                Box::new(NullPlatform::new())
            },
            ui: Box::new(NullUi::new()),
            audio: Box::new(NullAudio::new()),
        }
    } else if options.thin_renderer {
        // The second renderer: off screen, with no window, text or
        // sound, ending in one picture.
        let mut config = WgpuHostConfig::new(options.frames);
        config.width_px = options.width_px;
        config.height_px = options.height_px;
        config.frame_seconds = options.frame_seconds;
        if let Some(path) = options.capture_path {
            config.picture = Some(Box::new(move |picture| save_png(&picture, &path)));
        }
        let (host, render) = wgpu_adapters(config);
        Front {
            host: Box::new(host),
            render: Box::new(render),
            platform: Box::new(StillPlatform::new(
                device,
                options.width_px,
                options.height_px,
            )),
            ui: Box::new(NullUi::new()),
            audio: Box::new(NullAudio::new()),
        }
    } else {
        let mut config = BevyHostConfig::new("Open World Earth", device);
        config.width_px = options.width_px;
        config.height_px = options.height_px;
        config.pictures = Some(options.pictures.clone().into());
        if let Some(path) = options.capture_path {
            // With a server, frames last as long as they really take.
            if in_step {
                config.fixed_frame_seconds = Some(options.frame_seconds);
            }
            config.capture = Some(Capture {
                after_frames: options.frames,
                path,
            });
        }
        let (host, render, platform, ui) = bevy_adapters(config);
        Front {
            host: Box::new(host),
            render: Box::new(render),
            platform: Box::new(platform),
            ui: Box::new(ui),
            audio: Box::new(KiraAudio::new()),
        }
    };
    let (audio, tape): (Box<dyn AudioPort>, _) = match options.sound_path {
        Some(path) => {
            let (audio, recorder) = earth_audio_kira::recorded(tape::RATE_HZ);
            (Box::new(audio), Some((recorder, path)))
        }
        None => (audio, None),
    };
    let microphone: Box<dyn MicrophonePort> = if options.tone_microphone {
        Box::new(ToneMicrophone::new())
    } else {
        Box::new(DeviceMicrophone::new())
    };
    let platform: Box<dyn PlatformPort> = if options.script.is_empty() {
        platform
    } else {
        let scripted = ScriptedPlatform::new(platform, options.script);
        // A flight takes as long on a slow machine as on a fast one.
        let by_clock = (options.headless && keeps_time) || (options.flight.is_some() && !in_step);
        Box::new(if by_clock {
            scripted.keeping_time(earth_composition::TICK_RATE_HZ)
        } else {
            scripted
        })
    };
    // Where each frame is given its length, what the world holds in it is the
    // same on every machine: nothing of it hangs on how fast tiles are made.
    let making = if options.headless && !is_shared && keeps_time {
        Making::Beside
    } else if options.headless || options.thin_renderer {
        Making::InFrame
    } else if in_step {
        Making::InStep
    } else {
        Making::Beside
    };
    let mut measured = Vec::new();
    let mut simulation = if options.test_scene {
        single_player_test_scene(render, platform)
    } else if elsewhere {
        let net: Box<dyn NetPort> = match &options.connect {
            // The player has yet to choose.
            None => nowhere(),
            Some(address) => match servers::connect(address, weather) {
                Ok(net) => net,
                Err(problem) => {
                    let _ = writeln!(std::io::stderr(), "{problem}");
                    return ExitCode::FAILURE;
                }
            },
        };
        let adapters = ClientAdapters {
            render,
            platform,
            ui,
            audio,
            microphone,
            narrator: Box::new(SystemNarrator::new()),
            tiles: tiles_at(&options.tiles, in_step),
            server_tiles: tiles_at(&options.tiles, in_step),
            task: tasks(making, WorkerTasks::for_this_machine),
            server_task: Box::new(InlineTasks::new()),
            telemetry: telemetry(timed, "the client's half", &mut measured),
            // The server is somewhere else.
            server_telemetry: telemetry(false, "", &mut measured),
            script: Box::new(ow_null::NullScript::new()),
        };
        let mut simulation = remote_earth(
            adapters,
            net,
            &options.earth,
            &options.name,
            options.token.unwrap_or_else(device_token),
        );
        if let Some(address) = &options.connect {
            come_by(&mut simulation, address, &way_in(address));
        }
        if let Some(client) = simulation.client_mut() {
            client.set_only_watches(options.watch);
        }
        simulation
    } else {
        let adapters = ClientAdapters {
            render,
            platform,
            ui,
            audio,
            microphone,
            narrator: Box::new(SystemNarrator::new()),
            tiles: tiles_at(&options.tiles, in_step),
            server_tiles: tiles_at(&options.tiles, in_step),
            task: tasks(making, WorkerTasks::for_this_machine),
            server_task: tasks(making, ground_tasks),
            telemetry: telemetry(timed, "the client's half", &mut measured),
            server_telemetry: telemetry(timed, "the server's half", &mut measured),
            script: Box::new(earth_composition::Scripts::new()),
        };
        if let Some(address) = &options.host {
            let token = options.token.unwrap_or_else(device_token);
            let hosted =
                open_doors(address, weather.delay_seconds, &Encryption::Made).and_then(|doors| {
                    host_game(adapters, doors, &options.earth, (&options.name, token))
                });
            match hosted {
                Ok(simulation) => simulation,
                Err(problem) => {
                    let _ = writeln!(std::io::stderr(), "--host: {problem}");
                    return ExitCode::FAILURE;
                }
            }
        } else {
            single_player_earth(adapters, &options.earth)
        }
    };
    // The language of the computer, unless the player chose one before or does now.
    if let Some(client) = simulation.client_mut() {
        speak(client, &system_language());
    }
    if let (Some(folder), Some(client)) = (&settings, simulation.client_mut()) {
        client.keep_settings(Box::new(FileStorage::new(folder)));
        client.keep_runs(Box::new(FileStorage::new(folder)));
        client.keep_pictures(Box::new(FileStorage::new(folder)));
    }
    if let Some(client) = simulation.client_mut() {
        let files = FolderFiles::new(options.challenges)
            .with_pictures(options.pictures)
            .with_texts(REPORTS_FOLDER);
        client.share_files(Box::new(files));
        let device = DeviceWatch::new(stops.as_ref().map(|stops| stops.notes()));
        client.watch_device(Box::new(device), earth_composition::BUILD);
        if let (Some(folder), true) = (&settings, stops.is_some()) {
            client.offer_report(Box::new(FileStorage::new(folder)));
        }
    }
    if let (Some(tag), Some(client)) = (&options.language, simulation.client_mut()) {
        speak(client, tag);
    }
    if options.read_aloud
        && let Some(client) = simulation.client_mut()
    {
        read_aloud(client);
    }
    if let Some(folder) = &options.saves {
        let store = Box::new(FileStorage::new(folder));
        keep_saves(&mut simulation, store, options.autosave_s);
    }
    let session: Box<dyn FrameHandler> =
        if options.record_path.is_some() || options.save_path.is_some() {
            Box::new(Recorded {
                simulation,
                path: options.record_path,
                save_path: options.save_path,
            })
        } else if elsewhere {
            // The player may walk into another server's part of the map.
            let over_udp =
                Arc::new(AtomicBool::new(options.connect.as_deref().is_some_and(
                    |address| address.starts_with(earth_net_udp::SCHEME),
                )));
            // The same way back to a server whose connection was lost.
            let (mut reach, came_over_udp) = (servers::reach(weather), Arc::clone(&over_udp));
            let back: Reach = Box::new(move |address| {
                reach(&servers::onward(
                    address,
                    came_over_udp.load(Ordering::Relaxed),
                ))
            });
            let connect: Connect = Box::new(move |address| {
                if address.starts_with(earth_net_udp::SCHEME) {
                    over_udp.store(true, Ordering::Relaxed);
                }
                let address = servers::onward(address, over_udp.load(Ordering::Relaxed));
                let _ = writeln!(std::io::stderr(), "moving to the server at {address}");
                servers::connect(&address, weather).inspect_err(|problem| {
                    let _ = writeln!(std::io::stderr(), "{problem}");
                })
            });
            let following = match options.servers {
                Some(servers) => {
                    let board = ServerBoard::new(servers, servers::reach(weather));
                    Following::choosing(simulation, board, connect)
                }
                None => Following::new(simulation, connect),
            };
            Box::new(following.coming_back(options.connect.as_deref(), back))
        } else if options.host.is_some() {
            Box::new(Hosted { simulation })
        } else {
            Box::new(simulation)
        };
    let session = match tape {
        Some((recorder, path)) => Box::new(Taped::new(session, recorder, path)),
        None => session,
    };
    let session = if is_measured {
        let halves = measured.iter().map(|(_, timings)| timings.clone());
        Box::new(Measuring::new(session, halves.collect(), plan))
    } else {
        session
    };
    let outcome = host.run(session);
    if options.timings {
        for (name, timings) in &measured {
            print_timings(timings, name);
        }
    }
    if let Some(stops) = &stops {
        match &outcome {
            Ok(()) => stops.finish(),
            Err(problem) => stops.fail(&format!("the game could not go on: {problem}")),
        }
    }
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            let _ = writeln!(std::io::stderr(), "{problem}");
            ExitCode::FAILURE
        }
    }
}

/// Where how fast the game was, and why it stopped, go as files.
const REPORTS_FOLDER: &str = "reports";

/// Watches over the game from here on. It is played without that if it cannot be.
fn watch_for_stops(folder: &str) -> Option<Arc<StopWatch>> {
    match StopWatch::begin(folder, earth_composition::BUILD) {
        Ok(stops) => {
            let stops = Arc::new(stops);
            // Without it, ending the game at a terminal is taken for a stop.
            let _ = stops.allow_being_ended();
            Some(stops)
        }
        Err(error) => {
            let _ = writeln!(
                std::io::stderr(),
                "a stop of the game would not be told of: {folder}: {error}"
            );
            None
        }
    }
}

/// The tag of the language this computer is set to, as far as the environment says.
/// Empty where it says nothing.
fn system_language() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|name| std::env::var(name).ok().filter(|tag| !tag.is_empty()))
        .unwrap_or_default()
}
