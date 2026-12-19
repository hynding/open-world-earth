//! The choices a person can make when starting a client, shared by the
//! command line and the page address.

use crate::places::{DEFAULT_PLACE, PLACES, place};
use ow_runtime::earth::{CameraPose, EarthViewerConfig};
use ow_sky::WorldTime;
use ow_world::QualityTier;

/// How a client starts: where it looks from, when, and how finely.
#[derive(Debug, Clone, PartialEq)]
pub struct EarthOptions {
    /// Where the camera starts.
    pub view: CameraPose,
    /// The moment the sun and sky start at.
    pub time: WorldTime,
    /// World seconds that pass per real second.
    pub time_rate: f64,
    /// The quality tier, or `None` to choose from the device.
    pub tier: Option<QualityTier>,
    /// Let detail drop when frames run slow.
    pub adaptive_detail: bool,
    /// Follow the tour from the start.
    pub tour: bool,
    /// The named version of the world to show. `base` is the world as
    /// surveyed; any other state uses its own layers where the tileset has
    /// them and the base ones elsewhere.
    pub state: String,
    /// Draw buildings, roads and trees.
    pub city: bool,
    /// Show place names.
    pub names: bool,
    /// Start in the map view.
    pub map: bool,
}

impl Default for EarthOptions {
    /// The default view in the early afternoon of 4 September 2024, the day
    /// the region's imagery was taken, with time passing at its real rate.
    fn default() -> Self {
        Self {
            view: place(DEFAULT_PLACE).or(PLACES.first()).map_or(
                CameraPose::from_degrees(34.0, -118.5, 5_000.0, 0.0, -30.0),
                |p| p.pose(),
            ),
            time: WorldTime::from_utc(2024, 9, 4, 20, 30, 0.0),
            time_rate: 1.0,
            tier: None,
            adaptive_detail: true,
            tour: false,
            state: "base".to_owned(),
            city: true,
            names: true,
            map: false,
        }
    }
}

impl EarthOptions {
    /// The names [`EarthOptions::set`] accepts, with what each takes.
    pub const HELP: &'static str = "\
  view NAME|LAT,LON,HEIGHT[,HEADING,PITCH]   where to look from: a place name
                                             (globe, california, bay, street,
                                             village, pier, palisades, ridge)
                                             or degrees and metres
  time YYYY-MM-DDTHH:MMZ                     the moment, in UTC
  time-rate N                                world seconds per real second
  quality low|medium|high|ultra              the quality tier
  fixed-detail                               never lower detail to save frames
  tour                                       fly the tour from space to the
                                             Palisades
  state NAME                                 the version of the world to show
                                             (default: base)
  map                                        start in the map view
  no-city                                    leave out buildings, roads and
                                             trees
  no-names                                   leave out place names";

    /// Sets one option by name. A value that cannot be understood is
    /// reported and changes nothing.
    pub fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
        let value = value.trim();
        match name {
            "view" => self.view = parse_view(value)?,
            "time" => self.time = parse_time(value)?,
            "time-rate" => {
                self.time_rate = value
                    .parse::<f64>()
                    .ok()
                    .filter(|rate| rate.is_finite())
                    .ok_or_else(|| format!("time-rate needs a number, not {value:?}"))?;
            }
            "quality" => {
                self.tier = Some(QualityTier::from_name(value).ok_or_else(|| {
                    format!("quality is low, medium, high or ultra, not {value:?}")
                })?);
            }
            "fixed-detail" => self.adaptive_detail = false,
            "tour" => self.tour = true,
            "state" => {
                if value.is_empty()
                    || !value
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                {
                    return Err(format!(
                        "state is a name of lower-case letters, digits and hyphens, not {value:?}"
                    ));
                }
                self.state = value.to_owned();
            }
            "map" => self.map = true,
            "no-city" => self.city = false,
            "no-names" => self.names = false,
            other => return Err(format!("unknown option {other:?}")),
        }
        Ok(())
    }

    /// True for options that are switches and take no value.
    pub fn is_switch(name: &str) -> bool {
        matches!(
            name,
            "tour" | "fixed-detail" | "map" | "no-city" | "no-names"
        )
    }

    /// The viewer configuration these options describe.
    pub fn viewer_config(&self) -> EarthViewerConfig {
        EarthViewerConfig {
            time_rate: self.time_rate,
            tier: self.tier,
            adaptive_detail: self.adaptive_detail,
            tour: self.tour.then(crate::places::tour),
            state: self.state.clone(),
            built: self.city,
            labels: self.names,
            map: self.map,
            ..EarthViewerConfig::new(self.view, self.time)
        }
    }
}

fn parse_view(text: &str) -> Result<CameraPose, String> {
    if let Some(named) = place(text) {
        return Ok(named.pose());
    }
    let problem = || {
        format!(
            "view is a place name or LAT,LON,HEIGHT[,HEADING,PITCH] in degrees and metres, not {text:?}"
        )
    };
    let numbers: Vec<f64> = text
        .split(',')
        .map(|part| part.trim().parse::<f64>().ok().filter(|n| n.is_finite()))
        .collect::<Option<_>>()
        .ok_or_else(problem)?;
    let (latitude, longitude, height, heading, pitch) = match numbers.as_slice() {
        [latitude, longitude, height] => (*latitude, *longitude, *height, 0.0, -30.0),
        [latitude, longitude, height, heading, pitch] => {
            (*latitude, *longitude, *height, *heading, *pitch)
        }
        _ => return Err(problem()),
    };
    if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err(problem());
    }
    Ok(CameraPose::from_degrees(
        latitude, longitude, height, heading, pitch,
    ))
}

fn parse_time(text: &str) -> Result<WorldTime, String> {
    let problem = || format!("time looks like 2024-09-04T20:30Z, not {text:?}");
    let (date, clock) = text
        .trim_end_matches('Z')
        .split_once('T')
        .ok_or_else(problem)?;
    let number = |part: Option<&str>| part.and_then(|p| p.parse::<u32>().ok());
    let mut date = date.split('-');
    let year = date.next().and_then(|p| p.parse::<i32>().ok());
    let (month, day) = (number(date.next()), number(date.next()));
    let mut clock = clock.split(':');
    let (hour, minute) = (number(clock.next()), number(clock.next()));
    let second = clock.next().map_or(Some(0.0), |p| p.parse::<f64>().ok());
    match (year, month, day, hour, minute, second) {
        (
            Some(year),
            Some(month @ 1..=12),
            Some(day @ 1..=31),
            Some(hour @ 0..=23),
            Some(minute @ 0..=59),
            Some(second),
        ) if (0.0..61.0).contains(&second) => {
            Ok(WorldTime::from_utc(year, month, day, hour, minute, second))
        }
        _ => Err(problem()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_set_by_name() {
        let mut options = EarthOptions::default();
        options.set("view", "pier").unwrap();
        assert!((options.view.position.height_m - 350.0).abs() < 1e-9);
        options.set("view", "34.05, -118.5, 2000, 90, -45").unwrap();
        assert!((options.view.heading_rad - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        options.set("view", "34.05,-118.5,2000").unwrap();
        options.set("time", "2024-12-21T16:05:30Z").unwrap();
        assert_eq!(options.time, WorldTime::from_utc(2024, 12, 21, 16, 5, 30.0));
        options.set("time-rate", "600").unwrap();
        options.set("quality", "ultra").unwrap();
        options.set("fixed-detail", "").unwrap();
        options.set("tour", "").unwrap();
        let config = options.viewer_config();
        assert_eq!(config.tier, Some(QualityTier::Ultra));
        assert!(!config.adaptive_detail && config.tour.is_some());
        assert_eq!(config.time_rate, 600.0);
    }

    #[test]
    fn values_that_make_no_sense_are_reported_and_change_nothing() {
        let mut options = EarthOptions::default();
        let before = options.clone();
        for (name, value) in [
            ("view", "nowhere"),
            ("view", "95,0,100"),
            ("view", "34,-118"),
            ("view", "34,-118,abc"),
            ("time", "yesterday"),
            ("time", "2024-13-01T00:00Z"),
            ("time-rate", "fast"),
            ("quality", "best"),
            ("colour", "blue"),
        ] {
            assert!(options.set(name, value).is_err(), "{name}={value}");
        }
        assert_eq!(options, before);
    }
}
