//! Ground colour from a Sentinel-2 true-colour scene, at 10 m.

use super::SourceRecord;
use crate::fetch::Download;
use earth_raster_tiff::{GeoRaster, Georeference, RasterError};
use ow_geo::{GeoRect, Geodetic, TransverseMercator, UtmZone};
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
/// How many pixels are kept beyond each side of a wanted area, for the
/// blend at its edge and the slight curve of its sides on the scene's grid.
const WINDOW_MARGIN_PX: f64 = 16.0;
/// An area's sides are followed through this many points to find the pixels
/// it covers.
const SIDE_POINTS: u32 = 9;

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

/// Where the scenes below a part of a path, such as `11/S/LT/2024/9/`, are
/// listed.
pub fn list_url(prefix: &str) -> String {
    let (host, folder) = BASE_URL.rsplit_once('/').unwrap_or((BASE_URL, ""));
    format!("{host}/?list-type=2&prefix={folder}/{prefix}&delimiter=/")
}

/// The paths of the scenes in such a list.
pub fn listed(list: &str) -> Vec<String> {
    let (_, folder) = BASE_URL.rsplit_once('/').unwrap_or((BASE_URL, ""));
    let names = list.split("<Prefix>").skip(1).filter_map(|rest| {
        let (path, _) = rest.split_once("</Prefix>")?;
        path.strip_prefix(folder)?
            .strip_prefix('/')?
            .strip_suffix('/')
    });
    // The first is the part that was asked for.
    names
        .filter(|path| path.split('/').count() == 6)
        .map(str::to_owned)
        .collect()
}

/// Where a scene is described: when it was taken, and how clear it is.
pub fn about_url(scene_path: &str) -> String {
    format!("{BASE_URL}/{scene_path}/{}.json", scene_name(scene_path))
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

/// Some of a picture's pixels: from a column and row on, so many across and
/// down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Window {
    column: u32,
    row: u32,
    width: u32,
    height: u32,
}

/// One copy of the scene at some reduction.
#[derive(Debug)]
struct Picture {
    width: u32,
    height: u32,
    /// The part of the picture that is held.
    held: Window,
    /// Red, green and blue bytes of the held part, row by row from the top.
    pixels: Vec<u8>,
}

impl Picture {
    /// A picture held whole.
    fn whole(width: u32, height: u32, pixels: Vec<u8>) -> Self {
        let held = Window {
            column: 0,
            row: 0,
            width,
            height,
        };
        Self {
            width,
            height,
            held,
            pixels,
        }
    }

    /// The colour of a pixel. Beyond the picture it is that of the nearest
    /// edge; in a part that is not held it is black, the marker for no data.
    fn pixel(&self, column: i64, row: i64) -> [f32; 3] {
        let column = column.clamp(0, i64::from(self.width) - 1) - i64::from(self.held.column);
        let row = row.clamp(0, i64::from(self.height) - 1) - i64::from(self.held.row);
        let across = i64::from(self.held.width);
        if !(0..across).contains(&column) || !(0..i64::from(self.held.height)).contains(&row) {
            return [0.0; 3];
        }
        let start = (row * across + column) as usize * 3;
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
        Self::whole(width, height, pixels)
    }
}

/// A scene held in memory at full size and at successive halvings, so that
/// it can be read cleanly at any scale.
#[derive(Debug)]
pub struct Scene {
    projection: TransverseMercator,
    placement: Georeference,
    copies: Vec<Picture>,
}

impl Scene {
    /// Loads a scene's true-colour picture.
    pub fn load(path: &Path) -> Result<Self, RasterError> {
        let mut scene = Self::read(path, None)?;
        while let Some(last) = scene
            .copies
            .last()
            .filter(|copy| copy.width > SMALLEST_COPY_PX)
        {
            let halved = last.halved();
            scene.copies.push(halved);
        }
        Ok(scene)
    }

    /// Loads the part of a scene's true-colour picture that covers `area`,
    /// at full size only. Inside the area it reads as the whole scene does
    /// for a footprint of one pixel; a wider footprint reads no smoother,
    /// and beyond the area the scene has no data.
    pub fn load_part(path: &Path, area: &GeoRect) -> Result<Self, RasterError> {
        Self::read(path, Some(area))
    }

    /// Reads a scene at full size, whole or only where it covers `area`.
    fn read(path: &Path, area: Option<&GeoRect>) -> Result<Self, RasterError> {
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
        let projection = zone.projection();
        let mut picture = Picture::whole(width, height, Vec::new());
        if let Some(area) = area {
            picture.held = window_over(area, &projection, &placement, width, height);
        }
        let held = picture.held;
        picture
            .pixels
            .reserve_exact(held.width as usize * held.height as usize * 3);
        let mut read = 0;
        while read < held.height && held.width > 0 {
            let rows = ROWS_PER_READ.min(held.height - read);
            let grid = raster.read_window(held.column, held.row + read, held.width, rows)?;
            for pixel in grid.values.chunks_exact(bands) {
                picture.pixels.extend(
                    pixel
                        .iter()
                        .take(3)
                        .map(|value| value.clamp(0.0, 255.0) as u8),
                );
            }
            read += rows;
        }
        Ok(Self {
            projection,
            placement,
            copies: vec![picture],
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

/// The pixels of a scene of `width` by `height` that cover an area, with a
/// margin; none across or down where the scene does not reach it.
fn window_over(
    area: &GeoRect,
    projection: &TransverseMercator,
    placement: &Georeference,
    width: u32,
    height: u32,
) -> Window {
    let (mut left, mut top) = (f64::INFINITY, f64::INFINITY);
    let (mut right, mut bottom) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    let last = f64::from(SIDE_POINTS - 1);
    for down in 0..SIDE_POINTS {
        for across in 0..SIDE_POINTS {
            let latitude = area.south_rad + area.height_rad() * f64::from(down) / last;
            let longitude = area.west_rad + area.width_rad() * f64::from(across) / last;
            let (easting, northing) = projection.forward(Geodetic::new(latitude, longitude, 0.0));
            let (x, y) = placement.pixel_of(easting, northing);
            (left, right) = (left.min(x), right.max(x));
            (top, bottom) = (top.min(y), bottom.max(y));
        }
    }
    let within = |value: f64, limit: u32| value.clamp(0.0, f64::from(limit)) as u32;
    let column = within((left - WINDOW_MARGIN_PX).floor(), width);
    let row = within((top - WINDOW_MARGIN_PX).floor(), height);
    Window {
        column,
        row,
        width: within((right + WINDOW_MARGIN_PX).ceil(), width).saturating_sub(column),
        height: within((bottom + WINDOW_MARGIN_PX).ceil(), height).saturating_sub(row),
    }
}

/// Several scenes laid side by side, read as one picture of the ground.
///
/// Neighbouring scenes overlap by some kilometres and each fades out towards
/// its own edge, so where two cover a place their colours are mixed by how
/// far each can be trusted there, and no seam shows.
#[derive(Debug)]
pub struct Mosaic {
    scenes: Vec<Scene>,
}

impl Mosaic {
    /// A mosaic of the given scenes. One scene alone reads exactly as that
    /// scene does.
    pub fn new(scenes: Vec<Scene>) -> Self {
        Self { scenes }
    }

    /// The colour of the ground at a position in radians, as red, green and
    /// blue from 0 to 255, with how much to trust it from 0 to 1.
    ///
    /// `footprint_m` is the width of ground the answer should average over.
    /// The answer is `None` outside every scene. Where no scene can be
    /// trusted the colour is that of the first scene covering the place,
    /// with a trust of 0.
    pub fn sample(
        &self,
        latitude_rad: f64,
        longitude_rad: f64,
        footprint_m: f64,
    ) -> Option<([f32; 3], f32)> {
        let mut seen = self
            .scenes
            .iter()
            .filter_map(|scene| scene.sample(latitude_rad, longitude_rad, footprint_m));
        let first = seen.next()?;
        let Some(second) = seen.next() else {
            return Some(first);
        };
        let (mut mixed, mut weight) = ([0.0_f32; 3], 0.0_f32);
        for (color, trust) in [first, second].into_iter().chain(seen) {
            for (sum, channel) in mixed.iter_mut().zip(color) {
                *sum += channel * trust;
            }
            weight += trust;
        }
        if weight <= 0.0 {
            return Some((first.0, 0.0));
        }
        Some((mixed.map(|sum| sum / weight), weight.min(1.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checker() -> Scene {
        painted(350_000.0, [200, 100, 50], [100, 200, 150])
    }

    /// A scene of two colours in a checkerboard whose left edge is at
    /// `left` metres east.
    fn painted(left: f64, even: [u8; 3], odd: [u8; 3]) -> Scene {
        let (width, height) = (2048, 2048);
        let pixels = (0..width * height)
            .flat_map(|index: u32| {
                if (index % width + index / width).is_multiple_of(2) {
                    even
                } else {
                    odd
                }
            })
            .collect();
        let mut copies = vec![Picture::whole(width, height, pixels)];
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
                left,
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
    fn a_part_of_a_scene_reads_as_the_whole_does_inside_its_area() {
        let whole = checker();
        let (south, west) = position(&whole, 355_000.0, 3_765_000.0);
        let (north, east) = position(&whole, 362_000.0, 3_772_000.0);
        let area = GeoRect {
            west_rad: west,
            south_rad: south,
            east_rad: east,
            north_rad: north,
        };
        let full = whole.copies.first().unwrap();
        let held = window_over(
            &area,
            &whole.projection,
            &whole.placement,
            full.width,
            full.height,
        );
        assert!(held.width < 800 && held.height < 800, "{held:?}");
        let mut pixels = Vec::new();
        for row in held.row..held.row + held.height {
            let start = (row * full.width + held.column) as usize * 3;
            pixels.extend_from_slice(&full.pixels[start..start + held.width as usize * 3]);
        }
        let part = Scene {
            projection: whole.projection,
            placement: whole.placement,
            copies: vec![Picture {
                width: full.width,
                height: full.height,
                held,
                pixels,
            }],
        };
        for down in 0..=20 {
            for across in 0..=20 {
                let latitude = south + (north - south) * f64::from(down) / 20.0;
                let longitude = west + (east - west) * f64::from(across) / 20.0;
                let read = part.sample(latitude, longitude, 10.0);
                assert!(read.is_some());
                assert_eq!(read, whole.sample(latitude, longitude, 10.0));
            }
        }
        let (latitude, longitude) = position(&whole, 351_000.0, 3_779_000.0);
        assert_eq!(
            part.sample(latitude, longitude, 10.0),
            Some(([0.0; 3], 0.0))
        );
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
    fn one_scene_in_a_mosaic_reads_as_itself() {
        let (scene, mosaic) = (checker(), Mosaic::new(vec![checker()]));
        for easting in [349_000.0, 350_600.0, 360_005.0] {
            let (latitude, longitude) = position(&scene, easting, 3_769_995.0);
            assert_eq!(
                mosaic.sample(latitude, longitude, 10.0),
                scene.sample(latitude, longitude, 10.0)
            );
        }
    }

    #[test]
    fn overlapping_scenes_are_mixed_by_trust() {
        // The second scene starts 15 km east of the first, so they share
        // the first scene's last 5.48 km.
        let red = painted(350_000.0, [200, 0, 0], [200, 0, 0]);
        let blue = painted(365_000.0, [0, 0, 200], [0, 0, 200]);
        let places =
            [360_005.0, 368_000.0, 378_000.0, 349_000.0].map(|e| position(&red, e, 3_769_995.0));
        let place = |index: usize| places[index];
        let mosaic = Mosaic::new(vec![red, blue]);

        // Only the first scene: its colour.
        let (latitude, longitude) = place(0);
        let (color, trust) = mosaic.sample(latitude, longitude, 10.0).unwrap();
        assert_eq!((color, trust), ([200.0, 0.0, 0.0], 1.0));

        // 3 km into the second and 2.48 km from the first one's edge: more
        // of the second, and together they are trusted nearly in full.
        let (latitude, longitude) = place(1);
        let (color, trust) = mosaic.sample(latitude, longitude, 10.0).unwrap();
        assert!(color[2] > color[0] && color[0] > 50.0, "{color:?}");
        assert!((color[0] + color[2] - 200.0).abs() < 0.5, "{color:?}");
        assert!(
            (trust - (3_000.0 + 2_480.0) / 6_000.0).abs() < 0.01,
            "{trust}"
        );

        // Past the first scene: the second alone.
        let (latitude, longitude) = place(2);
        let (color, _) = mosaic.sample(latitude, longitude, 10.0).unwrap();
        assert_eq!(color, [0.0, 0.0, 200.0]);
        let (latitude, longitude) = place(3);
        assert!(mosaic.sample(latitude, longitude, 10.0).is_none());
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
