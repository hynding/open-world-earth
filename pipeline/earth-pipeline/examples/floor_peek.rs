//! Prints the ground that is in the finest terrain tiles of a folder along a line, or writes all
//! of it below some height as a grid. To see what lies under the sea, and how two builds differ.
//! `cargo run --release -p earth-pipeline --example floor_peek -- TILES LAT LON HEADING_DEG STEP_M
//! COUNT`, or `TILES W S E N COLUMNS FILE` for a file of 32-bit numbers, rows from the south.

use ow_geo::TileId;
use ow_terrain::TerrainTile;
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const METRES_PER_DEGREE: f64 = 111_320.0;
/// The levels that are looked through, the finest first.
const LEVELS: [u8; 2] = [15, 14];

struct Ground {
    folder: PathBuf,
    tiles: HashMap<TileId, Option<TerrainTile>>,
}

impl Ground {
    fn at(&mut self, latitude: f64, longitude: f64) -> Option<f64> {
        LEVELS.into_iter().find_map(|level| {
            let (north, east) = (latitude.to_radians(), longitude.to_radians());
            let id = TileId::containing(level, north, east);
            let folder = &self.folder;
            let tile = self.tiles.entry(id).or_insert_with(|| {
                let path = earth_pipeline::build::tile_path(folder, "terrain", "base", id);
                TerrainTile::decode(&std::fs::read(path).ok()?).ok()
            });
            let bounds = id.bounds();
            tile.as_ref().map(|tile| {
                tile.sample_height_m(
                    (east - bounds.west_rad) / bounds.width_rad(),
                    (north - bounds.south_rad) / bounds.height_rad(),
                )
            })
        })
    }
}

fn peek(words: &[String]) -> Result<String, String> {
    let (tiles, rest) = words.split_first().ok_or("which tiles?")?;
    let mut ground = Ground {
        folder: Path::new(tiles).to_owned(),
        tiles: HashMap::new(),
    };
    let numbers: Vec<f64> = rest.iter().filter_map(|it| it.parse().ok()).collect();
    let show = |it: Option<f64>| it.map_or("none".to_owned(), |it| format!("{it:.2}"));
    match (&numbers[..], rest.last()) {
        ([west, south, east, north, columns], Some(file)) if rest.len() == 6 => {
            let step = (east - west) / columns;
            let rows = ((north - south) / step) as usize;
            let mut bytes = Vec::new();
            for index in 0..rows * *columns as usize {
                let (row, column) = (index / *columns as usize, index % *columns as usize);
                let height = ground.at(south + row as f64 * step, west + column as f64 * step);
                bytes.extend((height.unwrap_or(f64::NAN) as f32).to_le_bytes());
            }
            std::fs::write(file, bytes).map_err(|error| error.to_string())?;
            Ok(format!("{rows} rows\n"))
        }
        ([latitude, longitude, heading, step_m, count], _) => {
            let (sin, cos) = heading.to_radians().sin_cos();
            let line = (0..*count as u32).map(|index| {
                let along = f64::from(index) * step_m;
                let wide = METRES_PER_DEGREE * latitude.to_radians().cos();
                let found = ground.at(
                    latitude + along * cos / METRES_PER_DEGREE,
                    longitude + along * sin / wide,
                );
                format!("{along:6.0} {}\n", show(found))
            });
            Ok(line.collect())
        }
        _ => Err("usage: TILES LAT LON HEADING_DEG STEP_M COUNT".to_owned()),
    }
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let (text, code) = match peek(&words) {
        Ok(text) => (text, ExitCode::SUCCESS),
        Err(problem) => (format!("{problem}\n"), ExitCode::FAILURE),
    };
    let _ = write!(std::io::stdout(), "{text}");
    code
}
