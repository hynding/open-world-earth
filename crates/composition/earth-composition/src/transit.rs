//! Where the buses and trams of the first region go.

use ow_geo::Geodetic;
use ow_math::DVec3;
use ow_traffic::BusLine;

/// The lines, as text: see its first lines.
const LINES: &str = include_str!("bus_lines.txt");

/// What the tram stops are called, and where they are, in degrees north and east.
const TRAM_STATIONS: [(&str, f64, f64); 5] = [
    ("Downtown Santa Monica", 34.014_03, -118.491_37),
    ("17th Street", 34.023_15, -118.480_37),
    ("26th Street", 34.028_00, -118.469_10),
    ("Bundy", 34.031_69, -118.452_94),
    ("Sepulveda", 34.035_45, -118.434_24),
];

/// A line that is being read: its number, its ends and its way so far.
type Reading = (u8, [String; 2], Vec<DVec3>);

fn finished(reading: Option<Reading>) -> Option<BusLine> {
    let (number, ends, way) = reading?;
    BusLine::new(number, ends, way)
}

/// The bus lines.
pub fn bus_lines() -> Vec<BusLine> {
    let mut lines = Vec::new();
    let mut reading: Option<Reading> = None;
    for text in LINES.lines().filter(|text| !text.starts_with('#')) {
        if let Some((number, ends)) = text
            .strip_prefix("line ")
            .and_then(|rest| rest.split_once(' '))
        {
            lines.extend(finished(reading.take()));
            let ends = ends.split_once('|');
            reading = number.parse().ok().zip(ends).map(|(number, (one, other))| {
                let ends = [one, other].map(|end| end.trim().to_owned());
                (number, ends, Vec::new())
            });
            continue;
        }
        let mut degrees = text.split_whitespace().map(str::parse::<f64>);
        if let (Some((_, _, way)), Some(Ok(north)), Some(Ok(east))) =
            (reading.as_mut(), degrees.next(), degrees.next())
        {
            way.push(Geodetic::from_degrees(north, east, 0.0).to_ecef());
        }
    }
    lines.extend(finished(reading));
    lines
}

/// The stations of the trams.
pub fn tram_stations() -> Vec<(String, Geodetic)> {
    TRAM_STATIONS
        .iter()
        .map(|(name, north, east)| {
            let at = Geodetic::from_degrees(*north, *east, 0.0);
            ((*name).to_owned(), at)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_that_is_written_down_is_read() {
        let lines = bus_lines();
        let written = LINES
            .lines()
            .filter(|text| text.starts_with("line "))
            .count();
        assert_eq!(lines.len(), written);
        for line in &lines {
            assert!((2_000.0..20_000.0).contains(&line.length_m()), "{line:?}");
            assert!(line.ends.iter().all(|end| !end.is_empty()), "{line:?}");
        }
    }
}
