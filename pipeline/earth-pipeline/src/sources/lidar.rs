//! What stands on the ground, as a laser measured it from an aeroplane: the point clouds of the
//! USGS 3D Elevation Program, which are in the public domain.
//!
//! The program's public archive keeps each survey as an octree of small files (Entwine Point
//! Tiles). Those at the top hold few points spread over the whole survey, and each level below
//! adds more between them, so a region reads only its own columns of the tree, down to the level
//! whose points are as close together as it needs. They are not kept: they are made into a
//! [`Survey`] as they arrive, which is, and is a quarter of their size.

use super::SourceRecord;
use crate::fetch::{Download, fetch_all};
use crate::survey::{Survey, SurveyBuilder};
use earth_import_points::each_return;
use ow_geo::GeoRect;
use ow_null::NullCodec;
use ow_port_codec::{CodecPort, DataFormat, Value};
use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4};
use std::path::{Path, PathBuf};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex};

/// Where the surveys are published.
const BASE_URL: &str = "https://s3-us-west-2.amazonaws.com/usgs-lidar-public";
/// The radius of the sphere that the archive's coordinates (EPSG:3857) are drawn from, in metres.
const SPHERE_M: f64 = 6_378_137.0;
/// How many files of points are fetched at once, and threads read them.
const FILES_AT_ONCE: usize = 200;
/// What the archive writes in place of a count where another file goes on with the tree.
const GOES_ON: i64 = -1;
/// Times in the files count from this many seconds after the start of GPS time.
const GPS_ADJUSTED_S: f64 = 1.0e9;
/// The first day of GPS time, 6 January 1980, in days after 1 January 1970.
const GPS_FIRST_DAY: i64 = 3_657;
const DAY_S: f64 = 86_400.0;
/// What the points say they are.
const KIND_GROUND: u8 = 2;
const KIND_WATER: u8 = 9;
const KIND_BRIDGE: u8 = 17;
/// Birds, haze and echoes from below, and what was left out of the survey itself.
const KINDS_OF_NOISE: [u8; 4] = [7, 18, 20, 22];

/// A survey as a region file names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    /// Its name in the archive.
    pub name: String,
    /// The last day on which any of its points here was measured, as YYYY-MM-DD.
    pub date: String,
    /// How many levels of the tree are read.
    pub levels: u32,
}

impl Chosen {
    /// Reads the words after `usgs-lidar` in a region file.
    pub fn parse(words: &[String]) -> Result<Self, String> {
        let [name, date, levels] = words else {
            return Err("a survey needs its name, its last day and how many levels".to_owned());
        };
        let levels = levels.parse().ok().filter(|it| (1..=20).contains(it));
        Ok(Self {
            name: name.clone(),
            date: date.clone(),
            levels: levels.ok_or("a survey has from 1 to 20 levels")?,
        })
    }

    /// How the source is recorded in the manifest.
    pub fn record(&self) -> SourceRecord {
        SourceRecord {
            layer: "survey".to_owned(),
            name: "USGS 3D Elevation Program, lidar point cloud".to_owned(),
            version: format!("{}, {} levels", self.name, self.levels),
            date: Some(self.date.clone()),
            licence: "US public domain".to_owned(),
            attribution: "Elevation: U.S. Geological Survey, 3D Elevation Program".to_owned(),
            urls: vec![format!("{BASE_URL}/{}/ept.json", self.name)],
        }
    }

    /// Reads the survey of `area`, from the cache if it is there.
    pub fn load(&self, area: &GeoRect, cache: &Path) -> Result<Survey, String> {
        let folder = cache.join("lidar").join(&self.name);
        let degrees = |it: f64| format!("{:.4}", it.to_degrees());
        let corners = [area.west_rad, area.south_rad, area.east_rad, area.north_rad];
        let name = format!("{}_{}", self.levels, corners.map(degrees).join("_"));
        let points = folder.join("points");
        if Survey::is_large(area) {
            std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
            let tree = Tree::open(&self.name, &folder)?;
            let kept = folder.join(format!("{name}.pages"));
            return Survey::in_parts(&kept, area, &self.date, &mut |part, builder| {
                let files = tree.files_over(part, self.levels, &folder)?;
                self.measure(part, builder, &files, &points)
            });
        }
        let kept = folder.join(format!("{name}.survey"));
        if let Some(survey) = Survey::read(&kept, area) {
            return Ok(survey);
        }
        let tree = Tree::open(&self.name, &folder)?;
        let files = tree.files_over(area, self.levels, &folder)?;
        let (survey, _) = self.measure(area, SurveyBuilder::new(area), &files, &points)?;
        survey.write(&kept)?;
        Ok(survey)
    }

    /// Fetches these files of the tree and makes them a survey, and says on which day the last of
    /// it was measured.
    fn measure(
        &self,
        area: &GeoRect,
        builder: SurveyBuilder,
        files: &[String],
        folder: &Path,
    ) -> Result<(Survey, String), String> {
        let builder = Mutex::new(builder);
        let last_s = Mutex::new(0.0_f64);
        let problem: Mutex<Option<String>> = Mutex::new(None);
        let note = |message: String| {
            if let Ok(mut problem) = problem.lock() {
                problem.get_or_insert(message);
            }
        };
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        // One batch is fetched while another is read.
        let (send, receive) = sync_channel::<PathBuf>(FILES_AT_ONCE);
        let receive = Arc::new(Mutex::new(receive));
        std::thread::scope(|scope| {
            for _ in 0..threads {
                let receive = Arc::clone(&receive);
                let (builder, last_s, note) = (&builder, &last_s, &note);
                scope.spawn(move || {
                    loop {
                        let next = receive.lock().ok().and_then(|it| it.recv().ok());
                        let Some(path) = next else { break };
                        match measured(&path, area) {
                            Ok((points, seconds)) => {
                                if let (Ok(mut builder), Ok(mut last)) =
                                    (builder.lock(), last_s.lock())
                                {
                                    points.iter().for_each(|point| builder.add(point));
                                    *last = last.max(seconds);
                                }
                            }
                            Err(message) => note(message),
                        }
                        // It can be fetched again; the survey is what is kept.
                        let _ = std::fs::remove_file(&path);
                    }
                });
            }
            for batch in files.chunks(FILES_AT_ONCE) {
                let downloads: Vec<Download> = batch
                    .iter()
                    .map(|key| Download {
                        url: format!("{BASE_URL}/{}/ept-data/{key}.laz", self.name),
                        path: folder.join(format!("{key}.laz")),
                    })
                    .collect();
                if let Err(error) = fetch_all(&downloads) {
                    note(error.to_string());
                    break;
                }
                for download in downloads {
                    if send.send(download.path).is_err() {
                        break;
                    }
                }
            }
            drop(send);
        });
        if let Some(problem) = problem.into_inner().unwrap_or_default() {
            return Err(problem);
        }
        // Dates written like this compare rightly as text.
        let last = day_of(last_s.into_inner().unwrap_or_default());
        if last > self.date {
            return Err(format!(
                "{} was measured until {last} here, and the region file says {}",
                self.name, self.date
            ));
        }
        let builder = builder.into_inner().map_err(|error| error.to_string())?;
        Ok((builder.finish(), last))
    }
}

/// One measured point, ready for the survey.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Where it is, in degrees.
    pub longitude_deg: f64,
    /// Where it is, in degrees.
    pub latitude_deg: f64,
    /// How high it is, in metres above the sea.
    pub height_m: f32,
    /// What it is.
    pub kind: PointKind,
    /// Whether its flash had several echoes, as it has from leaves and wires.
    pub is_soft: bool,
}

/// What a measured point is, as the survey says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointKind {
    /// The bare ground.
    Ground,
    /// The sea, a pool or a pond.
    Water,
    /// The deck of a bridge.
    Bridge,
    /// Anything else: roofs, trees, cars. The survey does not tell them apart.
    Other,
}

/// The points of a file that are in `area`, and when the last of them was measured, in
/// seconds of GPS time.
fn measured(path: &Path, area: &GeoRect) -> Result<(Vec<Point>, f64), String> {
    let describe = |error: String| format!("{}: {error}", path.display());
    let bytes = std::fs::read(path).map_err(|error| describe(error.to_string()))?;
    let (mut points, mut last_s) = (Vec::new(), 0.0_f64);
    each_return(bytes, &mut |point| {
        let longitude = point.x / SPHERE_M;
        let latitude = 2.0 * (point.y / SPHERE_M).exp().atan() - FRAC_PI_2;
        if KINDS_OF_NOISE.contains(&point.kind) || !area.contains(latitude, longitude) {
            return;
        }
        last_s = last_s.max(point.seconds + GPS_ADJUSTED_S);
        points.push(Point {
            longitude_deg: longitude.to_degrees(),
            latitude_deg: latitude.to_degrees(),
            height_m: point.z as f32,
            kind: match point.kind {
                KIND_GROUND => PointKind::Ground,
                KIND_WATER => PointKind::Water,
                KIND_BRIDGE => PointKind::Bridge,
                _ => PointKind::Other,
            },
            is_soft: point.echoes > 1,
        });
    })
    .map_err(describe)?;
    Ok((points, last_s))
}

/// The day of a time in seconds of GPS time, as YYYY-MM-DD.
fn day_of(seconds: f64) -> String {
    let days = (seconds / DAY_S).floor() as i64 + GPS_FIRST_DAY;
    // Howard Hinnant's reckoning of the civil calendar, in years that begin in March.
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let date = day - (153 * month + 2) / 5 + 1;
    let (month, later) = if month < 10 {
        (month + 3, 0)
    } else {
        (month - 9, 1)
    };
    format!("{:04}-{month:02}-{date:02}", era * 400 + year + later)
}

/// The octree of a survey.
#[derive(Debug, Clone, PartialEq)]
struct Tree {
    name: String,
    /// The corner of its cube that is least in all three ways, and how long its sides are, in
    /// the metres of its coordinates.
    west: f64,
    south: f64,
    side: f64,
}

fn json(path: &Path) -> Result<Value, String> {
    let describe = |error: String| format!("{}: {error}", path.display());
    let bytes = std::fs::read(path).map_err(|error| describe(error.to_string()))?;
    NullCodec
        .decode_data(DataFormat::Json, &bytes)
        .map_err(|error| describe(error.to_string()))
}

impl Tree {
    fn open(name: &str, folder: &Path) -> Result<Self, String> {
        let overview = Download {
            url: format!("{BASE_URL}/{name}/ept.json"),
            path: folder.join("ept.json"),
        };
        fetch_all(std::slice::from_ref(&overview)).map_err(|error| error.to_string())?;
        let overview = json(&overview.path)?;
        let Some(Value::Array(sides)) = overview.get("bounds") else {
            return Err(format!("{name} does not say where it is"));
        };
        let sides: Vec<f64> = sides.iter().filter_map(Value::as_f64).collect();
        let [west, south, _, east, ..] = sides[..] else {
            return Err(format!("{name} does not say where it is"));
        };
        let code = overview.get("srs").and_then(|srs| srs.get("horizontal"));
        if code.and_then(Value::as_str) != Some("3857") {
            return Err(format!("{name} is not in the archive's usual coordinates"));
        }
        Ok(Self {
            name: name.to_owned(),
            west,
            south,
            side: east - west,
        })
    }

    /// Whether a box of the tree, named by its level and its place from west and south, may hold
    /// points of an area, given as west, south, east and north in the tree's metres.
    fn touches(&self, level: u32, column: f64, row: f64, area: [f64; 4]) -> bool {
        let side = self.side / 2.0_f64.powi(level as i32);
        let (west, south) = (self.west + column * side, self.south + row * side);
        west <= area[2] && west + side >= area[0] && south <= area[3] && south + side >= area[1]
    }

    /// The names of the files that hold points of `area`, down to so many levels.
    fn files_over(
        &self,
        area: &GeoRect,
        levels: u32,
        folder: &Path,
    ) -> Result<Vec<String>, String> {
        let north = |latitude: f64| SPHERE_M * (FRAC_PI_4 + latitude / 2.0).tan().ln();
        let area = [
            area.west_rad * SPHERE_M,
            north(area.south_rad),
            area.east_rad * SPHERE_M,
            north(area.north_rad),
        ];
        let mut files = BTreeMap::new();
        let mut wanted = vec!["0-0-0-0".to_owned()];
        while !wanted.is_empty() {
            let downloads: Vec<Download> = wanted
                .iter()
                .map(|key| Download {
                    url: format!("{BASE_URL}/{}/ept-hierarchy/{key}.json", self.name),
                    path: folder.join("tree").join(format!("{key}.json")),
                })
                .collect();
            fetch_all(&downloads).map_err(|error| error.to_string())?;
            wanted.clear();
            for download in &downloads {
                let Value::Map(boxes) = json(&download.path)? else {
                    return Err(format!("{}: no list of boxes", download.path.display()));
                };
                for (key, count) in boxes {
                    let parts: Vec<u32> = key.split('-').filter_map(|it| it.parse().ok()).collect();
                    let [level, column, row, _] = parts[..] else {
                        continue;
                    };
                    if level > levels || !self.touches(level, column.into(), row.into(), area) {
                        continue;
                    }
                    match count.as_i64() {
                        Some(GOES_ON) => wanted.push(key),
                        Some(count) if count > 0 => {
                            files.insert((level, column, row, key), ());
                        }
                        _ => {}
                    }
                }
            }
        }
        Ok(files.into_keys().map(|(_, _, _, key)| key).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_told_from_gps_time() {
        assert_eq!(day_of(0.0), "1980-01-06");
        assert_eq!(day_of(1.0e9), "2011-09-14");
        // Noon on 4 December 2023, the day most of Santa Monica was measured.
        assert_eq!(day_of(1_385_726_418.0), "2023-12-04");
    }

    #[test]
    fn a_survey_is_named_with_its_day_and_levels() {
        let words = |text: &str| text.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let chosen = Chosen::parse(&words("CA_X 2023-12-08 10")).unwrap();
        assert_eq!((chosen.levels, chosen.date.as_str()), (10, "2023-12-08"));
        assert_eq!(chosen.record().date.as_deref(), Some("2023-12-08"));
        for bad in [
            "CA_X 2023-12-08",
            "CA_X 2023-12-08 0",
            "CA_X 2023-12-08 many",
        ] {
            assert!(Chosen::parse(&words(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn boxes_of_the_tree_are_found_by_where_they_are() {
        let tree = Tree {
            name: "x".to_owned(),
            west: 0.0,
            south: 0.0,
            side: 1_000.0,
        };
        let area = [600.0, 100.0, 700.0, 200.0];
        assert!(tree.touches(0, 0.0, 0.0, area));
        assert!(tree.touches(1, 1.0, 0.0, area));
        assert!(!tree.touches(1, 0.0, 0.0, area));
        assert!(!tree.touches(1, 1.0, 1.0, area));
        assert!(tree.touches(3, 5.0, 1.0, area));
    }
}
