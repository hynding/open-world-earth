//! The region file: everything the pipeline needs to know about a region.

use crate::limits::Limit;
use ow_built::{Style, Trains, TreeSpecies};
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

/// How often buildings are in each style somewhere.
#[derive(Debug, Clone, PartialEq)]
pub struct StyleMix {
    /// Whether it is of houses; otherwise it is of what is larger.
    pub of_houses: bool,
    /// Where it holds, or `None` for all of the region.
    pub within: Option<GeoRect>,
    /// The styles, each with its share. They need not add up to anything.
    pub shares: Vec<(Style, f64)>,
}

impl StyleMix {
    /// Reads what follows the key: four numbers that say where, if it is not everywhere, and
    /// then each style and its share.
    fn parse(of_houses: bool, rest: &str) -> Result<Self, String> {
        let (within, shares) = shares_of(rest, &Style::named)?;
        Ok(Self {
            of_houses,
            within,
            shares,
        })
    }
}

/// A cave or a rock that leans over, or how many of them there are. Lengths are in metres, and
/// places are longitude and latitude in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RockSpec {
    /// A cave in the slope that suits it best near a place.
    Cave {
        /// Where.
        at: (f64, f64),
        /// How far its walls are from the middle.
        half_m: f64,
        /// How high it is.
        high_m: f64,
        /// How far it goes in.
        deep_m: f64,
        /// How high its floor is over the ground before it.
        sill_m: f64,
    },
    /// A rock that is wider than its foot.
    Crag {
        /// Where.
        at: (f64, f64),
        /// How far it reaches from its middle, along and across.
        half_m: [f64; 2],
        /// How high it is.
        high_m: f64,
        /// How high its edge is over the ground.
        edge_m: f64,
    },
    /// Low rocks on the shore, each with a tide pool in its top.
    TidePools {
        /// The middle of where they lie.
        at: (f64, f64),
        /// How many there are to be.
        count: usize,
        /// How far from the middle they lie at the most, in metres.
        reach_m: f64,
    },
    /// An arch of rock in the shallows that the sea goes through, or a cave there.
    Shore {
        /// Where its mouth is.
        at: (f64, f64),
        /// Which way it goes in, in degrees clockwise from north.
        heading_deg: f64,
        /// How far its walls are from the middle, how high it is over the sea, and how long.
        size_m: [f64; 3],
        /// Whether it ends in rock.
        is_shut: bool,
    },
    /// Caves and crags beside the trails of the hills.
    ByTrails {
        /// How far apart they are at the least.
        apart_m: f64,
    },
}

impl RockSpec {
    /// Reads what follows one of the keys `cave`, `crag`, `tide-pools`, `sea-arch`,
    /// `sea-cave` and `rocks-by-trails`: numbers alone, a place as latitude and longitude first.
    fn parse(key: &str, rest: &str) -> Result<Self, String> {
        let numbers: Vec<f64> = rest
            .split_whitespace()
            .map(|word| word.parse().ok().filter(|number: &f64| number.is_finite()))
            .collect::<Option<_>>()
            .ok_or("a rock is given in numbers")?;
        let is_long = |lengths: &[f64]| lengths.iter().all(|metres| *metres > 0.0);
        match (key, &numbers[..]) {
            ("cave", &[north, east, half_m, high_m, deep_m, sill_m])
                if is_long(&[half_m, high_m, deep_m]) && sill_m >= 0.0 =>
            {
                Ok(Self::Cave {
                    at: (east, north),
                    half_m,
                    high_m,
                    deep_m,
                    sill_m,
                })
            }
            ("crag", &[north, east, long_m, wide_m, high_m, edge_m])
                if is_long(&[long_m, wide_m, edge_m, high_m - edge_m]) =>
            {
                Ok(Self::Crag {
                    at: (east, north),
                    half_m: [long_m, wide_m],
                    high_m,
                    edge_m,
                })
            }
            ("tide-pools", &[north, east, count, reach_m])
                if (1.0..=200.0).contains(&count) && count.fract() == 0.0 && reach_m > 0.0 =>
            {
                Ok(Self::TidePools {
                    at: (east, north),
                    count: count as usize,
                    reach_m,
                })
            }
            ("sea-arch" | "sea-cave", &[north, east, heading_deg, half_m, high_m, long_m])
                if is_long(&[half_m, high_m, long_m]) =>
            {
                Ok(Self::Shore {
                    at: (east, north),
                    heading_deg,
                    size_m: [half_m, high_m, long_m],
                    is_shut: key == "sea-cave",
                })
            }
            ("rocks-by-trails", &[apart_m]) if apart_m > 0.0 => Ok(Self::ByTrails { apart_m }),
            _ => Err(format!(
                "{key} has too many or too few numbers, or one too small"
            )),
        }
    }
}

/// Which trees a mix is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Planted {
    /// Those along the street of this name, which has all of them side by side.
    On(String),
    /// Those along the streets that have no line of their own: each has one of them.
    Streets,
    /// Those between the two halves of wide streets.
    Medians,
    /// Those in gardens and parks.
    Gardens,
}

/// How often trees are of each species somewhere.
#[derive(Debug, Clone, PartialEq)]
pub struct TreeMix {
    /// Which trees it is of.
    pub planted: Planted,
    /// Where it holds, or `None` for all of the region.
    pub within: Option<GeoRect>,
    /// The species, each with its share. They need not add up to anything.
    pub shares: Vec<(TreeSpecies, f64)>,
}

impl TreeMix {
    /// Reads what follows one of the keys `trees-on`, `street-trees`, `median-trees` and
    /// `garden-trees`. The first has the name of a street and a colon before the rest.
    fn parse(key: &str, rest: &str) -> Result<Self, String> {
        let (planted, rest) = match key {
            "trees-on" => {
                let (name, rest) = rest
                    .split_once(':')
                    .ok_or("trees-on needs the name of a street and a colon")?;
                (Planted::On(name.trim().to_owned()), rest)
            }
            "street-trees" => (Planted::Streets, rest),
            "median-trees" => (Planted::Medians, rest),
            _ => (Planted::Gardens, rest),
        };
        let (within, shares) = shares_of(rest, &TreeSpecies::named)?;
        Ok(Self {
            planted,
            within,
            shares,
        })
    }

    /// Whether it holds at a place, as longitude and latitude in degrees.
    pub fn holds_at(&self, (longitude_deg, latitude_deg): (f64, f64)) -> bool {
        let (east, north) = (longitude_deg.to_radians(), latitude_deg.to_radians());
        self.within.is_none_or(|area| area.contains(north, east))
    }

    /// The species that a draw from 0 to 1 falls on.
    pub fn drawn(&self, draw: f64) -> TreeSpecies {
        let all: f64 = self.shares.iter().map(|(_, share)| share).sum();
        let mut left = draw * all;
        for (species, share) in &self.shares {
            left -= share;
            if left < 0.0 {
                return *species;
            }
        }
        self.shares
            .last()
            .map_or_else(Default::default, |last| last.0)
    }
}

/// A fire station of a region.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FireStation {
    /// The number it is known by.
    pub number: u32,
    /// Where it is: the longitude and the latitude, in degrees.
    pub place: (f64, f64),
}

impl FireStation {
    /// Reads what follows the key `fire-station`: a number, a latitude and a longitude.
    fn parse(rest: &str) -> Result<Self, String> {
        let words: Vec<&str> = rest.split_whitespace().collect();
        let [number, latitude, longitude] = words.as_slice() else {
            return Err("a fire station has a number, a latitude and a longitude".into());
        };
        let degrees = |word: &str| {
            word.parse::<f64>()
                .map_err(|_| format!("{word} is no place"))
        };
        Ok(Self {
            number: number
                .parse()
                .map_err(|_| format!("{number} is no number of a station"))?,
            place: (degrees(longitude)?, degrees(latitude)?),
        })
    }
}

/// Steps from the deck of a pier down to the ground beside it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PierSteps {
    /// Where they begin, on the deck, as longitude and latitude in degrees.
    pub top: (f64, f64),
    /// Where they come down, the same way.
    pub foot: (f64, f64),
}

impl PierSteps {
    /// Reads what follows the key `pier-steps`: the latitude and longitude of the top, then those
    /// of the foot.
    fn parse(rest: &str) -> Result<Self, String> {
        let numbers: Option<Vec<f64>> = rest
            .split_whitespace()
            .map(|word| word.parse().ok().filter(|number: &f64| number.is_finite()))
            .collect();
        match numbers.as_deref() {
            Some(&[top_north, top_east, foot_north, foot_east]) => Ok(Self {
                top: (top_east, top_north),
                foot: (foot_east, foot_north),
            }),
            _ => Err("pier-steps needs two places, each a latitude and a longitude".to_owned()),
        }
    }
}

/// What a region file says of the railways whose name has some words in it.
#[derive(Debug, Clone, PartialEq)]
pub struct RailRule {
    /// The words.
    pub named: String,
    /// Which trains run on them; `None` for one that is only planned or is under the ground,
    /// which is left out.
    pub trains: Option<Trains>,
    /// Where it is left out, for one that is under the ground there and nowhere else.
    pub within: Option<GeoRect>,
}

impl RailRule {
    /// Reads what follows one of the keys `trains-on` and `no-track`. The first has a colon
    /// and what runs there after the words.
    fn parse(key: &str, rest: &str) -> Result<Self, String> {
        let mut within = None;
        let (named, trains) = if key == "no-track" {
            let (area, named) = shares_area(rest)?;
            within = area;
            (named, None)
        } else {
            let (named, what) = rest
                .split_once(':')
                .ok_or("trains-on needs the name of a railway and a colon")?;
            let trains = match what.trim() {
                "passengers" => Trains::Passengers,
                "freight" => Trains::Freight,
                "none" => Trains::None,
                _ => return Err("trains are passengers, freight or none".into()),
            };
            (named, Some(trains))
        };
        let named = named.trim().to_owned();
        if named.is_empty() {
            return Err(format!("{key} needs the name of a railway"));
        }
        Ok(Self {
            named,
            trains,
            within,
        })
    }
}

/// The four numbers a line may begin with that say where it holds, and what follows them.
fn shares_area(rest: &str) -> Result<(Option<GeoRect>, &str), String> {
    let mut left = rest.trim_start();
    let mut sides: Vec<f64> = Vec::new();
    while let Some((word, more)) = left.split_once(' ') {
        let Ok(side) = word.parse() else { break };
        sides.push(side);
        left = more.trim_start();
    }
    match sides[..] {
        [] => Ok((None, left)),
        [west, south, east, north] if west < east && south < north => {
            let within = GeoRect::from_degrees(west, south, east, north);
            Ok((Some(within), left))
        }
        _ => Err("where a track is left out is four numbers: west south east north".into()),
    }
}

/// Where a mix holds, and what it is of with the share of each.
type Shares<T> = (Option<GeoRect>, Vec<(T, f64)>);

/// Reads four numbers that say where a mix holds, if it is not everywhere, and then the name of
/// each thing in it and its share.
fn shares_of<T>(rest: &str, named: &dyn Fn(&str) -> Option<T>) -> Result<Shares<T>, String> {
    let words: Vec<&str> = rest.split_whitespace().collect();
    let sides: Vec<f64> = words.iter().map_while(|word| word.parse().ok()).collect();
    let within = match sides[..] {
        [] => None,
        [west, south, east, north] if west < east && south < north => {
            Some(GeoRect::from_degrees(west, south, east, north))
        }
        _ => return Err("where a mix holds is four numbers: west south east north".into()),
    };
    let mut shares = Vec::new();
    for pair in words.get(sides.len()..).unwrap_or_default().chunks(2) {
        let [name, share] = pair else {
            return Err("each name needs a share".into());
        };
        let what = named(name).ok_or(format!("{name} is not known"))?;
        let share = share.parse().ok().filter(|share| *share > 0.0_f64);
        shares.push((what, share.ok_or("a share is a number over 0")?));
    }
    if shares.is_empty() {
        return Err("a mix needs at least one name".into());
    }
    Ok((within, shares))
}

/// How many measured trees are planted on a hectare at the most where a region does not say.
const MOST_TREES: usize = 12;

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
    /// The floor of the sea as it was measured. A region without this line has one that is
    /// modelled from how far the shore is.
    pub sea_floor: Option<SourceSpec>,
    /// The map of what lies below the surface, if one is read.
    pub geology: Option<SourceSpec>,
    /// What stands on the ground, as it was measured from the air. A region without this line
    /// guesses the heights and roofs that its map does not have, and is compared with nothing.
    pub survey: Option<SourceSpec>,
    /// How much may be guessed and how far what is built may be from what was measured. A build
    /// that is over one of these fails.
    pub limits: Vec<Limit>,
    /// Heights for everywhere else.
    pub global_elevation: SourceSpec,
    /// Buildings, roads and names. A region without this line is built as
    /// bare terrain.
    pub built: Option<SourceSpec>,
    /// Names and borders of the whole world. A region without this line has no
    /// atlas, and its viewer shows only the names of what is near.
    pub world: Option<SourceSpec>,
    /// What grows or lies on the land of the whole world, for its colour from afar. A region
    /// without this line has a world coloured by its heights. It needs the line `world` too.
    pub land_cover: Option<SourceSpec>,
    /// How often houses and larger buildings are in each style. The first that holds where a
    /// building is counts. Without any, all are plain.
    pub styles: Vec<StyleMix>,
    /// Which trees are planted where. The first that holds counts.
    pub trees: Vec<TreeMix>,
    /// How many of the trees that were measured are planted on a hectare at the most, without
    /// those along streets.
    pub most_trees: usize,
    /// What a measured tree is that is far higher than it is wide, if the region says so,
    /// whatever is planted around it.
    pub slender_trees: Option<TreeSpecies>,
    /// Its caves and the rocks that lean over.
    pub rocks: Vec<RockSpec>,
    /// What runs on which railway. The first whose words a railway's name has counts.
    pub rails: Vec<RailRule>,
    /// Its fire stations, whose buildings get bays for their engines.
    pub fire_stations: Vec<FireStation>,
    /// Words in the names of buildings that are shown with them though the source does not say
    /// that they are public.
    pub public_names: Vec<String>,
    /// Where steps go down from piers.
    pub pier_steps: Vec<PierSteps>,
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
        let (mut elevation, mut imagery, mut global_elevation, mut built) =
            (None, Vec::new(), None, None);
        let (mut world, mut land_cover, mut survey) = (None, None, None);
        let (mut sea_floor, mut geology) = (None, None);
        let (mut styles, mut trees) = (Vec::new(), Vec::new());
        let (mut rails, mut rocks) = (Vec::new(), Vec::new());
        let mut fire_stations = Vec::new();
        let mut public_names = Vec::new();
        let mut most_trees = MOST_TREES;
        let mut limits = Vec::new();
        let mut slender_trees = None;
        let mut pier_steps = Vec::new();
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
                "house-styles" | "block-styles" => {
                    let mix = StyleMix::parse(key == "house-styles", rest);
                    styles.push(mix.map_err(|message| fail(&message))?);
                }
                "trees-on" | "street-trees" | "median-trees" | "garden-trees" => {
                    let mix = TreeMix::parse(key, rest);
                    trees.push(mix.map_err(|message| fail(&message))?);
                }
                "most-trees" => {
                    let most = rest.parse().ok().filter(|most| *most > 0);
                    most_trees = most.ok_or_else(|| fail("most-trees needs a number"))?;
                }
                "slender-trees" => {
                    let species = TreeSpecies::named(rest.trim());
                    let missing = || fail("slender-trees needs the name of a tree");
                    slender_trees = Some(species.ok_or_else(missing)?);
                }
                "trains-on" | "no-track" => {
                    let rule = RailRule::parse(key, rest);
                    rails.push(rule.map_err(|message| fail(&message))?);
                }
                "fire-station" => {
                    let station = FireStation::parse(rest);
                    fire_stations.push(station.map_err(|message| fail(&message))?);
                }
                "public-name" if rest.trim().is_empty() => {
                    return Err(fail("a public name has words"));
                }
                "public-name" => public_names.push(rest.trim().to_owned()),
                "pier-steps" => {
                    pier_steps.push(PierSteps::parse(rest).map_err(|message| fail(&message))?);
                }
                "cave" | "crag" | "tide-pools" | "sea-arch" | "sea-cave" | "rocks-by-trails" => {
                    let spec = RockSpec::parse(key, rest);
                    rocks.push(spec.map_err(|message| fail(&message))?);
                }
                "sea-floor" => sea_floor = Some(source()?),
                "geology" => geology = Some(source()?),
                "survey" => survey = Some(source()?),
                "at-most" => {
                    limits.push(Limit::parse(rest).map_err(|message| fail(&message))?);
                }
                "world" => world = Some(source()?),
                "land-cover" => land_cover = Some(source()?),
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
            sea_floor,
            geology,
            survey,
            limits,
            global_elevation: global_elevation.ok_or_else(|| missing("global-elevation"))?,
            built,
            world,
            land_cover,
            styles,
            trees,
            most_trees,
            slender_trees,
            rocks,
            rails,
            fire_stations,
            public_names,
            pier_steps,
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
        assert_eq!(
            region.elevation.arguments,
            ["n35w119@2024-02-07", "n34w119@2019-09-17"]
        );
        assert_eq!(
            region.imagery[0].arguments.last().map(String::as_str),
            Some("2024-09-04")
        );
    }

    #[test]
    fn a_region_from_before_the_fire_names_the_edition_of_its_heights() {
        let others = [
            include_str!("../../../regions/downtown-los-angeles.region"),
            include_str!("../../../regions/greater-los-angeles.region"),
        ];
        for file in [FILE, others[0], others[1]] {
            let region = Region::parse(file).unwrap();
            let limit = region.snapshot_before.unwrap();
            for tile in &region.elevation.arguments {
                let (_, day) = tile.split_once('@').unwrap();
                assert!(day < limit.as_str(), "{tile} in {}", region.name);
            }
        }
    }

    #[test]
    fn a_region_says_how_often_each_style_is_met_and_where() {
        let region = Region::parse(FILE).unwrap();
        assert!(region.styles.iter().any(|mix| mix.of_houses));
        assert!(region.styles.iter().any(|mix| !mix.of_houses));
        let read = |line: &str| Region::parse(&format!("{line}\n{FILE}"));
        let first = read("house-styles -118.5 34.0 -118.4 34.1 spanish 3 ranch 1").unwrap();
        assert_eq!(
            first.styles[0].shares,
            [(Style::Spanish, 3.0), (Style::Ranch, 1.0)]
        );
        assert!(first.styles[0].within.is_some());
        let all = read("block-styles deco 1").unwrap();
        assert!(all.styles[0].within.is_none() && !all.styles[0].of_houses);
        for bad in [
            "",
            "1 2 3 deco 1",
            "gothic 1",
            "deco",
            "deco 0",
            "2 0 1 1 deco 1",
        ] {
            assert_eq!(
                read(&format!("house-styles {bad}")).unwrap_err().line,
                1,
                "{bad}"
            );
        }
    }

    #[test]
    fn a_region_says_which_trees_are_planted_where() {
        let region = Region::parse(FILE).unwrap();
        for planted in [Planted::Streets, Planted::Medians, Planted::Gardens] {
            let mut mixes = region.trees.iter().filter(|mix| mix.planted == planted);
            // One of each holds everywhere.
            assert!(mixes.any(|mix| mix.within.is_none()), "{planted:?}");
        }
        let read = |line: &str| Region::parse(&format!("{line}\n{FILE}"));
        let first = read("trees-on Ocean Avenue: canary-island-date-palm 3 jacaranda 1").unwrap();
        let mix = &first.trees[0];
        assert_eq!(mix.planted, Planted::On("Ocean Avenue".to_owned()));
        assert_eq!(mix.drawn(0.7), TreeSpecies::DatePalm);
        assert_eq!(mix.drawn(0.8), TreeSpecies::Jacaranda);
        assert_eq!(mix.drawn(1.0), TreeSpecies::Jacaranda);
        let boxed = read("garden-trees -118.5 34.0 -118.4 34.1 olive 1").unwrap();
        assert!(boxed.trees[0].holds_at((-118.45, 34.05)));
        assert!(!boxed.trees[0].holds_at((-118.55, 34.05)));
        for bad in ["trees-on Ocean Avenue olive 1", "street-trees oak 1"] {
            assert_eq!(read(bad).unwrap_err().line, 1, "{bad}");
        }
    }

    #[test]
    fn a_region_says_what_runs_on_its_railways() {
        let read = |line: &str| Region::parse(&format!("{line}\n{FILE}"));
        let first = read("trains-on Coast Line: passengers\nno-track Line of 2030").unwrap();
        assert_eq!(first.rails[0].named, "Coast Line");
        assert_eq!(first.rails[0].trains, Some(Trains::Passengers));
        assert_eq!(first.rails[1].trains, None);
        assert_eq!(first.rails[1].within, None);
        let under = read("no-track -118.3 34.0 -118.2 34.1 Line A").unwrap();
        assert_eq!(under.rails[0].named, "Line A");
        assert!(under.rails[0].within.is_some());
        for bad in [
            "trains-on Coast Line",
            "trains-on X: ghosts",
            "no-track",
            "no-track -118.3 34.0 Line A",
        ] {
            assert_eq!(read(bad).unwrap_err().line, 1, "{bad}");
        }
    }

    #[test]
    fn a_region_says_which_names_are_public() {
        let region = Region::parse(FILE).unwrap();
        assert!(region.public_names.iter().any(|name| name == "Getty"));
        let read = |line: &str| Region::parse(&format!("{line}\n{FILE}"));
        let first = read("public-name Old Mill").unwrap();
        assert_eq!(first.public_names[0], "Old Mill");
        assert_eq!(read("public-name").unwrap_err().line, 1);
    }

    #[test]
    fn a_region_says_where_its_fire_stations_are() {
        assert_eq!(Region::parse(FILE).unwrap().fire_stations.len(), 10);
        let read = |line: &str| Region::parse(&format!("{line}\n{FILE}"));
        let first = read("fire-station 7 34.1 -118.5").unwrap().fire_stations[0];
        assert_eq!((first.number, first.place), (7, (-118.5, 34.1)));
        for bad in ["fire-station 7", "fire-station x 34.1 -118.5"] {
            assert_eq!(read(bad).unwrap_err().line, 1, "{bad}");
        }
    }

    #[test]
    fn a_region_says_where_steps_go_down_from_piers() {
        let read = |line: &str| Region::parse(&format!("{line}\n{FILE}"));
        let first = read("pier-steps 34.1 -118.5 34.2 -118.6").unwrap();
        assert_eq!(first.pier_steps[0].top, (-118.5, 34.1));
        assert_eq!(first.pier_steps[0].foot, (-118.6, 34.2));
        assert_eq!(read("pier-steps 34.1 -118.5").unwrap_err().line, 1);
    }

    #[test]
    fn a_region_says_where_its_caves_and_crags_are() {
        assert!(!Region::parse(FILE).unwrap().rocks.is_empty());
        let read = |line: &str| Region::parse(&format!("{line}\n{FILE}"));
        let first = read("cave 34.1 -118.5 2 2.8 20 0").unwrap();
        assert_eq!(
            first.rocks[0],
            RockSpec::Cave {
                at: (-118.5, 34.1),
                half_m: 2.0,
                high_m: 2.8,
                deep_m: 20.0,
                sill_m: 0.0,
            }
        );
        for bad in [
            "cave 34.1 -118.5",
            "cave here -118.5 2 2.8 20 0",
            "crag 34.1 -118.5 4 3 2 2.5",
            "sea-arch 34.1 -118.5 30 2 4 0",
            "rocks-by-trails 0",
            "tide-pools 34.1 -118.5 0 30",
        ] {
            assert_eq!(read(bad).unwrap_err().line, 1, "{bad}");
        }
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
