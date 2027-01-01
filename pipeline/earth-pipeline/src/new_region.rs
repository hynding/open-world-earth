//! Beginning a new region: from a name and a place to a region file.
//!
//! `earth-pipeline new-region` asks for what it is not given: what the region is called, where
//! its middle is, and how large it is. It finds out by itself which sources cover it: the finer
//! ground heights of the USGS where there are any and those of Copernicus elsewhere, and for
//! the colour of the ground the clearest pictures of Sentinel-2 in the year before the map. The
//! file it writes builds as it is, and says in comments what else may stand in it.

use crate::fetch;
use crate::plan::{FINEST_LEVEL, detailed_area, plan, tiles_of};
use crate::region::Region;
use crate::sources::{copernicus, sentinel2, usgs};
use ow_geo::{GeoRect, Geodetic, UtmZone};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// The map that is read, and the day it is of: the release that the first regions are made
/// from, which the pipeline is known to read.
const MAP_RELEASE: &str = "2024-12-18-0";
/// Pictures are taken before this day, and looked for in the year before it.
const PICTURES_BEFORE: &str = "2025-01-01";
const PICTURES_OF: &str = "2024";
/// How large a region is if nobody says, in kilometres from side to side.
const USUAL_KM: f64 = 6.0;
/// How small and how large one may be from side to side, in kilometres. Building the largest
/// that has been tried, 120 by 80 km, takes hours.
const SIZE_KM: (f64, f64) = (1.0, 120.0);
/// How far north and south there is a grid of pictures to choose from, in degrees.
const MOST_LATITUDE_DEG: f64 = 80.0;
/// One degree of latitude, in kilometres.
const DEGREE_KM: f64 = 111.2;
/// The area is looked at in this many points from side to side.
const POINTS: u32 = 5;
/// How many pictures more are named in the file, to choose from if the first has a cloud.
const MORE_PICTURES: usize = 2;
/// How much a degree more of sun counts against a percent of cloud: of two clear pictures the
/// one with shorter shadows is taken.
const SUN_PER_CLOUD: f64 = 0.02;
/// The letters of the grid that pictures are cut by: of its bands from south to north, and of
/// its squares. Neither has I or O.
const BANDS: &[u8] = b"CDEFGHJKLMNPQRSTUVWX";
const SQUARES: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
/// How many letters the rows of squares go through before they begin again, and by how many
/// those of every other zone are moved.
const ROW_LETTERS: i64 = 20;
const ROWS_MOVED: i64 = 5;
/// The side of a square, in metres.
const SQUARE_M: f64 = 100_000.0;

/// What is known of the region before anything is looked up.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    /// The short name, for paths.
    pub name: String,
    /// What people read.
    pub title: String,
    /// The middle: latitude and longitude in degrees.
    pub at: (f64, f64),
    /// From west to east and from south to north, in kilometres.
    pub size_km: (f64, f64),
    /// The file to write.
    pub file: PathBuf,
}

/// Where the sources are, or what stands for them in a test.
pub trait Sources {
    /// How many bytes each file has, or `None` where there is none.
    fn sizes(&self, urls: &[String]) -> Result<Vec<Option<u64>>, String>;
    /// The text at each address, or `None` where there is none.
    fn texts(&self, urls: &[String]) -> Result<Vec<Option<String>>, String>;
}

/// The sources on the network.
#[derive(Debug, Clone, Copy, Default)]
pub struct Online;

impl Sources for Online {
    fn sizes(&self, urls: &[String]) -> Result<Vec<Option<u64>>, String> {
        fetch::sizes(urls).map_err(|error| error.to_string())
    }

    fn texts(&self, urls: &[String]) -> Result<Vec<Option<String>>, String> {
        fetch::texts(urls).map_err(|error| error.to_string())
    }
}

/// A title as a name for paths: lower-case letters, digits and hyphens.
fn as_name(title: &str) -> String {
    let words: Vec<String> = title
        .to_lowercase()
        .split(|letter: char| !letter.is_ascii_lowercase() && !letter.is_ascii_digit())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect();
    words.join("-")
}

/// Numbers with commas between them, all finite.
fn numbers(words: &str) -> Option<Vec<f64>> {
    let all = words.split(',').map(|word| word.trim().parse().ok());
    all.map(|number| number.filter(|it: &f64| it.is_finite()))
        .collect()
}

fn a_title(words: &str) -> Result<String, String> {
    if as_name(words).is_empty() {
        return Err("a region needs a name with a letter from a to z in it".to_owned());
    }
    Ok(words.to_owned())
}

fn a_name(words: &str) -> Result<String, String> {
    if words.is_empty() || as_name(words) != words {
        return Err("it is lower-case letters, digits and hyphens".to_owned());
    }
    Ok(words.to_owned())
}

fn a_place(words: &str) -> Result<(f64, f64), String> {
    match numbers(words).as_deref() {
        Some(&[latitude, longitude])
            if latitude.abs() < MOST_LATITUDE_DEG && longitude.abs() <= 180.0 =>
        {
            Ok((latitude, longitude))
        }
        _ => Err(format!(
            "it is a latitude, a comma and a longitude in degrees, such as 37.8024,-122.4058, up \
             to {MOST_LATITUDE_DEG} degrees north and south"
        )),
    }
}

fn a_size(words: &str) -> Result<(f64, f64), String> {
    let is_fit = |km: f64| (SIZE_KM.0..=SIZE_KM.1).contains(&km);
    match numbers(words).as_deref() {
        Some(&[km]) if is_fit(km) => Ok((km, km)),
        Some(&[wide, long]) if is_fit(wide) && is_fit(long) => Ok((wide, long)),
        _ => Err(format!(
            "it is {} to {} kilometres, or two such numbers with a comma: west to east, and \
             south to north",
            SIZE_KM.0, SIZE_KM.1
        )),
    }
}

/// Somebody who answers questions: where the answers come from, and where the questions go.
pub struct Talk<'a> {
    /// The answers, one to a line.
    pub answers: &'a mut dyn BufRead,
    /// Where questions are written.
    pub questions: &'a mut dyn Write,
}

impl Talk<'_> {
    /// What `given` says, or else what is answered. An empty answer is `usual`. A wrong answer
    /// is asked for again, and something wrong that was given is an error.
    fn ask<T>(
        &mut self,
        question: &str,
        (given, usual): (Option<&String>, Option<&str>),
        reads: impl Fn(&str) -> Result<T, String>,
    ) -> Result<T, String> {
        if let Some(words) = given {
            return reads(words.trim()).map_err(|why| format!("{words:?}: {why}"));
        }
        let usual_words = usual.map(|words| format!(" [{words}]")).unwrap_or_default();
        loop {
            // Losing a question is no reason to stop: no answer comes then.
            let _ = write!(self.questions, "{question}{usual_words}\n> ");
            let _ = self.questions.flush();
            let mut line = String::new();
            let count = self.answers.read_line(&mut line);
            if count.map_err(|error| error.to_string())? == 0 {
                return Err(format!("no answer came to: {question}"));
            }
            let words = match (line.trim(), usual) {
                ("", Some(usual)) => usual,
                (words, _) => words,
            };
            match reads(words) {
                Ok(it) => return Ok(it),
                Err(why) => {
                    let _ = writeln!(self.questions, "That does not fit: {why}.");
                }
            }
        }
    }
}

impl Wanted {
    /// Takes what the options say, and asks for the rest.
    pub fn ask(
        options: &std::collections::HashMap<String, String>,
        talk: &mut Talk<'_>,
    ) -> Result<Self, String> {
        let option = |name: &str| options.get(name);
        let title = talk.ask(
            "What is the region called, as people read it?",
            (option("title"), None),
            a_title,
        )?;
        let name = as_name(&title);
        let name = talk.ask("And in file names?", (option("name"), Some(&name)), a_name)?;
        let at = talk.ask(
            "Where is its middle? Latitude and longitude in degrees, as maps show them for a \
             point, such as 37.8024,-122.4058",
            (option("at"), None),
            a_place,
        )?;
        let usual = USUAL_KM.to_string();
        let size_km = talk.ask(
            "How many kilometres is it from side to side? One number, or two: west to east, \
             south to north. A small one is built in minutes",
            (option("size"), Some(&usual)),
            a_size,
        )?;
        let file = option("out").map_or_else(
            || Path::new("regions").join(format!("{name}.region")),
            PathBuf::from,
        );
        Ok(Self {
            name,
            title,
            at,
            size_km,
            file,
        })
    }

    /// West, south, east and north, in degrees to a tenth of a second or so.
    fn sides_deg(&self) -> Result<[f64; 4], String> {
        let (latitude, longitude) = self.at;
        let (wide, long) = self.size_km;
        let north = long / 2.0 / DEGREE_KM;
        let east = wide / 2.0 / (DEGREE_KM * latitude.to_radians().cos());
        let round = |degrees: f64| (degrees * 1e4).round() / 1e4;
        let sides = [
            longitude - east,
            latitude - north,
            longitude + east,
            latitude + north,
        ]
        .map(round);
        let [west, _, east, _] = sides;
        if west < -180.0 || east > 180.0 {
            return Err("a region cannot go over the line where the day changes".to_owned());
        }
        Ok(sides)
    }
}

/// Points all over an area: latitude and longitude in degrees.
fn points_of(area: &GeoRect) -> Vec<(f64, f64)> {
    let along = |from: f64, to: f64, step: u32| {
        (from + (to - from) * f64::from(step) / f64::from(POINTS - 1)).to_degrees()
    };
    let all = (0..POINTS).flat_map(|row| (0..POINTS).map(move |column| (row, column)));
    all.map(|(row, column)| {
        (
            along(area.south_rad, area.north_rad, row),
            along(area.west_rad, area.east_rad, column),
        )
    })
    .collect()
}

/// The square of the grid of pictures that a place is in, as a path: `11/S/LT`.
fn square_at((latitude, longitude): (f64, f64)) -> Option<String> {
    let place = Geodetic::from_degrees(latitude, longitude, 0.0);
    let zone = UtmZone::containing(place);
    let (easting_m, northing_m) = zone.projection().forward(place);
    let band = BANDS.get(((latitude + 80.0) / 8.0).clamp(0.0, 19.0) as usize)?;
    let number = i64::from(zone.number);
    let column = (number - 1) % 3 * 8 + (easting_m / SQUARE_M).floor() as i64 - 1;
    let moved = if number % 2 == 0 { ROWS_MOVED } else { 0 };
    let row = ((northing_m / SQUARE_M).floor() as i64 + moved).rem_euclid(ROW_LETTERS);
    let letter = |index: i64| SQUARES.get(usize::try_from(index).ok()?);
    Some(format!(
        "{number}/{}/{}{}",
        char::from(*band),
        char::from(*letter(column)?),
        char::from(*letter(row)?)
    ))
}

/// A picture there is.
#[derive(Debug, Clone, PartialEq)]
struct Picture {
    /// Its path in the collection.
    path: String,
    /// The day, as YYYY-MM-DD.
    day: String,
    /// How much of it is under cloud, in percent.
    cloud: f64,
    /// How many of the points that were asked for are in it.
    covers: usize,
    /// What is against it; the least is best.
    against: f64,
}

/// The number after a name in the description of a picture.
fn number_in(text: &str, name: &str) -> Option<f64> {
    let (_, rest) = text.split_once(&format!("\"{name}\":"))?;
    let end = rest.find([',', '}'])?;
    rest.get(..end)?.trim().parse().ok()
}

/// The corners of what a picture shows: longitude and latitude in degrees.
fn outline_in(text: &str) -> Vec<(f64, f64)> {
    let rest = text
        .split_once("\"coordinates\":")
        .map_or("", |(_, rest)| rest);
    let end = rest.find("]]").unwrap_or(0);
    let words = rest
        .get(..end)
        .unwrap_or_default()
        .split(['[', ']', ',', ' ']);
    let numbers: Vec<f64> = words.filter_map(|word| word.parse().ok()).collect();
    let (pairs, _) = numbers.as_chunks::<2>();
    pairs.iter().map(|[east, north]| (*east, *north)).collect()
}

/// Whether a point is inside an outline.
fn is_inside(outline: &[(f64, f64)], (latitude, longitude): (f64, f64)) -> bool {
    let next = outline.iter().cycle().skip(1);
    let crossed = outline.iter().zip(next).filter(|(a, b)| {
        (a.1 > latitude) != (b.1 > latitude)
            && longitude < (b.0 - a.0) * (latitude - a.1) / (b.1 - a.1) + a.0
    });
    crossed.count() % 2 == 1
}

impl Picture {
    /// Reads the description of the picture at `path`, for these points.
    fn read(path: &str, text: &str, points: &[(f64, f64)]) -> Option<Self> {
        let day = text.split_once("\"datetime\": \"")?.1.get(..10)?.to_owned();
        let cloud = number_in(text, "eo:cloud_cover")?;
        let snow = number_in(text, "s2:snow_ice_percentage").unwrap_or(0.0);
        let sun_deg = number_in(text, "view:sun_elevation").unwrap_or(0.0);
        let outline = outline_in(text);
        Some(Self {
            path: path.to_owned(),
            day,
            cloud,
            covers: points.iter().filter(|it| is_inside(&outline, **it)).count(),
            against: cloud + snow - sun_deg * SUN_PER_CLOUD,
        })
    }
}

/// Which squares have all points in them between them, those with the most first.
fn squares_of(points: &[(f64, f64)]) -> Vec<(String, Vec<(f64, f64)>)> {
    let mut squares: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
    for point in points {
        if let Some(square) = square_at(*point) {
            squares.entry(square).or_default().push(*point);
        }
    }
    let mut squares: Vec<_> = squares.into_iter().collect();
    squares.sort_by_key(|(_, points)| std::cmp::Reverse(points.len()));
    squares
}

/// The best pictures of each square, best first.
fn pictures(sources: &dyn Sources, area: &GeoRect) -> Result<Vec<Vec<Picture>>, String> {
    let mut found: Vec<Vec<Picture>> = Vec::new();
    for (square, points) in squares_of(&points_of(area)) {
        let months: Vec<String> = (1..=12)
            .map(|month| sentinel2::list_url(&format!("{square}/{PICTURES_OF}/{month}/")))
            .collect();
        let paths: Vec<String> = (sources.texts(&months)?.iter().flatten())
            .flat_map(|list| sentinel2::listed(list))
            .collect();
        let urls: Vec<String> = paths.iter().map(|it| sentinel2::about_url(it)).collect();
        let about = sources.texts(&urls)?;
        let mut these: Vec<Picture> = (paths.iter().zip(&about))
            .filter_map(|(path, text)| Picture::read(path, text.as_deref()?, &points))
            .filter(|picture| picture.covers > 0)
            .collect();
        these.sort_by(|a, b| {
            let more = b.covers.cmp(&a.covers);
            more.then(a.against.total_cmp(&b.against))
                .then(a.path.cmp(&b.path))
        });
        these.truncate(1 + MORE_PICTURES);
        if these.is_empty() {
            return Err(format!("there is no picture of the square {square}"));
        }
        found.push(these);
    }
    Ok(found)
}

/// Names of files, each with its size in bytes.
type Sizes = Vec<(String, u64)>;

/// The tiles of ground heights under an area: what the line in the file calls them, and each
/// with its size in bytes. The finer ones are taken if they are there for all of its land.
fn heights(sources: &dyn Sources, area: &GeoRect) -> Result<(&'static str, Sizes), String> {
    let degrees = |from: f64, to: f64| {
        let (from, to) = (from.to_degrees().floor(), to.to_degrees().ceil());
        from as i32..to as i32
    };
    let (rows, columns) = (
        degrees(area.south_rad, area.north_rad),
        degrees(area.west_rad, area.east_rad),
    );
    let corners: Vec<(i32, i32)> = rows
        .rev()
        .flat_map(|south| columns.clone().map(move |west| (south, west)))
        .collect();
    let there = |name: &dyn Fn(i32, i32) -> String,
                 download: fn(&str, &Path) -> fetch::Download| {
        let names: Vec<String> = corners.iter().map(|(s, w)| name(*s, *w)).collect();
        let urls: Vec<String> = (names.iter())
            .map(|name| download(name, Path::new("")).url)
            .collect();
        let sizes = sources.sizes(&urls)?;
        let all = names.into_iter().zip(sizes);
        Ok::<_, String>(
            all.map(|(name, size)| Some((name, size?)))
                .collect::<Vec<_>>(),
        )
    };
    let coarse = there(&copernicus::tile_at, copernicus::download)?;
    let fine = there(&usgs::tile_at, usgs::download)?;
    // What neither has is sea.
    let has_fine = fine
        .iter()
        .zip(&coarse)
        .all(|(a, b)| a.is_some() || b.is_none());
    let (kind, tiles) = if has_fine {
        ("usgs-3dep-13", fine)
    } else {
        (copernicus::KIND, coarse)
    };
    let tiles: Sizes = tiles.into_iter().flatten().collect();
    if tiles.is_empty() {
        return Err("there are no ground heights: it is all sea there".to_owned());
    }
    Ok((kind, tiles))
}

/// A region file, and what there is to say of it.
#[derive(Debug, Clone, PartialEq)]
pub struct NewRegion {
    /// The text of the file.
    pub text: String,
    /// How many bytes its sources are to download, the map aside.
    pub bytes: u64,
    /// How many tiles of ground it has.
    pub tiles: usize,
    /// What the ground heights are from.
    pub heights: &'static str,
}

/// Looks up what covers a region, and writes its file.
pub fn look_up(wanted: &Wanted, sources: &dyn Sources) -> Result<NewRegion, String> {
    let [west, south, east, north] = wanted.sides_deg()?;
    let bounds = GeoRect::from_degrees(west, south, east, north);
    let tiles = tiles_of(&plan(&bounds, FINEST_LEVEL, ""));
    let (kind, tiles_of_heights) = heights(sources, &detailed_area(&tiles, &bounds))?;
    let pictures = pictures(sources, &bounds)?;
    let files: BTreeSet<String> = (pictures.iter())
        .filter_map(|these| these.first())
        .map(|picture| sentinel2::download(&picture.path, Path::new("")).url)
        .collect();
    let files: Vec<String> = files.into_iter().collect();
    let of_pictures: u64 = sources.sizes(&files)?.into_iter().flatten().sum();
    let of_heights: u64 = tiles_of_heights.iter().map(|(_, size)| size).sum();
    let names: Vec<&str> = tiles_of_heights
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    let heights_from = if kind == copernicus::KIND {
        "Ground heights at about 30 m, from the Copernicus elevation model: of the surface, so\n\
         # woods and large buildings are low hills in it. It is for where the USGS has none."
    } else {
        "Ground heights at about 10 m, from the USGS 3D Elevation Program."
    };
    let mut imagery = String::new();
    for these in &pictures {
        for (at, it) in these.iter().enumerate() {
            let line = format!("imagery sentinel-2-l2a {} {}", it.path, it.day);
            let mark = if at == 0 { "" } else { "# " };
            imagery.push_str(&format!("# {:.1}% cloud:\n{mark}{line}\n", it.cloud));
        }
    }
    let text = format!(
        "# {title}.
#
# One fact per line. The pipeline needs nothing else to build the region. docs/new-region.md
# says what else may stand here.

name {name}
title {title}

# The area built at full detail: west, south, east, north, in degrees.
bounds {west} {south} {east} {north}

# Pictures of the ground are from before this day, as the map is.
snapshot-before {PICTURES_BEFORE}

# {heights_from}
elevation {kind} {heights}

# Ground colour at 10 m, from the clearest Sentinel-2 pictures of {PICTURES_OF}. The cloud is that of
# the whole picture, 110 km wide. Should one lie here, take the next: put the # before the other.
{imagery}
# Heights for the rest of the globe and the surroundings.
global-elevation terrarium

# Buildings, roads and names from Overture Maps, the release of 18 December 2024.
built overture {MAP_RELEASE}

# Names and borders of the whole world, and the colour of its land from afar.
world natural-earth v5.1.2
land-cover natural-earth

# How often houses and larger buildings are in each style, and which trees stand along streets
# and in gardens, each with its share. These are only examples: say what it is like there.
# house-styles {styles}
# block-styles plain 60 contemporary 20 mid-century 20
# street-trees sweetgum 50 camphor-tree 30 jacaranda 20
# garden-trees tree 60 olive 20 orange-tree 20
",
        title = wanted.title,
        name = wanted.name,
        heights = names.join(" "),
        styles = "traditional 40 cottage 30 contemporary 20 ranch 10",
    );
    // What is written is read before anybody relies on it.
    Region::parse(&text).map_err(|error| error.to_string())?;
    Ok(NewRegion {
        text,
        bytes: of_heights + of_pictures,
        tiles: tiles.len(),
        heights: kind,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Sources with heights of the USGS in the west alone, and two pictures a year.
    struct Few;

    const ABOUT: &str = r#"{"properties": {"eo:cloud_cover": CLOUD, "view:sun_elevation": 50.5,
        "s2:snow_ice_percentage": 0.0, "datetime": "2024-MONTH-04T18:45:03.178000Z"},
        "geometry": {"type": "Polygon", "coordinates": [[[-180.0, -80.0], [180.0, -80.0],
        [180.0, 80.0], [-180.0, 80.0], [-180.0, -80.0]]]}}"#;

    impl Sources for Few {
        fn sizes(&self, urls: &[String]) -> Result<Vec<Option<u64>>, String> {
            let is_there = |url: &String| !url.contains("USGS") || url.contains("w12");
            Ok(urls
                .iter()
                .map(|url| is_there(url).then_some(1_000))
                .collect())
        }

        fn texts(&self, urls: &[String]) -> Result<Vec<Option<String>>, String> {
            let answer = |url: &String| {
                if let Some((_, prefix)) = url.split_once("prefix=") {
                    let month = prefix
                        .trim_end_matches("/&delimiter=/")
                        .rsplit('/')
                        .next()?;
                    let is_there = ["3", "9"].contains(&month);
                    let (prefix, _) = prefix.split_once('&')?;
                    let name = format!("<Prefix>{prefix}PIC_{month}/</Prefix>");
                    return Some(if is_there { name } else { String::new() });
                }
                let (month, cloud) = if url.contains("PIC_3") {
                    ("03", "0.5")
                } else {
                    ("09", "7")
                };
                Some(ABOUT.replace("CLOUD", cloud).replace("MONTH", month))
            };
            Ok(urls.iter().map(answer).collect())
        }
    }

    fn asked(options: &[(&str, &str)], answers: &str) -> (Result<Wanted, String>, String) {
        let options: HashMap<String, String> = (options.iter())
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
            .collect();
        let mut questions = Vec::new();
        let wanted = Wanted::ask(
            &options,
            &mut Talk {
                answers: &mut answers.as_bytes(),
                questions: &mut questions,
            },
        );
        (wanted, String::from_utf8(questions).unwrap())
    }

    #[test]
    fn what_is_not_given_is_asked_for_until_it_fits() {
        let (wanted, questions) = asked(&[], "Telegraph Hill\n\nhere\n37.8024, -122.4058\n\n");
        let wanted = wanted.unwrap();
        assert_eq!(wanted.name, "telegraph-hill");
        assert_eq!(wanted.at, (37.8024, -122.4058));
        assert_eq!(wanted.size_km, (USUAL_KM, USUAL_KM));
        assert_eq!(wanted.file, Path::new("regions/telegraph-hill.region"));
        assert!(questions.contains("[telegraph-hill]"), "{questions}");
        assert_eq!(questions.matches("does not fit").count(), 1);
        // What is given is not asked for, and is an error if it is wrong.
        let given = [
            ("title", "A"),
            ("name", "a"),
            ("at", "1,2"),
            ("size", "3,4"),
        ];
        let (wanted, questions) = asked(&given, "");
        assert_eq!(wanted.unwrap().size_km, (3.0, 4.0));
        assert!(questions.is_empty());
        assert!(asked(&[("title", "A"), ("at", "95,2")], "\n").0.is_err());
        assert!(asked(&[], "A\n").0.unwrap_err().contains("no answer"));
    }

    #[test]
    fn a_square_of_the_grid_is_found_everywhere() {
        for (place, square) in [
            ((34.0, -118.5), "11/S/LT"),
            ((52.52, 13.4), "33/U/UU"),
            ((-33.86, 151.21), "56/H/LH"),
            ((37.8, -122.41), "10/S/EG"),
            ((-22.91, -43.2), "23/K/PQ"),
            ((35.68, 139.77), "54/S/UE"),
        ] {
            assert_eq!(square_at(place).as_deref(), Some(square));
        }
    }

    #[test]
    fn a_region_file_is_written_that_reads() {
        let wanted = |at: &str| {
            let given = [
                ("title", "New Town"),
                ("name", "new-town"),
                ("at", at),
                ("size", "4"),
            ];
            asked(&given, "").0.unwrap()
        };
        let made = look_up(&wanted("37.8024,-122.4058"), &Few).unwrap();
        let region = Region::parse(&made.text).unwrap();
        assert_eq!(region.title, "New Town");
        assert_eq!(made.heights, "usgs-3dep-13");
        let heights = &region.elevation.arguments;
        assert!(heights.contains(&"n38w123".to_owned()), "{heights:?}");
        // The clear one is taken, and the other is there to choose.
        let [picture] = &region.imagery[..] else {
            panic!("{:?}", region.imagery)
        };
        assert_eq!(picture.arguments, ["10/S/EG/2024/3/PIC_3", "2024-03-04"]);
        assert!(
            made.text
                .contains("# imagery sentinel-2-l2a 10/S/EG/2024/9/PIC_9")
        );
        assert_eq!(
            made.bytes,
            1_000 * (region.elevation.arguments.len() as u64 + 1)
        );
        // Where the finer heights are missing the others are taken.
        let made = look_up(&wanted("52.52,13.4"), &Few).unwrap();
        let region = Region::parse(&made.text).unwrap();
        assert_eq!(region.elevation.kind, copernicus::KIND);
        let heights = &region.elevation.arguments;
        assert!(heights.contains(&"N52_E013".to_owned()), "{heights:?}");
        // Every example in a comment is one that reads.
        let examples = made
            .text
            .replace("\n# house-", "\nhouse-")
            .replace("\n# block-", "\nblock-");
        let examples = examples
            .replace("\n# street-", "\nstreet-")
            .replace("\n# garden-", "\ngarden-");
        let region = Region::parse(&examples).unwrap();
        assert_eq!((region.styles.len(), region.trees.len()), (2, 2));
    }

    #[test]
    fn a_picture_that_shows_only_a_part_comes_after_one_that_shows_all() {
        let whole = ABOUT.replace("CLOUD", "9").replace("MONTH", "01");
        let part = whole
            .replace("180.0, 80.0", "180.0, 1.0")
            .replace("\": 9", "\": 0");
        let points = [(0.0, 0.0), (40.0, 0.0)];
        let read = |text: &str| Picture::read("a", text, &points).unwrap().covers;
        assert_eq!((read(&whole), read(&part)), (2, 1));
    }
}
