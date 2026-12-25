//! Says what barriers, poles and wires a built layer holds, how long the
//! wires' spans are, how steep they hang, and how many poles hold nothing.
//! Lists the places with the most of them, to go and look.
//! `cargo run --release -p earth-pipeline --example barrier_check -- BUILT_FOLDER`

use ow_built::{BuiltTile, GeoPoint};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Metres in one degree of latitude.
const METRES_PER_DEGREE: f64 = 111_320.0;

fn apart_m(from: GeoPoint, to: GeoPoint) -> f64 {
    let east = (to.longitude_deg - from.longitude_deg)
        * METRES_PER_DEGREE
        * from.latitude_deg.to_radians().cos();
    east.hypot((to.latitude_deg - from.latitude_deg) * METRES_PER_DEGREE)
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

fn main() -> ExitCode {
    let mut out = std::io::stdout();
    let Some(folder) = std::env::args().nth(1) else {
        let _ = writeln!(out, "usage: barrier_check BUILT_FOLDER");
        return ExitCode::FAILURE;
    };
    let mut paths = Vec::new();
    files(Path::new(&folder), &mut paths);
    let tiles: Vec<BuiltTile> = paths
        .iter()
        .filter_map(|path| BuiltTile::decode(&std::fs::read(path).ok()?).ok())
        .collect();
    let mut lengths: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    let mut busiest: Vec<(f64, GeoPoint)> = Vec::new();
    for tile in &tiles {
        let mut here_m = 0.0;
        for barrier in &tile.barriers {
            let long_m: f64 = barrier
                .points
                .windows(2)
                .map(|pair| apart_m(pair[0].point, pair[1].point))
                .sum();
            let total = lengths.entry(format!("{:?}", barrier.kind)).or_default();
            total.0 += 1;
            total.1 += long_m;
            here_m += long_m;
        }
        if let Some(first) = tile.barriers.first().and_then(|b| b.points.first()) {
            busiest.push((here_m, first.point));
        }
    }
    for (kind, (many, long_m)) in &lengths {
        let _ = writeln!(out, "{many:5} pieces of {kind}, {long_m:.0} m");
    }
    busiest.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (long_m, at) in busiest.iter().take(6) {
        let _ = writeln!(
            out,
            "  {long_m:.0} m of them near {:.5},{:.5}",
            at.latitude_deg, at.longitude_deg
        );
    }
    let spans: Vec<_> = tiles
        .iter()
        .flat_map(|tile| &tile.wires)
        .flat_map(|wire| wire.windows(2))
        .map(|pair| (pair[0], pair[1]))
        .collect();
    let mut long: Vec<f64> = spans
        .iter()
        .map(|(a, b)| apart_m(a.point, b.point))
        .collect();
    long.sort_by(f64::total_cmp);
    let steepest = spans
        .iter()
        .map(|(a, b)| f64::from((a.height_m - b.height_m).abs()) / apart_m(a.point, b.point))
        .fold(0.0, f64::max);
    let _ = writeln!(
        out,
        "{} spans of wire: shortest {:.0} m, middle {:.0} m, longest {:.0} m; steepest {steepest:.2}",
        long.len(),
        long.first().unwrap_or(&0.0),
        long.get(long.len() / 2).unwrap_or(&0.0),
        long.last().unwrap_or(&0.0),
    );
    let mut kinds: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    for pole in tiles.iter().flat_map(|tile| &tile.poles) {
        let holds = spans
            .iter()
            .any(|(a, b)| apart_m(a.point, pole.point) < 0.5 || apart_m(b.point, pole.point) < 0.5);
        let counted = kinds.entry(format!("{:?}", pole.kind)).or_default();
        counted[usize::from(holds)] += 1;
        if holds && counted[1] % 60 == 1 {
            let _ = writeln!(
                out,
                "  a {:?} pole with wires at {:.5},{:.5}",
                pole.kind, pole.point.latitude_deg, pole.point.longitude_deg
            );
        }
    }
    for (kind, [bare, holding]) in &kinds {
        let _ = writeln!(out, "{kind}: {holding} hold wires, {bare} hold none");
    }
    ExitCode::SUCCESS
}
