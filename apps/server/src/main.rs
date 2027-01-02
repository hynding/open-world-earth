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
//!
//! `earth-server --experiment NAME` lives through a part of the town many
//! times over, as fast as it will go, and writes tables of what it counted.

mod experiment;
mod kept;

use earth_composition::mods::{every_rule, tell_of_mod};
use earth_composition::{
    AdminRequest, BanList, ChallengeList, DayOnTheStreets, EarthOptions, Encryption,
    HeadlessAdapters, MissionAttempt, ModeratorList, PhysicsChoice, PlaceList, ReportList,
    SafePlaces, SessionReplay, TICK_RATE_HZ, ask_server, bans_of, between_servers, challenges_of,
    day_on_the_streets, dedicated_earth, dedicated_test_scene, handovers_from, invite_friends,
    is_encrypted, keep_saves, keep_secrets, moderators_of, open_doors, places_of, players_in,
    replay_session, reports_of, safe_places_of, said_across_from, set_bans, set_challenges,
    set_invitation, set_moderators, set_places, set_reports, set_safe_places, set_wall_clock,
    shown_across_from, with_invitation,
};
use earth_geodata_pack::open_tiles;
use earth_net_tungstenite::WsClient;
use earth_platform_native::{
    FileStorage, MinuteLog, PacedHost, StderrTelemetry, StopAsked, TimedTelemetry, WorkerTasks,
    print_timings, probe, secret_number,
};
use kept::{Kept, KeptList};
use ow_port_net::{Delivery, NetEvent, NetPort};
use ow_port_platform::{FrameControl, FrameHandler, HostPort};
use ow_port_telemetry::Severity;
use ow_runtime::Simulation;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

/// The time between status lines, in seconds.
const REPORT_INTERVAL_SECONDS: f64 = 1.0;
/// The folder tiles are read from unless `--tiles` says otherwise.
const DEFAULT_TILES: &str = "data/tiles";
/// World seconds that pass in each second simulated while a day is
/// watched, unless `--speed` says otherwise: a day in six minutes.
const DEFAULT_DAY_SPEED: f64 = 240.0;
/// How long a handover waits for a neighbouring server to be reached
/// before it is given up, in seconds.
const CARRY_SECONDS: f64 = 10.0;
/// How long a neighbour that could not be reached is left before it is
/// tried again, in seconds.
const RETRY_SECONDS: f64 = 5.0;
/// How often the world is saved into its folder, in seconds.
const WORLD_SAVED_EVERY_S: f64 = 60.0;
/// How many steps a second a server can be asked for.
const STEPS_A_SECOND: [u32; 3] = [20, 30, 60];
/// The files in the folder of a world that its lists and its invitation are kept in, unless
/// other files are named.
const BANS_FILE: &str = "bans.txt";
const MODERATORS_FILE: &str = "moderators.txt";
const CHALLENGES_FILE: &str = "challenges.txt";
const PLACES_FILE: &str = "places.txt";
const REPORTS_FILE: &str = "reports.txt";
const SAFE_PLACES_FILE: &str = "safe-places.txt";
const INVITATION_FILE: &str = "invitation.txt";
/// How to call the program.
const USAGE: &str = "\
usage: earth-server [--frames N]
       earth-server --listen ADDRESS --play START [--name NAME] [--frames N]
                    [--encrypt | --certificate FILE --key FILE] [--private]
                    [--world FOLDER]
                    [--bans FILE] [--moderators FILE] [--challenges FILE]
                    [--places FILE] [--reports FILE] [--safe-places FILE]
                    [--steps N]
                    [--tiles FOLDER] [--rules FILE] [--rule NAME=VALUE]...
                    [--mod FILE]... [--timings] [--soak-file FILE]
                    [--area S,W,N,E --server-key N
                     --neighbour NAME=ADDRESS=S,W,N,E]...
       earth-server --replay FILE [--tiles FOLDER] [--physics rapier|avian|jolt]
       earth-server --attempt SCENARIO [--ending NAME] [--record FILE]
                    [--tiles FOLDER] [--play START] [--physics rapier|avian|jolt]
       earth-server --experiment NAME|FILE [--out FOLDER] [--cores N] ...
       earth-server --list-experiments
       earth-server --check-mod FILE
       earth-server --list-rules
       earth-server --day START [--speed N] [--tiles FOLDER] [--rules FILE]
                    [--time T] [--weather NAME] [--weather-seed N]
                    [--physics rapier|avian|jolt]
                    [--rule NAME=VALUE]...
  --frames N       stop after N frames
  --listen ADDRESS serve a shared session to desktop and browser clients
                   on this address, such as 0.0.0.0:7777: WebSocket on
                   TCP, and UDP on the same number. While it runs,
                   type `kick NAME`, `ban NAME`, `unban NAME`, `say WORDS`,
                   `moderator NAME`, `dismiss NAME`, `reports`,
                   `settle NUMBER`, `safe LAT LON METRES NAME` or
                   `unsafe NAME` and Enter. A moderator can say /kick, /ban,
                   /unban, /say, /reports, /settle, /safe METRES NAME and
                   /unsafe in the chat
  --play START     where players of a shared session start (street, beach,
                   village, bluff, stables, airport, shop) or LAT,LON
  --private        let in only whoever comes with an invitation, and those who
                   were in before. The link to send to friends is printed;
                   type `invitation` and Enter for a new one, after which the
                   old one lets nobody in. Whoever is in can pass on an
                   invitation of their own
  --world FOLDER   keep the world in this folder: what players changed, own and
                   have done, and where everyone was. It is saved every minute
                   and when the server stops, on Control-C or when `stop` is
                   typed, and goes on from there the next time. The bans, the
                   moderators, the shared challenges, the places players put up
                   and the invitation are kept there too, unless other files are
                   named for them.
                   Without it all of that lasts until the server stops
  --soak-file FILE write a line for every minute: memory, how long the ticks and
                   their parts took, and how much there is of everything.
                   'earth-speed soak FILE' says whether anything grew
  --timings        say how long the parts of the ticks took when the server
                   stops
  --name NAME      what the server calls itself to those who join
  --encrypt        encrypt everything, with a certificate made for this run.
                   Players need the whole https:// address that is printed,
                   which tells them which certificate to expect. It is good
                   for 13 days: start the server again before then. Browsers
                   and desktop players come in over WebTransport on UDP, and
                   desktop players it does not reach over TLS on TCP
  --certificate FILE --key FILE
                   encrypt everything with this certificate and its private
                   key, two PEM files such as a web server uses. Players use
                   https:// and a name the certificate is for
  --bans FILE      keep the list of banned players in this file, and keep out
                   whoever is on it; without it bans last until the server
                   stops. The file holds the players' private numbers
  --moderators FILE
                   keep the list of moderators in this file, in the same way
  --challenges FILE
                   keep the challenges that players share here in this file,
                   with the best time of each; without it they last until
                   the server stops. It holds players' private numbers too
  --places FILE    keep the places that players build and put up here in this
                   file, in the same way
  --reports FILE   keep what players tell of others with /report in this file,
                   in the same way; it holds players' private numbers
  --safe-places FILE
                   keep the places where nobody can be harmed in this file, one
                   `LAT LON METRES NAME` to a line. The rule
                   session.safe_everywhere=1 makes the whole world such a place
  --steps N        advance the world 60, 30 or 20 times a second (60). With
                   fewer, one server holds more players who are far apart from
                   each other
  --lag-ms N       hold every message back N milliseconds each way
  --area S,W,N,E   the part of the map this server looks after, in degrees,
                   when several servers share the map
  --neighbour NAME=ADDRESS=S,W,N,E
                   another server of the map, where its clients reach it
                   and its part; a player who walks into its part is
                   handed to it. May be given more than once
  --server-key N   a whole number above 0 that all servers of the map are
                   given; none takes a player from a server without it
  --replay FILE    play a recording made with the client's --record back and
                   say whether the world came out the same, or else whether
                   the players were kept on the recorded course. It is played
                   on the engine it was recorded with unless --physics is given
  --attempt SCENARIO
                   have an automatic player attempt a scenario, a file or the
                   name of one that ships, and say how long each step took
  --ending NAME    which of its endings it goes to, for a mission
  --players N      how many go through the mission side by side (1, at most 8)
  --record FILE    keep a recording of the attempt
  --day START      let 24 hours pass around a player standing at a start
                   (street, beach, village, bluff, stables, airport, shop) or LAT,LON
  --speed N        world seconds per second simulated while the day passes
                   (240)
  --tiles FOLDER   the tileset to stand on, a folder or a .owpk pack (data/tiles)
  --rules FILE     rules of the simulation, one `name value` to a line
  --mod FILE       lay the mod in a file, or one that ships by its name, over
                   the world. Players need nothing: what there is to see is
                   sent to them. May be given more than once
  --check-mod FILE say what a mod holds and may do, and what is wrong with it.
                   docs/modding.md says how to write one. earth-client has it
                   too, and opens the sounds as well
  --list-rules     write every rule there is with its value";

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
        /// The engine to play it on, if not the one it was recorded with.
        physics: Option<PhysicsChoice>,
    },
    /// Say which experiments ship.
    ListExperiments,
    /// Write every rule there is.
    ListRules,
    /// Say what a mod holds and what is wrong with it.
    CheckMod {
        /// Its file, or the name of one that ships.
        file: String,
    },
    /// Have the automatic player attempt a scenario.
    Attempt {
        /// The scenario, and where and under which rules it is played.
        earth: Box<EarthOptions>,
        /// The folder the tileset is read from.
        tiles: String,
        /// The file the recording is written to, if it is kept.
        record: Option<String>,
        /// Which ending of a mission it goes to.
        ending: Option<String>,
        /// How many players go through a mission side by side.
        players: usize,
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
    /// Serve a shared session.
    Host {
        /// Where players start, when and under which rules.
        earth: Box<EarthOptions>,
        /// The folder the tileset is read from.
        tiles: String,
        /// The address to listen on.
        listen: String,
        /// What the server calls itself.
        name: String,
        /// The number of frames to run, or `None` to run until stopped.
        frames: Option<u64>,
        /// How long every message is held back each way, in milliseconds.
        lag_ms: f64,
        /// Whether and how everything is encrypted.
        encryption: Encryption,
        /// Whether only the invited are let in.
        private: bool,
        /// Say how long the parts of the ticks took when it stops.
        timings: bool,
        /// The file that a line is written to for every minute, if one is.
        soak: Option<String>,
        /// The folder the world is kept in, if it is kept.
        world: Option<String>,
        /// The files its lists are kept in, those that are named.
        files: Box<Files>,
    },
}

/// The simulation plus a status line now and then.
struct ServerLoop {
    /// Where a line is written for every minute, if one is.
    minutes: Option<MinuteLog>,
    simulation: Simulation,
    since_report_seconds: f64,
    /// What whoever runs a shared session types, a line at a time.
    console: Option<std::sync::mpsc::Receiver<String>>,
    /// The standing connections to neighbouring servers.
    carrying: Vec<Carried>,
    /// What is kept in files.
    lists: Lists,
    /// The link to a private session, with a gap for its invitation.
    way_in: Option<String>,
    /// The file the invitation is kept in, if it is kept.
    invitation: Option<PathBuf>,
    /// Whether the system wants the server to stop.
    stop: StopAsked,
}

/// The standing connection to one neighbouring server.
struct Carried {
    /// What the neighbour calls itself.
    to: String,
    /// Where it is reached.
    address: String,
    /// The connection, once made.
    link: Option<WsClient>,
    /// The connection being made on another thread.
    connecting: Option<std::sync::mpsc::Receiver<Result<WsClient, String>>>,
    /// How long until the neighbour is tried again, in seconds.
    retry_in_seconds: f64,
    /// Players handed over and not yet sent, each with how long it has
    /// waited, in seconds.
    handovers: Vec<(Vec<u8>, f64)>,
    /// The newest of what this server shows the neighbour, not yet
    /// sent.
    shown: Option<Vec<u8>>,
    /// What players near the edge have just said aloud.
    said: Vec<Vec<u8>>,
    /// Whether it has been said that the neighbour cannot be reached,
    /// so that it is said once.
    said_down: bool,
}

impl Carried {
    fn carry(&mut self, elapsed_seconds: f64) {
        self.retry_in_seconds = (self.retry_in_seconds - elapsed_seconds).max(0.0);
        if let Some(waiting) = &self.connecting {
            match waiting.try_recv() {
                Ok(Ok(link)) => {
                    if self.said_down {
                        let _ =
                            writeln!(std::io::stderr(), "the server {} is reached again", self.to);
                    }
                    self.said_down = false;
                    self.link = Some(link);
                    self.connecting = None;
                }
                Ok(Err(problem)) => {
                    self.down(&problem);
                    self.connecting = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.connecting = None,
            }
        } else if self.link.is_none() && self.retry_in_seconds <= 0.0 {
            let (sender, receiver) = std::sync::mpsc::channel();
            let address = between_servers(&self.address);
            std::thread::spawn(move || {
                // Nobody waiting any more is no fault.
                let _ = sender.send(WsClient::connect(&address, 0.0));
            });
            self.connecting = Some(receiver);
        }
        let mut ended = None;
        if let Some(link) = &mut self.link {
            for event in link.poll() {
                if let NetEvent::Disconnected(_, why) = event {
                    ended = Some(why);
                }
            }
            if ended.is_none() && !link.is_connecting() && !link.peers().is_empty() {
                for (bytes, _) in self.handovers.drain(..) {
                    if let Err(error) = link.broadcast(Delivery::ReliableOrdered, bytes) {
                        ended = Some(error.to_string());
                    }
                }
                if let Some(bytes) = self.shown.take() {
                    // What is shown is renewed in a moment; one lost is
                    // no loss.
                    let _ = link.broadcast(Delivery::Unreliable, bytes);
                }
                for bytes in self.said.drain(..) {
                    let _ = link.broadcast(Delivery::Unreliable, bytes);
                }
            }
        }
        if let Some(why) = ended {
            self.link = None;
            self.down(&why);
        }
        // What could not be sent at once is past.
        self.said.clear();
        // A player cannot wait between two servers for ever.
        let to = &self.to;
        self.handovers.retain_mut(|(_, waited_seconds)| {
            *waited_seconds += elapsed_seconds;
            if *waited_seconds >= CARRY_SECONDS {
                let _ = writeln!(
                    std::io::stderr(),
                    "a player handed to {to} was lost: the server there was not reached within \
                     {CARRY_SECONDS} s"
                );
            }
            *waited_seconds < CARRY_SECONDS
        });
    }

    /// Notes that the neighbour cannot be reached, and waits before it
    /// is tried again.
    fn down(&mut self, why: &str) {
        if !self.said_down {
            let _ = writeln!(
                std::io::stderr(),
                "the server {} at {} cannot be reached: {why}",
                self.to,
                self.address
            );
        }
        self.said_down = true;
        self.retry_in_seconds = RETRY_SECONDS;
    }
}

/// What a line typed at the server asks for, if anything.
fn console_request(line: &str) -> Option<AdminRequest> {
    let line = line.trim();
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    let rest = rest.trim();
    if word == "reports" {
        return Some(AdminRequest::Reports);
    }
    if rest.is_empty() {
        return None;
    }
    match word {
        "settle" => Some(AdminRequest::Settle(rest.to_owned())),
        "safe" => Some(AdminRequest::MakeSafe(rest.to_owned())),
        "unsafe" => Some(AdminRequest::MakeUnsafe(rest.to_owned())),
        "kick" => Some(AdminRequest::Kick(rest.to_owned())),
        "ban" => Some(AdminRequest::Ban(rest.to_owned())),
        "unban" => Some(AdminRequest::Unban(rest.to_owned())),
        "say" => Some(AdminRequest::Say(rest.to_owned())),
        "moderator" => Some(AdminRequest::Appoint(rest.to_owned())),
        "dismiss" => Some(AdminRequest::Dismiss(rest.to_owned())),
        _ => None,
    }
}

/// Gives the session a new invitation, keeps it in `file` if there is one, and prints the
/// link friends come in by.
fn invite(simulation: &mut Simulation, way_in: &str, file: Option<&Path>) {
    match invite_friends(simulation, secret_number) {
        Ok(invitation) => {
            if let Some(file) = file
                && let Err(error) = std::fs::write(file, format!("{invitation}\n"))
            {
                let file = file.display();
                let _ = writeln!(
                    std::io::stderr(),
                    "{file}: the invitation was not kept: {error}"
                );
            }
            tell_way_in(way_in, &invitation);
        }
        Err(problem) => {
            let _ = writeln!(std::io::stdout(), "{problem}");
        }
    }
}

fn tell_way_in(way_in: &str, invitation: &str) {
    let _ = writeln!(
        std::io::stdout(),
        "friends come in by {}",
        with_invitation(way_in, invitation)
    );
}

/// Gives the session the invitation it had the last time, or a new one if there is none.
fn invite_as_before(simulation: &mut Simulation, way_in: &str, file: Option<&Path>) {
    let kept = file.and_then(|file| std::fs::read_to_string(file).ok());
    let kept = kept.as_deref().map(str::trim).filter(|it| !it.is_empty());
    match kept {
        Some(invitation) if set_invitation(simulation, invitation).is_ok() => {
            tell_way_in(way_in, invitation);
        }
        _ => invite(simulation, way_in, file),
    }
}

impl ServerLoop {
    /// Carries what this server has for its neighbours: players handed
    /// over, and what it shows them of its side of the edge. Each
    /// neighbour has one standing connection, to its own address, made
    /// on a thread of its own so that a neighbour that is down does not
    /// hold up the world.
    fn carry(&mut self, elapsed_seconds: f64) {
        for handover in handovers_from(&mut self.simulation) {
            self.link_to(&handover.to, &handover.address)
                .handovers
                .push((handover.bytes, 0.0));
        }
        for shown in shown_across_from(&mut self.simulation) {
            self.link_to(&shown.to, &shown.address).shown = Some(shown.bytes);
        }
        for said in said_across_from(&mut self.simulation) {
            self.link_to(&said.to, &said.address).said.push(said.bytes);
        }
        for link in &mut self.carrying {
            link.carry(elapsed_seconds);
        }
    }

    /// The standing connection to a neighbour, made if there is none.
    fn link_to(&mut self, to: &str, address: &str) -> &mut Carried {
        let index = match self
            .carrying
            .iter()
            .position(|link| link.address == address)
        {
            Some(index) => index,
            None => {
                self.carrying.push(Carried {
                    to: to.to_owned(),
                    address: address.to_owned(),
                    link: None,
                    connecting: None,
                    retry_in_seconds: 0.0,
                    handovers: Vec::new(),
                    shown: None,
                    said: Vec::new(),
                    said_down: false,
                });
                self.carrying.len() - 1
            }
        };
        &mut self.carrying[index]
    }

    fn report(&self) {
        if let Some(server) = self.simulation.server() {
            let mut line = format!(
                "tick {} entities {} time {:.2} s",
                server.clock().tick().0,
                server.world().entity_count(),
                server.clock().simulated_seconds(),
            );
            if self.console.is_some() {
                line.push_str(&format!(" players {}", players_in(&self.simulation)));
            }
            // A closed output is no reason to stop the world.
            let _ = writeln!(std::io::stdout(), "{line}");
        }
    }
}

impl FrameHandler for ServerLoop {
    fn frame(&mut self, elapsed_seconds: f64) -> FrameControl {
        let begins = Instant::now();
        let typed: Vec<String> = self
            .console
            .as_ref()
            .map(|console| console.try_iter().collect())
            .unwrap_or_default();
        if self.stop.is_asked() {
            let _ = writeln!(std::io::stdout(), "stopping");
            return FrameControl::Exit;
        }
        for line in typed {
            if line.trim() == "stop" {
                return FrameControl::Exit;
            }
            if line.trim() == "invitation"
                && let Some(way_in) = &self.way_in
            {
                invite(&mut self.simulation, way_in, self.invitation.as_deref());
                continue;
            }
            match console_request(&line) {
                Some(request) => ask_server(&mut self.simulation, request),
                None => {
                    let _ = writeln!(
                        std::io::stderr(),
                        "not understood: {line:?}. Type kick NAME, ban NAME, unban NAME, \
                         say WORDS, moderator NAME, dismiss NAME, reports, settle NUMBER, \
                         safe LAT LON METRES NAME, unsafe NAME or stop, or invitation on a \
                         private server."
                    );
                }
            }
        }
        keep_secrets(&mut self.simulation, secret_number);
        set_wall_clock(&mut self.simulation, unix_s());
        let control = self.simulation.advance(elapsed_seconds);
        self.lists.keep(&self.simulation);
        self.carry(elapsed_seconds);
        self.since_report_seconds += elapsed_seconds;
        if self.since_report_seconds >= REPORT_INTERVAL_SECONDS {
            self.since_report_seconds = 0.0;
            self.report();
        }
        if let Some(minutes) = &mut self.minutes {
            minutes.frame(elapsed_seconds, begins.elapsed().as_secs_f64());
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
    let mut attempt = false;
    let mut record = None;
    let mut ending = None;
    let mut players = None;
    let mut physics = None;
    let mut day = false;
    let mut tiles = DEFAULT_TILES.to_owned();
    let mut speed = DEFAULT_DAY_SPEED;
    let mut earth = EarthOptions::default();
    let mut listen = None;
    let mut name = "Open World Earth".to_owned();
    let mut lag_ms = 0.0;
    let mut encrypt = false;
    let mut private = false;
    let mut timings = false;
    let mut soak = None;
    let mut certificate = None;
    let mut key = None;
    let mut world = None;
    let mut files = Files::default();
    let mut steps = false;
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
            "--attempt" => {
                let named = value()?;
                read_scenario(named, &mut earth).map_err(|why| format!("--attempt: {why}"))?;
                attempt = true;
            }
            "--record" => record = Some(value()?.clone()),
            "--ending" => ending = Some(value()?.clone()),
            "--players" => {
                let text = value()?;
                players = Some(
                    text.parse::<usize>()
                        .ok()
                        .filter(|players| (1..=ATTEMPT_PLAYERS_AT_MOST).contains(players))
                        .ok_or_else(|| {
                            format!("--players: {text} is not 1 to {ATTEMPT_PLAYERS_AT_MOST}")
                        })?,
                );
            }
            "--listen" => listen = Some(value()?.clone()),
            "--name" => name = value()?.clone(),
            "--encrypt" => encrypt = true,
            "--private" => private = true,
            "--timings" => timings = true,
            "--soak-file" => soak = Some(value()?.clone()),
            "--certificate" => certificate = Some(value()?.clone()),
            "--key" => key = Some(value()?.clone()),
            "--world" => world = Some(value()?.clone()),
            name @ ("--bans" | "--moderators" | "--challenges" | "--places" | "--reports"
            | "--safe-places") => files.name(name, value()?),
            "--steps" => {
                let text = value()?;
                earth.tick_rate_hz = text
                    .parse::<u32>()
                    .ok()
                    .filter(|steps| STEPS_A_SECOND.contains(steps))
                    .map(f64::from)
                    .ok_or_else(|| format!("--steps: {text} is not 20, 30 or 60"))?;
                steps = true;
            }
            "--play" => earth
                .set("play", value()?)
                .map_err(|problem| format!("--play: {problem}"))?,
            "--lag-ms" => {
                let text = value()?;
                lag_ms = text
                    .parse::<f64>()
                    .ok()
                    .filter(|lag| (0.0..=2_000.0).contains(lag))
                    .ok_or_else(|| format!("--lag-ms: {text} is not between 0 and 2000"))?;
            }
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
            "--list-experiments" => return Ok(Mode::ListExperiments),
            "--list-rules" => return Ok(Mode::ListRules),
            "--check-mod" => {
                return Ok(Mode::CheckMod {
                    file: value()?.clone(),
                });
            }
            "--mod" => earth
                .add_mod_named(value()?, |file| std::fs::read(file))
                .map_err(|problem| format!("--mod: {problem}"))?,
            "--rules" => {
                let file = value()?;
                let text = std::fs::read_to_string(file)
                    .map_err(|error| format!("--rules: {file}: {error}"))?;
                earth
                    .add_rules_text(&text)
                    .map_err(|problem| format!("--rules: {file}: {problem}"))?;
            }
            name @ ("--time" | "--weather" | "--weather-seed" | "--rule" | "--physics"
            | "--area" | "--neighbour" | "--server-key") => {
                earth
                    .set(name.trim_start_matches('-'), value()?)
                    .map_err(|problem| format!("{name}: {problem}"))?;
                if name == "--physics" {
                    physics = Some(earth.physics);
                }
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    let encryption = match (encrypt, certificate, key) {
        (false, None, None) => Encryption::Plain,
        (true, None, None) => Encryption::Made,
        (false, Some(certificate), Some(key)) => Encryption::Files { certificate, key },
        (true, _, _) => {
            return Err(
                "--encrypt makes a certificate; --certificate and --key name one".to_owned(),
            );
        }
        _ => return Err("--certificate and --key are given together".to_owned()),
    };
    if record.is_some() && !attempt {
        return Err("--record is for an attempt: give --attempt too".to_owned());
    }
    if ending.is_some() && !attempt {
        return Err("--ending is for an attempt: give --attempt too".to_owned());
    }
    if players.is_some() && ending.is_none() {
        return Err("--players is for an attempt at an ending: give --ending too".to_owned());
    }
    let players = players.unwrap_or(1);
    if players > 1 && record.is_some() {
        return Err("--record keeps the attempt of one player: leave --players out".to_owned());
    }
    if attempt {
        if earth.scenario.is_mission() != ending.is_some() {
            let endings = &earth.scenario.plot.endings;
            let endings: Vec<&str> = endings.iter().map(|it| it.id.as_str()).collect();
            return Err(match endings.as_slice() {
                [] => "--ending is for a mission, and that is none".to_owned(),
                ids => format!("a mission needs --ending, one of {}", ids.join(", ")),
            });
        }
        if listen.is_some() || replay.is_some() || day {
            return Err("--attempt cannot be given with --listen, --replay or --day".to_owned());
        }
        if earth.starts_at().is_none() {
            return Err("that scenario has no start of its own: give --play START too".to_owned());
        }
        return Ok(Mode::Attempt {
            earth: Box::new(earth),
            tiles,
            record,
            ending,
            players,
        });
    }
    if let Some(listen) = listen {
        if replay.is_some() || day {
            return Err("--listen cannot be given with --replay or --day".to_owned());
        }
        if earth.starts_at().is_none() {
            return Err("--listen needs --play START: where the players start".to_owned());
        }
        if !earth.neighbours.is_empty() && (earth.area.is_none() || earth.server_key == 0) {
            return Err(
                "--neighbour needs --area, this server's own part of the map, and \
                 --server-key, the number its neighbours are given too"
                    .to_owned(),
            );
        }
        if encryption != Encryption::Plain
            && let Some(plain) = earth
                .neighbours
                .iter()
                .find(|neighbour| !is_encrypted(&neighbour.address))
        {
            // Whoever joined an encrypted session is not sent on to one that
            // is not.
            return Err(format!(
                "--neighbour {}: {} is not encrypted and this server is; give its https:// address",
                plain.name, plain.address
            ));
        }
        if private {
            earth
                .set("rule", "session.invited_only=1")
                .map_err(|problem| format!("--private: {problem}"))?;
        }
        return Ok(Mode::Host {
            earth: Box::new(earth),
            tiles,
            listen,
            name,
            frames,
            lag_ms,
            encryption,
            private,
            timings,
            soak,
            world,
            files: Box::new(files),
        });
    }
    if encryption != Encryption::Plain {
        return Err(
            "--encrypt and --certificate are for a shared session: give --listen too".to_owned(),
        );
    }
    if soak.is_some() {
        return Err("--soak-file is for a shared session: give --listen too".to_owned());
    }
    if timings {
        return Err("--timings is for a shared session: give --listen too".to_owned());
    }
    if private {
        return Err("--private is for a shared session: give --listen too".to_owned());
    }
    if world.is_some() {
        return Err("--world is for a shared session: give --listen too".to_owned());
    }
    if steps {
        return Err("--steps is for a shared session: give --listen too".to_owned());
    }
    if let Some(name) = files.first_named() {
        return Err(format!("{name} is for a shared session: give --listen too"));
    }
    match (replay, day) {
        (Some(_), true) => Err("--replay and --day cannot both be given".to_owned()),
        (Some(file), false) => Ok(Mode::Replay {
            file,
            tiles,
            physics,
        }),
        (None, true) => Ok(Mode::Day {
            earth: Box::new(earth),
            tiles,
            speed,
        }),
        (None, false) => Ok(Mode::Scene { frames }),
    }
}

/// The adapters of a headless session on the tiles in a folder or a pack.
fn headless(tiles: &str) -> HeadlessAdapters {
    HeadlessAdapters {
        tiles: open_tiles(tiles, |folder| Box::new(FileStorage::read_only(folder))),
        telemetry: Box::new(StderrTelemetry::new(Severity::Info)),
        script: Box::new(earth_composition::Scripts::new()),
        task: Box::new(WorkerTasks::for_this_machine()),
    }
}

/// Plays a recording back and says how it went.
fn replay(file: &str, tiles: &str, physics: Option<PhysicsChoice>) -> Result<(), String> {
    let bytes = std::fs::read(file).map_err(|error| format!("{file}: {error}"))?;
    let outcome = replay_session(&bytes, headless(tiles), physics)?;
    let line = format!(
        "replay of {file}: {} ticks played, {} digests compared",
        outcome.ticks, outcome.compared
    );
    let _ = writeln!(std::io::stdout(), "{line}");
    let verdict = replay_verdict(&outcome)?;
    let _ = writeln!(std::io::stdout(), "{verdict}");
    Ok(())
}

/// What a replay showed. It is an error when it differs from a recording
/// made by this same build, or when the players could not be kept on the
/// recorded course.
fn replay_verdict(outcome: &SessionReplay) -> Result<String, String> {
    if outcome.matched() {
        return Ok("the replay matched the recording".to_owned());
    }
    let differs = match outcome.first_difference {
        Some((tick, recorded, played)) => format!(
            "the replay differs from the recording by tick {tick}: \
             the recording's digest is {recorded:016x} and this run's {played:016x}"
        ),
        None => return Err("the replay did not reach the end of the recording".to_owned()),
    };
    if outcome.should_match() {
        return Err(format!("{differs}, on the build it was made with"));
    }
    let with = format!(
        "recorded with \"{}\" on {}, played with \"{}\" on {}",
        outcome.recorded_with.build,
        outcome.recorded_with.physics,
        outcome.played_with.build,
        outcome.played_with.physics
    );
    if outcome.kept_course() {
        Ok(format!(
            "{differs}\n{with}\nthe replay kept to the recorded course: {} marks, \
             put back {} times, never more than {:.2} m off",
            outcome.marks, outcome.put_back, outcome.strayed_m
        ))
    } else {
        Err(format!(
            "{differs}\n{with}\nthe replay left the recorded course: \
             {} of {} marks found someone doing something else",
            outcome.astray, outcome.marks
        ))
    }
}

/// The most automatic players that go through a mission side by side.
const ATTEMPT_PLAYERS_AT_MOST: usize = 8;

/// The most play an attempt at a scenario may take, in seconds.
const ATTEMPT_AT_MOST_S: f64 = 1_200.0;

/// Chooses the scenario that ships under a name, or the one in a file.
fn read_scenario(named: &str, earth: &mut EarthOptions) -> Result<(), String> {
    if earth.set("scenario", named).is_ok() {
        return Ok(());
    }
    let text = std::fs::read_to_string(named).map_err(|error| {
        format!("{named} is neither a scenario that ships nor a file that reads: {error}")
    })?;
    earth
        .set_scenario_text(&text)
        .map_err(|problem| format!("{named}: {problem}"))
}

/// Says what a mod holds and what is wrong with it.
fn look_at_mod(file: &str) -> Result<(), String> {
    // A server plays nothing, so it has nothing to open a sound with.
    let (about, outcome) = tell_of_mod(file, |file| std::fs::read(file), None);
    let _ = writeln!(std::io::stdout(), "{about}");
    outcome
}

/// Has the automatic player attempt a scenario and says how it went.
fn attempt(earth: &EarthOptions, tiles: &str, record: Option<String>) -> Result<(), String> {
    let (seen, recording) = earth_composition::attempt(earth, headless(tiles), ATTEMPT_AT_MOST_S)?;
    let mut out = std::io::stdout();
    for failure in &seen.failures {
        let _ = writeln!(out, "an attempt failed: {failure}");
    }
    for (seconds, text) in &seen.steps {
        let _ = writeln!(out, "{seconds:>7.1} s  {text}");
    }
    if let Some(file) = record {
        std::fs::write(&file, &recording).map_err(|error| format!("{file}: {error}"))?;
        let _ = writeln!(out, "recorded in {file}: {} bytes", recording.len());
    }
    match (&seen.finished, seen.seconds) {
        (Some(words), Some(seconds)) => {
            let _ = writeln!(out, "finished after {seconds:.1} s: {words}");
            Ok(())
        }
        _ => {
            let (latitude, longitude, activity) = seen.last_seen;
            Err(format!(
                "the scenario was not finished; the player was last seen {} at \
                 {latitude:.5},{longitude:.5}",
                activity.words()
            ))
        }
    }
}

/// Has the automatic player go through a mission to one of its endings and
/// says how it went.
fn attempt_ending(
    earth: &EarthOptions,
    tiles: &str,
    ending: &str,
    record: Option<String>,
) -> Result<(), String> {
    let (seen, recording) =
        earth_composition::attempt_ending(earth, headless(tiles), ending, ATTEMPT_AT_MOST_S)?;
    if let Some(file) = record {
        std::fs::write(&file, &recording).map_err(|error| format!("{file}: {error}"))?;
        let bytes = recording.len();
        let _ = writeln!(std::io::stdout(), "recorded in {file}: {bytes} bytes");
    }
    tell_attempt(&seen, ending)
}

/// Has several automatic players go through a mission side by side, and says how it went.
fn attempt_together(
    earth: &EarthOptions,
    tiles: &str,
    ending: &str,
    players: usize,
) -> Result<(), String> {
    let adapters = headless(tiles);
    let seen =
        earth_composition::attempt_together(earth, adapters, ending, players, ATTEMPT_AT_MOST_S)?;
    let mut out = std::io::stdout();
    let _ = writeln!(out, "at most {} things to do at one time", seen.tasks);
    if !seen.scores.is_empty() {
        let _ = writeln!(out, "points of the teams: {:?}", seen.scores);
    }
    for told in &seen.told {
        let _ = writeln!(out, "told last: {told}");
    }
    tell_attempt(&seen.attempt, ending)
}

/// Writes how a mission went, and fails if it did not come to the ending wanted.
fn tell_attempt(seen: &MissionAttempt, ending: &str) -> Result<(), String> {
    let mut out = std::io::stdout();
    for failure in &seen.failures {
        let _ = writeln!(out, "it went wrong: {failure}");
    }
    for (seconds, text) in &seen.steps {
        let _ = writeln!(out, "{seconds:>7.1} s  {text}");
    }
    match &seen.ended {
        Some((seconds, came_to)) if came_to == ending => {
            let _ = writeln!(out, "came to the ending {ending} after {seconds:.1} s");
            Ok(())
        }
        Some((_, came_to)) => Err(format!("the mission ended another way: {came_to}")),
        None => {
            let (latitude, longitude, activity) = seen.last_seen;
            Err(format!(
                "the mission did not end; the player was last seen {} at \
                 {latitude:.5},{longitude:.5}, where the screen said {:?}",
                activity.words(),
                seen.last_prompt
            ))
        }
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
        minutes: None,
        simulation: dedicated_test_scene(),
        since_report_seconds: 0.0,
        console: None,
        carrying: Vec::new(),
        lists: Lists::default(),
        way_in: None,
        invitation: None,
        stop: StopAsked::default(),
    };
    Box::new(host)
        .run(Box::new(handler))
        .map_err(|problem| problem.to_string())
}

/// Writes a list that is kept in a file, if it has changed.
fn keep<L: KeptList>(kept: &mut Option<Kept<L>>, now: &L) {
    if let Some(kept) = kept
        && let Err(problem) = kept.keep(now)
    {
        let _ = writeln!(std::io::stderr(), "{problem}");
    }
}

/// Opens the file an option named, if it did.
fn open_kept<L: KeptList>(option: &str, file: Option<String>) -> Result<Option<Kept<L>>, String> {
    file.map(|file| {
        Kept::open(std::path::Path::new(&file)).map_err(|problem| format!("{option}: {problem}"))
    })
    .transpose()
}

/// The files that the lists of a shared session are kept in, those that were named.
#[derive(Debug, Clone, Default, PartialEq)]
struct Files {
    bans: Option<String>,
    moderators: Option<String>,
    challenges: Option<String>,
    places: Option<String>,
    reports: Option<String>,
    safe_places: Option<String>,
}

impl Files {
    /// Each option that names one, the file, and what it is called in the folder of a world.
    fn all(&mut self) -> [(&'static str, &mut Option<String>, &'static str); 6] {
        [
            ("--bans", &mut self.bans, BANS_FILE),
            ("--moderators", &mut self.moderators, MODERATORS_FILE),
            ("--challenges", &mut self.challenges, CHALLENGES_FILE),
            ("--places", &mut self.places, PLACES_FILE),
            ("--reports", &mut self.reports, REPORTS_FILE),
            ("--safe-places", &mut self.safe_places, SAFE_PLACES_FILE),
        ]
    }

    /// Takes the file that an option names.
    fn name(&mut self, option: &str, file: &str) {
        for (name, named, _) in self.all() {
            if name == option {
                *named = Some(file.to_owned());
            }
        }
    }

    /// The first option that named a file.
    fn first_named(&mut self) -> Option<&'static str> {
        let named = self.all().into_iter().find(|(_, file, _)| file.is_some());
        named.map(|(name, ..)| name)
    }

    /// Has those that were not named be in the folder of a world.
    fn or_in(mut self, folder: &Path) -> Self {
        for (_, file, there) in self.all() {
            file.get_or_insert_with(|| folder.join(there).to_string_lossy().into_owned());
        }
        self
    }
}

/// The lists that a shared session keeps in files, those that it keeps.
#[derive(Default)]
struct Lists {
    bans: Option<Kept<BanList>>,
    moderators: Option<Kept<ModeratorList>>,
    challenges: Option<Kept<ChallengeList>>,
    places: Option<Kept<PlaceList>>,
    reports: Option<Kept<ReportList>>,
    safe_places: Option<Kept<SafePlaces>>,
    /// The folder the world is kept in.
    world: Option<PathBuf>,
}

impl Lists {
    /// Opens the files that were named, and those of the world for the others.
    fn open(world: Option<String>, files: Files) -> Result<Self, String> {
        let world = world.map(PathBuf::from);
        let files = match &world {
            Some(folder) => files.or_in(folder),
            None => files,
        };
        if let Some(folder) = &world {
            std::fs::create_dir_all(folder)
                .map_err(|error| format!("--world: {}: {error}", folder.display()))?;
        }
        Ok(Self {
            world,
            bans: open_kept("--bans", files.bans)?,
            moderators: open_kept("--moderators", files.moderators)?,
            challenges: open_kept("--challenges", files.challenges)?,
            places: open_kept("--places", files.places)?,
            reports: open_kept("--reports", files.reports)?,
            safe_places: open_kept("--safe-places", files.safe_places)?,
        })
    }

    /// Gives a session what was kept from before.
    fn give(&self, simulation: &mut Simulation) {
        if let Some(kept) = &self.bans {
            set_bans(simulation, kept.list().clone());
        }
        if let Some(kept) = &self.moderators {
            set_moderators(simulation, kept.list().clone());
        }
        if let Some(kept) = &self.challenges {
            set_challenges(simulation, kept.list().clone());
        }
        if let Some(kept) = &self.places {
            set_places(simulation, kept.list().clone());
        }
        if let Some(kept) = &self.reports {
            set_reports(simulation, kept.list().clone());
        }
        if let Some(kept) = &self.safe_places {
            set_safe_places(simulation, kept.list().clone());
        }
    }

    /// Writes those that have changed.
    fn keep(&mut self, simulation: &Simulation) {
        keep(&mut self.bans, &bans_of(simulation));
        keep(&mut self.moderators, &moderators_of(simulation));
        if let Some(challenges) = challenges_of(simulation) {
            keep(&mut self.challenges, challenges);
        }
        if let Some(places) = places_of(simulation) {
            keep(&mut self.places, places);
        }
        if let Some(reports) = reports_of(simulation) {
            keep(&mut self.reports, reports);
        }
        if let Some(places) = safe_places_of(simulation) {
            keep(&mut self.safe_places, places);
        }
    }
}

/// What the clock on the wall says, in seconds since the start of 1970.
fn unix_s() -> u64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    since.map_or(0, |since| since.as_secs())
}

/// How long a shared session goes on, and what is said of how fast it was.
struct Lasts {
    /// For so many frames, or until it is stopped.
    frames: Option<u64>,
    /// Say how long the parts of the ticks took when it stops.
    timings: bool,
    /// Write a line for every minute to this file.
    soak: Option<String>,
}

/// Serves a shared session to whoever comes in by `net` for as long as `lasts` says.
fn host(
    earth: &EarthOptions,
    tiles: &str,
    net: Box<dyn NetPort>,
    name: &str,
    lasts: Lasts,
    way_in: Option<String>,
    lists: Lists,
) -> Result<(), String> {
    let mut earth = earth.clone();
    let world = lists.world.clone();
    if let Some(folder) = &world {
        let words = earth
            .set_kept_world(&mut FileStorage::read_only(folder))
            .map_err(|problem| format!("--world: {}: {problem}", folder.display()))?;
        let _ = writeln!(std::io::stdout(), "{words}");
    }
    let mut adapters = headless(tiles);
    let mut measured = None;
    if lasts.timings || lasts.soak.is_some() {
        let telemetry = TimedTelemetry::new(adapters.telemetry);
        measured = telemetry.timings();
        adapters.telemetry = Box::new(telemetry);
    }
    let mut simulation = dedicated_earth(adapters, net, &earth, name)?;
    if let Some(folder) = &world {
        let store = Box::new(FileStorage::new(folder));
        keep_saves(&mut simulation, store, WORLD_SAVED_EVERY_S);
    }
    let invitation = world.map(|folder| folder.join(INVITATION_FILE));
    lists.give(&mut simulation);
    if let Some(way_in) = &way_in {
        invite_as_before(&mut simulation, way_in, invitation.as_deref());
    }
    let stop = StopAsked::listen()?;
    // Lines typed at the server, read on a thread of their own so that
    // waiting for one never holds the world up.
    let (typed, console) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::stdin().lines() {
            let Ok(line) = line else {
                break;
            };
            if typed.send(line).is_err() {
                break;
            }
        }
    });
    let mut host = PacedHost::new(earth.tick_rate_hz);
    if let Some(frames) = lasts.frames {
        host = host.with_max_frames(frames);
    }
    let minutes = (lasts.soak.as_ref().zip(measured.as_ref()))
        .map(|(path, all)| MinuteLog::begin(path, vec![all.clone()]).with_parts());
    let handler = ServerLoop {
        minutes,
        simulation,
        since_report_seconds: 0.0,
        console: Some(console),
        carrying: Vec::new(),
        lists,
        way_in,
        invitation,
        stop,
    };
    let ended = Box::new(host).run(Box::new(handler));
    if let Some(measured) = measured.filter(|_| lasts.timings) {
        print_timings(&measured, "the server");
    }
    ended.map_err(|problem| problem.to_string())
}

/// Runs the experiment that is asked for, or says how to ask for one.
fn experiment_or_usage(arguments: &[String]) -> ExitCode {
    let (problem, code) = match experiment::asked(arguments) {
        Ok(asked) => match experiment::run(&asked) {
            Ok(()) => return ExitCode::SUCCESS,
            Err(problem) => (problem, 1),
        },
        Err(problem) => (format!("{problem}\n{}", experiment::USAGE), 2),
    };
    let _ = writeln!(std::io::stderr(), "{problem}");
    ExitCode::from(code)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.iter().any(|argument| argument == "--experiment") {
        return experiment_or_usage(&arguments);
    }
    let done = match mode(&arguments) {
        Ok(Mode::ListExperiments) => {
            experiment::list();
            Ok(())
        }
        Ok(Mode::Scene { frames }) => scene(frames),
        Ok(Mode::Replay {
            file,
            tiles,
            physics,
        }) => replay(&file, &tiles, physics),
        Ok(Mode::Attempt {
            earth,
            tiles,
            record,
            ending: None,
            ..
        }) => attempt(&earth, &tiles, record),
        Ok(Mode::Attempt {
            earth,
            tiles,
            ending: Some(ending),
            players,
            ..
        }) if players > 1 => attempt_together(&earth, &tiles, &ending, players),
        Ok(Mode::Attempt {
            earth,
            tiles,
            record,
            ending: Some(ending),
            ..
        }) => attempt_ending(&earth, &tiles, &ending, record),
        Ok(Mode::ListRules) => {
            let _ = write!(std::io::stdout(), "{}", every_rule());
            Ok(())
        }
        Ok(Mode::CheckMod { file }) => look_at_mod(&file),
        Ok(Mode::Day {
            earth,
            tiles,
            speed,
        }) => day(&earth, &tiles, speed),
        Ok(Mode::Host {
            earth,
            tiles,
            listen,
            name,
            frames,
            lag_ms,
            encryption,
            private,
            timings,
            soak,
            world,
            files,
        }) => Lists::open(world, *files).and_then(|lists| {
            let doors = open_doors(&listen, lag_ms / 1000.0, &encryption)?;
            let words = &doors.words;
            let _ = writeln!(
                std::io::stdout(),
                "earth-server \"{name}\" listening on {words}; {} ticks a second",
                earth.tick_rate_hz
            );
            let way_in = private.then_some(doors.way_in);
            let lasts = Lasts {
                frames,
                timings,
                soak,
            };
            host(&earth, &tiles, doors.net, &name, lasts, way_in, lists)
        }),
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
    fn an_attempt_is_read() {
        assert_eq!(
            read(&["--check-mod", "a.mod"]),
            Ok(Mode::CheckMod {
                file: "a.mod".to_owned()
            })
        );
        assert!(look_at_mod("surveyor").is_ok() && look_at_mod("/no/such.mod").is_err());
        assert!(read(&["--mod", "/no/such.mod"]).is_err());
        let Ok(Mode::Attempt { earth, record, .. }) =
            read(&["--attempt", "pier-slalom", "--record", "a.owrp"])
        else {
            panic!("not an attempt");
        };
        assert_eq!(earth.scenario.id, "pier-slalom");
        assert_eq!(record.as_deref(), Some("a.owrp"));
        assert!(read(&["--attempt", "no-such-scenario"]).is_err());
        assert!(read(&["--attempt", "storm-run"]).is_err());
        assert!(read(&["--attempt", "storm-run", "--play", "street"]).is_ok());
        assert!(read(&["--attempt", "pier-slalom", "--replay", "a.owrp"]).is_err());
        assert!(read(&["--record", "a.owrp"]).is_err());
        let Ok(Mode::Attempt { ending, .. }) =
            read(&["--attempt", "ring-in-the-sand", "--ending", "returned"])
        else {
            panic!("not an attempt at an ending");
        };
        assert_eq!(ending.as_deref(), Some("returned"));
        assert!(read(&["--attempt", "ring-in-the-sand"]).is_err());
        assert!(read(&["--attempt", "pier-slalom", "--ending", "returned"]).is_err());
        assert!(read(&["--ending", "returned"]).is_err());
        let eight = [
            "--attempt",
            "after-the-shaking",
            "--ending",
            "stayed",
            "--players",
        ];
        let asked = |players| read(&[&eight[..], &[players]].concat());
        let Ok(Mode::Attempt { players, .. }) = asked("8") else {
            panic!("not an attempt by eight");
        };
        assert_eq!(players, 8);
        assert!(asked("9").is_err());
        assert!(read(&["--players", "2"]).is_err());
    }

    #[test]
    fn a_replay_that_differs_is_a_fault_only_on_the_same_build() {
        let mut outcome = SessionReplay {
            finished: true,
            compared: 10,
            marks: 100,
            ..SessionReplay::default()
        };
        assert!(replay_verdict(&outcome).unwrap().contains("matched"));
        outcome.first_difference = Some((60, 1, 2));
        assert!(replay_verdict(&outcome).is_err());
        outcome.recorded_with.build = "another".to_owned();
        assert!(replay_verdict(&outcome).unwrap().contains("kept to"));
        outcome.astray = 50;
        assert!(replay_verdict(&outcome).is_err());
    }

    #[test]
    fn a_replay_and_a_day_are_read() {
        assert_eq!(
            read(&["--replay", "run.owrp", "--tiles", "/srv/tiles"]),
            Ok(Mode::Replay {
                file: "run.owrp".to_owned(),
                tiles: "/srv/tiles".to_owned(),
                physics: None,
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
    fn a_shared_session_is_read_and_needs_a_start() {
        let Ok(Mode::Host {
            earth,
            listen,
            name,
            frames,
            lag_ms,
            files,
            ..
        }) = read(&[
            "--listen",
            "0.0.0.0:7777",
            "--play",
            "beach",
            "--name",
            "The bay",
            "--frames",
            "600",
            "--lag-ms",
            "150",
            "--bans",
            "bans.txt",
            "--moderators",
            "moderators.txt",
            "--challenges",
            "challenges.txt",
            "--places",
            "places.txt",
            "--reports",
            "reports.txt",
            "--safe-places",
            "safe.txt",
            "--steps",
            "30",
            "--rule",
            "session.max_players=8",
        ])
        else {
            panic!("a shared session was not read");
        };
        assert_eq!(
            (listen.as_str(), name.as_str()),
            ("0.0.0.0:7777", "The bay")
        );
        assert_eq!((frames, lag_ms), (Some(600), 150.0));
        assert_eq!(earth.tick_rate_hz, 30.0);
        assert!(read(&["--steps", "30"]).is_err());
        assert!(read(&["--listen", "a", "--play", "beach", "--steps", "45"]).is_err());
        let named = |file: &str| Some(file.to_owned());
        assert_eq!(
            files,
            Box::new(Files {
                bans: named("bans.txt"),
                moderators: named("moderators.txt"),
                challenges: named("challenges.txt"),
                places: named("places.txt"),
                reports: named("reports.txt"),
                safe_places: named("safe.txt"),
            })
        );
        for (option, ..) in Files::default().all() {
            assert!(read(&[option, "list.txt"]).is_err(), "{option}");
        }
        assert!(read(&["--world", "bay"]).is_err());
        assert!(read(&["--private"]).is_err());
        assert!(read(&["--timings"]).is_err());
        assert!(read(&["--soak-file", "a"]).is_err());
        assert_eq!(earth.rules.get("session.invited_only"), None);
        let Ok(Mode::Host {
            earth: among_friends,
            private: true,
            ..
        }) = read(&["--listen", "0.0.0.0:7777", "--play", "beach", "--private"])
        else {
            panic!("a private session was not read");
        };
        assert_eq!(among_friends.rules.get("session.invited_only"), Some(1.0));
        let hosting = |more: &[&str]| {
            let given = ["--listen", "0.0.0.0:7777", "--play", "beach"];
            read(&[&given, more].concat()).map(|mode| match mode {
                Mode::Host { encryption, .. } => encryption,
                other => panic!("read as {other:?}"),
            })
        };
        assert_eq!(hosting(&[]), Ok(Encryption::Plain));
        assert_eq!(hosting(&["--encrypt"]), Ok(Encryption::Made));
        assert_eq!(
            hosting(&["--certificate", "a.pem", "--key", "a.key"]),
            Ok(Encryption::Files {
                certificate: "a.pem".to_owned(),
                key: "a.key".to_owned()
            })
        );
        assert!(hosting(&["--certificate", "a.pem"]).is_err());
        assert!(hosting(&["--encrypt", "--key", "a.key"]).is_err());
        assert!(read(&["--encrypt"]).is_err());
        // Nobody is sent on from an encrypted server to one that is not.
        let beside = |address: &str| {
            hosting(&[
                "--encrypt",
                "--area",
                "34.0,-118.6,34.1,-118.5",
                "--server-key",
                "42",
                "--neighbour",
                &format!("East={address}=34.0,-118.5,34.1,-118.4"),
            ])
        };
        assert!(beside("ws://east.example:7778").is_err());
        let hash = "ab".repeat(32);
        assert!(beside(&format!("https://east.example:7778/#sha256={hash}")).is_ok());
        assert!(earth.play.is_some());
        assert_eq!(earth.rules.get("session.max_players"), Some(8.0));
        assert!(read(&["--listen", "0.0.0.0:7777"]).is_err());
        assert!(read(&["--listen", "a", "--play", "beach", "--day", "street"]).is_err());
        assert!(read(&["--listen", "a", "--play", "beach", "--lag-ms", "-1"]).is_err());
    }

    #[test]
    fn a_kept_world_keeps_its_lists_unless_other_files_are_named() {
        let folder = std::env::temp_dir().join(format!("earth-world-{}", std::process::id()));
        let world = folder.join("bay").to_string_lossy().into_owned();
        let named = folder.join("mine.txt").to_string_lossy().into_owned();
        let files = Files {
            moderators: Some(named.clone()),
            ..Files::default()
        };
        let mut lists = Lists::open(Some(world.clone()), files).unwrap();
        let bans = BanList::parse("beef Bo\n").unwrap();
        keep(&mut lists.bans, &bans);
        let mut moderators = ModeratorList::default();
        moderators.appoint(0xcafe, "Cy");
        keep(&mut lists.moderators, &moderators);
        assert!(Path::new(&world).join(BANS_FILE).exists());
        assert!(Path::new(&named).exists());
        let again = Lists::open(Some(world), Files::default()).unwrap();
        assert_eq!(again.bans.unwrap().list(), &bans);
        assert_eq!(again.moderators.unwrap().list(), &ModeratorList::default());
        // Without a world nothing is kept that was not asked for.
        assert!(Lists::open(None, Files::default()).unwrap().bans.is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn lines_typed_at_the_server_are_understood() {
        assert_eq!(
            console_request("kick Ada 2\n"),
            Some(AdminRequest::Kick("Ada 2".to_owned()))
        );
        assert_eq!(console_request(" reports "), Some(AdminRequest::Reports));
        assert_eq!(
            console_request("settle 3"),
            Some(AdminRequest::Settle("3".to_owned()))
        );
        assert_eq!(
            console_request("safe 34 -118.5 50 The square"),
            Some(AdminRequest::MakeSafe("34 -118.5 50 The square".to_owned()))
        );
        assert_eq!(
            console_request("ban Bo"),
            Some(AdminRequest::Ban("Bo".to_owned()))
        );
        assert_eq!(
            console_request("unban Bo"),
            Some(AdminRequest::Unban("Bo".to_owned()))
        );
        assert_eq!(
            console_request("say Closing soon."),
            Some(AdminRequest::Say("Closing soon.".to_owned()))
        );
        assert_eq!(
            console_request("moderator Bo"),
            Some(AdminRequest::Appoint("Bo".to_owned()))
        );
        assert_eq!(
            console_request("dismiss Bo"),
            Some(AdminRequest::Dismiss("Bo".to_owned()))
        );
        assert_eq!(console_request("kick"), None);
        assert_eq!(console_request("dance now"), None);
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
