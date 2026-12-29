//! The region file: everything the pipeline needs to know about a region.

use ow_geo::GeoRect;
use std::fmt;

/// One source of ground heights or ground colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceSpec {
    /// The kind of source, such as `usgs-3dep-13`.
    pub kind: String,
    /// What to fetch from it: tile names, a scene path, a date.
    pub arguments: Vec<String>,
}

/// A region to build.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    /// A short name for file paths.
    pub name: String,
    /// The name people see.
    pub title: String,
    /// The area built at full detail.
    pub bounds: GeoRect,
    /// Sources the snapshot rule applies to must be dated before this day,
    /// written as YYYY-MM-DD.
    pub snapshot_before: Option<String>,
    /// Detailed ground heights for the region.
    pub elevation: SourceSpec,
    /// Ground colour for the region.
    pub imagery: Vec<SourceSpec>,
    /// Heights for everywhere else.
    pub global_elevation: SourceSpec,
    /// Buildings, roads and names. A region without this line is built as
    /// bare terrain.
    pub built: Option<SourceSpec>,
    /// Names and borders of the whole world. A region without this line has no
    /// atlas, and its viewer shows only the names of what is near.
    pub world: Option<SourceSpec>,
}

/// Why a region file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionError {
    /// The line the problem is on, counted from 1; 0 when a line is missing.
    pub line: usize,
    /// What is wrong.
    pub message: String,
}

impl fmt::Display for RegionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "region file line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for RegionError {}

impl Region {
    /// Reads a region file.
    pub fn parse(text: &str) -> Result<Self, RegionError> {
        let (mut name, mut title, mut bounds, mut snapshot_before) = (None, None, None, None);
        let (mut elevation, mut imagery, mut global_elevation, mut built, mut world) =
            (None, Vec::new(), None, None, None);
        for (index, line) in text.lines().enumerate() {
            let fail = |message: &str| RegionError {
                line: index + 1,
                message: message.to_owned(),
            };
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let rest = rest.trim();
            let source = || {
                let mut words = rest.split_whitespace().map(str::to_owned);
                let kind = words.next().ok_or_else(|| fail("a source needs a kind"))?;
                Ok(SourceSpec {
                    kind,
                    arguments: words.collect(),
                })
            };
            match key {
                "name" => {
                    if rest.is_empty()
                        || !rest
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
                    {
                        return Err(fail(
                            "the name may hold only lower-case letters, digits and hyphens",
                        ));
                    }
                    name = Some(rest.to_owned());
                }
                "title" => title = Some(rest.to_owned()),
                "snapshot-before" => snapshot_before = Some(rest.to_owned()),
                "bounds" => {
                    let numbers: Vec<f64> = rest
                        .split_whitespace()
                        .filter_map(|word| word.parse().ok())
                        .collect();
                    let [west, south, east, north] = numbers[..] else {
                        return Err(fail("bounds needs four numbers: west south east north"));
                    };
                    if !(west < east
                        && south < north
                        && west >= -180.0
                        && east <= 180.0
                        && south >= -90.0
                        && north <= 90.0)
                    {
                        return Err(fail(
                            "bounds must be west < east and south < north, in degrees",
                        ));
                    }
                    bounds = Some(GeoRect::from_degrees(west, south, east, north));
                }
                "elevation" => elevation = Some(source()?),
                "imagery" => imagery.push(source()?),
                "global-elevation" => global_elevation = Some(source()?),
                "built" => built = Some(source()?),
                "world" => world = Some(source()?),
                _ => return Err(fail("unknown key")),
            }
        }
        let missing = |what: &str| RegionError {
            line: 0,
            message: format!("the file has no {what} line"),
        };
        Ok(Self {
            name: name.ok_or_else(|| missing("name"))?,
            title: title.ok_or_else(|| missing("title"))?,
            bounds: bounds.ok_or_else(|| missing("bounds"))?,
            snapshot_before,
            elevation: elevation.ok_or_else(|| missing("elevation"))?,
            imagery: if imagery.is_empty() {
                return Err(missing("imagery"));
            } else {
                imagery
            },
            global_elevation: global_elevation.ok_or_else(|| missing("global-elevation"))?,
            built,
            world,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = include_str!("../../../regions/santa-monica-palisades.region");

    #[test]
    fn the_first_region_file_reads() {
        let region = Region::parse(FILE).unwrap();
        assert_eq!(region.name, "santa-monica-palisades");
        assert!(
            region
                .bounds
                .contains(34.0086_f64.to_radians(), (-118.4986_f64).to_radians()),
            "the pier is inside"
        );
        assert_eq!(region.snapshot_before.as_deref(), Some("2025-01-01"));
        assert_eq!(region.elevation.kind, "usgs-3dep-13");
        let built = region.built.unwrap();
        assert_eq!(built.kind, "overture");
        assert_eq!(built.arguments, ["2024-12-18-0"]);
        let world = region.world.unwrap();
        assert_eq!(world.kind, "natural-earth");
        assert_eq!(world.arguments, ["v5.1.2"]);
        assert_eq!(region.elevation.arguments, ["n35w119", "n34w119"]);
        assert_eq!(
            region.imagery[0].arguments.last().map(String::as_str),
            Some("2024-09-04")
        );
    }

    #[test]
    fn a_region_may_name_several_scenes() {
        let wider = FILE.replace(
            "\nglobal-elevation",
            "\nimagery sentinel-2-l2a 11/S/MT/2024/9/S2A_11SMT_20240904_0_L2A 2024-09-04\n\
             global-elevation",
        );
        let region = Region::parse(&wider).unwrap();
        assert_eq!(region.imagery.len(), 2);
        assert!(region.imagery[1].arguments[0].ends_with("S2A_11SMT_20240904_0_L2A"));
        let none: String = FILE
            .lines()
            .filter(|line| !line.starts_with("imagery"))
            .map(|line| format!("{line}\n"))
            .collect();
        assert_eq!(Region::parse(&none).unwrap_err().line, 0);
    }

    #[test]
    fn problems_name_their_line() {
        let error = Region::parse("name ok\nbounds 1 2 3\n").unwrap_err();
        assert_eq!(error.line, 2);
        assert!(Region::parse("name Not Valid\n").is_err());
        assert!(Region::parse("mystery 1\n").is_err());
        assert_eq!(Region::parse("name ok\n").unwrap_err().line, 0);
        assert!(
            Region::parse(&FILE.replace("-118.600 33.980 -118.440 34.130", "10 5 0 6")).is_err()
        );
    }
}
