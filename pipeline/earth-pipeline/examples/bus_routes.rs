//! Works out the way of a bus line from the corners it passes, along the roads of a built
//! layer, or lists the bus stops and the corner each is by.
//! `cargo run --release -p earth-pipeline --example bus_routes -- BUILT_FOLDER`
//! `... -- BUILT_FOLDER "Ocean Avenue/Wilshire Boulevard" "Wilshire Boulevard/26th Street"`

use ow_built::{BuiltTile, FittingKind, GeoPoint, RoadKind};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Metres in one degree of latitude.
const METRES_PER_DEGREE: f64 = 111_320.0;
/// How far off the roads the way that is written down may run, in metres.
const OFF_M: f64 = 6.0;
/// How far from a stop the corner is that it is by, at most, in metres.
const NEAR_M: f64 = 110.0;

type Key = (i64, i64);

fn metres(from: GeoPoint, to: GeoPoint) -> (f64, f64) {
    let east = (to.longitude_deg - from.longitude_deg)
        * METRES_PER_DEGREE
        * from.latitude_deg.to_radians().cos();
    (
        east,
        (to.latitude_deg - from.latitude_deg) * METRES_PER_DEGREE,
    )
}

fn apart_m(from: GeoPoint, to: GeoPoint) -> f64 {
    let (east, north) = metres(from, to);
    east.hypot(north)
}

fn key(at: GeoPoint) -> Key {
    let round = |deg: f64| (deg * 1.0e5).round() as i64;
    (round(at.latitude_deg), round(at.longitude_deg))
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

/// How much longer a road counts than it is, for a bus.
fn worth(kind: RoadKind) -> Option<f64> {
    match kind {
        RoadKind::Major => Some(1.0),
        RoadKind::Minor => Some(1.1),
        RoadKind::Residential => Some(2.0),
        _ => None,
    }
}

#[derive(Default)]
struct Roads {
    at: BTreeMap<Key, GeoPoint>,
    leads: BTreeMap<Key, Vec<(Key, f64)>>,
}

impl Roads {
    fn nearest(&self, to: GeoPoint) -> Option<Key> {
        self.at
            .iter()
            .min_by(|a, b| apart_m(*a.1, to).total_cmp(&apart_m(*b.1, to)))
            .map(|(key, _)| *key)
    }

    /// The shortest way from one point to another.
    fn way(&self, from: Key, to: Key) -> Vec<GeoPoint> {
        let mut gone: BTreeMap<Key, (u64, Key)> = BTreeMap::from([(from, (0, from))]);
        let mut open = BinaryHeap::from([Reverse((0_u64, from))]);
        while let Some(Reverse((cost, here))) = open.pop() {
            if here == to {
                break;
            }
            for (next, long_m) in self.leads.get(&here).into_iter().flatten() {
                let there = cost + (long_m * 1000.0) as u64;
                if gone.get(next).is_none_or(|(known, _)| there < *known) {
                    gone.insert(*next, (there, here));
                    open.push(Reverse((there, *next)));
                }
            }
        }
        let mut way = Vec::new();
        let mut here = to;
        while let Some((_, before)) = gone.get(&here) {
            way.extend(self.at.get(&here));
            if here == from {
                way.reverse();
                return way;
            }
            here = *before;
        }
        Vec::new()
    }
}

/// Leaves out the points that a way does not need to stay within `OFF_M` of itself.
fn simpler(way: &[GeoPoint]) -> Vec<GeoPoint> {
    let (Some(first), Some(last)) = (way.first(), way.last()) else {
        return Vec::new();
    };
    let line = metres(*first, *last);
    let long_m = line.0.hypot(line.1).max(0.01);
    let off = |at: &GeoPoint| {
        let from = metres(*first, *at);
        let on = ((from.0 * line.0 + from.1 * line.1) / (long_m * long_m)).clamp(0.0, 1.0);
        (from.0 - line.0 * on).hypot(from.1 - line.1 * on)
    };
    let farthest = way
        .iter()
        .enumerate()
        .map(|(index, at)| (index, off(at)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    match farthest {
        Some((index, off_m)) if off_m > OFF_M && index > 0 && index + 1 < way.len() => {
            let mut left = simpler(&way[..=index]);
            left.pop();
            left.extend(simpler(&way[index..]));
            left
        }
        _ => vec![*first, *last],
    }
}

fn main() -> ExitCode {
    let mut out = std::io::stdout();
    let mut args = std::env::args().skip(1);
    let Some(folder) = args.next() else {
        let _ = writeln!(out, "usage: bus_routes BUILT_FOLDER [CORNER...]");
        return ExitCode::FAILURE;
    };
    let mut paths = Vec::new();
    files(Path::new(&folder), &mut paths);
    let tiles: Vec<BuiltTile> = paths
        .iter()
        .filter_map(|path| BuiltTile::decode(&std::fs::read(path).ok()?).ok())
        .filter(|tile| tile.id.level == 15)
        .collect();
    let corners: Vec<(GeoPoint, [&str; 2])> = tiles
        .iter()
        .flat_map(|tile| &tile.crossroads)
        .map(|corner| (corner.point, [&*corner.names[0].0, &*corner.names[1].0]))
        .collect();
    let wanted: Vec<String> = args.collect();
    if wanted.is_empty() {
        let mut by: BTreeMap<String, Vec<GeoPoint>> = BTreeMap::new();
        for tile in &tiles {
            for stop in tile
                .standing
                .iter()
                .filter(|standing| standing.kind == FittingKind::BusStop)
            {
                let near = corners
                    .iter()
                    .map(|corner| (apart_m(corner.0, stop.point), corner.1))
                    .filter(|(away_m, _)| *away_m < NEAR_M)
                    .min_by(|a, b| a.0.total_cmp(&b.0));
                let name = near.map_or("nowhere".to_owned(), |(_, names)| names.join("/"));
                by.entry(name).or_default().push(stop.point);
            }
        }
        for (name, places) in by {
            let places: Vec<String> = places
                .iter()
                .map(|at| format!("{:.5},{:.5}", at.latitude_deg, at.longitude_deg))
                .collect();
            let _ = writeln!(out, "{} {name}: {}", places.len(), places.join(" "));
        }
        return ExitCode::SUCCESS;
    }
    let mut roads = Roads::default();
    for road in tiles.iter().flat_map(|tile| &tile.roads) {
        let Some(worth) = worth(road.kind) else {
            continue;
        };
        for pair in road.points.windows(2) {
            let (a, b) = (pair[0].point, pair[1].point);
            roads.at.insert(key(a), a);
            roads.at.insert(key(b), b);
            let long_m = apart_m(a, b) * worth;
            roads
                .leads
                .entry(key(a))
                .or_default()
                .push((key(b), long_m));
            roads
                .leads
                .entry(key(b))
                .or_default()
                .push((key(a), long_m));
        }
    }
    let mut way: Vec<GeoPoint> = Vec::new();
    let mut from: Option<(Key, GeoPoint)> = None;
    for corner in &wanted {
        let names: Vec<&str> = corner.split('/').collect();
        let at = corners
            .iter()
            .filter(|(_, known)| {
                names.iter().all(|name| known.contains(name)) || {
                    let turned = [known[1], known[0]];
                    names == turned
                }
            })
            .map(|(at, _)| *at)
            .min_by(|a, b| {
                let far = |at: &GeoPoint| from.map_or(0.0, |(_, from)| apart_m(from, *at));
                far(a).total_cmp(&far(b))
            });
        let Some((at, there)) = at.and_then(|at| Some((at, roads.nearest(at)?))) else {
            let _ = writeln!(out, "no corner {corner}");
            return ExitCode::FAILURE;
        };
        if let Some((before, _)) = from {
            let on = roads.way(before, there);
            if on.is_empty() {
                let _ = writeln!(out, "no way to {corner}");
                return ExitCode::FAILURE;
            }
            way.extend(on);
        }
        from = Some((there, at));
    }
    way.dedup();
    let long_m: f64 = way.windows(2).map(|pair| apart_m(pair[0], pair[1])).sum();
    let _ = writeln!(out, "// {long_m:.0} m");
    for at in simpler(&way) {
        let _ = writeln!(out, "({:.5}, {:.5}),", at.latitude_deg, at.longitude_deg);
    }
    ExitCode::SUCCESS
}
