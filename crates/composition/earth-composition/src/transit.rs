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

/// The stations of the passenger trains of greater Los Angeles as the map of Overture has
/// them: the name and where it is, in degrees north and east.
const TRAIN_STATIONS: [(&str, f64, f64); 35] = [
    ("Anaheim", 33.803882, -117.877079),
    ("Anaheim Canyon", 33.854205, -117.840498),
    ("Baldwin Park", 34.085552, -117.958351),
    ("Buena Park", 33.876203, -117.988881),
    ("Burbank Airport North", 34.206266, -118.349932),
    ("Burbank Airport South", 34.192951, -118.353505),
    ("Cal State LA", 34.062686, -118.168441),
    ("Chatsworth", 34.252933, -118.599297),
    ("Claremont", 34.094015, -117.716536),
    ("Commerce", 33.990686, -118.143914),
    ("Covina", 34.092155, -117.889579),
    ("Downtown Burbank", 34.178619, -118.311766),
    ("El Monte", 34.076737, -118.035650),
    ("Fairplex", 34.095864, -117.767837),
    ("Fullerton", 33.868591, -117.922705),
    ("Glendale", 34.123572, -118.259173),
    ("Industry", 34.008069, -117.845445),
    ("Montclair", 34.094090, -117.696477),
    ("Montebello/Commerce", 34.006950, -118.126103),
    ("Moorpark", 34.284867, -118.877889),
    ("Newhall", 34.379332, -118.526912),
    ("Northridge", 34.230456, -118.545146),
    ("Norwalk/Santa Fe Springs", 33.916362, -118.059832),
    ("Orange", 33.788810, -117.857265),
    ("Pomona Downtown", 34.059094, -117.751298),
    ("Pomona North", 34.093751, -117.752331),
    ("Santa Ana", 33.751607, -117.856470),
    ("Santa Clarita", 34.413720, -118.525028),
    ("Simi Valley", 34.270192, -118.695234),
    ("Sun Valley", 34.222393, -118.373347),
    ("Sylmar/San Fernando", 34.292145, -118.449574),
    ("Tustin", 33.707938, -117.805992),
    ("Union Station", 34.055862, -118.234286),
    ("Van Nuys", 34.211268, -118.446697),
    ("Via Princessa", 34.408463, -118.469239),
];

/// The stations of the passenger trains.
pub fn train_stations() -> Vec<(String, Geodetic)> {
    TRAIN_STATIONS
        .iter()
        .map(|(name, north, east)| {
            let at = Geodetic::from_degrees(*north, *east, 0.0);
            ((*name).to_owned(), at)
        })
        .collect()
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
