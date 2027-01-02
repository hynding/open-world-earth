//! Says which streets nobody can drive along, because something solid stands across their lanes
//! or their surface has a step in it: walks the middle and both halves of every street and freeway
//! of a built layer, half a metre and a metre above what a car stands on.
//! `cargo run --release -p earth-pipeline --example street_check -- TILES [W S E N]`, with the
//! area in degrees to look at a part. It lists each place with what stands there, and ends with
//! how many there are of each sort.
//! A `step` is how high the ground or a deck rises at once, a `low bridge` is another road's
//! deck so low over the street that it is a wall, and a `bridge` is a parapet.

use ow_built::{
    BuiltMesh, BuiltTile, GeoPoint, Road, RoadKind, barriers_mesh, bridges_mesh, deck_height_m,
    solid_as,
};
use ow_geo::{Geodetic, LocalFrame, TileId};
use ow_math::DVec3;
use ow_terrain::TerrainTile;
use std::collections::{BTreeMap, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The level of the finest tiles.
const LEVEL: u8 = 15;
/// How far apart along a street it is looked at, in metres.
const STEP_M: f64 = 0.5;
/// How high above what it stands on a car is looked for room, in metres.
const HIGH_M: [f64; 2] = [0.5, 1.1];
/// The highest step a wheel rolls over, in metres.
const ROLLS_OVER_M: f64 = 0.3;
/// How high a deck over a street may be for it to be what leaves no room there, in metres.
const LOW_M: f64 = 2.5;
/// A street that is so far under the ground is in a tunnel, in metres.
const BORED_M: f64 = 3.0;
/// How wide the squares are that what is solid is sorted into, in metres.
const SQUARE_M: f64 = 6.0;
/// Two places nearer than this are one, in metres.
const SAME_M: f64 = 18.0;

type Square = (i64, i64);

fn square(east: f64, north: f64) -> Square {
    (
        (east / SQUARE_M).floor() as i64,
        (north / SQUARE_M).floor() as i64,
    )
}

/// What is solid in a tile, by the squares it lies in.
#[derive(Default)]
struct Solids {
    faces: Vec<([DVec3; 3], &'static str)>,
    by: HashMap<Square, Vec<usize>>,
}

impl Solids {
    fn add(&mut self, mesh: &BuiltMesh, frame: &LocalFrame, what: &'static str) {
        let corner = |index: &u32| {
            let [x, y, z] = mesh.positions[*index as usize];
            let at = mesh.center + DVec3::new(f64::from(x), f64::from(y), f64::from(z));
            let local = frame.to_local(at);
            DVec3::new(local.x, -local.z, local.y)
        };
        for face in mesh.indices.as_chunks::<3>().0 {
            let face = [corner(&face[0]), corner(&face[1]), corner(&face[2])];
            let of = |pick: fn(&DVec3) -> f64| {
                let all = face.iter().map(pick);
                let least = all.clone().fold(f64::MAX, f64::min);
                (least, all.fold(f64::MIN, f64::max))
            };
            let (east, north) = (of(|at| at.x), of(|at| at.y));
            let (from, to) = (square(east.0, north.0), square(east.1, north.1));
            let number = self.faces.len();
            self.faces.push((face, what));
            for x in from.0..=to.0 {
                for y in from.1..=to.1 {
                    self.by.entry((x, y)).or_default().push(number);
                }
            }
        }
    }

    /// What the straight way from one place to another, a short one, runs into.
    fn between(&self, from: DVec3, to: DVec3) -> Option<&'static str> {
        let way = to - from;
        let near = self.by.get(&square(to.x, to.y))?;
        near.iter().find_map(|number| {
            let ([a, b, c], what) = &self.faces[*number];
            let (one, other) = (*b - *a, *c - *a);
            let across = way.cross(other);
            let det = one.dot(across);
            if det.abs() < 1e-9 {
                return None;
            }
            let off = from - *a;
            let u = off.dot(across) / det;
            let turned = off.cross(one);
            let v = way.dot(turned) / det;
            let t = other.dot(turned) / det;
            (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (0.0..=1.0).contains(&t)).then_some(*what)
        })
    }
}

/// A place where a street cannot be driven.
struct Found {
    at: GeoPoint,
    what: &'static str,
    kind: RoadKind,
    lane: &'static str,
    by_m: f64,
}

fn is_driven(road: &Road) -> bool {
    matches!(
        road.kind,
        RoadKind::Motorway | RoadKind::Major | RoadKind::Minor | RoadKind::Residential
    )
}

fn check(folder: &Path, id: TileId) -> Vec<Found> {
    let read = |layer: &str| {
        std::fs::read(earth_pipeline::build::tile_path(folder, layer, "base", id)).ok()
    };
    let Some(tile) = read("built").and_then(|bytes| BuiltTile::decode(&bytes).ok()) else {
        return Vec::new();
    };
    let Some(ground) = read("terrain").and_then(|bytes| TerrainTile::decode(&bytes).ok()) else {
        return Vec::new();
    };
    let bounds = id.bounds();
    let frame = LocalFrame::at(bounds.center());
    let mut solids = Solids::default();
    solids.add(&solid_as(&tile, &|_| 0, &|_| &[]), &frame, "building");
    solids.add(&bridges_mesh(&tile), &frame, "bridge");
    solids.add(&barriers_mesh(&tile), &frame, "barrier");
    let mut found = Vec::new();
    for road in tile.roads.iter().filter(|road| is_driven(road)) {
        let quarter_m = f64::from(road.width_m) * 0.25;
        for (lane, out_m) in [("middle", 0.0), ("left", quarter_m), ("right", -quarter_m)] {
            let mut before: Option<DVec3> = None;
            for pair in road.points.windows(2) {
                let place = |point: GeoPoint, height_m: f64| {
                    let (east, north) = (point.longitude_deg, point.latitude_deg);
                    let at = Geodetic::from_degrees(north, east, height_m).to_ecef();
                    let local = frame.to_local(at);
                    DVec3::new(local.x, -local.z, local.y)
                };
                let from = place(pair[0].point, f64::from(pair[0].height_m));
                let to = place(pair[1].point, f64::from(pair[1].height_m));
                let way = to - from;
                let long_m = way.x.hypot(way.y);
                if long_m < 0.05 {
                    continue;
                }
                let left = DVec3::new(-way.y / long_m, way.x / long_m, 0.0) * out_m;
                let steps = (long_m / STEP_M).ceil().max(1.0) as usize;
                for step in 0..=steps {
                    let share = step as f64 / steps as f64;
                    let on_line = from + way * share + left;
                    let (a, b) = (pair[0].point, pair[1].point);
                    let point = GeoPoint::new(
                        a.longitude_deg + (b.longitude_deg - a.longitude_deg) * share,
                        a.latitude_deg + (b.latitude_deg - a.latitude_deg) * share,
                    );
                    let beside = frame.to_world(DVec3::new(on_line.x, on_line.z, -on_line.y));
                    let beside = Geodetic::from_ecef(beside);
                    let (u, v) = (
                        (beside.longitude_rad - bounds.west_rad) / bounds.width_rad(),
                        (beside.latitude_rad - bounds.south_rad) / bounds.height_rad(),
                    );
                    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
                        before = None;
                        continue;
                    }
                    let ground_m = ground.sample_height_m(u, v) - beside.height_m + on_line.z;
                    if on_line.z < ground_m - BORED_M {
                        before = None;
                        continue;
                    }
                    let place = GeoPoint::new(
                        beside.longitude_rad.to_degrees(),
                        beside.latitude_rad.to_degrees(),
                    );
                    let lifted_m = beside.height_m - on_line.z;
                    let below_m = on_line.z.max(ground_m) + lifted_m + ROLLS_OVER_M;
                    let deck_m = deck_height_m(&tile, place, below_m);
                    let stands_m =
                        deck_m.map_or(ground_m, |deck_m| ground_m.max(deck_m - lifted_m));
                    let here = DVec3::new(on_line.x, on_line.y, stands_m);
                    let mut tell = |what, by_m| {
                        let kind = road.kind;
                        found.push(Found {
                            at: point,
                            what,
                            kind,
                            lane,
                            by_m,
                        });
                    };
                    if let Some(was) = before {
                        let short = (here.x - was.x).hypot(here.y - was.y) < 1.5;
                        let rise_m = (here.z - was.z).abs();
                        if short && rise_m > ROLLS_OVER_M + STEP_M * 0.4 {
                            tell("step", rise_m);
                        }
                        let up = |high_m: f64| DVec3::new(0.0, 0.0, high_m);
                        let hit = HIGH_M.iter().find_map(|high_m| {
                            solids.between(was + up(*high_m), here + up(*high_m))
                        });
                        if let (true, Some(what)) = (short, hit) {
                            // A deck over the street leaves no room, or a parapet stands on it.
                            let over_m = (what == "bridge")
                                .then(|| deck_height_m(&tile, place, below_m + LOW_M))
                                .flatten()
                                .map(|deck_m| deck_m - lifted_m - here.z)
                                .filter(|over_m| *over_m > ROLLS_OVER_M);
                            match over_m {
                                Some(over_m) => tell("low bridge", over_m),
                                None => tell(what, here.z - on_line.z),
                            }
                        }
                    }
                    before = Some(here);
                }
            }
        }
    }
    found
}

fn tiles_in(folder: &Path, area: Option<[f64; 4]>) -> Vec<TileId> {
    let base = folder.join("built/base").join(LEVEL.to_string());
    let names = |folder: &PathBuf| -> Vec<(u32, PathBuf)> {
        let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
        entries
            .filter_map(|entry| {
                let number = entry.path().file_stem()?.to_str()?.parse().ok()?;
                Some((number, entry.path()))
            })
            .collect()
    };
    let mut ids: Vec<TileId> = names(&base)
        .into_iter()
        .flat_map(|(x, column)| names(&column).into_iter().map(move |(y, _)| (x, y)))
        .filter_map(|(x, y)| TileId::new(LEVEL, x, y))
        .filter(|id| {
            area.is_none_or(|[west, south, east, north]| {
                let middle = id.bounds().center();
                (west..=east).contains(&middle.longitude_rad.to_degrees())
                    && (south..=north).contains(&middle.latitude_rad.to_degrees())
            })
        })
        .collect();
    ids.sort_by_key(|id| (id.x, id.y));
    ids
}

fn apart_m(a: GeoPoint, b: GeoPoint) -> f64 {
    let east = (a.longitude_deg - b.longitude_deg) * a.latitude_deg.to_radians().cos();
    east.hypot(a.latitude_deg - b.latitude_deg) * 111_320.0
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout();
    let Some(folder) = words.first().map(PathBuf::from) else {
        let _ = writeln!(out, "usage: street_check TILES [W S E N]");
        return ExitCode::FAILURE;
    };
    let numbers: Vec<f64> = words[1..].iter().filter_map(|it| it.parse().ok()).collect();
    let ids = tiles_in(&folder, numbers.try_into().ok());
    let (next, all) = (AtomicUsize::new(0), Mutex::new(Vec::new()));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(2, usize::from) {
            scope.spawn(|| {
                while let Some(id) = ids.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let found = check(&folder, *id);
                    if let Ok(mut all) = all.lock() {
                        all.extend(found);
                    }
                }
            });
        }
    });
    let mut all = all.into_inner().unwrap_or_default();
    all.sort_by(|a, b| a.at.latitude_deg.total_cmp(&b.at.latitude_deg));
    let mut places: Vec<(Found, u32, Vec<&str>)> = Vec::new();
    for it in all {
        let same = places.iter_mut().rev().take(400);
        let same = same
            .into_iter()
            .find(|(other, ..)| other.what == it.what && apart_m(other.at, it.at) < SAME_M);
        match same {
            Some((other, times, lanes)) => {
                *times += 1;
                other.by_m = other.by_m.max(it.by_m);
                if !lanes.contains(&it.lane) {
                    lanes.push(it.lane);
                }
            }
            None => {
                let lanes = vec![it.lane];
                places.push((it, 1, lanes));
            }
        }
    }
    let mut sums: BTreeMap<(String, &str, usize), usize> = BTreeMap::new();
    for (it, times, lanes) in &places {
        let (north, east) = (it.at.latitude_deg, it.at.longitude_deg);
        let _ = writeln!(
            out,
            "{north:.6},{east:.6} {} {:?} {:.2} m {times} {}",
            it.what,
            it.kind,
            it.by_m,
            lanes.join("+")
        );
        *sums
            .entry((format!("{:?}", it.kind), it.what, lanes.len()))
            .or_default() += 1;
    }
    for ((kind, what, lanes), count) in sums {
        let _ = writeln!(out, "{kind} {what} in {lanes} of 3 lines: {count}");
    }
    let _ = writeln!(out, "{} tiles looked at", ids.len());
    ExitCode::SUCCESS
}
