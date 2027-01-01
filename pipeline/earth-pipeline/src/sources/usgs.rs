//! Ground heights from the USGS 3D Elevation Program, at a third of an
//! arc-second (about 10 m).

use super::{SourceRecord, copernicus, heights_download};
use crate::fetch::Download;
use earth_raster_tiff::{GeoRaster, Georeference, RasterError};
use ow_geo::GeoRect;
use std::path::Path;

/// Where the one-degree tiles are published.
const BASE_URL: &str = "https://prd-tnm.s3.amazonaws.com/StagedProducts/Elevation/13/TIFF/current";
/// Heights below this, in metres, are treated as missing whatever the file's
/// own marker says; nothing on Earth's land is this low.
const LOWEST_VALID_M: f32 = -1000.0;

/// The name of the tile with this corner in the south-west, in whole degrees:
/// it is named by the one in the north-west.
pub fn tile_at(south_deg: i32, west_deg: i32) -> String {
    let north_deg = south_deg + 1;
    let (ns, ew) = (
        if north_deg < 0 { 's' } else { 'n' },
        if west_deg < 0 { 'w' } else { 'e' },
    );
    format!("{ns}{:02}{ew}{:03}", north_deg.abs(), west_deg.abs())
}

/// The download for one tile, named like `n35w119`.
pub fn download(tile: &str, cache: &Path) -> Download {
    Download {
        url: format!("{BASE_URL}/{tile}/USGS_13_{tile}.tif"),
        path: cache.join("usgs").join(format!("USGS_13_{tile}.tif")),
    }
}

/// How the source is recorded in the manifest.
pub fn record(tiles: &[String], cache: &Path) -> SourceRecord {
    SourceRecord {
        layer: "elevation".to_owned(),
        name: "USGS 3D Elevation Program, 1/3 arc-second".to_owned(),
        version: tiles.join(" "),
        date: None,
        licence: "US public domain".to_owned(),
        attribution: "Elevation: U.S. Geological Survey, 3D Elevation Program".to_owned(),
        urls: tiles.iter().map(|tile| download(tile, cache).url).collect(),
    }
}

/// A rectangle of heights cut from one tile and held in memory.
#[derive(Debug)]
struct Patch {
    placement: Georeference,
    /// The first column and row of the patch within the whole raster.
    column: u32,
    row: u32,
    width: u32,
    height: u32,
    heights_m: Vec<f32>,
    no_data: Option<f32>,
    /// How many columns and rows the whole raster has, if it ends where the next one
    /// begins. What lies between the two is then as high as the edge. Other rasters reach
    /// over each other.
    whole: Option<(i64, i64)>,
}

/// An index that is one past an end of `count`, moved back to that end.
fn kept_in(index: i64, count: i64) -> i64 {
    match index {
        -1 => 0,
        past if past == count => count - 1,
        inside => inside,
    }
}

impl Patch {
    fn height_at(&self, column: i64, row: i64) -> Option<f32> {
        let (column, row) = match self.whole {
            Some((columns, rows)) => (kept_in(column, columns), kept_in(row, rows)),
            None => (column, row),
        };
        let column = u32::try_from(column - i64::from(self.column))
            .ok()
            .filter(|c| *c < self.width)?;
        let row = u32::try_from(row - i64::from(self.row))
            .ok()
            .filter(|r| *r < self.height)?;
        let height = *self
            .heights_m
            .get(row as usize * self.width as usize + column as usize)?;
        let missing = !height.is_finite()
            || height < LOWEST_VALID_M
            || self.no_data.is_some_and(|marker| height == marker);
        (!missing).then_some(height)
    }

    /// The height at a position, blended from the four nearest pixels.
    fn sample(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
        let (x, y) = self.placement.pixel_of(longitude_deg, latitude_deg);
        // Pixel values sit at pixel centres.
        let (x, y) = (x - 0.5, y - 0.5);
        let (column, row) = (x.floor(), y.floor());
        let (fx, fy) = ((x - column) as f32, (y - row) as f32);
        let (column, row) = (column as i64, row as i64);
        let top = self.height_at(column, row)? * (1.0 - fx) + self.height_at(column + 1, row)? * fx;
        let bottom = self.height_at(column, row + 1)? * (1.0 - fx)
            + self.height_at(column + 1, row + 1)? * fx;
        Some(top * (1.0 - fy) + bottom * fy)
    }
}

/// Detailed ground heights over an area.
#[derive(Debug, Default)]
pub struct Elevation {
    patches: Vec<Patch>,
}

impl Elevation {
    /// Loads the part of each tile that lies inside `area`.
    pub fn load(tiles: &[String], cache: &Path, area: &GeoRect) -> Result<Self, RasterError> {
        let mut patches = Vec::new();
        for tile in tiles {
            let mut raster = GeoRaster::open(&heights_download(tile, cache).path)?;
            let placement = raster.georeference();
            let (left, top) =
                placement.pixel_of(area.west_rad.to_degrees(), area.north_rad.to_degrees());
            let (right, bottom) =
                placement.pixel_of(area.east_rad.to_degrees(), area.south_rad.to_degrees());
            let clamp = |value: f64, limit: u32| value.clamp(0.0, f64::from(limit)) as u32;
            // One pixel of margin for the blend at the edges.
            let column = clamp(left.floor() - 1.0, raster.width());
            let row = clamp(top.floor() - 1.0, raster.height());
            let width = clamp(right.ceil() + 1.0, raster.width()).saturating_sub(column);
            let height = clamp(bottom.ceil() + 1.0, raster.height()).saturating_sub(row);
            if width == 0 || height == 0 {
                continue;
            }
            let grid = raster.read_window(column, row, width, height)?;
            patches.push(Patch {
                placement,
                column,
                row,
                width,
                height,
                heights_m: grid.values,
                no_data: raster.no_data(),
                whole: copernicus::is_tile(tile)
                    .then(|| (i64::from(raster.width()), i64::from(raster.height()))),
            });
        }
        Ok(Self { patches })
    }
}

/// Something that knows how high the ground is.
pub trait Heights {
    /// The height in metres at a position in degrees, or `None` where it is
    /// not known.
    fn sample(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32>;
}

impl Heights for Elevation {
    fn sample(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
        self.patches
            .iter()
            .find_map(|patch| patch.sample(latitude_deg, longitude_deg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_are_blended_between_pixel_centres() {
        let placement = Georeference {
            left: -119.0,
            top: 35.0,
            pixel_width: 0.5,
            pixel_height: 0.5,
            epsg: Some(4269),
        };
        let heights_m = vec![10.0, 20.0, 0.0, 30.0, 40.0, 0.0, 0.0, 0.0, -999_999.0];
        let patch = Patch {
            placement,
            column: 0,
            row: 0,
            width: 3,
            height: 3,
            heights_m,
            no_data: Some(-999_999.0),
            whole: None,
        };
        assert_eq!(patch.sample(34.75, -118.75), Some(10.0));
        assert_eq!(patch.sample(34.75, -118.5), Some(15.0));
        assert_eq!(patch.sample(34.5, -118.75), Some(20.0));
        assert_eq!(patch.sample(34.5, -118.5), Some(25.0));
        assert_eq!(
            patch.sample(34.2, -118.2),
            None,
            "a missing pixel poisons the blend"
        );
        assert_eq!(patch.sample(36.0, -118.75), None, "outside the patch");
        // The first column and row begin where another raster ends.
        assert_eq!(patch.sample(34.75, -118.9), None);
        let patch = Patch {
            whole: Some((3, 3)),
            ..patch
        };
        assert_eq!(patch.sample(34.75, -118.9), Some(10.0));
        assert_eq!(patch.sample(34.95, -118.9), Some(10.0));
        assert_eq!(patch.sample(36.0, -118.75), None, "outside the patch");
    }

    #[test]
    fn tiles_are_named_by_their_north_west_corner() {
        assert_eq!(tile_at(34, -119), "n35w119");
        assert_eq!(tile_at(-1, 100), "n00e100");
        let download = download("n35w119", Path::new("cache"));
        assert!(download.url.ends_with("/n35w119/USGS_13_n35w119.tif"));
        assert_eq!(download.path, Path::new("cache/usgs/USGS_13_n35w119.tif"));
    }
}
