//! Says what a landmark model would stand on and take the place of: for
//! each place, the height of the ground, the smallest block the finest
//! built tiles have there with what is in it, and the nearest road surface.
//! `cargo run --release -p earth-pipeline --example landmark_peek --
//! LAT,LON...`
//!
//! `LAT,LON,METRES` lists every block with a corner so near as well: its size, and its corners in
//! metres east and north of the place, and how high motorways run there. The tiles are those in `data/tiles`, or in `TILES`.

use ow_built::{Building, BuiltTile, GeoPoint, RoadKind};
use ow_geo::{Geodetic, LocalFrame, TileId};
use ow_terrain::TerrainTile;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

/// The levels of tile looked in, finest first.
const LEVELS: [u8; 9] = [18, 17, 16, 15, 14, 13, 12, 11, 10];

fn read(layer: &str, latitude: f64, longitude: f64) -> Option<(TileId, Vec<u8>)> {
    LEVELS.iter().find_map(|level| {
        let id = TileId::containing(*level, latitude.to_radians(), longitude.to_radians());
        let tiles = std::env::var("TILES").unwrap_or_else(|_| "data/tiles".to_owned());
        let path: PathBuf = [tiles.as_str(), layer, "base"].iter().collect();
        let path = path
            .join(level.to_string())
            .join(id.x.to_string())
            .join(format!("{}.owt", id.y));
        std::fs::read(path).ok().map(|bytes| (id, bytes))
    })
}

/// The corners of a footprint in metres east and north of a place.
fn around(here: &LocalFrame, corners: &[GeoPoint]) -> Vec<(f64, f64)> {
    corners
        .iter()
        .map(|corner| {
            let at = Geodetic::from_degrees(corner.latitude_deg, corner.longitude_deg, 0.0);
            let local = here.to_local(at.to_ecef());
            (local.x, -local.z)
        })
        .collect()
}

/// The area of an outline in square metres, and whether it holds the
/// place it is measured from.
fn covers(corners: &[(f64, f64)]) -> (f64, bool) {
    let (mut twice, mut inside) = (0.0, false);
    for (index, b) in corners.iter().enumerate() {
        let a = corners[(index + corners.len() - 1) % corners.len()];
        twice += a.0 * b.1 - b.0 * a.1;
        if (a.1 > 0.0) != (b.1 > 0.0) && 0.0 < (b.0 - a.0) * -a.1 / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    (twice.abs() / 2.0, inside)
}

fn peek(place: &str) -> Result<String, String> {
    let numbers: Vec<f64> = place
        .split(',')
        .map(|text| text.parse().map_err(|error| format!("{place}: {error}")))
        .collect::<Result<_, _>>()?;
    let (latitude, longitude, within_m) = match numbers.as_slice() {
        [latitude, longitude] => (latitude, longitude, None),
        [latitude, longitude, within_m] => (latitude, longitude, Some(*within_m)),
        _ => return Err(format!("{place}: not a latitude and a longitude")),
    };
    let here = LocalFrame::at(Geodetic::from_degrees(*latitude, *longitude, 0.0));
    let mut text = format!("{place}\n");
    if let Some((id, bytes)) = read("terrain", *latitude, *longitude) {
        let tile = TerrainTile::decode(&bytes).map_err(|error| error.to_string())?;
        let bounds = id.bounds();
        let u = (longitude.to_radians() - bounds.west_rad) / bounds.width_rad();
        let v = (latitude.to_radians() - bounds.south_rad) / bounds.height_rad();
        text.push_str(&format!("  ground {:.2} m\n", tile.sample_height_m(u, v)));
    }
    let Some((_, bytes)) = read("built", *latitude, *longitude) else {
        return Ok(text);
    };
    let tile = BuiltTile::decode(&bytes).map_err(|error| error.to_string())?;
    let mut under: Vec<(f64, usize, &Building)> = tile
        .buildings
        .iter()
        .enumerate()
        .filter_map(|(index, building)| {
            let (area, inside) = covers(&around(&here, &building.footprint));
            inside.then_some((area, index, building))
        })
        .collect();
    under.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (area, index, building) in under {
        let inside = tile
            .places
            .iter()
            .filter(|place| place.building as usize == index)
            .count();
        text.push_str(&format!(
            "  block of {area:.0} m2 from {:.2} m, {:.1} m high, {inside} places in it\n",
            building.base_m, building.height_m
        ));
    }
    for (index, building) in tile.buildings.iter().enumerate() {
        let corners = around(&here, &building.footprint);
        let near = |within_m: f64| corners.iter().any(|(x, y)| x.hypot(*y) < within_m);
        if !within_m.is_some_and(near) {
            continue;
        }
        let told: Vec<String> = corners
            .iter()
            .map(|(x, y)| format!("{x:.1},{y:.1}"))
            .collect();
        text.push_str(&format!(
            "  near: {:.0} m2 from {:.1} m, {:.1} m high: {}\n",
            covers(&corners).0,
            building.base_m,
            building.height_m,
            told.join(" ")
        ));
    }
    for road in &tile.roads {
        let Some(within_m) = within_m.filter(|_| road.kind == RoadKind::Motorway) else {
            continue;
        };
        for point in &road.points {
            let (x, y) = around(&here, &[point.point])[0];
            if x.hypot(y) < within_m {
                text.push_str(&format!(
                    "  motorway at {x:.1},{y:.1} at {:.1} m\n",
                    point.height_m
                ));
            }
        }
    }
    let nearest = tile
        .roads
        .iter()
        .flat_map(|road| road.points.iter().map(move |point| (road, point)))
        .map(|(road, point)| {
            let at = around(&here, &[point.point]);
            (at[0].0.hypot(at[0].1), road, point)
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((away, road, point)) = nearest {
        text.push_str(&format!(
            "  road {:?} {:.1} m wide, a point {away:.1} m off at {:.2} m\n",
            road.kind, road.width_m, point.height_m
        ));
    }
    Ok(text)
}

fn main() -> ExitCode {
    for place in std::env::args().skip(1) {
        match peek(&place) {
            Ok(text) => {
                let _ = write!(std::io::stdout(), "{text}");
            }
            Err(problem) => {
                let _ = writeln!(std::io::stderr(), "{problem}");
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}
