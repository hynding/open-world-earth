//! The client's command line.

use crate::flight::Flight;
use crate::script::{Stroke, parse_script};
use earth_composition::EarthOptions;
use earth_net_udp::Weather;

/// Where the settings of whoever plays are kept unless they say otherwise.
const SETTINGS_FOLDER: &str = "settings";
/// Where the game of whoever just starts it is saved unless they say otherwise.
const SAVES_FOLDER: &str = "saves";

/// How many frames a second a script counts, and a run with nothing drawn makes.
pub(crate) const TICKS_PER_SECOND: f64 = earth_composition::TICK_RATE_HZ;
/// The longest soak run, in hours of the world.
const LONGEST_SOAK_HOURS: f64 = 1_000.0;

/// What the command line asked for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Options {
    /// Save a frame here and close.
    pub(crate) capture_path: Option<String>,
    /// The frame to save, counted from the first drawn.
    pub(crate) frames: u32,
    /// Window width in logical pixels.
    pub(crate) width_px: u32,
    /// Window height in logical pixels.
    pub(crate) height_px: u32,
    /// The length of every frame of a capture, in seconds.
    pub(crate) frame_seconds: f64,
    /// Key presses to make by themselves, by frame.
    pub(crate) script: Vec<Stroke>,
    /// The folder the tileset is read from.
    pub(crate) tiles: String,
    /// Show the phase 0 test scene instead of the Earth.
    pub(crate) test_scene: bool,
    /// A mod to look over in place of playing.
    pub(crate) check_mod: Option<String>,
    /// Draw with the thin renderer in place of Bevy: off screen, the
    /// world viewer only, to one picture.
    pub(crate) thin_renderer: bool,
    /// Draw nothing and make no sound: run `frames` frames as fast as
    /// they will go and close.
    pub(crate) headless: bool,
    /// Save a recording of the play session here when the client closes.
    pub(crate) record_path: Option<String>,
    /// Save the game here when the client closes.
    pub(crate) save_path: Option<String>,
    /// The folder the game is saved to while it is played.
    pub(crate) saves: Option<String>,
    /// The folder for the pictures taken in photo mode.
    pub(crate) pictures: String,
    /// The folder for challenges that are passed on as files.
    pub(crate) challenges: String,
    /// The folder the player's settings are kept in, if one was named.
    pub(crate) settings: Option<String>,
    /// Carry on from the newest game in that folder.
    pub(crate) carry_on: bool,
    /// How often the game saves itself there, in seconds; 0 for never.
    pub(crate) autosave_s: f64,
    /// The address of a server to join, when playing with others.
    pub(crate) connect: Option<String>,
    /// Whether the player only wants to watch others there.
    pub(crate) watch: bool,
    /// The addresses of the servers to choose from, when the player is to
    /// choose one.
    pub(crate) servers: Option<Vec<String>>,
    /// The address to let others into this game at.
    pub(crate) host: Option<String>,
    /// The name to go by on a server.
    pub(crate) name: String,
    /// The private number to give a server, in place of this device's own.
    pub(crate) token: Option<u64>,
    /// How long every message to and from a server is held back, in
    /// milliseconds.
    pub(crate) lag_ms: f64,
    /// The share of datagrams to lose each way over UDP, in per cent.
    pub(crate) loss_percent: f64,
    /// Say how long the parts of the frames took when the client closes.
    pub(crate) timings: bool,
    /// The fixed way to go.
    pub(crate) flight: Option<Flight>,
    /// The file to add a record of the run's speed to.
    pub(crate) speed_path: Option<String>,
    /// How long to go on, in hours of the world.
    pub(crate) soak_hours: Option<f64>,
    /// The file to write every minute of the run to.
    pub(crate) soak_path: Option<String>,
    /// With nothing drawn, keep real time and make tiles beside the frames.
    pub(crate) real_time: bool,
    /// Keeps to what a browser tab may take, on this machine.
    pub(crate) as_a_tab: bool,
    /// Hear a tone where the microphone would be, to try voices with.
    pub(crate) tone_microphone: bool,
    /// Start with lists and news read aloud.
    pub(crate) read_aloud: bool,
    /// The tag of the language to show the game in.
    pub(crate) language: Option<String>,
    /// Save what is heard here when the client closes, in place of playing it.
    pub(crate) sound_path: Option<String>,
    /// Where to look from, when, and how finely.
    pub(crate) earth: EarthOptions,
}

impl Options {
    /// Whether somebody sits at it: neither a script nor a picture says what happens.
    pub(crate) fn is_played(&self) -> bool {
        self.script.is_empty()
            && self.capture_path.is_none()
            && !self.headless
            && !self.is_measured()
    }

    /// Whether the run is measured from its beginning to its end.
    pub(crate) fn is_measured(&self) -> bool {
        self.flight.is_some() || self.speed_path.is_some() || self.soak_path.is_some()
    }

    /// When the run ends by itself, in seconds of the world.
    pub(crate) fn ends_s(&self) -> Option<f64> {
        let soak_s = self.soak_hours.map(|hours| hours * 3_600.0);
        soak_s.or_else(|| self.flight.as_ref().map(|flight| flight.seconds))
    }

    /// The folder to keep the player's settings in. A run that nobody plays
    /// neither reads nor changes them, unless it was told where they are.
    pub(crate) fn settings_folder(&self) -> Option<String> {
        self.settings
            .clone()
            .or_else(|| self.is_played().then(|| SETTINGS_FOLDER.to_owned()))
    }

    /// How to call the program.
    pub(crate) const USAGE: &'static str = "\
usage: earth-client [options]
  --tiles FOLDER|FILE.owpk                   the tileset to draw (data/tiles)
  --capture FILE.png                         save a frame and close
  --frames N                                 the frame to save (300)
  --frame-seconds S                          how long each frame of a capture
                                             stands for (1/60)
  --script 'F:+KEY F:-KEY F:KEY ...'         press (+), let go (-) or tap keys
                                             on frame F: w a s d e v m space
                                             shift left right up down; also
                                             pad.south, pad.ly=0.5 and
                                             finger1@X,Y for a gamepad's
                                             buttons and sticks and fingers
  --size WIDTHxHEIGHT                        the window size (1280x720)
  --test-scene                               show the phase 0 test scene
  --renderer bevy|wgpu                       what draws (bevy). wgpu is the
                                             thin renderer: it draws the
                                             world viewer off screen, with no
                                             window, text or play, and needs
                                             --capture
  --headless                                 draw nothing and make no sound:
                                             run --frames frames as fast as
                                             they will go, then close
  --sound-file FILE.wav                      save what is heard to a file when
                                             the client closes, in place of
                                             playing it; also with --headless
  --as-a-tab                                 keep to what a browser tab may
                                             take: its memory for tiles and
                                             its frame rate
  --timings                                  say how long the parts of the
                                             frames took when the client
                                             closes
  --flight FILE.flight                       go the fixed way in a file and
                                             close; see flights/
  --speed-file FILE                          add a record of how fast the run
                                             was to a file, for earth-speed
                                             to compare
  --soak HOURS                               go on for so many hours of the
                                             world, a --flight again and again
  --soak-file FILE                           write memory, the time of a frame
                                             and how much there is of what to a
                                             file every minute of the world,
                                             for earth-speed
  --real-time                                with --headless: keep the time of a
                                             clock and make tiles beside the
                                             frames, as when drawn, so that
                                             --timings says what a player meets
  --scenario-file FILE                       play the scenario in a file; its
                                             script is written in Rhai
  --mod FILE                                 lay the mod in a file, or one that
                                             ships by its name, over the world;
                                             may be given more than once. See
                                             docs/modding.md
  --check-mod FILE                           say what a mod and its files hold
                                             and what is wrong with them, then
                                             close
  --rules FILE                               rules of the simulation, one
                                             `name value` to a line
  --record FILE                              save a recording of the play
                                             session when the client closes,
                                             for earth-server --replay
  --save FILE                                save the game when the client
                                             closes
  --saves FOLDER                             save the game here while it is
                                             played: when F9 is pressed, every
                                             two minutes and at the end (saves,
                                             when the game opens with the ways
                                             to begin; else it is not saved)
  --pictures FOLDER                          keep the pictures taken in photo
                                             mode here (pictures)
  --challenges FOLDER                        put challenges that are shared as
                                             files here, and take in those of
                                             others from here (challenges)
  --settings FOLDER                          keep the player's settings here
                                             (settings; a run with a script or
                                             a capture keeps none unless told)
  --continue                                 carry on from the newest game in
                                             the --saves folder (saves)
  --autosave-seconds N                       how often the game saves itself
                                             there (120; 0 for never)
  --load FILE                                carry on from a saved game: the
                                             place, the hour, what the player
                                             had and what was broken
  --watch                                    with --connect or --servers, come
                                             only to watch others play. Say
                                             /watch for the next player and
                                             /play to play yourself
  --connect ADDRESS                          play with others on a server, or
                                             with a friend by their link,
                                             such as ws://example.org:7777, or
                                             udp://example.org:7777 to be held
                                             up less by a poor line, or the
                                             https:// address of a server that
                                             encrypts, whole.
                                             Enter opens a line to say, and B
                                             is held to speak
  --host PORT|ADDRESS                        let friends into this game, with
                                             --play: whoever has the link that is
                                             printed, which Y copies in the game,
                                             can join while this program runs.
                                             Everything is encrypted. From outside
                                             this network the port has to be let
                                             through to this computer
  --servers FILE                             choose a server to join from the
                                             list in a file, an address to a
                                             line, by pressing its number
  --name NAME                                the name to go by there (Player)
  --microphone device|tone                   what the others hear: this
                                             computer's microphone (device),
                                             or a tone, to try voices with
  --read-aloud                               have lists, what is offered and
                                             news read aloud from the start, by
                                             the system's voices; O and then 6
                                             changes it
  --language en|es|ar                        the language to show the game in;
                                             the computer's own, or the one
                                             chosen under O and then 1, if left
                                             out
  --lag-ms N                                 hold every message to and from
                                             the server back N milliseconds
  --loss-percent N                           lose that share of what goes each
                                             way over udp://, to try a poor line
and, each with -- in front:";
    /// The folder tiles are read from unless `--tiles` says otherwise: where
    /// the pipeline writes them.
    const DEFAULT_TILES: &'static str = "data/tiles";
    /// Frames drawn before a capture unless `--frames` says otherwise; long
    /// enough for shaders to compile and the terrain in view to load.
    const DEFAULT_CAPTURE_FRAMES: u32 = 300;
    /// The default window size in logical pixels.
    const DEFAULT_SIZE_PX: (u32, u32) = (1280, 720);

    /// What the link to a server is to be like on top of what it is.
    pub(crate) fn weather(&self) -> Weather {
        Weather {
            delay_seconds: self.lag_ms / 1_000.0,
            loss: self.loss_percent / 100.0,
        }
    }

    /// Whether a server keeps the session, and not this program.
    pub(crate) fn plays_elsewhere(&self) -> bool {
        self.connect.is_some() || self.servers.is_some()
    }

    /// Reads the options from the arguments after the program name.
    pub(crate) fn parse(arguments: &[String]) -> Result<Self, String> {
        let mut options = Self {
            capture_path: None,
            frames: Self::DEFAULT_CAPTURE_FRAMES,
            width_px: Self::DEFAULT_SIZE_PX.0,
            height_px: Self::DEFAULT_SIZE_PX.1,
            frame_seconds: 1.0 / earth_composition::TICK_RATE_HZ,
            script: Vec::new(),
            tiles: Self::DEFAULT_TILES.to_owned(),
            test_scene: false,
            check_mod: None,
            thin_renderer: false,
            headless: false,
            record_path: None,
            save_path: None,
            saves: None,
            pictures: "pictures".to_owned(),
            challenges: "challenges".to_owned(),
            settings: None,
            carry_on: false,
            autosave_s: earth_composition::AUTOSAVE_EVERY_S,
            connect: None,
            watch: false,
            servers: None,
            host: None,
            name: "Player".to_owned(),
            token: None,
            lag_ms: 0.0,
            loss_percent: 0.0,
            timings: false,
            flight: None,
            speed_path: None,
            soak_hours: None,
            soak_path: None,
            real_time: false,
            as_a_tab: false,
            tone_microphone: false,
            read_aloud: false,
            language: None,
            sound_path: None,
            earth: EarthOptions::default(),
        };
        let mut rest = arguments.iter();
        while let Some(argument) = rest.next() {
            let mut value = || {
                rest.next()
                    .ok_or_else(|| format!("{argument} needs a value"))
            };
            match argument.as_str() {
                "--capture" => options.capture_path = Some(value()?.clone()),
                "--frames" => {
                    let text = value()?;
                    options.frames = text
                        .parse()
                        .map_err(|_| format!("--frames: {text} is not a whole number"))?;
                }
                "--frame-seconds" => {
                    let text = value()?;
                    options.frame_seconds = text
                        .parse::<f64>()
                        .ok()
                        .filter(|seconds| (0.001..=1.0).contains(seconds))
                        .ok_or_else(|| {
                            format!("--frame-seconds: {text} is not between 0.001 and 1")
                        })?;
                }
                "--script" => {
                    options.script =
                        parse_script(value()?).map_err(|problem| format!("--script: {problem}"))?;
                }
                "--size" => {
                    let text = value()?;
                    let (width, height) = text
                        .split_once('x')
                        .and_then(|(width, height)| {
                            Some((width.parse().ok()?, height.parse().ok()?))
                        })
                        .filter(|(width, height)| *width > 0 && *height > 0)
                        .ok_or_else(|| format!("--size: {text} is not WIDTHxHEIGHT"))?;
                    options.width_px = width;
                    options.height_px = height;
                }
                "--tiles" => options.tiles = value()?.clone(),
                "--test-scene" => options.test_scene = true,
                "--check-mod" => options.check_mod = Some(value()?.clone()),
                "--renderer" => {
                    options.thin_renderer = match value()?.as_str() {
                        "bevy" => false,
                        "wgpu" => true,
                        other => {
                            return Err(format!("--renderer: {other} is not bevy or wgpu"));
                        }
                    };
                }
                "--headless" => options.headless = true,
                "--timings" => options.timings = true,
                "--flight" => {
                    let file = value()?;
                    let text = std::fs::read_to_string(file)
                        .map_err(|error| format!("--flight: {file}: {error}"))?;
                    let name = std::path::Path::new(file).file_stem();
                    let name = name.map(|name| name.to_string_lossy()).unwrap_or_default();
                    let flight = Flight::read(&name, &text, &mut options.earth)
                        .map_err(|problem| format!("--flight: {file}: {problem}"))?;
                    options.flight = Some(flight);
                }
                "--speed-file" => options.speed_path = Some(value()?.clone()),
                "--soak" => {
                    let text = value()?;
                    options.soak_hours = Some(
                        text.parse::<f64>()
                            .ok()
                            .filter(|hours| *hours > 0.0 && *hours <= LONGEST_SOAK_HOURS)
                            .ok_or_else(|| {
                                format!("--soak: {text} is not a number of hours up to {LONGEST_SOAK_HOURS}")
                            })?,
                    );
                }
                "--soak-file" => options.soak_path = Some(value()?.clone()),
                "--real-time" => options.real_time = true,
                "--as-a-tab" => options.as_a_tab = true,
                "--record" => {
                    options.record_path = Some(value()?.clone());
                    options.earth.record = true;
                }
                "--save" => options.save_path = Some(value()?.clone()),
                "--saves" => options.saves = Some(value()?.clone()),
                "--pictures" => options.pictures = value()?.clone(),
                "--challenges" => options.challenges = value()?.clone(),
                "--settings" => options.settings = Some(value()?.clone()),
                "--continue" => options.carry_on = true,
                "--autosave-seconds" => {
                    let text = value()?;
                    options.autosave_s = text
                        .parse::<f64>()
                        .ok()
                        .filter(|every| every.is_finite() && *every >= 0.0)
                        .ok_or_else(|| {
                            format!("--autosave-seconds: {text} is not a number from 0 up")
                        })?;
                }
                "--connect" => options.connect = Some(value()?.clone()),
                "--watch" => options.watch = true,
                "--host" => {
                    let text = value()?;
                    options.host = Some(match text.parse::<u16>() {
                        Ok(port) => format!("0.0.0.0:{port}"),
                        Err(_) => text.clone(),
                    });
                }
                "--servers" => {
                    let file = value()?;
                    let text = std::fs::read_to_string(file)
                        .map_err(|error| format!("--servers: {file}: {error}"))?;
                    options.servers = Some(earth_composition::parse_servers(&text));
                }
                "--read-aloud" => options.read_aloud = true,
                "--language" => {
                    let tag = value()?;
                    if ow_runtime::Language::of_tag(tag).is_none() {
                        return Err(format!("--language takes en, es or ar, not {tag}"));
                    }
                    options.language = Some(tag.clone());
                }
                "--microphone" => {
                    options.tone_microphone = match value()?.as_str() {
                        "device" => false,
                        "tone" => true,
                        other => {
                            return Err(format!("--microphone: {other} is not device or tone"));
                        }
                    };
                }
                "--sound-file" => options.sound_path = Some(value()?.clone()),
                "--name" => options.name = value()?.clone(),
                "--token" => {
                    let text = value()?;
                    options.token = Some(
                        text.parse::<u64>()
                            .ok()
                            .filter(|token| *token != 0)
                            .ok_or_else(|| {
                                format!("--token: {text} is not a whole number above 0")
                            })?,
                    );
                }
                "--lag-ms" => {
                    let text = value()?;
                    options.lag_ms = text
                        .parse::<f64>()
                        .ok()
                        .filter(|lag| (0.0..=2_000.0).contains(lag))
                        .ok_or_else(|| format!("--lag-ms: {text} is not between 0 and 2000"))?;
                }
                "--loss-percent" => {
                    let text = value()?;
                    options.loss_percent = text
                        .parse::<f64>()
                        .ok()
                        .filter(|loss| (0.0..=90.0).contains(loss))
                        .ok_or_else(|| format!("--loss-percent: {text} is not between 0 and 90"))?;
                }
                "--load" => {
                    let file = value()?;
                    let bytes =
                        std::fs::read(file).map_err(|error| format!("--load: {file}: {error}"))?;
                    options
                        .earth
                        .set_save_bytes(&bytes)
                        .map_err(|problem| format!("--load: {file}: {problem}"))?;
                }
                "--scenario-file" => {
                    let file = value()?;
                    let text = std::fs::read_to_string(file)
                        .map_err(|error| format!("--scenario-file: {file}: {error}"))?;
                    options
                        .earth
                        .set_scenario_text(&text)
                        .map_err(|problem| format!("--scenario-file: {file}: {problem}"))?;
                }
                "--mod" => options
                    .earth
                    .add_mod_named(value()?, |file| std::fs::read(file))
                    .map_err(|problem| format!("--mod: {problem}"))?,
                "--rules" => {
                    let file = value()?;
                    let text = std::fs::read_to_string(file)
                        .map_err(|error| format!("--rules: {file}: {error}"))?;
                    options
                        .earth
                        .add_rules_text(&text)
                        .map_err(|problem| format!("--rules: {file}: {problem}"))?;
                }
                other => {
                    let name = other
                        .strip_prefix("--")
                        .ok_or_else(|| format!("unknown option {other}"))?;
                    let text = if EarthOptions::is_switch(name) {
                        String::new()
                    } else {
                        value()?.clone()
                    };
                    options
                        .earth
                        .set(name, &text)
                        .map_err(|problem| format!("--{name}: {problem}"))?;
                }
            }
        }
        if let (Some(flight), Some(ends_s)) = (&options.flight, options.ends_s()) {
            if !options.script.is_empty() {
                return Err("--flight and --script each say what is pressed".to_owned());
            }
            // Kept by the clock it counts as it was written.
            let by_clock = options.real_time || !options.headless;
            let frames_per_second = if by_clock {
                TICKS_PER_SECOND
            } else {
                1.0 / options.frame_seconds
            };
            options.script = flight.lay(ends_s, frames_per_second, &mut options.earth);
        }
        if options.is_played() && !options.test_scene {
            options.earth.receive_newcomers();
        }
        // Whoever starts the game with nothing in particular in mind finds it as they left it.
        let is_plain = options.is_played()
            && options.earth.welcome == Some(true)
            && !options.plays_elsewhere()
            && options.record_path.is_none();
        if options.saves.is_none() && (is_plain || options.carry_on) {
            options.saves = Some(SAVES_FOLDER.to_owned());
        }
        if options.carry_on && options.earth.load.is_some() {
            return Err("--continue and --load each name a game to carry on from".to_owned());
        }
        if options.watch && !options.plays_elsewhere() {
            return Err("--watch is for a server: give --connect or --servers too".to_owned());
        }
        if options.connect.is_some() && options.servers.is_some() {
            return Err("--connect and --servers each say what to join".to_owned());
        }
        if options.host.is_some() {
            if options.plays_elsewhere() {
                return Err("--host lets others in here; --connect and --servers go \
                            to them"
                    .to_owned());
            }
            if options.earth.starts_at().is_none() {
                return Err("--host needs a game to let others into: give --play START".to_owned());
            }
            if options.record_path.is_some() || options.save_path.is_some() {
                return Err(
                    "--record and --save are for a game of one's own, without --host".to_owned(),
                );
            }
            options
                .earth
                .set("rule", "session.invited_only=1")
                .map_err(|problem| format!("--host: {problem}"))?;
        }
        if options.plays_elsewhere() {
            if options.record_path.is_some()
                || options.save_path.is_some()
                || options.saves.is_some()
            {
                return Err(
                    "--record, --save and --saves belong to the server when playing with others"
                        .to_owned(),
                );
            }
            // The camera waits where the server's players usually start
            // until the server says where this one is.
            if options.earth.starts_at().is_none() {
                options
                    .earth
                    .set("play", "street")
                    .map_err(|problem| format!("--connect: {problem}"))?;
            }
        }
        if options.thin_renderer {
            if options.capture_path.is_none() {
                return Err("--renderer wgpu draws to a picture, so it needs --capture".to_owned());
            }
            if options.earth.starts_at().is_some()
                || options.headless
                || options.sound_path.is_some()
            {
                return Err(
                    "--renderer wgpu draws the world viewer only: not --play, --connect, \
                     --headless or --sound-file"
                        .to_owned(),
                );
            }
        }
        if options.headless && options.capture_path.is_some() {
            return Err("--headless draws nothing, so there is no frame to --capture".to_owned());
        }
        Ok(options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(list: &[&str]) -> Result<Options, String> {
        Options::parse(
            &list
                .iter()
                .map(|text| (*text).to_owned())
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn a_folder_of_saves_is_read() {
        let options = parse(&["--saves", "games", "--continue"]).unwrap();
        assert_eq!((options.is_measured(), options.ends_s()), (false, None));
        assert_eq!(options.saves.as_deref(), Some("games"));
        assert!(options.carry_on && options.autosave_s > 0.0);
        let never = parse(&["--saves", "games", "--autosave-seconds", "0"]).unwrap();
        assert_eq!(never.autosave_s, 0.0);
        let usual = parse(&["--continue"]).unwrap();
        assert_eq!(usual.saves.as_deref(), Some(SAVES_FOLDER));
        assert!(parse(&["--saves", "games", "--connect", "a"]).is_err());
        assert!(parse(&["--autosave-seconds", "-1"]).is_err());
    }

    #[test]
    fn a_flight_is_gone_to_its_end_or_for_hours() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../flights/walk.flight");
        let once = parse(&["--flight", file, "--speed-file", "a"]).unwrap();
        let flight = once.flight.as_ref().unwrap();
        assert_eq!(flight.name, "walk");
        assert_eq!(once.ends_s(), Some(flight.seconds));
        assert!(once.is_measured() && once.settings_folder().is_none());
        assert!(!once.script.is_empty());
        let long = parse(&["--flight", file, "--soak", "2"]).unwrap();
        assert_eq!(long.ends_s(), Some(7_200.0));
        assert!(long.script.len() > once.script.len() * 10);
        assert!(parse(&["--flight", file, "--script", "1:w"]).is_err());
        assert!(parse(&["--soak", "0"]).is_err() && parse(&["--flight", "none"]).is_err());
    }

    #[test]
    fn whoever_just_starts_the_game_is_welcomed_and_finds_it_again() {
        let plain = parse(&[]).unwrap();
        assert_eq!(plain.earth.welcome, Some(true));
        assert_eq!(plain.saves.as_deref(), Some(SAVES_FOLDER));
        let at = parse(&["--saves", "games", "--quality", "low"]).unwrap();
        assert_eq!(at.earth.welcome, Some(true));
        assert_eq!(at.saves.as_deref(), Some("games"));
        // Whoever asks for something gets that, and what nobody plays welcomes nobody.
        for asked in [&["--play", "beach"][..], &["--welcome", "off"]] {
            let options = parse(asked).unwrap();
            assert_eq!((options.earth.welcome, options.saves), (Some(false), None));
        }
        assert_eq!(parse(&["--headless"]).unwrap().earth.welcome, None);
        let scripted = parse(&["--headless", "--welcome", "on"]).unwrap();
        assert_eq!((scripted.earth.welcome, scripted.saves), (Some(true), None));
        // On a server they are asked there, and the server keeps the game.
        let joins = parse(&["--connect", "ws://a"]).unwrap();
        assert_eq!((joins.earth.welcome, joins.saves), (Some(true), None));
    }

    #[test]
    fn what_is_heard_can_go_to_a_file() {
        let options = parse(&["--headless", "--sound-file", "a.wav"]).unwrap();
        assert_eq!(options.sound_path.as_deref(), Some("a.wav"));
        let drawn = ["--renderer", "wgpu", "--capture", "a.png"];
        assert!(parse(&drawn).is_ok());
        assert!(parse(&[&drawn[..], &["--sound-file", "a.wav"]].concat()).is_err());
    }

    #[test]
    fn joining_a_server_is_read_and_plays() {
        let options = parse(&[
            "--connect",
            "ws://127.0.0.1:7777",
            "--name",
            "Ada",
            "--lag-ms",
            "150",
            "--token",
            "42",
        ])
        .unwrap();
        assert_eq!(options.connect.as_deref(), Some("ws://127.0.0.1:7777"));
        assert_eq!((options.name.as_str(), options.lag_ms), ("Ada", 150.0));
        assert_eq!(options.token, Some(42));
        assert!(options.earth.play.is_some());
        assert!(parse(&["--connect", "a", "--save", "b"]).is_err());
        assert!(parse(&["--connect", "a", "--watch"]).unwrap().watch);
        assert!(parse(&["--watch"]).is_err());
        assert!(parse(&["--servers", "/no/such/file"]).is_err());
        let hosts = parse(&["--play", "beach", "--host", "7777"]).unwrap();
        assert_eq!(hosts.host.as_deref(), Some("0.0.0.0:7777"));
        assert_eq!(hosts.earth.rules.get("session.invited_only"), Some(1.0));
        assert!(parse(&["--host", "7777"]).is_err());
        assert!(parse(&["--host", "7777", "--connect", "a"]).is_err());
        assert!(parse(&["--token", "0"]).is_err());
        assert!(parse(&["--lag-ms", "many"]).is_err());
        assert!(parse(&["--loss-percent", "100"]).is_err());
        let poor = parse(&["--connect", "udp://a:1", "--loss-percent", "5"]).unwrap();
        assert!((poor.weather().loss - 0.05).abs() < 1e-9);
        assert!(parse(&[]).unwrap().connect.is_none());
    }

    #[test]
    fn defaults_open_a_window_without_capturing() {
        let options = parse(&[]).unwrap();
        assert_eq!(options.capture_path, None);
        assert_eq!((options.width_px, options.height_px), (1280, 720));
        assert_eq!(options.tiles, "data/tiles");
        assert!(!options.test_scene && !options.timings);
        assert!(parse(&["--timings"]).unwrap().timings);
        assert!(!options.real_time && parse(&["--real-time"]).unwrap().real_time);
        assert!(!options.as_a_tab && parse(&["--as-a-tab"]).unwrap().as_a_tab);
        let mut plain = EarthOptions::default();
        plain.receive_newcomers();
        assert_eq!(options.earth, plain);
    }

    #[test]
    fn earth_options_pass_through_by_name() {
        let options = parse(&[
            "--tiles",
            "/srv/tiles",
            "--view",
            "pier",
            "--quality",
            "high",
            "--tour",
            "--fixed-detail",
            "--time",
            "2024-09-04T23:00Z",
        ])
        .unwrap();
        assert_eq!(options.tiles, "/srv/tiles");
        assert!(options.earth.tour && !options.earth.adaptive_detail);
        assert!((options.earth.view.position.height_m - 350.0).abs() < 1e-9);
        assert!(parse(&["--view", "nowhere"]).is_err());
        assert!(parse(&["--quality"]).is_err());
        assert!(parse(&["stray"]).is_err());
    }

    #[test]
    fn capture_frames_and_size_are_read() {
        let options =
            parse(&["--capture", "a.png", "--frames", "30", "--size", "640x360"]).unwrap();
        assert_eq!(options.capture_path.as_deref(), Some("a.png"));
        assert_eq!(options.frames, 30);
        assert_eq!((options.width_px, options.height_px), (640, 360));
    }

    #[test]
    fn a_scripted_capture_of_play_is_read() {
        let options = parse(&[
            "--play",
            "beach",
            "--scenario",
            "tutorial-swimming",
            "--arcade",
            "--frame-seconds",
            "0.1",
            "--script",
            "200:+w 200:+shift",
        ])
        .unwrap();
        assert!(options.earth.play.is_some() && options.earth.arcade);
        assert_eq!(options.frame_seconds, 0.1);
        assert_eq!(options.script.len(), 2);
    }

    #[test]
    fn a_recording_a_scenario_file_and_a_rule_file_are_read() {
        let folder =
            std::env::temp_dir().join(format!("earth-client-options-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let scenario = folder.join("walk.scenario");
        std::fs::write(
            &scenario,
            "scenario walk\ntitle A walk\nscript\nfn start() { say(\"Off you go.\"); }\nend script\nstep travel 10 | Walk.\n",
        )
        .unwrap();
        let rules = folder.join("busy.rules");
        std::fs::write(&rules, "traffic.density 3\n").unwrap();
        let options = parse(&[
            "--play",
            "street",
            "--scenario-file",
            scenario.to_str().unwrap(),
            "--rules",
            rules.to_str().unwrap(),
            "--record",
            "run.owrp",
            "--weather",
            "rain",
        ])
        .unwrap();
        assert_eq!(options.record_path.as_deref(), Some("run.owrp"));
        let play = options.earth.play_config().unwrap();
        assert!(play.record);
        assert_eq!(play.scenario.id, "walk");
        assert!(play.scenario.script.contains("Off you go"));
        assert_eq!(play.rules.get("traffic.density"), Some(3.0));
        assert!(parse(&["--scenario-file", "/no/such/file"]).is_err());
        assert!(parse(&["--rules", scenario.to_str().unwrap()]).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_thin_renderer_is_asked_for_by_name_and_only_for_the_viewer() {
        let options = parse(&["--renderer", "wgpu", "--capture", "out.png"]).unwrap();
        assert!(options.thin_renderer);
        assert!(!parse(&["--renderer", "bevy"]).unwrap().thin_renderer);
        assert!(parse(&["--renderer", "wgpu"]).is_err());
        assert!(parse(&["--renderer", "other", "--capture", "out.png"]).is_err());
        assert!(
            parse(&[
                "--renderer",
                "wgpu",
                "--capture",
                "out.png",
                "--play",
                "street"
            ])
            .is_err()
        );
        assert!(
            parse(&[
                "--renderer",
                "wgpu",
                "--capture",
                "out.png",
                "--connect",
                "ws://localhost:7777"
            ])
            .is_err()
        );
    }

    #[test]
    fn bad_input_is_refused() {
        assert!(parse(&["--size", "640"]).is_err());
        assert!(parse(&["--frame-seconds", "0"]).is_err());
        assert!(parse(&["--script", "soon:+w"]).is_err());
        assert!(parse(&["--size", "0x10"]).is_err());
        assert!(parse(&["--frames"]).is_err());
        assert!(parse(&["--what"]).is_err());
        assert!(parse(&["--headless", "--capture", "a.png"]).is_err());
        assert!(parse(&["--headless", "--frames", "90"]).unwrap().headless);
    }
}
