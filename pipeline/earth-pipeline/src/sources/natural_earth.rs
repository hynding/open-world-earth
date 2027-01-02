//! Names and borders of the whole world from Natural Earth, a public domain
//! map dataset made by volunteers for small and middling scales.

use super::SourceRecord;
use crate::fetch::Download;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Where the files are published, by release.
const BASE_URL: &str = "https://raw.githubusercontent.com/nvkelso/natural-earth-vector";
/// The length of a shapefile's header and of a record's, in bytes.
const HEADER_BYTES: usize = 100;
const RECORD_BYTES: usize = 8;
/// The kinds of shape read here.
const POLY_LINE: i32 = 3;
const POLYGON: i32 = 5;
/// The mark that ends the list of columns in a table.
const COLUMNS_END: u8 = 0x0D;

/// The layers used, each with whether its shapes are read as well as its table.
const LAYERS: [(&str, bool); 7] = [
    (COUNTRIES, false),
    (STATES, false),
    (CITIES, false),
    (SEAS, true),
    (LANDS, true),
    (COUNTRY_LINES, true),
    (LAKES, true),
];
/// Countries, with where their names belong.
pub const COUNTRIES: &str = "50m_cultural/ne_50m_admin_0_countries";
/// The states and provinces of the largest countries, with the same.
pub const STATES: &str = "50m_cultural/ne_50m_admin_1_states_provinces";
/// Cities and towns.
pub const CITIES: &str = "10m_cultural/ne_10m_populated_places_simple";
/// Oceans, seas and bays.
pub const SEAS: &str = "10m_physical/ne_10m_geography_marine_polys";
/// Lakes and reservoirs.
pub const LAKES: &str = "10m_physical/ne_10m_lakes";
/// Mountains, deserts, islands and the like.
pub const LANDS: &str = "10m_physical/ne_10m_geography_regions_polys";
/// Borders between countries on land.
pub const COUNTRY_LINES: &str = "50m_cultural/ne_50m_admin_0_boundary_lines_land";
/// Borders between the states of the largest countries.
pub const STATE_LINES: &str = "50m_cultural/ne_50m_admin_1_states_provinces_lines";

/// One release of the dataset, in the cache.
#[derive(Debug, Clone)]
pub struct NaturalEarth {
    release: String,
    folder: PathBuf,
}

/// The rings of an area or the parts of a line, as points of degrees east and north.
pub type Rings = Vec<Vec<(f64, f64)>>;

/// One thing of a layer: what its table says of it by the names of the columns in
/// small letters, and its lines in degrees east and north.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Feature {
    fields: HashMap<String, String>,
    /// The rings of an area or the parts of a line.
    pub parts: Rings,
}

impl Feature {
    /// What a column says, or nothing where there is no such column.
    pub fn text(&self, column: &str) -> &str {
        self.fields.get(column).map_or("", String::as_str)
    }

    /// The number in a column.
    pub fn number(&self, column: &str) -> Option<f64> {
        self.text(column)
            .parse()
            .ok()
            .filter(|n: &f64| n.is_finite())
    }
}

impl NaturalEarth {
    /// A release such as `v5.1.2`, kept below `cache`.
    pub fn new(release: &str, cache: &Path) -> Self {
        Self {
            release: release.to_owned(),
            folder: cache.join("natural-earth").join(release),
        }
    }

    /// How the source is recorded in the manifest.
    pub fn record(&self) -> SourceRecord {
        SourceRecord {
            layer: "names and borders of the world".to_owned(),
            name: "Natural Earth".to_owned(),
            version: self.release.clone(),
            date: None,
            licence: "Public domain".to_owned(),
            attribution: "World names and borders: Natural Earth".to_owned(),
            urls: vec![format!("{BASE_URL}/{}/", self.release)],
        }
    }

    fn file(&self, layer: &str, kind: &str) -> Download {
        Download {
            url: format!("{BASE_URL}/{}/{layer}.{kind}", self.release),
            path: self.folder.join(format!("{layer}.{kind}")),
        }
    }

    /// Every file that is needed.
    pub fn downloads(&self) -> Vec<Download> {
        LAYERS
            .into_iter()
            .chain([(STATE_LINES, true)])
            .flat_map(|(layer, has_shapes)| {
                let shapes = has_shapes.then(|| self.file(layer, "shp"));
                std::iter::once(self.file(layer, "dbf")).chain(shapes)
            })
            .collect()
    }

    /// Everything in a layer. Shapes are read where they were fetched.
    pub fn layer(&self, layer: &str) -> Result<Vec<Feature>, String> {
        let read = |kind: &str| {
            let path = self.file(layer, kind).path;
            std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
        };
        let damaged = |what: &str| format!("Natural Earth {layer}: the {what} is damaged");
        let table = table_of(&read("dbf")?).ok_or_else(|| damaged("table"))?;
        let has_shapes = LAYERS
            .into_iter()
            .chain([(STATE_LINES, true)])
            .any(|(name, has_shapes)| name == layer && has_shapes);
        let shapes = if has_shapes {
            shapes_of(&read("shp")?).ok_or_else(|| damaged("list of shapes"))?
        } else {
            Vec::new()
        };
        if has_shapes && shapes.len() != table.len() {
            return Err(damaged("list of shapes"));
        }
        let mut shapes = shapes.into_iter();
        Ok(table
            .into_iter()
            .map(|fields| Feature {
                fields,
                parts: shapes.next().unwrap_or_default(),
            })
            .collect())
    }
}

fn u16_at(bytes: &[u8], at: usize) -> Option<usize> {
    let two = bytes.get(at..at + 2)?.try_into().ok()?;
    Some(usize::from(u16::from_le_bytes(two)))
}

fn i32_at(bytes: &[u8], at: usize) -> Option<i32> {
    Some(i32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn f64_at(bytes: &[u8], at: usize) -> Option<f64> {
    let number = f64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?);
    number.is_finite().then_some(number)
}

/// The rows of a dBASE table, each by the names of its columns in small letters.
fn table_of(bytes: &[u8]) -> Option<Vec<HashMap<String, String>>> {
    let rows = usize::try_from(i32_at(bytes, 4)?).ok()?;
    let (first_row, row_bytes) = (u16_at(bytes, 8)?, u16_at(bytes, 10)?);
    let mut columns = Vec::new();
    let mut at = 32;
    while *bytes.get(at)? != COLUMNS_END {
        let name = bytes.get(at..at + 11)?;
        let name = name.split(|byte| *byte == 0).next()?;
        let width = usize::from(*bytes.get(at + 16)?);
        columns.push((String::from_utf8_lossy(name).to_lowercase(), width));
        at += 32;
    }
    (0..rows)
        .map(|row| {
            let start = first_row + row * row_bytes;
            let row = bytes.get(start..start + row_bytes)?;
            // The first byte says whether the row was struck out.
            let mut at = 1;
            columns
                .iter()
                .map(|(name, width)| {
                    let value = row.get(at..at + width)?;
                    at += width;
                    let value = String::from_utf8_lossy(value);
                    let value = value.trim_matches(|c: char| c == '\0' || c.is_whitespace());
                    Some((name.clone(), value.to_owned()))
                })
                .collect()
        })
        .collect()
}

/// The lines of every shape of a shapefile. One that has none is empty.
fn shapes_of(bytes: &[u8]) -> Option<Vec<Rings>> {
    let mut shapes = Vec::new();
    let mut at = HEADER_BYTES;
    while at < bytes.len() {
        // Lengths are counted in pairs of bytes, the larger part first.
        let long: [u8; 4] = bytes.get(at + 4..at + 8)?.try_into().ok()?;
        let long = usize::try_from(i32::from_be_bytes(long)).ok()? * 2;
        let shape = bytes.get(at + RECORD_BYTES..at + RECORD_BYTES + long)?;
        shapes.push(match i32_at(shape, 0)? {
            POLY_LINE | POLYGON => lines_of(shape)?,
            _ => Vec::new(),
        });
        at += RECORD_BYTES + long;
    }
    Some(shapes)
}

fn lines_of(shape: &[u8]) -> Option<Vec<Vec<(f64, f64)>>> {
    let parts = usize::try_from(i32_at(shape, 36)?).ok()?;
    let points = usize::try_from(i32_at(shape, 40)?).ok()?;
    let first_point = 44 + parts * 4;
    let mut starts = (0..parts)
        .map(|part| usize::try_from(i32_at(shape, 44 + part * 4)?).ok())
        .collect::<Option<Vec<usize>>>()?;
    starts.push(points);
    starts
        .windows(2)
        .map(|ends| {
            let (from, to) = (*ends.first()?, *ends.last()?);
            (from..to)
                .map(|point| {
                    let at = first_point + point * 16;
                    Some((f64_at(shape, at)?, f64_at(shape, at + 8)?))
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &[(&str, &str)]) -> Vec<u8> {
        let mut bytes = vec![0; 32];
        bytes[4..8].copy_from_slice(&(rows.len() as i32).to_le_bytes());
        bytes[8..10].copy_from_slice(&(32_u16 * 3 + 1).to_le_bytes());
        bytes[10..12].copy_from_slice(&(1_u16 + 12 + 5).to_le_bytes());
        for (name, width) in [("NAME", 12_u8), ("MIN_ZOOM", 5)] {
            let mut column = [0; 32];
            column[..name.len()].copy_from_slice(name.as_bytes());
            column[16] = width;
            bytes.extend(column);
        }
        bytes.push(COLUMNS_END);
        for (name, zoom) in rows {
            bytes.push(b' ');
            let mut cell = name.as_bytes().to_vec();
            cell.resize(12, 0);
            bytes.extend(cell);
            bytes.extend(format!("{zoom:>5}").into_bytes());
        }
        bytes
    }

    #[test]
    fn a_table_reads_row_by_row_with_what_fills_its_cells_left_out() {
        let rows = table_of(&table(&[("Åland", "4.7"), ("Chad", "2")])).unwrap();
        let first = Feature {
            fields: rows[0].clone(),
            parts: Vec::new(),
        };
        assert_eq!(first.text("name"), "Åland");
        assert_eq!(first.number("min_zoom"), Some(4.7));
        assert_eq!(first.number("name"), None);
        assert_eq!(rows[1]["name"], "Chad");
        assert!(table_of(&table(&[("Chad", "2")])[..100]).is_none());
    }

    #[test]
    fn a_line_in_two_parts_reads_as_two() {
        let mut shape = Vec::new();
        shape.extend(POLY_LINE.to_le_bytes());
        shape.extend([0; 32]);
        shape.extend(2_i32.to_le_bytes());
        shape.extend(5_i32.to_le_bytes());
        shape.extend(0_i32.to_le_bytes());
        shape.extend(2_i32.to_le_bytes());
        for point in 0..5 {
            shape.extend(f64::from(point).to_le_bytes());
            shape.extend((f64::from(point) * -10.0).to_le_bytes());
        }
        let mut file = vec![0; HEADER_BYTES];
        file.extend(1_i32.to_be_bytes());
        file.extend((shape.len() as i32 / 2).to_be_bytes());
        file.extend(&shape);
        let shapes = shapes_of(&file).unwrap();
        assert_eq!(shapes.len(), 1);
        assert_eq!(shapes[0][0], vec![(0.0, -0.0), (1.0, -10.0)]);
        assert_eq!(shapes[0][1].len(), 3);
        file.truncate(file.len() - 4);
        assert!(shapes_of(&file).is_none());
    }
}
