//! Says how the bridges of a built layer lie: how high above the ground
//! each runs, how steep it is, and how much room there is over the roads
//! underneath. `cargo run --release -p earth-pipeline --example
//! bridge_check -- BUILT_FOLDER TERRAIN_FOLDER`

use ow_built::{BuiltTile, GeoPoint, Road};
use ow_geo::TileId;
use ow_terrain::TerrainTile;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Metres in one degree of latitude.
const METRES_PER_DEGREE: f64 = 111_320.0;
/// The level of the finest built tiles.
const LEVEL: u8 = 15;

fn offset_m(from: GeoPoint, to: GeoPoint) -> (f64, f64) {
    (
        (to.longitude_deg - from.longitude_deg)
            * METRES_PER_DEGREE
            * from.latitude_deg.to_radians().cos(),
        (to.latitude_deg - from.latitude_deg) * METRES_PER_DEGREE,
    )
}

/// Where two stretches cross on the plan, as shares of each.
fn crossing(a: (GeoPoint, GeoPoint), b: (GeoPoint, GeoPoint)) -> Option<(f64, f64)> {
    let along = offset_m(a.0, a.1);
    let other = offset_m(b.0, b.1);
    let gap = offset_m(a.0, b.0);
    let turn = along.0 * other.1 - along.1 * other.0;
    if turn.abs() < 1e-6 {
        return None;
    }
    let s = (gap.0 * other.1 - gap.1 * other.0) / turn;
    let t = (gap.0 * along.1 - gap.1 * along.0) / turn;
    ((0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t)).then_some((s, t))
}

fn ground_m(terrain: &Path, at: GeoPoint) -> Option<f64> {
    let (latitude, longitude) = (at.latitude_deg.to_radians(), at.longitude_deg.to_radians());
    for level in (8..=17).rev() {
        let id = TileId::containing(level, latitude, longitude);
        let path = terrain
            .join(level.to_string())
            .join(id.x.to_string())
            .join(format!("{}.owt", id.y));
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let tile = TerrainTile::decode(&bytes).ok()?;
        let bounds = id.bounds();
        return Some(tile.sample_height_m(
            (longitude - bounds.west_rad) / bounds.width_rad(),
            (latitude - bounds.south_rad) / bounds.height_rad(),
        ));
    }
    None
}

fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else {
            found.push(path);
        }
    }
}

/// How much room there is between a stretch of a bridge and the roads that
/// cross under it, in metres.
fn rooms(road: &Road, first: usize, last: usize, tile: &BuiltTile) -> Vec<f64> {
    let mut found = Vec::new();
    let points = road.points.get(first..=last).unwrap_or_default();
    for pair in points.windows(2) {
        let [a, b] = pair else { continue };
        for other in &tile.roads {
            for (index, under) in other.points.windows(2).enumerate() {
                let [c, d] = under else { continue };
                if other.is_bridge(index) || std::ptr::eq(other, road) {
                    continue;
                }
                if let Some((s, t)) = crossing((a.point, b.point), (c.point, d.point)) {
                    let over = f64::from(a.height_m) + f64::from(b.height_m - a.height_m) * s;
                    let below = f64::from(c.height_m) + f64::from(d.height_m - c.height_m) * t;
                    found.push(over - below);
                }
            }
        }
    }
    found
}

fn check(arguments: &[String]) -> Result<String, String> {
    let [built, terrain] = arguments else {
        return Err("usage: bridge_check BUILT_FOLDER TERRAIN_FOLDER".to_owned());
    };
    let mut paths = Vec::new();
    files(&Path::new(built).join(LEVEL.to_string()), &mut paths);
    paths.sort();
    let mut text = String::new();
    let (mut bridges, mut one_way) = (0, 0);
    for path in paths {
        let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
        let tile = BuiltTile::decode(&bytes).map_err(|error| error.to_string())?;
        for road in &tile.roads {
            one_way += usize::from(road.one_way);
            for (first, last) in &road.bridges {
                bridges += 1;
                let (first, last) = (usize::from(*first), usize::from(*last));
                let points = road.points.get(first..=last).unwrap_or_default();
                let (mut length_m, mut steepest) = (0.0, 0.0_f64);
                for pair in points.windows(2) {
                    let [a, b] = pair else { continue };
                    let step = offset_m(a.point, b.point);
                    let step_m = step.0.hypot(step.1);
                    length_m += step_m;
                    if step_m > 1.0 {
                        steepest = steepest.max(f64::from(b.height_m - a.height_m).abs() / step_m);
                    }
                }
                let (Some(a), Some(b)) = (points.first(), points.last()) else {
                    continue;
                };
                let highest = points
                    .iter()
                    .filter_map(|p| {
                        Some(f64::from(p.height_m) - ground_m(Path::new(terrain), p.point)?)
                    })
                    .fold(f64::MIN, f64::max);
                let rooms: Vec<String> = rooms(road, first, last, &tile)
                    .iter()
                    .map(|room_m| format!("{room_m:.1}"))
                    .collect();
                text.push_str(&format!(
                    "{:?} {:.5},{:.5} {length_m:.0} m long, {:.1} to {:.1} m, up to {highest:.1} m over the ground, slope {:.0}%, over roads [{}]\n",
                    road.kind,
                    a.point.latitude_deg,
                    a.point.longitude_deg,
                    a.height_m,
                    b.height_m,
                    steepest * 100.0,
                    rooms.join(" "),
                ));
            }
        }
    }
    text.push_str(&format!("{bridges} bridges, {one_way} one-way roads\n"));
    Ok(text)
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (text, code) = match check(&arguments) {
        Ok(text) => (text, ExitCode::SUCCESS),
        Err(error) => (format!("{error}\n"), ExitCode::FAILURE),
    };
    let _ = std::io::stdout().write_all(text.as_bytes());
    code
}
