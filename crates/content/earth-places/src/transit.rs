//! Where the buses and trams of the first region go.

use ow_geo::Geodetic;
use ow_math::DVec3;
use ow_traffic::BusLine;

/// The lines, as text: see its first lines.
const LINES: &str = include_str!("bus_lines.txt");

/// What the tram stops are called, and where they are, in degrees north and east: the first five
/// by what is announced there, the others, nearest home first, as the map of Overture has them.
const TRAM_STATIONS: [(&str, f64, f64); 88] = [
    ("Downtown Santa Monica", 34.014_03, -118.491_37),
    ("17th Street", 34.023_15, -118.480_37),
    ("26th Street", 34.028_00, -118.469_10),
    ("Bundy", 34.031_69, -118.452_94),
    ("Sepulveda", 34.035_45, -118.434_24),
    ("Westwood/Rancho Park", 34.03682, -118.42458),
    ("Palms", 34.02932, -118.40428),
    ("Culver City", 34.02788, -118.38885),
    ("La Cienega/Jefferson", 34.02636, -118.37215),
    ("Westchester/Veterans", 33.96198, -118.37457),
    ("Aviation/Century", 33.94594, -118.37872),
    ("Expo/La Brea", 34.02481, -118.35515),
    ("Farmdale", 34.02390, -118.34620),
    ("Mariposa", 33.92322, -118.38758),
    ("Downtown Inglewood", 33.96727, -118.35142),
    ("Aviation/LAX", 33.92962, -118.37721),
    ("El Segundo", 33.91620, -118.38673),
    ("Martin Luther King Jr.", 34.01028, -118.33538),
    ("Expo/Crenshaw", 34.02198, -118.33485),
    ("Leimert Park", 34.00463, -118.33267),
    ("Fairview Heights", 33.97518, -118.33627),
    ("Hyde Park", 33.98836, -118.33084),
    ("Douglas", 33.90513, -118.38293),
    ("Hawthorne/Lennox", 33.93350, -118.35198),
    ("Expo/Western", 34.01829, -118.30871),
    ("Redondo Beach", 33.89450, -118.36898),
    ("Crenshaw", 33.92521, -118.32653),
    ("Expo/Vermont", 34.01825, -118.29174),
    ("Expo Park/USC", 34.01824, -118.28570),
    ("Jefferson/USC", 34.02213, -118.27812),
    ("LATTC/Ortho Institute", 34.02916, -118.27357),
    ("Vermont/Athens", 33.92869, -118.29187),
    ("Grand/LATTC", 34.03312, -118.26924),
    ("Pico", 34.04067, -118.26619),
    ("Harbor Freeway", 33.92872, -118.28126),
    ("San Pedro Street", 34.02702, -118.25596),
    ("7th Street/Metro Center", 34.04866, -118.25874),
    ("Grand Avenue Arts/Bunker Hill", 34.05497, -118.25143),
    ("Avalon", 33.92749, -118.26522),
    ("Vernon", 34.00334, -118.24331),
    ("Washington", 34.02005, -118.24308),
    ("Slauson", 33.98915, -118.24342),
    ("Historic Broadway", 34.05208, -118.24653),
    ("Florence", 33.97416, -118.24329),
    ("Firestone", 33.95995, -118.24322),
    ("Little Tokyo/Arts District", 34.04886, -118.23875),
    ("103rd Street/Watts Towers", 33.94264, -118.24317),
    ("Union Station", 34.05591, -118.23477),
    ("Chinatown", 34.06378, -118.23587),
    ("Pico/Aliso", 34.04764, -118.22602),
    ("Willowbrook/Rosa Parks", 33.92829, -118.23837),
    ("Mariachi Plaza", 34.04748, -118.21908),
    ("Lincoln/Cypress", 34.08075, -118.22071),
    ("Soto", 34.04361, -118.21023),
    ("Heritage Square", 34.08713, -118.21329),
    ("Compton", 33.89793, -118.22430),
    ("Long Beach Boulevard", 33.92489, -118.20997),
    ("Indiana", 34.03427, -118.19217),
    ("Southwest Museum", 34.09828, -118.20665),
    ("Artesia", 33.87646, -118.22265),
    ("Highland Park", 34.11121, -118.19254),
    ("Maravilla", 34.03330, -118.16815),
    ("East LA Civic Center", 34.03336, -118.16121),
    ("Atlantic", 34.03340, -118.15459),
    ("Del Amo", 33.84788, -118.21088),
    ("South Pasadena", 34.11525, -118.15780),
    ("Lakewood Boulevard", 33.91308, -118.14064),
    ("Fillmore", 34.13355, -118.14812),
    ("Wardlow", 33.81985, -118.19608),
    ("Del Mar", 34.14198, -118.14821),
    ("Memorial Park", 34.14848, -118.14746),
    ("Willow Street", 33.80670, -118.18967),
    ("Lake", 34.15181, -118.13212),
    ("Pacific Coast Highway", 33.78948, -118.18938),
    ("Norwalk", 33.91404, -118.10463),
    ("Anaheim Street", 33.78197, -118.18938),
    ("Pacific Avenue", 33.77233, -118.19376),
    ("Allen", 34.15244, -118.11356),
    ("5th Street", 33.77354, -118.18938),
    ("Downtown Long Beach", 33.76804, -118.19296),
    ("1st Street", 33.76871, -118.18940),
    ("Sierra Madre Villa", 34.14845, -118.08149),
    ("Arcadia", 34.14288, -118.02924),
    ("Monrovia", 34.13315, -118.00345),
    ("Duarte/City of Hope", 34.13252, -117.96750),
    ("Irwindale", 34.12881, -117.93334),
    ("Azusa Downtown", 34.13592, -117.90670),
    ("APU/Citrus College", 34.13711, -117.89083),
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
