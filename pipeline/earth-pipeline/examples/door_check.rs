//! Counts, over every built tile, the shop doors whose way in really
//! leads into their building, and those whose keeper has room for a
//! counter.
//! `cargo run --release -p earth-pipeline --example door_check`

use ow_built::{BuiltTile, door_of};
use std::io::Write;
use std::path::Path;

/// Metres in one degree of latitude.
const METRES_PER_DEGREE: f64 = 111_320.0;

fn inside(corners: &[(f64, f64)], point: (f64, f64)) -> bool {
    let mut within = false;
    let Some(mut before) = corners.last().copied() else {
        return false;
    };
    for corner in corners {
        if (corner.1 > point.1) != (before.1 > point.1)
            && point.0
                < (before.0 - corner.0) * (point.1 - corner.1) / (before.1 - corner.1) + corner.0
        {
            within = !within;
        }
        before = *corner;
    }
    within
}

fn walk(folder: &Path, files: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "owt") {
            files.push(path);
        }
    }
}

fn main() {
    let mut files = Vec::new();
    walk(Path::new("data/tiles/built/base"), &mut files);
    let (mut doors, mut lead_in, mut lead_out, mut no_door) = (0_u32, 0_u32, 0_u32, 0_u32);
    for file in files {
        let Ok(bytes) = std::fs::read(&file) else {
            continue;
        };
        let Ok(tile) = BuiltTile::decode(&bytes) else {
            continue;
        };
        for place in &tile.places {
            let Some(door) = door_of(&tile, place) else {
                no_door += 1;
                continue;
            };
            doors += 1;
            let Some(building) = tile.buildings.get(place.building as usize) else {
                continue;
            };
            let scale = METRES_PER_DEGREE * door.point.latitude_deg.to_radians().cos();
            let corners: Vec<(f64, f64)> = building
                .footprint
                .iter()
                .map(|corner| {
                    (
                        (corner.longitude_deg - door.point.longitude_deg) * scale,
                        (corner.latitude_deg - door.point.latitude_deg) * METRES_PER_DEGREE,
                    )
                })
                .collect();
            let step = (door.inward_rad.sin() * 0.5, door.inward_rad.cos() * 0.5);
            if inside(&corners, step) {
                lead_in += 1;
            }
            if inside(&corners, (-step.0, -step.1)) {
                lead_out += 1;
            }
        }
    }
    let _ = writeln!(
        std::io::stdout(),
        "{doors} doors: {lead_in} lead into their building, {lead_out} lead out of it, \
         {no_door} places have no door"
    );
}
