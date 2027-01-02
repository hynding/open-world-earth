//! The floor of the sea as it was measured: the Coastal National Elevation Database of the USGS,
//! which lays sonar and laser surveys together with the land beside them, at one metre. NOAA
//! publishes it. It is in the public domain.
//!
//! Its files are large, and hold smaller copies of themselves. Only the part of the copy that a
//! region asks for is fetched.

use super::SourceRecord;
use super::usgs::Patch;
use crate::ranges::{HttpRanges, RangeReader};
use earth_raster_tiff::{GeoRaster, RasterError};
use ow_geo::{GeoRect, Geodetic, TransverseMercator, UtmZone};
use std::path::Path;

/// What the sea floor line of a region file calls it.
pub const KIND: &str = "usgs-coned";
/// Where NOAA publishes its surveys.
const BASE_URL: &str = "https://noaa-nos-coastal-lidar-pds.s3.amazonaws.com/dem";
/// The EPSG codes of the northern UTM zones on NAD 83 start here: zone 11 is 26911.
const EPSG_NAD83_UTM: u32 = 26_900;
/// There are so many of those.
const ZONES: u32 = 23;

/// The model as a region file names it.
#[derive(Debug, Clone, PartialEq)]
pub struct Chosen {
    /// Its folder among those that NOAA publishes.
    folder: String,
    /// The last day on which any of it was measured, as YYYY-MM-DD.
    date: String,
    /// How wide the pixels are that are read, in metres, at the most.
    pixel_m: f64,
    /// What the names of its files begin with, and how those go on that are read.
    stem: String,
    files: Vec<String>,
}

impl Chosen {
    /// Reads the words after the kind in a region file.
    pub fn parse(words: &[String]) -> Result<Self, String> {
        let [folder, date, pixel_m, stem, files @ ..] = words else {
            return Err(
                "a sea floor needs a folder, its last day, how wide its pixels are, what its \
                 files' names begin with and how they go on"
                    .to_owned(),
            );
        };
        let pixel_m = pixel_m.parse().ok().filter(|it| (1.0..=100.0).contains(it));
        if files.is_empty() {
            return Err("the sea floor line names no files".to_owned());
        }
        Ok(Self {
            folder: folder.clone(),
            date: date.clone(),
            pixel_m: pixel_m.ok_or("the pixels of a sea floor are 1 to 100 m wide")?,
            stem: stem.clone(),
            files: files.to_vec(),
        })
    }

    fn url(&self, file: &str) -> String {
        format!("{BASE_URL}/{}/{}{file}.tif", self.folder, self.stem)
    }

    /// How the source is recorded in the manifest.
    pub fn record(&self) -> SourceRecord {
        SourceRecord {
            layer: "sea floor".to_owned(),
            name: "USGS Coastal National Elevation Database, topobathymetric model".to_owned(),
            version: format!("{}, {} m", self.folder, self.pixel_m),
            date: Some(self.date.clone()),
            licence: "US public domain".to_owned(),
            attribution: "Sea floor: U.S. Geological Survey, Coastal National Elevation Database, \
                          from the NOAA Office for Coastal Management"
                .to_owned(),
            urls: self.files.iter().map(|file| self.url(file)).collect(),
        }
    }

    /// Reads the floor of `area`, from the cache what is there.
    pub fn load(&self, area: &GeoRect, cache: &Path) -> Result<MeasuredFloor, String> {
        let folder = cache.join("coned").join(&self.folder);
        let mut floor = MeasuredFloor::default();
        for file in &self.files {
            let ranges = HttpRanges::open(&self.url(file), &folder.join(file))?;
            let part = Part::read(ranges, self.pixel_m, area);
            let Some(part) = part.map_err(|error| format!("{file}: {error}"))? else {
                continue;
            };
            let plane = (part.zone, part.zone.projection());
            if floor.plane.get_or_insert(plane).0 != part.zone {
                return Err(format!("{file} is in another zone than those before it"));
            }
            floor.patches.push(part.patch);
        }
        Ok(floor)
    }
}

/// What one file has of an area, and the zone it is drawn in.
#[derive(Debug)]
struct Part {
    zone: UtmZone,
    patch: Patch,
}

impl Part {
    fn read(ranges: HttpRanges, pixel_m: f64, area: &GeoRect) -> Result<Option<Self>, RasterError> {
        let mut raster = GeoRaster::of(Box::new(RangeReader::new(ranges)))?;
        let zone = raster.georeference().epsg.and_then(|code| {
            let number = code.checked_sub(EPSG_NAD83_UTM)?;
            (1..=ZONES).contains(&number).then_some(number as u8)
        });
        let Some(number) = zone else {
            let why = "the sea floor is not in a UTM zone on NAD 83";
            return Err(RasterError::Format(why.to_owned()));
        };
        raster.coarsen_to(pixel_m)?;
        let zone = UtmZone {
            number,
            north: true,
        };
        let projection = zone.projection();
        // The sides of the area are bent a little in the plane, and its corners hold the bend.
        let corner = |latitude_rad, longitude_rad| {
            projection.forward(Geodetic::new(latitude_rad, longitude_rad, 0.0))
        };
        let middle = (area.west_rad + area.east_rad) / 2.0;
        let places = [area.west_rad, middle, area.east_rad]
            .into_iter()
            .flat_map(|east| [corner(area.south_rad, east), corner(area.north_rad, east)]);
        let (low, high) = places.fold(
            ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN)),
            |(low, high), (x, y)| ((low.0.min(x), low.1.min(y)), (high.0.max(x), high.1.max(y))),
        );
        let patch = Patch::cut(&mut raster, low, high, false)?;
        Ok(patch.map(|patch| Self { zone, patch }))
    }
}

/// The measured floor of the sea over an area, and the land beside it.
#[derive(Debug, Default)]
pub struct MeasuredFloor {
    /// The zone that all of it is drawn in.
    plane: Option<(UtmZone, TransverseMercator)>,
    patches: Vec<Patch>,
}

impl MeasuredFloor {
    /// How high the ground is at a position in degrees, in metres above the sea, under water as
    /// on land. `None` where it was not measured.
    pub fn sample(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
        let at = Geodetic::from_degrees(latitude_deg, longitude_deg, 0.0);
        let (_, projection) = self.plane.as_ref()?;
        let (x, y) = projection.forward(at);
        self.patches.iter().find_map(|patch| patch.sample(x, y))
    }
}

#[cfg(test)]
impl MeasuredFloor {
    /// A floor that is as high at a latitude and longitude in degrees as `height_m` says, for
    /// tests by the first region. What it has no height for is not measured.
    pub fn made_up(area: &GeoRect, height_m: impl Fn(f64, f64) -> Option<f32>) -> Self {
        let zone = UtmZone {
            number: 11,
            north: true,
        };
        let projection = zone.projection();
        let corner =
            |latitude, longitude| projection.forward(Geodetic::new(latitude, longitude, 0.0));
        let (left, _) = corner(area.north_rad, area.west_rad);
        let (_, top) = corner(area.north_rad, area.west_rad);
        let (right, bottom) = corner(area.south_rad, area.east_rad);
        let placement = earth_raster_tiff::Georeference {
            left: left - 500.0,
            top: top + 500.0,
            pixel_width: 20.0,
            pixel_height: 20.0,
            epsg: None,
        };
        let width = ((right - left + 1_000.0) / 20.0) as u32;
        let height = ((top - bottom + 1_000.0) / 20.0) as u32;
        let patch = Patch::made_up(placement, (width, height), |column, row| {
            let (x, y) = placement.map_of(column, row);
            let at = projection.inverse(x, y);
            height_m(at.latitude_rad.to_degrees(), at.longitude_rad.to_degrees())
        });
        Self {
            plane: Some((zone, projection)),
            patches: vec![patch],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn a_sea_floor_line_says_what_is_read() {
        let chosen = Chosen::parse(&words("Coast_2016 2014-12-31 8 Coast_1m_ C_09 C_10")).unwrap();
        let record = chosen.record();
        assert_eq!(record.urls.len(), 2);
        assert!(record.urls[1].ends_with("/dem/Coast_2016/Coast_1m_C_10.tif"));
        assert_eq!(record.date.as_deref(), Some("2014-12-31"));
        for bad in [
            "Coast_2016 2014-12-31 8 Coast_1m_",
            "Coast_2016 2014-12-31 0 Coast_1m_ C_09",
            "Coast_2016 2014-12-31",
        ] {
            assert!(Chosen::parse(&words(bad)).is_err(), "{bad}");
        }
    }

    #[test]
    fn nothing_is_known_where_nothing_was_read() {
        assert_eq!(MeasuredFloor::default().sample(34.0, -118.5), None);
    }
}
