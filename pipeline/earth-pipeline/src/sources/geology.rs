//! What rock and soil lies where, from the geologic maps that the National Park Service
//! publishes for its parks and what is round them (Geologic Resources Inventory).
//!
//! The maps are at a scale of 1:100,000, so an edge is right to 50 m or so. The files are read
//! from the copy of data.gov that Harvard's Library Innovation Lab keeps, because it does not
//! change: an archive with everything the service hands out for a map, in which the map for
//! globes is an archive of its own.

use super::SourceRecord;
use crate::fetch::Download;
use earth_import_maps::file_in_zip;
use ow_geo::GeoRect;
use ow_terrain::Formation;
use std::path::{Path, PathBuf};

/// The name of the source in a region file.
pub const KIND: &str = "nps-gri";
/// Where the archives are published.
const BASE_URL: &str = "https://s3.us-west-2.amazonaws.com/us-west-2.opendata.source.coop/harvard-lil/gov-data/collections/data_gov";
/// The most bytes that an archive in it and the map itself may have.
const MOST_ARCHIVE: usize = 64 << 20;
const MOST_MAP: usize = 512 << 20;
/// The name of a layer of the map that has the ground ends so.
const LAYER: &str = " - Geologic Units</name>";
/// What comes before what the map says of an area, each after its name.
const VALUE: &str = "padding:3px\">";
/// How far apart the places are that stand for what lies round them where nothing was mapped, in
/// degrees, and from how many of them away what was mapped is taken to go on.
const COARSE_DEG: f64 = 0.002;
const GOES_ON: usize = 14;
/// How many places along a side of a tile the ground is told for.
const SIDE: usize = 32;

/// Formations whose name does not say that they are mostly mudstone, shale and siltstone.
const OF_MUD: [&str; 7] = [
    "Modelo",
    "Monterey",
    "Santa Susana",
    "Pico",
    "Fernando",
    "Towsley",
    "Pacific Palisades area",
];

/// Which map a region takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen {
    /// The name of the data set on data.gov.
    name: String,
    /// The archive in it that has the map for globes.
    file: String,
    /// The day of the map, as YYYY-MM-DD.
    date: String,
}

impl Chosen {
    /// Reads what a region file says after the kind of the source.
    pub fn parse(arguments: &[String]) -> Result<Self, String> {
        let [name, file, date] = arguments else {
            return Err("a geology line needs a data set, a file in it and a date".to_owned());
        };
        Ok(Self {
            name: name.clone(),
            file: file.clone(),
            date: date.clone(),
        })
    }

    fn url(&self) -> String {
        format!("{BASE_URL}/{}/v1.zip", self.name)
    }

    fn path(&self, cache: &Path) -> PathBuf {
        cache.join("geology").join(format!("{}.zip", self.name))
    }

    /// What has to be fetched.
    pub fn download(&self, cache: &Path) -> Download {
        Download {
            url: self.url(),
            path: self.path(cache),
        }
    }

    /// How the source is recorded in the manifest.
    pub fn record(&self) -> SourceRecord {
        SourceRecord {
            layer: "geology".to_owned(),
            name: "National Park Service Geologic Resources Inventory".to_owned(),
            version: self.name.clone(),
            date: Some(self.date.clone()),
            licence: "Published without constraints on access, for use at 1:100,000 and smaller"
                .to_owned(),
            attribution: "Rock and soil: National Park Service Geologic Resources Inventory, adapted from maps of the California Geological Survey"
                .to_owned(),
            urls: vec![self.url()],
        }
    }

    /// Reads the map where it meets an area.
    pub fn load(&self, cache: &Path, area: &GeoRect) -> Result<GeologicMap, String> {
        let path = self.path(cache);
        let fail = |error: String| format!("{}: {error}", path.display());
        let bag = std::fs::read(&path).map_err(|error| fail(error.to_string()))?;
        let inner = |bytes: &[u8], ending: &str, most| {
            file_in_zip(bytes, ending, most).map_err(|error| fail(error.to_string()))
        };
        let parcel = inner(&bag, &format!("/{}", self.file), MOST_ARCHIVE)?;
        let packed = inner(&parcel, ".kmz", MOST_ARCHIVE)?;
        let map = String::from_utf8(inner(&packed, ".kml", MOST_MAP)?)
            .map_err(|_| fail("the map is no text".to_owned()))?;
        let map = GeologicMap::read(&map, area).map_err(fail)?;
        Ok(map)
    }
}

/// What a map calls an area, and what of it.
fn formation_of(name: &str, lithology: &str) -> Formation {
    let low = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
    let is_old = low.starts_with("old") || low.starts_with("very old");
    if lithology == "unconsolidated" {
        return if has(&["beach", "eolian", "dune"]) {
            Formation::Sand
        } else if has(&["fill"]) {
            Formation::Fill
        } else if has(&["landslide"]) {
            Formation::SlideDebris
        } else if has(&["marine"]) && !has(&["nonmarine"]) {
            Formation::Terrace
        } else if is_old {
            Formation::OldFan
        } else {
            Formation::YoungAlluvium
        };
    }
    if low == "water" {
        Formation::Sand
    } else if has(&["slate", "phyllite", "schist"]) {
        Formation::Slate
    } else if has(&["limestone", "marble"]) {
        Formation::Limestone
    } else if has(&["granit", "granodiorite", "tonalite", "diorite"]) {
        Formation::Granite
    } else if has(&["volcanic", "basalt", "andesit", "dacit"]) || lithology.contains("igneous") {
        Formation::Volcanic
    } else if has(&["sandstone"]) {
        Formation::Sandstone
    } else if has(&["conglomerate", "trabuco", "breccia"]) {
        Formation::Conglomerate
    } else if has(&["shale", "siltstone", "mudstone", "claystone", "diatom"])
        || OF_MUD.iter().any(|known| name.contains(known))
    {
        Formation::Mudstone
    } else {
        Formation::Sandstone
    }
}

/// An area of the map.
#[derive(Debug, Clone)]
struct Area {
    formation: Formation,
    is_water: bool,
    /// Its outline and its holes, in degrees east and north.
    rings: Vec<Vec<(f64, f64)>>,
    low: (f64, f64),
    high: (f64, f64),
}

impl Area {
    fn holds(&self, (east, north): (f64, f64)) -> bool {
        if east < self.low.0 || east > self.high.0 || north < self.low.1 || north > self.high.1 {
            return false;
        }
        let mut is_in = false;
        for ring in &self.rings {
            for pair in ring.windows(2) {
                let [a, b] = pair else { continue };
                if (a.1 > north) != (b.1 > north)
                    && east < (b.0 - a.0) * (north - a.1) / (b.1 - a.1) + a.0
                {
                    is_in = !is_in;
                }
            }
        }
        is_in
    }
}

/// A geologic map, as far as a region needs it.
#[derive(Debug)]
pub struct GeologicMap {
    areas: Vec<Area>,
    /// What is taken to lie where nothing was mapped, row by row from the south-west.
    coarse: Vec<Option<Formation>>,
    corner: (f64, f64),
    columns: usize,
    mapped: f64,
}

/// What stands between two marks, and what follows the second.
fn between<'a>(text: &'a str, from: &str, to: &str) -> Option<(&'a str, &'a str)> {
    let (_, rest) = text.split_once(from)?;
    rest.split_once(to)
}

/// What the map says of an area under one of its headings.
fn said<'a>(area: &'a str, heading: &str) -> Option<&'a str> {
    let (_, rest) = area.split_once(&format!("{VALUE}{heading}</td>"))?;
    between(rest, VALUE, "</td>").map(|(value, _)| value)
}

/// The corners in a list of `east,north,height`.
fn corners(text: &str) -> Option<Vec<(f64, f64)>> {
    text.split_whitespace()
        .map(|corner| {
            let mut numbers = corner.split(',').map(str::parse::<f64>);
            Some((numbers.next()?.ok()?, numbers.next()?.ok()?))
        })
        .collect()
}

impl GeologicMap {
    /// Reads the areas of a map for globes that meet `area`, with what may go on into it.
    fn read(map: &str, area: &GeoRect) -> Result<Self, String> {
        let (_, layer) = map
            .split_once(LAYER)
            .ok_or("the map has no layer of geologic units")?;
        let wide = area.expanded((COARSE_DEG * GOES_ON as f64).to_radians());
        let low = (wide.west_rad.to_degrees(), wide.south_rad.to_degrees());
        let high = (wide.east_rad.to_degrees(), wide.north_rad.to_degrees());
        let mut areas = Vec::new();
        let mut rest = layer;
        while let Some((placemark, after)) = between(rest, "<Placemark", "</Placemark>") {
            rest = after;
            let name = said(placemark, "Unit Name").ok_or("an area has no name")?;
            let lithology = said(placemark, "Major Lithology").unwrap_or_default();
            let mut polygons = placemark;
            while let Some((polygon, after)) = between(polygons, "<Polygon>", "</Polygon>") {
                polygons = after;
                let mut rings = Vec::new();
                let mut lists = polygon;
                while let Some((list, after)) = between(lists, "<coordinates>", "</coordinates>") {
                    lists = after;
                    rings.push(corners(list).ok_or("an area has a corner that is no place")?);
                }
                let all = || rings.iter().flatten();
                let least = all().fold((f64::MAX, f64::MAX), |a, b| (a.0.min(b.0), a.1.min(b.1)));
                let most = all().fold((f64::MIN, f64::MIN), |a, b| (a.0.max(b.0), a.1.max(b.1)));
                if least.0 > high.0 || most.0 < low.0 || least.1 > high.1 || most.1 < low.1 {
                    continue;
                }
                areas.push(Area {
                    formation: formation_of(name, lithology),
                    is_water: name == "water",
                    rings,
                    low: least,
                    high: most,
                });
            }
        }
        let steps = |from: f64, to: f64| ((to - from) / COARSE_DEG).ceil() as usize;
        let (columns, rows) = (steps(low.0, high.0), steps(low.1, high.1));
        let mut is_mapped = 0;
        let mut coarse = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            for column in 0..columns {
                let at = |low: f64, index: usize| low + (index as f64 + 0.5) * COARSE_DEG;
                let here = (at(low.0, column), at(low.1, row));
                let found = areas.iter().find(|area| area.holds(here));
                let is_in = area.contains(here.1.to_radians(), here.0.to_radians());
                is_mapped += usize::from(found.is_some() && is_in);
                coarse.push(
                    found
                        .filter(|area| !area.is_water)
                        .map(|area| area.formation),
                );
            }
        }
        let all = (area.width_rad() * area.height_rad())
            .to_degrees()
            .to_degrees();
        let mut map = Self {
            areas,
            coarse,
            corner: low,
            columns: columns.max(1),
            mapped: (is_mapped as f64 * COARSE_DEG * COARSE_DEG / all).min(1.0),
        };
        for _ in 0..GOES_ON {
            map.go_on();
        }
        Ok(map)
    }

    /// Takes what lies beside each place where nothing is known to go on there.
    fn go_on(&mut self) {
        let (wide, before) = (self.columns, self.coarse.clone());
        let known = |index: Option<usize>| *before.get(index?)?;
        for (index, here) in self.coarse.iter_mut().enumerate() {
            if here.is_none() {
                let column = index % wide;
                *here = known((column > 0).then(|| index - 1))
                    .or_else(|| known((column + 1 < wide).then_some(index + 1)))
                    .or_else(|| known(Some(index + wide)))
                    .or_else(|| known(index.checked_sub(wide)));
            }
        }
    }

    /// How much of the region was mapped, from 0 to 1. Water counts as mapped.
    pub fn mapped_share(&self) -> f64 {
        self.mapped
    }

    /// What lies in a tile, as [`ow_terrain::TerrainTile::with_formations`] takes it, or
    /// nothing if that is not known of any of it.
    pub fn in_tile(&self, bounds: &GeoRect) -> Vec<Formation> {
        let degrees = |from: f64, size: f64, index: usize| {
            (from + size * (index as f64 + 0.5) / SIDE as f64).to_degrees()
        };
        let (west, south) = (bounds.west_rad.to_degrees(), bounds.south_rad.to_degrees());
        let (east, north) = (bounds.east_rad.to_degrees(), bounds.north_rad.to_degrees());
        let near: Vec<&Area> = (self.areas.iter())
            .filter(|area| area.low.0 <= east && area.high.0 >= west)
            .filter(|area| area.low.1 <= north && area.high.1 >= south)
            .collect();
        let mut found = Vec::with_capacity(SIDE * SIDE);
        for row in 0..SIDE {
            for column in 0..SIDE {
                let at = (
                    degrees(bounds.west_rad, bounds.width_rad(), column),
                    degrees(bounds.south_rad, bounds.height_rad(), row),
                );
                let mapped = near.iter().find(|area| area.holds(at));
                found.push(match mapped {
                    Some(area) => area.formation,
                    None => self.goes_on_at(at).unwrap_or_default(),
                });
            }
        }
        if found.iter().all(|one| *one == Formation::Unmapped) {
            found.clear();
        }
        found
    }

    fn goes_on_at(&self, (east, north): (f64, f64)) -> Option<Formation> {
        let (x, y) = (
            (east - self.corner.0) / COARSE_DEG,
            (north - self.corner.1) / COARSE_DEG,
        );
        if x < 0.0 || y < 0.0 || x >= self.columns as f64 {
            return None;
        }
        *self.coarse.get(y as usize * self.columns + x as usize)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(name: &str, lithology: &str, (west, east): (f64, f64)) -> String {
        let row = |heading: &str, value: &str| {
            format!("<td style=\"{VALUE}{heading}</td><td style=\"{VALUE}{value}</td>")
        };
        format!(
            "<Placemark id=\"1\">{}{}<Polygon><outerBoundaryIs><coordinates>\n{west},34.0,0 \
             {east},34.0,0 {east},34.02,0 {west},34.02,0 {west},34.0,0 \n</coordinates>\
             </outerBoundaryIs></Polygon></Placemark>",
            row("Unit Name", name),
            row("Major Lithology", lithology),
        )
    }

    #[test]
    fn a_map_tells_what_lies_where_and_goes_on_a_little_beyond_its_edge() {
        let map = format!(
            "<name>P - Faults</name><Placemark></Placemark><name>P{LAYER}{}{}",
            area(
                "Modelo Formation, undivided",
                "sedimentary",
                (-118.52, -118.51)
            ),
            area("Beach deposits", "unconsolidated", (-118.51, -118.50)),
        );
        let region = GeoRect::from_degrees(-118.52, 33.99, -118.50, 34.02);
        let map = GeologicMap::read(&map, &region).unwrap();
        assert!((map.mapped_share() - 2.0 / 3.0).abs() < 0.05);
        let found = map.in_tile(&region);
        assert_eq!(found.len(), SIDE * SIDE);
        // The south third was not mapped: what lies north of it goes on there.
        for row in [0, SIDE - 1] {
            assert_eq!(found[row * SIDE + 2], Formation::Mudstone);
            assert_eq!(found[row * SIDE + SIDE - 3], Formation::Sand);
        }
        let far = GeoRect::from_degrees(-117.52, 33.99, -117.50, 34.02);
        assert!(map.in_tile(&far).is_empty());
        assert!(GeologicMap::read("<kml></kml>", &region).is_err());
    }

    #[test]
    fn what_a_map_calls_an_area_says_what_is_there() {
        for (name, lithology, formation) in [
            (
                "Old fan deposits, Unit 2",
                "unconsolidated",
                Formation::OldFan,
            ),
            ("Alluvial fan", "unconsolidated", Formation::YoungAlluvium),
            (
                "Old shallow marine deposits on wave-cut surface",
                "unconsolidated",
                Formation::Terrace,
            ),
            (
                "Landslide deposits",
                "unconsolidated",
                Formation::SlideDebris,
            ),
            ("Artificial fill", "unconsolidated", Formation::Fill),
            (
                "Santa Monica Slate, phyllite",
                "metamorphic",
                Formation::Slate,
            ),
            (
                "Modelo Formation, sandstone",
                "sedimentary",
                Formation::Sandstone,
            ),
            ("Santa Susana Formation", "sedimentary", Formation::Mudstone),
            ("Trabuco Formation", "sedimentary", Formation::Conglomerate),
            (
                "Intrusive rocks, undivided",
                "intrusive igneous (plutonic)",
                Formation::Volcanic,
            ),
            (
                "Granitic rocks",
                "intrusive igneous (plutonic)",
                Formation::Granite,
            ),
            ("water", "NA", Formation::Sand),
        ] {
            assert_eq!(formation_of(name, lithology), formation, "{name}");
        }
    }
}
