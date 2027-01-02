//! Players without screens, to try a server with a large group.
//!
//! `earth-crowd ADDRESS --players N` has N players join a server on this machine, walk, run,
//! drive and fly about for a while, and says what each of them was sent and how evenly.
//!
//! `earth-crowd --spread FOLDER --players N` writes a world for `earth-server --world FOLDER`
//! in which the same players were last seen all over the map, so that the next group to join
//! is not all in one street.
//!
//! `earth-crowd ADDRESS --hours H --log FILE` has them come and go for hours and try whatever
//! the server offers, while things happen round them. Each minute is a line of the log, which
//! `earth-speed soak` reads.

mod busy;
mod curious;
mod doings;
mod report;
mod spread;

use doings::{Doing, Mind};
use earth_composition::NetPort;
use earth_net_tungstenite::WsClient;
use earth_net_udp::{UdpClient, Weather};
use earth_platform_native::PacedHost;
use ow_port_platform::{FrameControl, FrameHandler, HostPort};
use ow_runtime::LightPlayer;
use std::io::Write;
use std::net::ToSocketAddrs;
use std::process::ExitCode;
use std::sync::{Arc, Mutex, PoisonError};

/// How many times a second each player acts.
const FRAMES_PER_SECOND: f64 = 60.0;
/// The number of the first player's device; the next has the one above it.
const FIRST_TOKEN: u64 = 0x0c20_3d00;
/// How long the players are in the world before anything is counted, in seconds.
const SETTLES_S: f64 = 10.0;
/// How long everyone may take to come in, in seconds.
const COME_IN_WITHIN_S: f64 = 90.0;
/// The time between one player coming in and the next, in seconds.
const COME_IN_EVERY_S: f64 = 0.15;
/// How to call the program.
const USAGE: &str = "\
usage: earth-crowd ADDRESS [--players N] [--seconds S] [--doing LIST]
       earth-crowd ADDRESS --hours H --log FILE [--players N] [--stay S]
                   [--happens S] [--places FILE] [--happenings FILE]
       earth-crowd --spread FOLDER [--players N]
  ADDRESS          a server on this machine, ws://127.0.0.1:PORT or
                   udp://127.0.0.1:PORT. No other machine is tried
  --players N      how many players come in (32)
  --seconds S      how long they are measured for (30)
  --doing LIST     what they do, in turn: walk, run, drive, fly, stand
                   (walk,drive,run,fly)
  --every S        the time between one coming in and the next (0.15)
  --spread FOLDER  write a world for earth-server --world FOLDER in which these
                   players are spread over the map, each with a car at hand, and
                   may do there what moderators may
  --hours H        have them try everything there is for so many hours
  --log FILE       where a line is written for each minute of that
  --stay S         how long each stays before they leave and come again, give or
                   take (600); 0 for until the end
  --happens S      the time between one thing happening near somebody, such as a
                   fire or a falling bridge, and the next (20); 0 for nothing
  --places FILE    places they go to, LATITUDE,LONGITUDE a line
                   (ci/busy-places.txt)
  --happenings FILE
                   what may happen: on each line what a moderator would type for
                   it, with semicolons between (ci/busy-happenings.txt)";

/// What the command line asked for.
#[derive(Debug, Clone, PartialEq)]
struct Wanted {
    address: Option<String>,
    spread: Option<String>,
    players: usize,
    seconds: f64,
    doing: Vec<Doing>,
    every_s: f64,
    hours: Option<f64>,
    stay_s: f64,
    happens_s: f64,
    log: Option<String>,
    places: String,
    happenings: String,
}

fn read(arguments: &[String]) -> Result<Wanted, String> {
    let mut wanted = Wanted {
        address: None,
        spread: None,
        players: 32,
        seconds: 30.0,
        doing: vec![Doing::Walk, Doing::Drive, Doing::Run, Doing::Fly],
        every_s: COME_IN_EVERY_S,
        hours: None,
        stay_s: 600.0,
        happens_s: 20.0,
        log: None,
        places: "ci/busy-places.txt".to_owned(),
        happenings: "ci/busy-happenings.txt".to_owned(),
    };
    let mut rest = arguments.iter();
    while let Some(option) = rest.next() {
        let mut value = || rest.next().ok_or_else(|| format!("{option} needs a value"));
        let number = |text: &String| {
            (text.parse::<f64>().ok())
                .filter(|number| number.is_finite() && *number >= 0.0)
                .ok_or_else(|| format!("{text} is not a number"))
        };
        match option.as_str() {
            "--players" => wanted.players = number(value()?)?.clamp(1.0, 1_000.0) as usize,
            "--seconds" => wanted.seconds = number(value()?)?.max(1.0),
            "--every" => wanted.every_s = number(value()?)?,
            "--hours" => wanted.hours = Some(number(value()?)?),
            "--stay" => wanted.stay_s = number(value()?)?,
            "--happens" => wanted.happens_s = number(value()?)?,
            "--log" => wanted.log = Some(value()?.clone()),
            "--places" => wanted.places.clone_from(value()?),
            "--happenings" => wanted.happenings.clone_from(value()?),
            "--spread" => wanted.spread = Some(value()?.clone()),
            "--doing" => {
                wanted.doing = (value()?.split(','))
                    .map(|word| Doing::named(word).ok_or_else(|| format!("nobody can {word}")))
                    .collect::<Result<_, _>>()?;
            }
            address if !address.starts_with('-') && wanted.address.is_none() => {
                wanted.address = Some(address.to_owned());
            }
            other => return Err(format!("{other} is not understood")),
        }
    }
    if wanted.address.is_some() == wanted.spread.is_some() {
        return Err("give the address of a server or a folder to spread players in".to_owned());
    }
    if let Some(address) = &wanted.address {
        is_here(address)?;
    }
    if wanted.hours.is_some() != (wanted.log.is_some() && wanted.address.is_some()) {
        return Err("--hours and --log go together, with the address of a server".to_owned());
    }
    Ok(wanted)
}

/// Refuses a server that is not on this machine: a crowd of made-up players is no guest.
fn is_here(address: &str) -> Result<(), String> {
    let place = address
        .strip_prefix("ws://")
        .or_else(|| address.strip_prefix("udp://"))
        .ok_or_else(|| format!("{address} does not begin with ws:// or udp://"))?
        .trim_end_matches('/');
    let mut found = place
        .to_socket_addrs()
        .map_err(|error| format!("{address}: {error}"))?;
    if found.all(|at| at.ip().is_loopback()) {
        Ok(())
    } else {
        Err(format!(
            "{address} is not on this machine, and only a server here is tried"
        ))
    }
}

fn connect(address: &str) -> Result<Box<dyn NetPort>, String> {
    if address.starts_with("udp://") {
        return Ok(Box::new(UdpClient::connect(address, Weather::CLEAR)?));
    }
    Ok(Box::new(WsClient::connect(address, 0.0)?))
}

/// Everyone, and how far they are.
struct Crowd {
    address: String,
    wanted: Wanted,
    players: Vec<(LightPlayer, Mind)>,
    now_s: f64,
    /// When everyone was in the world, and when counting began.
    all_in_s: Option<f64>,
    counting: bool,
    outcome: Arc<Mutex<Result<(), String>>>,
}

impl Crowd {
    fn step(&mut self, elapsed_s: f64) -> Result<FrameControl, String> {
        self.now_s += elapsed_s;
        let here = self.players.len();
        if here < self.wanted.players && self.now_s >= here as f64 * self.wanted.every_s {
            let net = connect(&self.address)?;
            let doing = self.wanted.doing[here % self.wanted.doing.len()];
            let name = format!("Guest {}", here + 1);
            let player = LightPlayer::new(net, &name, FIRST_TOKEN + here as u64);
            self.players.push((player, Mind::new(doing, here)));
        }
        for (player, mind) in &mut self.players {
            player.frame(elapsed_s);
            mind.act(player, elapsed_s);
        }
        let in_world = (self.players.iter())
            .filter(|(player, _)| player.in_world_s().is_some())
            .count();
        if self.all_in_s.is_none() {
            if in_world == self.wanted.players {
                self.all_in_s = Some(self.now_s);
            } else if self.now_s > COME_IN_WITHIN_S {
                let why = (self.players.iter())
                    .find_map(|(player, _)| player.ended())
                    .unwrap_or("nobody said why");
                return Err(format!(
                    "only {in_world} of {} came in within {COME_IN_WITHIN_S} s: {why}",
                    self.wanted.players
                ));
            }
        }
        let Some(all_in_s) = self.all_in_s else {
            return Ok(FrameControl::Continue);
        };
        if !self.counting && self.now_s > all_in_s + SETTLES_S {
            self.counting = true;
            for (player, _) in &mut self.players {
                player.count_anew();
            }
        }
        if self.now_s <= all_in_s + SETTLES_S + self.wanted.seconds {
            return Ok(FrameControl::Continue);
        }
        for line in report::lines(&self.players, all_in_s) {
            let _ = writeln!(std::io::stdout(), "{line}");
        }
        report::verdict(&self.players)?;
        Ok(FrameControl::Exit)
    }
}

impl FrameHandler for Crowd {
    fn frame(&mut self, elapsed_seconds: f64) -> FrameControl {
        match self.step(elapsed_seconds) {
            Ok(control) => control,
            Err(problem) => {
                *self.outcome.lock().unwrap_or_else(PoisonError::into_inner) = Err(problem);
                FrameControl::Exit
            }
        }
    }
}

fn run(wanted: Wanted) -> Result<(), String> {
    if let Some(folder) = &wanted.spread {
        let words = spread::write(folder, wanted.players, FIRST_TOKEN)?;
        let _ = writeln!(std::io::stdout(), "{words}");
        return Ok(());
    }
    if let (Some(hours), Some(log), Some(address)) = (wanted.hours, &wanted.log, &wanted.address) {
        let busy = busy::Busy::new(busy::Wanted {
            address: address.clone(),
            players: wanted.players,
            hours,
            stay_s: wanted.stay_s,
            happens_s: wanted.happens_s,
            log: log.clone(),
            places: busy::read_places(&wanted.places)?,
            happenings: busy::read_happenings(&wanted.happenings)?,
            first_token: FIRST_TOKEN,
        })?;
        return Box::new(PacedHost::new(FRAMES_PER_SECOND))
            .run(Box::new(busy))
            .map_err(|problem| problem.to_string());
    }
    let outcome = Arc::new(Mutex::new(Ok(())));
    let crowd = Crowd {
        address: wanted.address.clone().unwrap_or_default(),
        players: Vec::new(),
        now_s: 0.0,
        all_in_s: None,
        counting: false,
        outcome: Arc::clone(&outcome),
        wanted,
    };
    Box::new(PacedHost::new(FRAMES_PER_SECOND))
        .run(Box::new(crowd))
        .map_err(|problem| problem.to_string())?;
    std::mem::replace(
        &mut *outcome.lock().unwrap_or_else(PoisonError::into_inner),
        Ok(()),
    )
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let done = read(&arguments)
        .map_err(|problem| format!("{problem}\n{USAGE}"))
        .and_then(run);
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

    fn given(list: &[&str]) -> Result<Wanted, String> {
        read(&list.iter().map(|it| (*it).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn only_a_server_on_this_machine_is_tried() {
        assert!(given(&["ws://127.0.0.1:7777"]).is_ok());
        assert!(given(&["udp://127.0.0.1:7777", "--players", "64"]).is_ok());
        assert!(given(&["ws://192.0.2.7:7777"]).is_err());
        assert!(given(&["https://127.0.0.1:7777"]).is_err());
        assert!(given(&[]).is_err());
        assert!(given(&["ws://127.0.0.1:7777", "--spread", "a"]).is_err());
    }

    #[test]
    fn the_places_they_go_to_read() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../ci/busy-places.txt");
        let places = busy::read_places(file).unwrap();
        assert!(
            places
                .iter()
                .all(|at| (33.9..34.1).contains(&at.0) && at.1 < -118.4)
        );
        assert!(places.len() > 50);
    }

    #[test]
    fn what_they_do_is_read() {
        let wanted = given(&["ws://127.0.0.1:1", "--doing", "stand,drive"]).unwrap();
        assert_eq!(wanted.doing, [Doing::Stand, Doing::Drive]);
        assert!(given(&["ws://127.0.0.1:1", "--doing", "dance"]).is_err());
        assert!(given(&["ws://127.0.0.1:1", "--hours", "2", "--log", "a"]).is_ok());
        assert!(given(&["ws://127.0.0.1:1", "--hours", "2"]).is_err());
        assert!(given(&["ws://127.0.0.1:1", "--players", "many"]).is_err());
    }
}
