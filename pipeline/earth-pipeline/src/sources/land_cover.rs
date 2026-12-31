//! What grows or lies on the land of the whole world, from the pictures that go with
//! Natural Earth.
//!
//! The picture is a pale wash made to print names over: forest, crops, desert, tundra and
//! ice each have their own tint. Here every tint is turned into the colour the same ground
//! has when seen from space, and lakes are laid in from their outlines.

use super::SourceRecord;
use super::natural_earth::{LAKES, NaturalEarth, Rings};
use crate::fetch::Download;
use earth_raster_tiff::GeoRaster;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where the pictures are published.
const BASE_URL: &str = "https://naturalearth.s3.amazonaws.com/10m_raster";
/// The picture with the land's cover alone: no shading, sea or lakes. A pixel is a 45th of
/// a degree wide.
const PICTURE: &str = "NE1_LR_LC";
/// The colour of the picture where there is no land.
const NO_LAND: [u8; 3] = [255; 3];
/// What stands in for the edge of the land, whose colour in the picture is mixed with the sea's.
const SHORE: [u8; 3] = [1, 0, 1];
/// The colour of a lake seen from space, as red, green and blue from 0 to 255.
const LAKE: [u8; 3] = [24, 56, 88];
/// How many of the finest copies of the picture have to be without land where it is sea.
const NEAR_COPIES: usize = 3;
/// More than the rounding of an angle comes to, in pixels.
const ROUNDING_PX: f64 = 1.0e-6;
/// How many rows of the picture are read at once.
const ROWS_AT_ONCE: u32 = 256;
/// What each tint of the picture looks like from space, both as red, green and blue from 0
/// to 255. A tint between two of them gives a colour between theirs.
const TINTS: [([f32; 3], [f32; 3]); 13] = [
    // Rain forest and the forests of the north.
    ([168.0, 199.0, 171.0], [40.0, 62.0, 32.0]),
    // Mixed forest.
    ([186.0, 206.0, 174.0], [62.0, 82.0, 44.0]),
    // Woodland and savanna.
    ([212.0, 224.0, 189.0], [98.0, 108.0, 58.0]),
    // Crops and grass.
    ([231.0, 232.0, 190.0], [126.0, 124.0, 76.0]),
    // Steppe and scrub.
    ([232.0, 220.0, 192.0], [160.0, 132.0, 92.0]),
    // Dry plains.
    ([240.0, 231.0, 203.0], [186.0, 156.0, 110.0]),
    // Sand.
    ([246.0, 239.0, 219.0], [214.0, 182.0, 134.0]),
    // The palest sand.
    ([251.0, 247.0, 235.0], [226.0, 200.0, 154.0]),
    // Desert rock.
    ([224.0, 206.0, 194.0], [156.0, 124.0, 96.0]),
    // Tundra.
    ([226.0, 226.0, 218.0], [116.0, 112.0, 88.0]),
    // High bare mountains.
    ([228.0, 227.0, 226.0], [152.0, 144.0, 130.0]),
    // Ice.
    ([236.0, 241.0, 248.0], [238.0, 243.0, 250.0]),
    // Fresh snow on ice.
    ([252.0, 253.0, 255.0], [250.0, 252.0, 255.0]),
];
/// Keeps a tint that is just that of an entry from counting without end, in squared steps
/// of colour.
const TINT_SOFTNESS: f32 = 4.0;

/// The colour from space of ground that has a tint in the picture.
fn seen_from_space(tint: [u8; 3]) -> [u8; 3] {
    let (mut sum, mut weights) = ([0.0_f32; 3], 0.0_f32);
    for (from, to) in &TINTS {
        let apart: f32 = tint
            .iter()
            .zip(from)
            .map(|(a, b)| (f32::from(*a) - b).powi(2))
            .sum();
        let weight = (apart + TINT_SOFTNESS).powi(-2);
        weights += weight;
        for (sum, channel) in sum.iter_mut().zip(to) {
            *sum += channel * weight;
        }
    }
    sum.map(|sum| (sum / weights).round().clamp(0.0, 255.0) as u8)
}

/// One copy of the picture, `None` in the sea.
#[derive(Debug)]
struct Copy {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 3]>,
}

impl Copy {
    fn pixel(&self, column: usize, row: usize) -> Option<[u8; 3]> {
        self.pixels
            .get(row * self.width + column)
            .copied()
            .filter(|pixel| ![NO_LAND, SHORE].contains(pixel))
    }

    fn is_shore(&self, column: usize, row: usize) -> bool {
        self.pixels.get(row * self.width + column) == Some(&SHORE)
    }

    /// The picture at half the width, each pixel the mean of the land in four.
    fn halved(&self) -> Self {
        let (width, height) = (self.width.div_ceil(2), self.height.div_ceil(2));
        let mut pixels = Vec::with_capacity(width * height);
        for row in 0..height {
            for column in 0..width {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .into_iter()
                    .filter(|(right, _)| column * 2 + right < self.width)
                    .filter_map(|(right, down)| self.pixel(column * 2 + right, row * 2 + down));
                let (mut sum, mut count) = ([0_u16; 3], 0_u16);
                for land in four {
                    count += 1;
                    for (sum, channel) in sum.iter_mut().zip(land) {
                        *sum += u16::from(channel);
                    }
                }
                let has_shore = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .into_iter()
                    .filter(|(right, _)| column * 2 + right < self.width)
                    .any(|(right, down)| self.is_shore(column * 2 + right, row * 2 + down));
                pixels.push(if count == 0 && has_shore {
                    SHORE
                } else if count == 0 {
                    NO_LAND
                } else {
                    sum.map(|sum| (sum / count) as u8)
                });
            }
        }
        Self {
            width,
            height,
            pixels,
        }
    }

    /// The colour of the land round a place in pixels, or `None` where there is none within
    /// a pixel. Columns go round the world.
    fn sample(&self, x: f64, y: f64) -> Option<[f32; 3]> {
        let (left, top) = ((x - 0.5).floor(), (y - 0.5).floor());
        let (across, down) = ((x - 0.5 - left) as f32, (y - 0.5 - top) as f32);
        let (mut sum, mut weights) = ([0.0_f32; 3], 0.0_f32);
        for (right, below, weight) in [
            (0, 0, (1.0 - across) * (1.0 - down)),
            (1, 0, across * (1.0 - down)),
            (0, 1, (1.0 - across) * down),
            (1, 1, across * down),
        ] {
            let column = (left as i64 + right).rem_euclid(self.width as i64) as usize;
            let row = (top as i64 + below).clamp(0, self.height as i64 - 1) as usize;
            if let Some(land) = self.pixel(column, row) {
                weights += weight;
                for (sum, channel) in sum.iter_mut().zip(land) {
                    *sum += f32::from(channel) * weight;
                }
            }
        }
        (weights > f32::EPSILON).then(|| sum.map(|sum| sum / weights))
    }
}

/// The colours of the land of the whole world as seen from space, with its lakes.
#[derive(Debug)]
pub struct LandCover {
    /// The whole picture first, then ever smaller copies.
    copies: Vec<Copy>,
}

impl LandCover {
    /// From a picture of the whole world in the colours seen from space, north at the top,
    /// white where there is no land.
    fn new(width: usize, height: usize, pixels: Vec<[u8; 3]>) -> Self {
        let mut copies = vec![Copy {
            width,
            height,
            pixels,
        }];
        while let Some(last) = copies.last().filter(|last| last.height > 1) {
            let next = last.halved();
            copies.push(next);
        }
        Self { copies }
    }

    /// Reads the picture and lays the lakes in it.
    pub fn load(source: &NaturalEarth, cache: &Path) -> Result<Self, String> {
        let path = unpacked(cache)?;
        let failed = |error| format!("{}: {error}", path.display());
        let mut raster = GeoRaster::open(&path).map_err(failed)?;
        let (width, height) = (raster.width(), raster.height());
        if raster.bands() != 3 {
            return Err(format!("{}: it is not in colour", path.display()));
        }
        let mut pixels = Vec::with_capacity(width as usize * height as usize);
        let mut last = (NO_LAND, NO_LAND);
        for row in (0..height).step_by(ROWS_AT_ONCE as usize) {
            let rows = ROWS_AT_ONCE.min(height - row);
            let strip = raster.read_window(0, row, width, rows).map_err(failed)?;
            for pixel in strip.values.as_chunks::<3>().0 {
                let tint = pixel.map(|channel| channel as u8);
                // Neighbours often have the same tint.
                if tint != last.0 {
                    last = (tint, seen_from_space(tint));
                }
                pixels.push(if tint == NO_LAND { NO_LAND } else { last.1 });
            }
        }
        let (width, height) = (width as usize, height as usize);
        without_shores(&mut pixels, width);
        for lake in source.layer(LAKES)? {
            fill(&mut pixels, width, height, &lake.parts, LAKE);
        }
        Ok(Self::new(width, height, pixels))
    }

    /// Whether a place is well out at sea: there is no land within about 10 km.
    pub fn is_out_at_sea(&self, latitude_rad: f64, longitude_rad: f64) -> bool {
        let (x, y) = self.pixel_of(latitude_rad, longitude_rad);
        self.copies
            .iter()
            .take(NEAR_COPIES)
            .enumerate()
            .all(|(level, copy)| {
                let scale = f64::from(1_u32 << level);
                // The last meridian is the first again, however its angle was rounded.
                let along = (x / scale + ROUNDING_PX).rem_euclid(copy.width as f64);
                let column = (along as usize).min(copy.width - 1);
                let row = ((y / scale) as usize).min(copy.height - 1);
                copy.pixel(column, row).is_none() && !copy.is_shore(column, row)
            })
    }

    /// Where a place is in the whole picture, in pixels from its north-west corner.
    fn pixel_of(&self, latitude_rad: f64, longitude_rad: f64) -> (f64, f64) {
        use std::f64::consts::{FRAC_PI_2, PI, TAU};
        let width = self.copies.first().map_or(1, |copy| copy.width) as f64;
        (
            (longitude_rad + PI) / TAU * width,
            (FRAC_PI_2 - latitude_rad) / TAU * width,
        )
    }

    /// The colour of the land at a place, as red, green and blue from 0 to 255, averaged
    /// over about `footprint_rad` of the way round the world. By the sea it is that of the
    /// nearest land.
    pub fn sample(&self, latitude_rad: f64, longitude_rad: f64, footprint_rad: f64) -> [f32; 3] {
        let (x, y) = self.pixel_of(latitude_rad, longitude_rad);
        let width = self.copies.first().map_or(1, |copy| copy.width) as f64;
        let finest = (footprint_rad / std::f64::consts::TAU * width)
            .max(1.0)
            .log2()
            .round() as usize;
        self.copies
            .iter()
            .enumerate()
            .skip(finest.min(self.copies.len().saturating_sub(1)))
            .find_map(|(level, copy)| {
                let scale = f64::from(1_u32 << level);
                copy.sample(x / scale, y / scale)
            })
            .unwrap_or(LAKE.map(f32::from))
    }
}

/// Marks the pixels at the edge of the land, so that their colour is not used. The picture mixes their tint with the white
/// of the sea, which would be ice.
fn without_shores(pixels: &mut [[u8; 3]], width: usize) {
    let is_sea: Vec<bool> = pixels.iter().map(|pixel| *pixel == NO_LAND).collect();
    let sea = |index: Option<usize>| index.and_then(|index| is_sea.get(index)) == Some(&true);
    for (index, pixel) in pixels.iter_mut().enumerate() {
        let beside = [
            index.checked_sub(1),
            Some(index + 1),
            index.checked_sub(width),
            Some(index + width),
        ];
        if *pixel != NO_LAND && beside.into_iter().any(sea) {
            *pixel = SHORE;
        }
    }
}

/// Colours every pixel whose middle is within an area, given by its rings in degrees east
/// and north. What is within two of them is outside it, as an island in a lake is.
fn fill(pixels: &mut [[u8; 3]], width: usize, height: usize, rings: &Rings, color: [u8; 3]) {
    let per_degree = width as f64 / 360.0;
    let place =
        |(east, north): (f64, f64)| ((east + 180.0) * per_degree, (90.0 - north) * per_degree);
    let rows = || rings.iter().flatten().map(|point| place(*point).1);
    let from = rows().fold(f64::INFINITY, f64::min).max(0.0) as usize;
    let to = rows().fold(0.0, f64::max).min(height as f64) as usize;
    for row in from..=to.min(height.saturating_sub(1)) {
        let middle = row as f64 + 0.5;
        let mut crossings: Vec<f64> = rings
            .iter()
            .flat_map(|ring| ring.windows(2))
            .filter_map(|ends| {
                let [a, b] = ends else { return None };
                let (a, b) = (place(*a), place(*b));
                ((a.1 <= middle) != (b.1 <= middle))
                    .then(|| a.0 + (b.0 - a.0) * (middle - a.1) / (b.1 - a.1))
            })
            .collect();
        crossings.sort_by(f64::total_cmp);
        for span in crossings.as_chunks::<2>().0 {
            let [left, right] = span.map(|x| (x + 0.5).max(0.0) as usize);
            let (left, right) = (left.min(width), right.min(width));
            if let Some(span) = pixels.get_mut(row * width + left..row * width + right) {
                span.fill(color);
            }
        }
    }
}

fn packed(cache: &Path) -> PathBuf {
    cache.join("natural-earth").join(format!("{PICTURE}.zip"))
}

/// The file that has to be fetched for the picture.
pub fn download(cache: &Path) -> Download {
    Download {
        url: format!("{BASE_URL}/{PICTURE}.zip"),
        path: packed(cache),
    }
}

/// How the source is recorded in the manifest.
pub fn record() -> SourceRecord {
    SourceRecord {
        layer: "land cover of the world".to_owned(),
        name: "Natural Earth I".to_owned(),
        version: PICTURE.to_owned(),
        date: None,
        licence: "Public domain".to_owned(),
        attribution: "World land cover: Natural Earth".to_owned(),
        urls: vec![format!("{BASE_URL}/{PICTURE}.zip")],
    }
}

/// Where the picture is, taken out of its archive by the `unzip` command the first time.
fn unpacked(cache: &Path) -> Result<PathBuf, String> {
    let archive = packed(cache);
    let picture = archive.with_extension("tif");
    if picture.is_file() {
        return Ok(picture);
    }
    let part = archive.with_extension("tif.part");
    let failed = |error: &dyn std::fmt::Display| format!("{}: {error}", archive.display());
    let file = std::fs::File::create(&part).map_err(|error| failed(&error))?;
    let status = Command::new("unzip")
        .arg("-p")
        .arg(&archive)
        .arg(format!("{PICTURE}.tif"))
        .stdout(file)
        .status()
        .map_err(|error| failed(&format!("could not run unzip: {error}")))?;
    if !status.success() {
        return Err(failed(&format!("unzip exited with {status}")));
    }
    std::fs::rename(&part, &picture).map_err(|error| failed(&error))?;
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: [u8; 3] = [40, 60, 30];
    const SAND: [u8; 3] = [210, 180, 130];

    /// A world of 8 by 4 pixels whose western half is green and eastern half sand, with sea
    /// in the southern half.
    fn world() -> LandCover {
        let pixels = (0..32)
            .map(|i| match (i / 8 < 2, i % 8 < 4) {
                (false, _) => NO_LAND,
                (true, true) => GREEN,
                (true, false) => SAND,
            })
            .collect();
        LandCover::new(8, 4, pixels)
    }

    #[test]
    fn forest_is_dark_green_sand_is_pale_and_ice_is_white() {
        let forest = seen_from_space([170, 199, 172]);
        assert!(forest[1] > forest[0] && forest[1] > forest[2] && forest[1] < 80);
        let sand = seen_from_space([246, 239, 218]);
        assert!(sand[0] > 190 && sand[0] > sand[2] + 40);
        assert!(seen_from_space([237, 242, 249]).iter().all(|c| *c > 220));
    }

    #[test]
    fn the_land_keeps_its_colour_to_the_shore_and_beyond() {
        let world = world();
        let at = |latitude: f64, longitude: f64, footprint: f64| {
            world
                .sample(latitude.to_radians(), longitude.to_radians(), footprint)
                .map(f32::round)
        };
        assert_eq!(at(45.0, -90.0, 0.0), GREEN.map(f32::from));
        assert_eq!(at(1.0, 90.0, 0.0), SAND.map(f32::from));
        // Far out at sea it is that of the land nearest, never white.
        assert_eq!(at(-60.0, 90.0, 0.0), SAND.map(f32::from));
        // Seen from afar both are one.
        let blurred = at(45.0, 0.0, std::f64::consts::TAU);
        assert!(blurred[0] > 40.0 && blurred[0] < 210.0);
    }

    #[test]
    fn far_from_the_shore_is_out_at_sea_and_a_lake_is_not() {
        let pixels = (0..72 * 36).map(|i| if i / 72 < 18 { GREEN } else { NO_LAND });
        let world = LandCover::new(72, 36, pixels.collect());
        let is_out = |latitude: f64| world.is_out_at_sea(latitude.to_radians(), 1.0);
        assert!(!is_out(45.0) && !is_out(-4.0) && is_out(-60.0));
    }

    #[test]
    fn an_island_too_small_for_a_colour_is_land_all_the_same() {
        let mut pixels = vec![NO_LAND; 72 * 36];
        pixels[20 * 72 + 30] = GREEN;
        without_shores(&mut pixels, 72);
        let world = LandCover::new(72, 36, pixels);
        let (latitude, longitude) = (90.0 - 20.5 * 5.0, 30.5 * 5.0 - 180.0);
        let is_out = |east: f64| {
            world.is_out_at_sea(f64::to_radians(latitude), f64::to_radians(longitude + east))
        };
        assert!(!is_out(0.0) && is_out(60.0));
        assert_eq!(
            world.is_out_at_sea(0.1, std::f64::consts::PI),
            world.is_out_at_sea(0.1, -std::f64::consts::PI)
        );
    }

    #[test]
    fn land_by_the_date_line_is_land_from_both_sides() {
        let mut pixels = vec![NO_LAND; 72 * 36];
        for row in pixels.chunks_mut(72).take(12) {
            row[..3].fill(GREEN);
        }
        let world = LandCover::new(72, 36, pixels);
        for latitude in [80.0_f64, 45.0, 32.0, 10.0, -60.0] {
            let at = |east: f64| world.is_out_at_sea(latitude.to_radians(), east);
            assert_eq!(at(180_f64.to_radians()), at(-180_f64.to_radians()));
            let rounded = std::f64::consts::PI - 1.0e-15;
            assert_eq!(at(rounded), at(-std::f64::consts::PI));
            // The ring of a tile reaches over the line.
            assert_eq!(at(3.1), at(3.1 - std::f64::consts::TAU));
            assert_eq!(at(-3.1), at(std::f64::consts::TAU - 3.1));
        }
    }

    #[test]
    fn the_pale_edge_of_the_land_is_left_out() {
        let mut pixels = vec![NO_LAND; 49];
        for index in (0..49).filter(|i| (1..6).contains(&(i % 7)) && (1..6).contains(&(i / 7))) {
            pixels[index] = GREEN;
        }
        without_shores(&mut pixels, 7);
        assert_eq!(pixels.iter().filter(|pixel| **pixel == GREEN).count(), 9);
        assert_eq!(pixels.iter().filter(|pixel| **pixel == SHORE).count(), 16);
        assert_eq!(pixels[24], GREEN);
    }

    #[test]
    fn a_lake_is_filled_but_for_its_island() {
        let (width, height) = (360, 180);
        let mut pixels = vec![GREEN; width * height];
        let square = |west: f64, south: f64, side: f64| {
            vec![
                (west, south),
                (west + side, south),
                (west + side, south + side),
                (west, south + side),
                (west, south),
            ]
        };
        let rings = vec![square(10.0, 20.0, 10.0), square(14.0, 24.0, 2.0)];
        fill(&mut pixels, width, height, &rings, LAKE);
        let blue = pixels.iter().filter(|pixel| **pixel == LAKE).count();
        assert_eq!(blue, 10 * 10 - 2 * 2);
        // 90 less 22.5 degrees from the top, 180 and 12.5 from the left.
        assert_eq!(pixels[67 * width + 192], LAKE);
        assert_eq!(pixels[65 * width + 195], GREEN);
    }
}
