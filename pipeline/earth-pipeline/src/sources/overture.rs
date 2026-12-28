//! Buildings, roads, water and names from Overture Maps.
//!
//! Overture publishes monthly and keeps only recent releases. The release
//! named in the region file is read from the public archive kept by Fused on
//! Source Cooperative, where each collection is a folder of large Parquet
//! files sorted by place, with a `_metadata` file that says which part of
//! which file covers where. Only the parts that touch the region are fetched.

use crate::fetch::{Download, fetch_all};
use crate::ranges::HttpRanges;
use crate::sources::SourceRecord;
use earth_table_parquet::{Table, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Where the archive of Overture releases lives.
const ARCHIVE: &str =
    "https://s3.us-west-2.amazonaws.com/us-west-2.opendata.source.coop/fused/overture";

/// The collections the pipeline reads, as folders below a release.
pub mod collections {
    /// Building outlines. The archive splits them into five folders.
    pub const BUILDINGS: [&str; 5] = [
        "theme=buildings/type=building/part=0",
        "theme=buildings/type=building/part=1",
        "theme=buildings/type=building/part=2",
        "theme=buildings/type=building/part=3",
        "theme=buildings/type=building/part=4",
    ];
    /// Road, rail and path centre lines.
    pub const SEGMENTS: &str = "theme=transportation/type=segment";
    /// Named places such as cities and neighbourhoods.
    pub const DIVISIONS: &str = "theme=divisions/type=division";
    /// Structures that are not buildings, such as piers and bridges.
    pub const INFRASTRUCTURE: &str = "theme=base/type=infrastructure";
    /// Places people go: shops, cafes, stations and the rest.
    pub const PLACES: &str = "theme=places/type=place";
    /// Lakes, ponds, creeks and swimming pools.
    pub const WATER: &str = "theme=base/type=water";
    /// What land is used for, such as sports grounds and golf courses.
    pub const LAND_USE: &str = "theme=base/type=land_use";
    /// Natural features of the land, such as peaks.
    pub const LAND: &str = "theme=base/type=land";
}

/// A rectangle in degrees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Box2 {
    /// The west edge, in degrees.
    pub west: f64,
    /// The south edge, in degrees.
    pub south: f64,
    /// The east edge, in degrees.
    pub east: f64,
    /// The north edge, in degrees.
    pub north: f64,
}

impl Box2 {
    /// Whether two rectangles overlap or touch.
    pub fn touches(&self, other: &Box2) -> bool {
        self.west <= other.east
            && other.west <= self.east
            && self.south <= other.north
            && other.south <= self.north
    }
}

/// One row of a collection: its columns by name.
pub type Row = Vec<(String, Value)>;

/// The value of a column in a row.
pub fn column<'a>(row: &'a Row, name: &str) -> Option<&'a Value> {
    row.iter()
        .find(|(column, _)| column == name)
        .map(|(_, value)| value)
}

/// The rectangle around a row's shape, from its `bbox` column.
pub fn row_box(row: &Row) -> Option<Box2> {
    let bbox = column(row, "bbox")?;
    let number = |name: &str| bbox.get(name).and_then(Value::as_f64);
    Some(Box2 {
        west: number("xmin")?,
        south: number("ymin")?,
        east: number("xmax")?,
        north: number("ymax")?,
    })
}

/// One release of Overture, read through a cache folder.
#[derive(Debug, Clone)]
pub struct Overture {
    release: String,
    cache: PathBuf,
}

impl Overture {
    /// The release named `release`, such as `2024-12-18-0`, cached below
    /// `cache`.
    pub fn new(release: &str, cache: &Path) -> Self {
        Self {
            release: release.to_owned(),
            cache: cache.join("overture").join(release),
        }
    }

    /// The day the release was published, as YYYY-MM-DD.
    pub fn date(&self) -> String {
        self.release.chars().take(10).collect()
    }

    fn url(&self, collection: &str, file: &str) -> String {
        format!("{ARCHIVE}/{}/{collection}/{file}", self.release)
    }

    fn folder(&self, collection: &str) -> PathBuf {
        self.cache.join(collection.replace(['=', '/'], "_"))
    }

    /// Every row of a collection whose rectangle touches `area`, with the
    /// named columns and `bbox`.
    pub fn rows(
        &self,
        collection: &str,
        area: &Box2,
        columns: &[&str],
    ) -> Result<Vec<Row>, String> {
        let mut rows = Vec::new();
        self.each_group(collection, area, columns, &mut |group| rows.extend(group))?;
        Ok(rows)
    }

    /// Hands `take` the rows of a collection whose rectangle touches `area`,
    /// one row group of the archive at a time and in the order [`Self::rows`]
    /// gives them, so that a city's worth of rows is never held at once.
    pub fn each_group(
        &self,
        collection: &str,
        area: &Box2,
        columns: &[&str],
        take: &mut dyn FnMut(Vec<Row>),
    ) -> Result<(), String> {
        let folder = self.folder(collection);
        let metadata = Download {
            url: self.url(collection, "_metadata"),
            path: folder.join("_metadata"),
        };
        fetch_all(std::slice::from_ref(&metadata)).map_err(|error| error.to_string())?;
        let describe = |error: earth_table_parquet::TableError| format!("{collection}: {error}");
        let overview = Table::open_file(&metadata.path).map_err(describe)?;

        // Which row groups of which files touch the area. A group's place
        // within its own file is its place among that file's groups here.
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        let mut wanted: BTreeMap<String, Vec<(usize, u64)>> = BTreeMap::new();
        for group in 0..overview.row_group_count() {
            let Some(file) = overview.group_file_path(group) else {
                return Err(format!(
                    "{collection}: the metadata names no file for a row group"
                ));
            };
            let within = seen.entry(file.clone()).or_insert(0);
            let position = *within;
            *within += 1;
            let range = |name: &str| overview.group_range(group, name);
            let touches = match (
                range("bbox.xmin"),
                range("bbox.xmax"),
                range("bbox.ymin"),
                range("bbox.ymax"),
            ) {
                (Some(xmin), Some(xmax), Some(ymin), Some(ymax)) => Box2 {
                    west: xmin.0,
                    south: ymin.0,
                    east: xmax.1,
                    north: ymax.1,
                }
                .touches(area),
                // Without statistics the group has to be read to find out.
                _ => true,
            };
            if touches {
                wanted
                    .entry(file)
                    .or_default()
                    .push((position, overview.rows_in_group(group)));
            }
        }

        let mut with_box: Vec<&str> = columns.to_vec();
        if !with_box.contains(&"bbox") {
            with_box.push("bbox");
        }
        for (file, groups) in wanted {
            let source = HttpRanges::open(
                &self.url(collection, &file),
                &folder.join(file.replace('/', "_")),
            )?;
            let table = Table::open(Arc::new(source)).map_err(describe)?;
            for (group, expected_rows) in groups {
                if table.rows_in_group(group) != expected_rows {
                    return Err(format!(
                        "{collection}/{file}: row group {group} has {} rows where the metadata \
                         says {expected_rows}",
                        table.rows_in_group(group)
                    ));
                }
                let mut rows = table.read_group(group, &with_box).map_err(describe)?;
                rows.retain(|row| row_box(row).is_some_and(|rectangle| rectangle.touches(area)));
                take(rows);
            }
        }
        Ok(())
    }

    /// The record of this source for the manifest.
    pub fn record(&self) -> SourceRecord {
        SourceRecord {
            layer: "built".to_owned(),
            name: "Overture Maps".to_owned(),
            version: self.release.clone(),
            date: Some(self.date()),
            licence: "ODbL 1.0 (buildings, transportation, base); CDLA Permissive 2.0 (places); \
                      ODbL 1.0 and CC BY 4.0 (divisions)"
                .to_owned(),
            attribution: "Buildings, roads and names: Overture Maps Foundation and \
                          OpenStreetMap contributors"
                .to_owned(),
            urls: vec![format!("{ARCHIVE}/{}/", self.release)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangles_that_share_only_an_edge_touch() {
        let a = Box2 {
            west: 0.0,
            south: 0.0,
            east: 1.0,
            north: 1.0,
        };
        let beside = Box2 {
            west: 1.0,
            east: 2.0,
            ..a
        };
        let apart = Box2 {
            west: 1.5,
            east: 2.0,
            ..a
        };
        assert!(a.touches(&beside) && beside.touches(&a));
        assert!(!a.touches(&apart));
    }

    #[test]
    fn a_release_knows_its_date_and_a_row_its_rectangle() {
        let overture = Overture::new("2024-12-18-0", Path::new("cache"));
        assert_eq!(overture.date(), "2024-12-18");
        assert!(overture.record().urls[0].ends_with("/2024-12-18-0/"));
        let row: Row = vec![(
            "bbox".to_owned(),
            Value::Record(vec![
                ("xmin".to_owned(), Value::Float(-118.5)),
                ("xmax".to_owned(), Value::Float(-118.4)),
                ("ymin".to_owned(), Value::Float(34.0)),
                ("ymax".to_owned(), Value::Float(34.1)),
            ]),
        )];
        assert_eq!(row_box(&row).unwrap().north, 34.1);
    }
}
