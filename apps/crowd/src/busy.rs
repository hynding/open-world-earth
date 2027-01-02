//! Hours of a busy server: players who try everything, come and go, lose their way in and find
//! it again, while things happen round them.
//!
//! Each minute is one line of a log that `earth-speed soak` reads, and whatever should not be
//! is written down as soon as it is seen: players who were put out, who hold something other
//! than the server believes, who were told something other than everybody else, who have been
//! at one thing for too long or are where nobody can be.

use crate::connect;
use crate::curious::{Curious, Knows, words_of};
use ow_geo::Geodetic;
use ow_math::{DVec3, SeededRng};
use ow_port_platform::{FrameControl, FrameHandler};
use ow_runtime::LightPlayer;
use ow_session::{MessageKind, NetId, PlayerActivity};
use std::collections::BTreeMap;
use std::io::Write;

/// The number of the device of the first player who comes only once; others follow it.
const ONCE_TOKEN: u64 = 0x0d00_0000;
/// How long a player is away before they come again, in seconds.
const AWAY_S: (f64, f64) = (1.0, 20.0);
/// How long it is until whoever was put out or found no server tries again, in seconds.
const TRIES_AGAIN_S: f64 = 2.0;
/// The share of those who leave without a word, as when a line is cut.
const LEAVES_SILENTLY: f64 = 0.3;
/// The share of those who come and were never there before.
const IS_NEW: f64 = 0.2;
/// How often players are held against each other, in seconds.
const COMPARED_EVERY_S: f64 = 5.0;
/// How many times in a row somebody has to have been told something else for it to count.
const DIFFERS_IN_A_ROW: u32 = 4;
/// How long a player is in the world before they are held against others, in seconds.
const KNOWS_ALL_AFTER_S: f64 = 20.0;
/// How far apart two players may have been told that one thing is, in metres, and how lately
/// both must have heard of it, in ticks.
const APART_MOST_M: f64 = 25.0;
/// How long somebody may be at one thing though they try to leave it, in seconds.
const AT_IT_MOST_S: f64 = 400.0;
/// The heights between which a player can be, in metres.
const HEIGHTS_M: (f64, f64) = (-400.0, 9_000.0);
/// How many players meet when some do.
const MEET_MOST: usize = 12;
/// How many seconds of those gather somewhere else next.
const MEETS_FOR_S: f64 = 240.0;
/// The most different words kept of what players were offered.
const WORDS_MOST: usize = 4_000;
/// A minute of the log, in seconds.
const MINUTE_S: f64 = 60.0;

/// What is asked for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Wanted {
    pub(crate) address: String,
    pub(crate) players: usize,
    pub(crate) hours: f64,
    /// How long players stay, in seconds, give or take half of it; 0 for until the end.
    pub(crate) stay_s: f64,
    /// The time between one thing happening and the next, in seconds; 0 for nothing.
    pub(crate) happens_s: f64,
    pub(crate) log: String,
    pub(crate) places: Vec<(f64, f64)>,
    /// What happens near somebody now and then: the lines a moderator would type for each.
    pub(crate) happenings: Vec<Vec<String>>,
    pub(crate) first_token: u64,
}

/// One player and their place in the crowd.
struct Seat {
    name: String,
    token: u64,
    player: Option<(LightPlayer, Curious)>,
    /// When they came or come, and when they leave, in seconds.
    comes_s: f64,
    leaves_s: f64,
    /// Since when they have been at the same thing, and whether that was told.
    at_it: (PlayerActivity, f64, bool),
    /// How often in a row they had been told something else than others, by what.
    differs: BTreeMap<MessageKind, u32>,
    is_lost: bool,
}

/// What was counted since the last line of the log.
#[derive(Default)]
struct Minute {
    joined: u32,
    left: u32,
    lost: u32,
    came_in_most_s: f64,
    silence_most_s: f64,
    bytes: u64,
    seconds: f64,
    same: u64,
    different: u64,
    told_otherwise: u32,
    shown_otherwise: u32,
}

/// The whole crowd over hours.
pub(crate) struct Busy {
    wanted: Wanted,
    seats: Vec<Seat>,
    dice: SeededRng,
    now_s: f64,
    compared_s: f64,
    happened_s: f64,
    came_once: u64,
    minutes: u32,
    minute: Minute,
    /// The newest tick of the server when the last line was written, and when that was.
    ticks: Option<(u64, f64)>,
    /// What players were offered, did and were answered, and how often.
    words: BTreeMap<String, u64>,
    /// Things shown to two players in two places the last time it was looked.
    apart: Vec<NetId>,
}

fn tell(now_s: f64, words: &str) {
    let _ = writeln!(std::io::stdout(), "{:>7.1} min  {words}", now_s / MINUTE_S);
}

impl Busy {
    pub(crate) fn new(wanted: Wanted) -> Result<Self, String> {
        std::fs::write(&wanted.log, ow_speed::SoakLog::HEAD_LINE)
            .map_err(|error| format!("{}: {error}", wanted.log))?;
        let seats = (0..wanted.players).map(|index| Seat {
            name: format!("Guest {}", index + 1),
            token: wanted.first_token + index as u64,
            player: None,
            comes_s: index as f64 * 0.3,
            leaves_s: f64::INFINITY,
            at_it: (PlayerActivity::Waiting, 0.0, false),
            differs: BTreeMap::new(),
            is_lost: false,
        });
        Ok(Self {
            seats: seats.collect(),
            dice: SeededRng::new(wanted.first_token),
            wanted,
            now_s: 0.0,
            compared_s: 0.0,
            happened_s: 0.0,
            came_once: 0,
            minutes: 0,
            minute: Minute::default(),
            ticks: None,
            words: BTreeMap::new(),
            apart: Vec::new(),
        })
    }

    fn come_and_go(&mut self) {
        for index in 0..self.seats.len() {
            let now_s = self.now_s;
            let Some(seat) = self.seats.get_mut(index) else {
                continue;
            };
            let why = (seat.player.as_ref())
                .and_then(|(player, _)| player.ended())
                .map(str::to_owned);
            if let Some(why) = why {
                // Trying again and again at a server that is away is being lost once.
                if !seat.is_lost {
                    self.minute.lost += 1;
                    tell(now_s, &format!("{} was lost: {why}", seat.name));
                }
                seat.is_lost = true;
                seat.player = None;
                seat.comes_s = now_s + TRIES_AGAIN_S;
            }
            if seat.player.is_some() {
                if now_s >= seat.leaves_s {
                    if let Some((mut player, _)) = seat.player.take()
                        && !self.dice.chance(LEAVES_SILENTLY)
                    {
                        player.leave();
                    }
                    self.minute.left += 1;
                    seat.comes_s = now_s + self.dice.range(AWAY_S.0, AWAY_S.1);
                    if self.dice.chance(IS_NEW) {
                        // The place is taken by somebody who was never there.
                        self.came_once += 1;
                        seat.token = ONCE_TOKEN + self.came_once;
                        seat.name = format!("Passer {}", self.came_once);
                    }
                }
                continue;
            }
            if now_s < seat.comes_s {
                continue;
            }
            match connect(&self.wanted.address) {
                Ok(net) => {
                    let player = LightPlayer::new(net, &seat.name, seat.token);
                    let mind = Curious::new(seat.token.wrapping_add((now_s * 7.0) as u64));
                    seat.player = Some((player, mind));
                    seat.comes_s = now_s;
                    seat.leaves_s = if self.wanted.stay_s > 0.0 {
                        now_s + self.wanted.stay_s * self.dice.range(0.1, 1.9)
                    } else {
                        f64::INFINITY
                    };
                    seat.at_it = (PlayerActivity::Waiting, now_s, false);
                    seat.differs.clear();
                    self.minute.joined += 1;
                }
                Err(why) => {
                    if !seat.is_lost {
                        self.minute.lost += 1;
                        tell(now_s, &format!("{} finds no server: {why}", seat.name));
                    }
                    seat.is_lost = true;
                    seat.comes_s = now_s + TRIES_AGAIN_S;
                }
            }
        }
    }

    fn act(&mut self, elapsed_s: f64) {
        let names: Vec<String> = self.seats.iter().map(|seat| seat.name.clone()).collect();
        // Every so often some of them go to the same place, and do there what they do.
        let round = (self.now_s / MEETS_FOR_S) as usize;
        let place = self
            .wanted
            .places
            .get(round * 7 % self.wanted.places.len().max(1));
        for (index, seat) in self.seats.iter_mut().enumerate() {
            let Some((player, mind)) = &mut seat.player else {
                continue;
            };
            player.frame(elapsed_s);
            if player.in_world_s().is_some() && seat.is_lost {
                seat.is_lost = false;
                tell(self.now_s, &format!("{} is back", seat.name));
            }
            let knows = Knows {
                places: &self.wanted.places,
                meet_at: place.copied().filter(|_| index < MEET_MOST),
                names: &names,
                may_order: seat.token < ONCE_TOKEN,
            };
            mind.act(player, elapsed_s, &knows);
        }
    }

    /// Notes what one player is at, and says so if it is for too long or nowhere.
    fn watch(&mut self) {
        let now_s = self.now_s;
        for seat in &mut self.seats {
            let Some((player, _)) = &mut seat.player else {
                continue;
            };
            let answers = player.take_answers();
            let Some(status) = player.status() else {
                if now_s - seat.comes_s > AT_IT_MOST_S && !seat.at_it.2 {
                    seat.at_it.2 = true;
                    tell(now_s, &format!("{} waits to be let in", seat.name));
                }
                continue;
            };
            let mut note = |kind: &str, words: &str| {
                let key = format!("{kind}\t{words}");
                if self.words.len() < WORDS_MOST || self.words.contains_key(&key) {
                    *self.words.entry(key).or_default() += 1;
                }
            };
            for answer in answers {
                note("answer", &answer);
            }
            if status.activity != seat.at_it.0 {
                note("activity", status.activity.words());
                seat.at_it = (status.activity, now_s, false);
            }
            if !status.prompt.is_empty() {
                note("prompt", &status.prompt);
            }
            if let Some(heading) = status.panel.first() {
                note("panel", heading);
            }
            let on_foot = status.activity == PlayerActivity::OnFoot;
            if !on_foot && !seat.at_it.2 && now_s - seat.at_it.1 > AT_IT_MOST_S {
                seat.at_it.2 = true;
                let words = words_of(status);
                let minutes = AT_IT_MOST_S / MINUTE_S;
                tell(
                    now_s,
                    &format!(
                        "{} does not get out of it for {minutes:.0} min: {words}",
                        seat.name
                    ),
                );
            }
            let at = status
                .follow
                .and_then(|own| player.view().newest_place(own));
            if let Some(at) = at {
                let place = Geodetic::from_ecef(at);
                if !at.length().is_finite()
                    || place.height_m < HEIGHTS_M.0
                    || place.height_m > HEIGHTS_M.1
                {
                    note("nowhere", &words_of(status));
                    if !seat.at_it.2 {
                        seat.at_it.2 = true;
                        tell(
                            now_s,
                            &format!(
                                "{} is {:.0} m high: {}",
                                seat.name,
                                place.height_m,
                                words_of(status)
                            ),
                        );
                    }
                }
            }
        }
    }

    /// Holds the players against each other: what each was told of what is the same for all,
    /// and where each was told that one thing is.
    fn compare(&mut self) {
        let now_s = self.now_s;
        let knows_all = |seat: &&mut Seat| now_s - seat.comes_s > KNOWS_ALL_AFTER_S;
        let mut told: Vec<(&mut Seat, BTreeMap<MessageKind, u64>)> = Vec::new();
        for seat in self.seats.iter_mut().filter(knows_all) {
            let player = seat.player.as_ref().map(|(player, _)| player);
            if let Some(player) = player.filter(|player| player.status().is_some()) {
                let of_it = player.told();
                told.push((seat, of_it));
            }
        }
        let mut tallies: BTreeMap<MessageKind, BTreeMap<u64, usize>> = BTreeMap::new();
        for (kind, number) in told.iter().flat_map(|(_, told)| told) {
            let tally = tallies.entry(*kind).or_default();
            *tally.entry(*number).or_default() += 1;
        }
        for (seat, told) in told {
            for (kind, tally) in &tallies {
                let most = tally.iter().max_by_key(|(_, count)| **count);
                let row = seat.differs.entry(*kind).or_default();
                if most.map(|(number, _)| number) == told.get(kind) {
                    *row = 0;
                    continue;
                }
                *row += 1;
                if *row == DIFFERS_IN_A_ROW {
                    self.minute.told_otherwise += 1;
                    let others = most.map_or(0, |(_, count)| *count);
                    let name = &seat.name;
                    tell(
                        now_s,
                        &format!("{name} was told something else of {kind:?} than {others} others"),
                    );
                }
            }
        }
        self.compare_shown();
    }

    fn compare_shown(&mut self) {
        let mut shown: BTreeMap<NetId, (DVec3, u64, &str)> = BTreeMap::new();
        let mut apart = Vec::new();
        for seat in &self.seats {
            let Some((player, _)) = &seat.player else {
                continue;
            };
            let hz = player.view().tick_hz();
            for (id, at, tick, _) in player.view().newest() {
                let (other, other_tick, whom) = *shown.entry(id).or_insert((at, tick, &seat.name));
                // What goes fast and was heard of at two moments is in two places.
                let between_s = tick.abs_diff(other_tick) as f64 / hz.max(1.0);
                if between_s < 0.5 && other.distance(at) > APART_MOST_M {
                    if self.apart.contains(&id) && !apart.contains(&id) {
                        self.minute.shown_otherwise += 1;
                        let metres = other.distance(at);
                        tell(
                            self.now_s,
                            &format!(
                                "{} and {whom} were told of {} in places {metres:.0} m apart",
                                seat.name, id.0
                            ),
                        );
                    }
                    apart.push(id);
                }
            }
        }
        self.apart = apart;
    }

    /// Has something happen near somebody.
    fn happen(&mut self) {
        let happenings = &self.wanted.happenings;
        let Some(lines) = happenings.get(self.dice.index(happenings.len().max(1))) else {
            return;
        };
        let whose = self.dice.index(self.seats.len().max(1));
        if let Some((player, _)) = self
            .seats
            .get_mut(whose)
            .and_then(|seat| seat.player.as_mut())
        {
            for line in lines {
                player.order(line);
            }
        }
    }

    fn end_minute(&mut self) {
        self.minutes += 1;
        let mut in_world = 0;
        let mut newest = 0;
        let mut hz = 0.0_f64;
        for seat in &mut self.seats {
            let Some((player, _)) = &mut seat.player else {
                continue;
            };
            if let Some(in_world_s) = player.in_world_s() {
                in_world += 1;
                if self.now_s - seat.comes_s - in_world_s < 1.5 * MINUTE_S {
                    self.minute.came_in_most_s = self.minute.came_in_most_s.max(in_world_s);
                }
            }
            let seen = player.measures();
            self.minute.silence_most_s = self.minute.silence_most_s.max(seen.longest_silence_s);
            self.minute.bytes += seen.bytes;
            self.minute.seconds += seen.seconds;
            self.minute.same += seen.agreement.same;
            self.minute.different += seen.agreement.different;
            hz = hz.max(player.view().tick_hz());
            newest = newest.max(player.view().newest_tick());
            player.count_anew();
        }
        // A server that was started again counts from nothing.
        let ticks_s = (self.ticks).map_or(0.0, |(tick, at_s)| {
            newest.saturating_sub(tick) as f64 / (self.now_s - at_s).max(0.001)
        });
        self.ticks = Some((newest, self.now_s));
        let minute = std::mem::take(&mut self.minute);
        let compared = (minute.same + minute.different).max(1) as f64;
        let values = [
            ("crowd.in_world", f64::from(in_world)),
            ("crowd.ticks_s", ticks_s),
            ("crowd.ticks_meant_s", hz),
            (
                "crowd.kB_s",
                minute.bytes as f64 / 1_000.0 / minute.seconds.max(0.001),
            ),
            ("crowd.silence_most_ms", minute.silence_most_s * 1_000.0),
            ("crowd.came_in_most_s", minute.came_in_most_s),
            ("crowd.joined", f64::from(minute.joined)),
            ("crowd.left", f64::from(minute.left)),
            ("crowd.lost", f64::from(minute.lost)),
            ("crowd.differs_share", minute.different as f64 / compared),
            ("crowd.told_otherwise", f64::from(minute.told_otherwise)),
            ("crowd.shown_otherwise", f64::from(minute.shown_otherwise)),
        ];
        let line = ow_speed::SoakMinute {
            minute: self.minutes,
            values: values
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect(),
        }
        .line();
        let file = std::fs::OpenOptions::new()
            .append(true)
            .open(&self.wanted.log);
        if let Err(error) = file.and_then(|mut file| file.write_all(line.as_bytes())) {
            tell(self.now_s, &format!("{}: {error}", self.wanted.log));
        }
        let words = self
            .words
            .iter()
            .map(|(words, count)| format!("{count}\t{words}\n"));
        let _ = std::fs::write(
            format!("{}.seen", self.wanted.log),
            words.collect::<String>(),
        );
    }
}

impl FrameHandler for Busy {
    fn frame(&mut self, elapsed_s: f64) -> FrameControl {
        self.now_s += elapsed_s;
        self.come_and_go();
        self.act(elapsed_s);
        if self.now_s - self.compared_s >= COMPARED_EVERY_S {
            self.compared_s = self.now_s;
            self.watch();
            self.compare();
        }
        if self.wanted.happens_s > 0.0 && self.now_s - self.happened_s >= self.wanted.happens_s {
            self.happened_s = self.now_s;
            self.happen();
        }
        if self.now_s >= f64::from(self.minutes + 1) * MINUTE_S {
            self.end_minute();
        }
        if self.now_s >= self.wanted.hours * 3_600.0 {
            return FrameControl::Exit;
        }
        FrameControl::Continue
    }
}

/// What may happen, from a file with the lines for one thing on each line, a semicolon between
/// one and the next.
pub(crate) fn read_happenings(path: &str) -> Result<Vec<Vec<String>>, String> {
    let text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let lines = text.lines().map(str::trim);
    let happenings = lines
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| line.split(';').map(|one| one.trim().to_owned()).collect());
    Ok(happenings.collect())
}

/// Reads places, one a line as latitude and longitude in degrees with a comma between.
pub(crate) fn read_places(file: &str) -> Result<Vec<(f64, f64)>, String> {
    let text = std::fs::read_to_string(file).map_err(|error| format!("{file}: {error}"))?;
    let lines = text.lines().enumerate();
    lines
        .filter(|(_, line)| !line.trim().is_empty() && !line.starts_with('#'))
        .map(|(number, line)| {
            let (latitude, longitude) = line.split_once(',').ok_or_else(|| {
                format!("{file}, line {}: LATITUDE,LONGITUDE is wanted", number + 1)
            })?;
            let degrees = |text: &str| {
                let number = text.trim().parse::<f64>();
                number.map_err(|_| format!("{file}: {text} is no number"))
            };
            Ok((degrees(latitude)?, degrees(longitude)?))
        })
        .collect()
}
