//! Ground colour from a Sentinel-2 true-colour scene, at 10 m.

use super::SourceRecord;
use crate::fetch::Download;
use earth_raster_tiff::{GeoRaster, Georeference, RasterError};
use ow_geo::{Geodetic, TransverseMercator, UtmZone};
use std::path::Path;

/// Where scenes are published as cloud-optimised files.
const BASE_URL: &str = "https://sentinel-cogs.s3.us-west-2.amazonaws.com/sentinel-s2-l2a-cogs";
/// The EPSG codes of the northern UTM zones start here: zone 11 is 32611.
const EPSG_UTM_NORTH: u32 = 32600;
/// The EPSG codes of the southern UTM zones start here.
const EPSG_UTM_SOUTH: u32 = 32700;
/// How many rows are read from the file at a time.
const ROWS_PER_READ: u32 = 1024;
/// Smaller copies of the scene are made until one is narrower than this.
const SMALLEST_COPY_PX: u32 = 128;
/// The scene fades out over this many metres from its edge, so that it
/// blends into whatever lies around it.
const FEATHER_M: f64 = 6_000.0;

/// The scene's name: the last part of its path.
fn scene_name(scene_path: &str) -> &str {
    scene_path.rsplit('/').next().unwrap_or(scene_path)
}

/// The download for a scene's true-colour picture. `scene_path` is its path
/// below the collection, such as `11/S/LT/2024/9/S2A_11SLT_20240904_0_L2A`.
pub fn download(scene_path: &str, cache: &Path) -> Download {
    Download {
        url: format!("{BASE_URL}/{scene_path}/TCI.tif"),
        path: cache
            .join("sentinel2")
            .join(format!("{}_TCI.tif", scene_name(scene_path))),
    }
}

/// How the source is recorded in the manifest.
pub fn record(scene_path: &str, date: &str, cache: &Path) -> SourceRecord {
    let year = date.get(..4).unwrap_or(date);
    SourceRecord {
        layer: "imagery".to_owned(),
        name: "Copernicus Sentinel-2 Level-2A true colour".to_owned(),
        version: scene_name(scene_path).to_owned(),
        date: Some(date.to_owned()),
        licence: "Copernicus Sentinel data, free and open with attribution".to_owned(),
        attribution: format!("Imagery: contains modified Copernicus Sentinel data {year}"),
        urls: vec![download(scene_path, cache).url],
    }
}

/// One copy of the scene at some reduction.
#[derive(Debug)]
struct Copy {
    width: u32,
    height: u32,
    /// Red, green and blue bytes, row by row from the top.
    pixels: Vec<u8>,
}

impl Copy {
    fn pixel(&self, column: i64, row: i64) -> [f32; 3] {
        let column = column.clamp(0, i64::from(self.width) - 1) as usize;
        let row = row.clamp(0, i64::from(self.height) - 1) as usize;
        let start = (row * self.width as usize + column) * 3;
        match self.pixels.get(start..start + 3) {
            Some(rgb) => [f32::from(rgb[0]), f32::from(rgb[1]), f32::from(rgb[2])],
            None => [0.0; 3],
        }
    }

    /// The colour at a continuous pixel position, blended from the four
    /// nearest pixels.
    fn sample(&self, x: f64, y: f64) -> [f32; 3] {
        let (x, y) = (x - 0.5, y - 0.5);
        let (column, row) = (x.floor(), y.floor());
        let (fx, fy) = ((x - column) as f32, (y - row) as f32);
        let (column, row) = (column as i64, row as i64);
        let (a, b, c, d) = (
            self.pixel(column, row),
            self.pixel(column + 1, row),
            self.pixel(column, row + 1),
            self.pixel(column + 1, row + 1),
        );
        std::array::from_fn(|i| {
            (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy
        })
    }

    /// The same picture at half the size, each pixel the mean of four.
    fn halved(&self) -> Self {
        let (width, height) = ((self.width / 2).max(1), (self.height / 2).max(1));
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
        for row in 0..i64::from(height) {
            for column in 0..i64::from(width) {
                let (x, y) = (column * 2, row * 2);
                let (a, b, c, d) = (
                    self.pixel(x, y),
                    self.pixel(x + 1, y),
                    self.pixel(x, y + 1),
                    self.pixel(x + 1, y + 1),
                );
                for i in 0..3 {
                    pixels.push(((a[i] + b[i] + c[i] + d[i]) / 4.0).round() as u8);
                }
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }
}

/// A scene held in memory at full size and at successive halvings, so that
/// it can be read cleanly at any scale.
#[derive(Debug)]
pub struct Scene {
    projection: TransverseMercator,
    placement: Georeference,
    copies: Vec<Copy>,
}

impl Scene {
    /// Loads a scene's true-colour picture.
    pub fn load(path: &Path) -> Result<Self, RasterError> {
        let mut raster = GeoRaster::open(path)?;
        let placement = raster.georeference();
        let zone = match placement.epsg {
            Some(code) if (EPSG_UTM_NORTH + 1..=EPSG_UTM_NORTH + 60).contains(&code) => UtmZone {
                number: (code - EPSG_UTM_NORTH) as u8,
                north: true,
            },
            Some(code) if (EPSG_UTM_SOUTH + 1..=EPSG_UTM_SOUTH + 60).contains(&code) => UtmZone {
                number: (code - EPSG_UTM_SOUTH) as u8,
                north: false,
            },
            _ => {
                return Err(RasterError::Format(
                    "the scene is not in a UTM zone".to_owned(),
                ));
            }
        };
        if raster.bands() < 3 {
            return Err(RasterError::Format(
                "the scene does not have three colour bands".to_owned(),
            ));
        }
        let (width, height, bands) = (raster.width(), raster.height(), raster.bands() as usize);
        let mut pixels = Vec::with_capacity(width as usize * height as usize * 3);
        let mut row = 0;
        while row < height {
            let rows = ROWS_PER_READ.min(height - row);
            let grid = raster.read_window(0, row, width, rows)?;
            for pixel in grid.values.chunks_exact(bands) {
                pixels.extend(
                    pixel
                        .iter()
                        .take(3)
                        .map(|value| value.clamp(0.0, 255.0) as u8),
                );
            }
            row += rows;
        }
        let mut copies = vec![Copy {
            width,
            height,
            pixels,
        }];
        while let Some(last) = copies.last().filter(|copy| copy.width > SMALLEST_COPY_PX) {
            copies.push(last.halved());
        }
        Ok(Self {
            projection: zone.projection(),
            placement,
            copies,
        })
    }

    /// The colour of the ground at a position in radians, as red, green and
    /// blue from 0 to 255, with how much to trust it from 0 to 1.
    ///
    /// `footprint_m` is the width of ground the answer should average over;
    /// a larger footprint reads a smaller copy of the scene. The trust falls
    /// to 0 at the scene's edge and where the scene has no data, and the
    /// answer is `None` outside the scene.
    pub fn sample(
        &self,
        latitude_rad: f64,
        longitude_rad: f64,
        footprint_m: f64,
    ) -> Option<([f32; 3], f32)> {
        let (easting, northing) =
            self.projection
                .forward(Geodetic::new(latitude_rad, longitude_rad, 0.0));
        let (x, y) = self.placement.pixel_of(easting, northing);
        let full = self.copies.first()?;
        let (width, height) = (f64::from(full.width), f64::from(full.height));
        if !(0.0..width).contains(&x) || !(0.0..height).contains(&y) {
            return None;
        }
        let pixel_m = self.placement.pixel_width;
        let level =
            ((footprint_m / pixel_m).max(1.0).log2().round() as usize).min(self.copies.len() - 1);
        let copy = self.copies.get(level)?;
        let scale = f64::from(1_u32 << level);
        let color = copy.sample(x / scale, y / scale);
        // Pure black is the scene's marker for no data.
        if full.pixel(x as i64, y as i64) == [0.0; 3] {
            return Some((color, 0.0));
        }
        let to_edge_m = x.min(y).min(width - x).min(height - y) * pixel_m;
        Some((color, (to_edge_m / FEATHER_M).clamp(0.0, 1.0) as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker() -> Scene {
        let (width, height) = (2048, 2048);
        let pixels = (0..width * height)
            .flat_map(|index: u32| {
                if (index % width + index / width).is_multiple_of(2) {
                    [200, 100, 50]
                } else {
                    [100, 200, 150]
                }
            })
            .collect();
        let mut copies = vec![Copy {
            width,
            height,
            pixels,
        }];
        while let Some(last) = copies.last().filter(|copy| copy.width > SMALLEST_COPY_PX) {
            copies.push(last.halved());
        }
        Scene {
            projection: UtmZone {
                number: 11,
                north: true,
            }
            .projection(),
            placement: Georeference {
                left: 350_000.0,
                top: 3_780_000.0,
                pixel_width: 10.0,
                pixel_height: 10.0,
                epsg: Some(32611),
            },
            copies,
        }
    }

    fn position(scene: &Scene, easting: f64, northing: f64) -> (f64, f64) {
        let place = scene.projection.inverse(easting, northing);
        (place.latitude_rad, place.longitude_rad)
    }

    #[test]
    fn a_pixel_centre_reads_that_pixel() {
        let scene = checker();
        let (latitude, longitude) = position(&scene, 360_005.0, 3_769_995.0);
        let (color, trust) = scene.sample(latitude, longitude, 10.0).unwrap();
        assert!(
            (color[0] - 200.0).abs() < 0.5 && (color[1] - 100.0).abs() < 0.5,
            "{color:?}"
        );
        assert_eq!(trust, 1.0);
    }

    #[test]
    fn a_wide_footprint_reads_the_average() {
        let scene = checker();
        let (latitude, longitude) = position(&scene, 360_000.0, 3_770_000.0);
        let (color, _) = scene.sample(latitude, longitude, 160.0).unwrap();
        assert!(
            (color[0] - 150.0).abs() < 1.0
                && (color[1] - 150.0).abs() < 1.0
                && (color[2] - 100.0).abs() < 1.0,
            "{color:?}"
        );
    }

    #[test]
    fn trust_fades_at_the_edge_and_ends_outside() {
        let scene = checker();
        let (latitude, longitude) = position(&scene, 350_600.0, 3_770_000.0);
        let (_, trust) = scene.sample(latitude, longitude, 10.0).unwrap();
        assert!((trust - 0.1).abs() < 0.01, "{trust}");
        let (latitude, longitude) = position(&scene, 349_000.0, 3_770_000.0);
        assert!(scene.sample(latitude, longitude, 10.0).is_none());
    }

    #[test]
    fn scenes_are_named_by_the_end_of_their_path() {
        let download = download(
            "11/S/LT/2024/9/S2A_11SLT_20240904_0_L2A",
            Path::new("cache"),
        );
        assert!(
            download
                .url
                .ends_with("/11/S/LT/2024/9/S2A_11SLT_20240904_0_L2A/TCI.tif")
        );
        assert_eq!(
            download.path,
            Path::new("cache/sentinel2/S2A_11SLT_20240904_0_L2A_TCI.tif")
        );
        assert!(
            record("a/b/SCENE", "2024-09-04", Path::new("c"))
                .attribution
                .ends_with("2024")
        );
    }
}
