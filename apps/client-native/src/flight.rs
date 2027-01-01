//! Fixed flights: ways through the world that every version goes alike, so that how fast they
//! are can be compared.
//!
//! A flight is a text file, one thing to a line:
//!
//! ```text
//! # Words for whoever reads it.
//! seconds 40                          how long it takes
//! from 5                              when measuring begins; what comes before is the start
//! option time 2024-09-21T20:00Z       any option of the client's that says where and when
//! to 0 34.01,-118.50,300,90,-10       where the camera is at a second, as --view takes it
//! to 20 34.03,-118.50,300,0,-10
//! script 300:e 360:+w 1500:-w         what is pressed, as --script takes it
//! ```

use crate::options::TICKS_PER_SECOND;
use crate::script::{Stroke, parse_script};
use earth_composition::{EarthOptions, parse_view};
use ow_runtime::earth::{Tour, TourStop};

/// The longest flight, in seconds.
const LONGEST_S: f64 = 3_600.0;

/// A way through the world.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Flight {
    /// What it is called: the name of its file.
    pub(crate) name: String,
    /// How long it takes, in seconds.
    pub(crate) seconds: f64,
    /// When measuring begins, in seconds from the start.
    pub(crate) measured_from_s: f64,
    /// Where the camera goes, where nobody plays.
    stops: Vec<TourStop>,
    /// What is pressed.
    script: Vec<Stroke>,
}

impl Flight {
    /// Reads a flight, and sets in `earth` what it says of where and when.
    pub(crate) fn read(name: &str, text: &str, earth: &mut EarthOptions) -> Result<Self, String> {
        let mut flight = Self {
            name: name.to_owned(),
            seconds: 0.0,
            measured_from_s: 0.0,
            stops: Vec::new(),
            script: Vec::new(),
        };
        for (at, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            flight
                .take(word, rest.trim(), earth)
                .map_err(|problem| format!("line {}: {problem}", at + 1))?;
        }
        if !(flight.measured_from_s..=LONGEST_S).contains(&flight.seconds) || flight.seconds <= 0.0
        {
            return Err(format!(
                "a flight takes some seconds, up to {LONGEST_S}, and is measured before its end"
            ));
        }
        Ok(flight)
    }

    fn take(&mut self, word: &str, rest: &str, earth: &mut EarthOptions) -> Result<(), String> {
        let seconds = |text: &str| {
            let seconds = text.parse::<f64>().ok();
            seconds
                .filter(|seconds| (0.0..=LONGEST_S).contains(seconds))
                .ok_or_else(|| format!("{text:?} is not a number of seconds"))
        };
        match word {
            "seconds" => self.seconds = seconds(rest)?,
            "from" => self.measured_from_s = seconds(rest)?,
            "option" => {
                let (name, value) = rest.split_once(' ').unwrap_or((rest, ""));
                earth.set(name, value.trim())?;
            }
            "to" => {
                let (at, pose) = rest.split_once(' ').ok_or("to SECOND PLACE is wanted")?;
                self.stops.push(TourStop {
                    at_seconds: seconds(at)?,
                    pose: parse_view(pose)?,
                });
            }
            "script" => self.script.extend(parse_script(rest)?),
            _ => return Err(format!("{word:?} means nothing")),
        }
        Ok(())
    }

    /// Has the flight gone, again and again for `seconds`. Each round begins where the one
    /// before ended, so its stops should end where they begin. A flight counts frames of a
    /// sixtieth of a second, and the run makes `frames_per_second`.
    pub(crate) fn lay(
        &self,
        seconds: f64,
        frames_per_second: f64,
        earth: &mut EarthOptions,
    ) -> Vec<Stroke> {
        let rounds = (seconds / self.seconds).ceil().max(1.0) as u32;
        if !self.stops.is_empty() {
            let stops = (0..rounds).flat_map(|round| {
                let begins_s = f64::from(round) * self.seconds;
                self.stops.iter().map(move |stop| TourStop {
                    at_seconds: begins_s + stop.at_seconds,
                    pose: stop.pose,
                })
            });
            earth.flight = Some(Tour::new(stops.collect()));
        }
        let round_frames = self.seconds * TICKS_PER_SECOND;
        let share = frames_per_second / TICKS_PER_SECOND;
        let mut strokes: Vec<Stroke> = (0..rounds)
            .flat_map(|round| {
                self.script.iter().map(move |stroke| Stroke {
                    frame: ((f64::from(round) * round_frames + f64::from(stroke.frame)) * share)
                        .round() as u32,
                    event: stroke.event,
                })
            })
            .collect();
        strokes.sort_by_key(|stroke| stroke.frame);
        strokes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLIGHT: &str = "# Words\nseconds 10\nfrom 2\noption quality high\n\
        to 0 34.0,-118.5,300,90,-10\nto 10 34.1,-118.5,300,90,-10\nscript 60:+w 120:-w\n";

    #[test]
    fn a_flight_is_gone_once_or_for_hours() {
        let mut earth = EarthOptions::default();
        let flight = Flight::read("coast", FLIGHT, &mut earth).unwrap();
        assert_eq!((flight.seconds, flight.measured_from_s), (10.0, 2.0));
        assert_eq!(earth.tier.map(|tier| tier.name()), Some("high"));
        assert_eq!(flight.lay(10.0, 60.0, &mut earth).len(), 2);
        assert_eq!(earth.flight.as_ref().unwrap().duration_seconds(), 10.0);
        let strokes = flight.lay(25.0, 10.0, &mut earth);
        assert_eq!(strokes.len(), 6);
        assert_eq!(strokes[2].frame, 110);
        assert_eq!(earth.flight.unwrap().duration_seconds(), 30.0);
    }

    #[test]
    fn what_is_wrong_is_told_with_its_line() {
        for (text, told) in [
            ("seconds 10\nfly high", "line 2"),
            ("seconds ten", "line 1"),
            ("seconds 10\nto 5", "line 2"),
            ("seconds 10\noption colour red", "line 2"),
            ("from 2", "some seconds"),
            ("seconds 10\nfrom 20", "some seconds"),
        ] {
            let problem = Flight::read("a", text, &mut EarthOptions::default()).unwrap_err();
            assert!(problem.contains(told), "{problem}");
        }
    }

    #[test]
    fn the_flights_that_ship_can_be_gone() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../flights");
        let mut count = 0;
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ending| ending != "flight") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let mut earth = EarthOptions::default();
            let flight = Flight::read("a", &text, &mut earth);
            let flight = flight.unwrap_or_else(|problem| panic!("{}: {problem}", path.display()));
            let strokes = flight.lay(flight.seconds, TICKS_PER_SECOND, &mut earth);
            assert!(earth.flight.is_some() || !strokes.is_empty());
            let last = strokes.last().map_or(0, |stroke| stroke.frame);
            assert!(f64::from(last) < flight.seconds * TICKS_PER_SECOND);
            count += 1;
        }
        assert!(count >= 4);
    }
}
