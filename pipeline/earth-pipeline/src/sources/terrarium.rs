//! Heights for the whole globe from the Terrarium terrain tiles, an open
//! dataset that merges public elevation models and sea-floor depths into
//! Web Mercator tiles.

use super::SourceRecord;
use crate::fetch::Download;
use earth_codec_image::decode_rgb;
use ow_geo::GeoRect;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

/// Where the tiles are published.
const BASE_URL: &str = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium";
/// The side of a tile, in pixels.
const TILE_SIZE: u32 = 256;
/// The finest zoom the dataset offers.
pub const MAX_ZOOM: u8 = 15;
/// The latitude, in degrees, where the Web Mercator square ends.
const MERCATOR_LIMIT_DEG: f64 = 85.051_128_78;
/// Heights are held as whole half-metres to halve the memory they take.
const UNITS_PER_METRE: f32 = 2.0;

/// The address of one tile: zoom, column, row.
pub type TileKey = (u8, u32, u32);

/// How the source is recorded in the manifest.
pub fn record() -> SourceRecord {
    SourceRecord {
        layer: "global elevation".to_owned(),
        name: "Terrarium terrain tiles (Mapzen, on AWS Open Data)".to_owned(),
        version: "current".to_owned(),
        date: None,
        licence: "Open data, attribution required; component datasets are public domain or openly licensed".to_owned(),
        attribution: "Elevation: Mapzen terrain tiles, with data from USGS 3DEP, SRTM, GMTED2010, ETOPO1 and others".to_owned(),
        urls: vec![format!("{BASE_URL}/{{zoom}}/{{column}}/{{row}}.png")],
    }
}

/// The continuous pixel position of a place at a zoom, in the Web Mercator
/// square. Latitudes beyond the square are held at its edge.
fn pixel_of(latitude_deg: f64, longitude_deg: f64, zoom: u8) -> (f64, f64) {
    let world = f64::from(TILE_SIZE) * f64::from(1_u32 << zoom);
    let latitude = latitude_deg
        .clamp(-MERCATOR_LIMIT_DEG, MERCATOR_LIMIT_DEG)
        .to_radians();
    let x = (longitude_deg + 180.0) / 360.0 * world;
    let y = (1.0 - latitude.tan().asinh() / std::f64::consts::PI) / 2.0 * world;
    (x, y.clamp(0.0, world))
}

/// The tiles at a zoom needed to sample anywhere inside an area.
pub fn tiles_covering(area: &GeoRect, zoom: u8) -> Vec<TileKey> {
    let count = 1_i64 << zoom;
    let size = f64::from(TILE_SIZE);
    let (left, top) = pixel_of(
        area.north_rad.to_degrees(),
        area.west_rad.to_degrees(),
        zoom,
    );
    let (right, bottom) = pixel_of(
        area.south_rad.to_degrees(),
        area.east_rad.to_degrees(),
        zoom,
    );
    // One pixel of margin for the blend at the edges.
    let first_column = ((left - 1.0) / size).floor() as i64;
    let last_column = ((right + 1.0) / size).floor() as i64;
    let first_row = (((top - 1.0) / size).floor() as i64).max(0);
    let last_row = (((bottom + 1.0) / size).floor() as i64).min(count - 1);
    let mut tiles = Vec::new();
    for row in first_row..=last_row {
        for column in first_column..=last_column {
            // Columns wrap around the antimeridian.
            tiles.push((zoom, column.rem_euclid(count) as u32, row as u32));
        }
    }
    tiles.sort_unstable();
    tiles.dedup();
    tiles
}

/// The download for one tile.
pub fn download(key: TileKey, cache: &Path) -> Download {
    let (zoom, column, row) = key;
    Download {
        url: format!("{BASE_URL}/{zoom}/{column}/{row}.png"),
        path: path_of(key, cache),
    }
}

fn path_of((zoom, column, row): TileKey, cache: &Path) -> PathBuf {
    cache
        .join("terrarium")
        .join(zoom.to_string())
        .join(column.to_string())
        .join(format!("{row}.png"))
}

/// Global heights, read from cached tiles as they are needed.
#[derive(Debug)]
pub struct Terrarium {
    cache: PathBuf,
    tiles: RwLock<HashMap<TileKey, Arc<Vec<i16>>>>,
}

impl Terrarium {
    /// A reader over the tiles in a cache folder.
    pub fn new(cache: &Path) -> Self {
        Self {
            cache: cache.to_owned(),
            tiles: RwLock::new(HashMap::new()),
        }
    }

    /// Decodes one tile's picture into heights. A tile that is missing or
    /// unreadable reads as sea level.
    fn decode(&self, key: TileKey) -> Vec<i16> {
        let pixels = (TILE_SIZE * TILE_SIZE) as usize;
        let picture = std::fs::read(path_of(key, &self.cache))
            .ok()
            .and_then(|bytes| decode_rgb(&bytes, TILE_SIZE).ok());
        let Some(picture) = picture.filter(|picture| picture.pixels.len() == pixels * 3) else {
            return vec![0; pixels];
        };
        picture
            .pixels
            .as_chunks::<3>()
            .0
            .iter()
            .map(|[red, green, blue]| {
                // The height in metres is red * 256 + green + blue / 256,
                // offset by 32 768.
                let metres = f32::from(*red) * 256.0 + f32::from(*green) + f32::from(*blue) / 256.0
                    - 32_768.0;
                (metres * UNITS_PER_METRE).round() as i16
            })
            .collect()
    }

    fn tile(&self, key: TileKey) -> Arc<Vec<i16>> {
        if let Some(tile) = self
            .tiles
            .read()
            .ok()
            .and_then(|tiles| tiles.get(&key).cloned())
        {
            return tile;
        }
        let tile = Arc::new(self.decode(key));
        if let Ok(mut tiles) = self.tiles.write() {
            return tiles.entry(key).or_insert(tile).clone();
        }
        tile
    }

    fn pixel(&self, zoom: u8, column: i64, row: i64) -> f32 {
        let world = i64::from(TILE_SIZE) << zoom;
        let column = column.rem_euclid(world);
        let row = row.clamp(0, world - 1);
        let size = i64::from(TILE_SIZE);
        let tile = self.tile((zoom, (column / size) as u32, (row / size) as u32));
        let index = (row % size) as usize * TILE_SIZE as usize + (column % size) as usize;
        tile.get(index)
            .map_or(0.0, |units| f32::from(*units) / UNITS_PER_METRE)
    }

    /// The height in metres at a position in degrees, read at a zoom and
    /// blended from the four nearest pixels. Sea floor is negative.
    pub fn sample(&self, latitude_deg: f64, longitude_deg: f64, zoom: u8) -> f32 {
        let zoom = zoom.min(MAX_ZOOM);
        let (x, y) = pixel_of(latitude_deg, longitude_deg, zoom);
        let (x, y) = (x - 0.5, y - 0.5);
        let (column, row) = (x.floor(), y.floor());
        let (fx, fy) = ((x - column) as f32, (y - row) as f32);
        let (column, row) = (column as i64, row as i64);
        let top =
            self.pixel(zoom, column, row) * (1.0 - fx) + self.pixel(zoom, column + 1, row) * fx;
        let bottom = self.pixel(zoom, column, row + 1) * (1.0 - fx)
            + self.pixel(zoom, column + 1, row + 1) * fx;
        top * (1.0 - fy) + bottom * fy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mercator_square_is_laid_out_as_published() {
        assert_eq!(pixel_of(0.0, 0.0, 0), (128.0, 128.0));
        let (x, y) = pixel_of(MERCATOR_LIMIT_DEG, -180.0, 3);
        assert!(x.abs() < 1.0e-9 && y.abs() < 1.0e-6);
        let (_, y) = pixel_of(-89.9, 0.0, 0);
        assert!((y - 256.0).abs() < 1.0e-6, "the poles are held at the edge");
        // Santa Monica Pier is in tile 10/174/409.
        let (x, y) = pixel_of(34.0086, -118.4986, 10);
        assert_eq!(((x / 256.0) as u32, (y / 256.0) as u32), (174, 409));
    }

    #[test]
    fn covering_tiles_include_a_margin_and_wrap() {
        let area = GeoRect::from_degrees(-118.6, 34.0, -118.5, 34.1);
        assert_eq!(
            tiles_covering(&area, 10),
            vec![(10, 174, 408), (10, 174, 409)]
        );
        let near_edge = GeoRect::from_degrees(-118.6, 34.0, -118.4767, 34.01);
        assert!(
            tiles_covering(&near_edge, 10).contains(&(10, 175, 409)),
            "the margin reaches the next column"
        );
        assert_eq!(
            tiles_covering(&GeoRect::from_degrees(-180.0, -90.0, 180.0, 90.0), 1).len(),
            4
        );
        let across = tiles_covering(&GeoRect::from_degrees(179.0, -1.0, 180.0, 1.0), 2);
        assert!(
            across.contains(&(2, 0, 1)) && across.contains(&(2, 3, 2)),
            "{across:?}"
        );
    }

    #[test]
    fn a_missing_tile_reads_as_sea_level() {
        let source = Terrarium::new(Path::new("/nonexistent"));
        assert_eq!(source.sample(10.0, 20.0, 3), 0.0);
    }

    #[test]
    fn tiles_decode_by_the_published_formula() {
        let folder = std::env::temp_dir().join(format!("terrarium-test-{}", std::process::id()));
        let path = path_of((0, 0, 0), &folder);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        // 1 000.5 m everywhere: 33 768.5 = 131 * 256 + 232 + 128 / 256.
        let picture = earth_codec_image::RgbImage {
            width: 256,
            height: 256,
            pixels: [131, 232, 128].repeat(256 * 256),
        };
        std::fs::write(&path, earth_codec_image::encode_png(&picture).unwrap()).unwrap();
        let source = Terrarium::new(&folder);
        assert_eq!(source.sample(12.0, 34.0, 0), 1000.5);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
