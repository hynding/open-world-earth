//! Pools, fountains, ponds and reservoirs, which are openings in the ground.

use super::{Metric, Position, Row, Shape, centre, inside, primary_name, shape, tag, text};
use crate::plan::{FINEST_LEVEL, FIRST_DETAILED_LEVEL};
use crate::sources::overture::{Box2, row_box};
use ow_geo::{GeoRect, TileId};
use ow_terrain::{Basin, BasinCorner, BasinKind};
use std::collections::{BTreeSet, HashMap, HashSet};

/// The smallest water that is made, in square metres.
const LEAST_M2: f64 = 6.0;
/// Corners nearer than this to the one before are left out, in metres.
const CORNERS_APART_M: f64 = 0.3;
/// The sides of an outline are parted so that none is longer than this, in metres, and
/// its bank follows the ground; or longer than this share of the way round it.
const SIDE_M: f64 = 6.0;
const SIDE_SHARE: f64 = 1.0 / 1200.0;
/// A pool is not made where the ground beside it differs by more than this, in metres.
const POOL_STEEPEST_M: f64 = 3.5;
/// How far up from the lowest to the highest ground beside it the rim of a pool is, as a
/// share, and how far its water is below its rim, in metres.
const RIM_UP_SHARE: f64 = 0.7;
const UNDER_RIM_M: f64 = 0.05;
/// How far the water of a fountain stands over the ground, in metres.
const FOUNTAIN_OVER_M: f64 = 0.3;
/// How far a pond lies under its lowest bank, in metres, leaving out this share of the
/// way round it, where an outlet may be mapped.
const POND_UNDER_M: f64 = 0.15;
const OUTLET_SHARE: f64 = 0.1;
/// Water no higher than this is the sea's, in metres.
const SEA_BELOW_M: f64 = 0.6;
/// How far from a pool its colour shows in a picture taken from space, in metres: two
/// pixels of it.
const STAINS_WITHIN_M: f64 = 24.0;
/// How deep a pool, a fountain, a small pond and a large one are, in metres, and from how
/// many square metres on a pond is large.
const POOL_DEEP_M: f64 = 1.8;
const FOUNTAIN_DEEP_M: f64 = 0.45;
const POND_DEEP_M: (f64, f64) = (1.0, 3.0);
const LARGE_FROM_M2: f64 = 2_000.0;
/// Water less wide than this share of a tile is left out of it: nobody sees it from as
/// far as such a tile is drawn. Tiles without the region's detailed heights have none.
const SEEN_SHARE: f64 = 0.0025;
/// The same for swimming pools but in the finest tiles: a city has tens of thousands, and those of
/// whole districts would take half of a browser's memory for the ground.
const POOL_SEEN_SHARE: f64 = 0.01;
/// How wide the squares are in which waters near a building are looked up, in degrees.
const NEAR_DEG: f64 = 0.001;

/// One water as the map has it, and once it is laid, how high the ground is around it.
#[derive(Debug, Clone, PartialEq)]
pub struct Water {
    kind: BasinKind,
    /// Its outline, counter-clockwise, in degrees.
    ring: Vec<Position>,
    ground_m: Vec<f64>,
    level_m: f64,
    depth_m: f64,
}

/// The area of an outline in square metres, above 0 if it runs counter-clockwise.
fn area_m2(ring: &[Position], metric: &Metric) -> f64 {
    let corners: Vec<(f64, f64)> = ring.iter().map(|at| metric.metres(*at)).collect();
    ow_built::signed_area_m2(&corners)
}

/// The rectangle an outline lies in.
fn box_of(ring: &[Position]) -> Box2 {
    let nothing = Box2 {
        west: f64::INFINITY,
        south: f64::INFINITY,
        east: f64::NEG_INFINITY,
        north: f64::NEG_INFINITY,
    };
    ring.iter().fold(nothing, |all, at| Box2 {
        west: all.west.min(at.0),
        south: all.south.min(at.1),
        east: all.east.max(at.0),
        north: all.north.max(at.1),
    })
}

/// What sort of water a row is, if it is one that stands open to the sky all year.
fn kind_of(row: &Row) -> Option<BasinKind> {
    let is = |name: &str, value: &str| tag(row, name) == Some(value);
    let is_hidden = ["indoor", "roof", "rooftop", "underground"]
        .iter()
        .any(|place| is("location", place))
        || is("indoor", "yes")
        || is("covered", "yes")
        || is("man_made", "reservoir_covered");
    let is_dry = is("intermittent", "yes") || is("landuse", "basin");
    let is_harbour = is("leisure", "marina") || tag(row, "seamark:type").is_some();
    if is_hidden || is_dry || is_harbour {
        return None;
    }
    let has_name = |word: &str| primary_name(row).is_some_and(|name| name.contains(word));
    match (text(row, "subtype")?, text(row, "class")?) {
        (_, "swimming_pool") => Some(BasinKind::Pool),
        (_, "fountain" | "reflecting_pool") => Some(BasinKind::Fountain),
        ("water", _) if has_name("Fountain") => Some(BasinKind::Fountain),
        ("pond" | "lake" | "reservoir" | "water", _) => Some(BasinKind::Pond),
        _ => None,
    }
}

/// An outline without corners that lie together, with its long sides parted, running
/// counter-clockwise. `None` for one that is too small.
fn tidy(ring: &[Position], metric: &Metric) -> Option<Vec<Position>> {
    let mut corners: Vec<Position> = Vec::with_capacity(ring.len());
    for at in ring {
        let is_apart = |other: &Position| metric.distance_m(*other, *at) > CORNERS_APART_M;
        if corners.last().is_none_or(is_apart) && corners.first().is_none_or(is_apart) {
            corners.push(*at);
        }
    }
    let area = area_m2(&corners, metric);
    if corners.len() < 3 || area.abs() < LEAST_M2 {
        return None;
    }
    if area < 0.0 {
        corners.reverse();
    }
    let next = corners.iter().skip(1).chain(corners.first());
    let sides: Vec<(Position, Position)> = corners.iter().copied().zip(next.copied()).collect();
    let round_m: f64 = sides.iter().map(|(a, b)| metric.distance_m(*a, *b)).sum();
    let longest_m = SIDE_M.max(round_m * SIDE_SHARE);
    let mut parted = Vec::with_capacity(corners.len());
    for (a, b) in sides {
        let parts = (metric.distance_m(a, b) / longest_m).ceil().max(1.0) as u32;
        parted.extend((0..parts).map(|part| {
            let share = f64::from(part) / f64::from(parts);
            (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share)
        }));
    }
    Some(parted)
}

/// The waters among rows of the water collection.
pub fn waters(rows: &[Row], bounds: &GeoRect) -> Vec<Water> {
    let middle = bounds.center();
    let metric = Metric::at((
        middle.longitude_rad.to_degrees(),
        middle.latitude_rad.to_degrees(),
    ));
    let mut found: Vec<Water> = Vec::new();
    for row in rows {
        let (Some(kind), Some(Shape::Areas(areas))) = (kind_of(row), shape(row)) else {
            continue;
        };
        for outline in areas.iter().filter_map(|rings| rings.first()) {
            let at = centre(outline);
            if !bounds.contains(at.1.to_radians(), at.0.to_radians()) {
                continue;
            }
            if let Some(ring) = tidy(outline, &metric) {
                found.push(Water {
                    kind,
                    ring,
                    ground_m: Vec::new(),
                    level_m: 0.0,
                    depth_m: 0.0,
                });
            }
        }
    }
    // The same pool may be mapped twice, and a pond as part of a larger one.
    let area = |water: &Water| area_m2(&water.ring, &metric);
    found.sort_by(|a, b| area(b).total_cmp(&area(a)));
    let mut kept: Vec<Water> = Vec::new();
    for water in found {
        if !kept.iter().any(|other| overlap(&other.ring, &water.ring)) {
            kept.push(water);
        }
    }
    kept
}

/// Whether one outline has a corner or the middle of the other in it.
fn overlap(a: &[Position], b: &[Position]) -> bool {
    let has = |a: &[Position], b: &[Position]| {
        inside(a, centre(b)) || b.iter().any(|corner| inside(a, *corner))
    };
    box_of(a).touches(&box_of(b)) && (has(a, b) || has(b, a))
}

/// Leaves out the pools that are in or under one of these buildings, and the ponds that
/// are wholly in one.
pub fn keep_open(waters: &mut Vec<Water>, buildings: &[Row]) {
    // A city has pools by the hundred thousand, so each building is held against those near it.
    let cells = |extent: &Box2| {
        let cell = |degrees: f64| (degrees / NEAR_DEG).floor() as i32;
        let (south, north) = (cell(extent.south), cell(extent.north));
        (cell(extent.west)..=cell(extent.east))
            .flat_map(move |x| (south..=north).map(move |y| (x, y)))
    };
    let mut near: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (index, water) in waters.iter().enumerate() {
        for cell in cells(&box_of(&water.ring)) {
            near.entry(cell).or_default().push(index);
        }
    }
    let mut built_over: HashSet<usize> = HashSet::new();
    for row in buildings {
        let Some(extent) = row_box(row) else { continue };
        let beside: BTreeSet<usize> = cells(&extent)
            .filter_map(|cell| near.get(&cell))
            .flatten()
            .copied()
            .filter(|index| {
                let water = waters.get(*index);
                water.is_some_and(|water| box_of(&water.ring).touches(&extent))
            })
            .collect();
        if beside.is_empty() {
            continue;
        }
        let Some(Shape::Areas(areas)) = shape(row) else {
            continue;
        };
        for outline in areas.iter().filter_map(|rings| rings.first()) {
            built_over.extend(beside.iter().copied().filter(|index| {
                waters.get(*index).is_some_and(|water| match water.kind {
                    // Houses stand by lakes, and boathouses in them.
                    BasinKind::Pond => water.ring.iter().all(|corner| inside(outline, *corner)),
                    _ => overlap(outline, &water.ring),
                })
            }));
        }
    }
    let mut index = 0;
    waters.retain(|_| {
        index += 1;
        !built_over.contains(&(index - 1))
    });
}

/// Finds how high each water stands from the height of the ground in metres at a latitude
/// and a longitude in degrees, and leaves out those that cannot lie there.
pub fn lay(waters: Vec<Water>, ground_m: &dyn Fn(f64, f64) -> Option<f32>) -> Vec<Water> {
    waters
        .into_iter()
        .filter_map(|mut water| {
            let heights: Option<Vec<f64>> = water
                .ring
                .iter()
                .map(|at| ground_m(at.1, at.0).map(f64::from))
                .collect();
            water.ground_m = heights?;
            let mut sorted = water.ground_m.clone();
            sorted.sort_by(f64::total_cmp);
            let (low, high) = (sorted.first().copied()?, sorted.last().copied()?);
            let metric = Metric::at(centre(&water.ring));
            match water.kind {
                BasinKind::Pool => {
                    if high - low > POOL_STEEPEST_M {
                        return None;
                    }
                    water.level_m = low + (high - low) * RIM_UP_SHARE - UNDER_RIM_M;
                    water.depth_m = POOL_DEEP_M;
                }
                BasinKind::Fountain => {
                    water.level_m = high + FOUNTAIN_OVER_M;
                    water.depth_m = FOUNTAIN_DEEP_M;
                }
                BasinKind::Pond => {
                    let from = (sorted.len() as f64 * OUTLET_SHARE) as usize;
                    water.level_m = sorted.get(from).copied()? - POND_UNDER_M;
                    water.depth_m = if area_m2(&water.ring, &metric) > LARGE_FROM_M2 {
                        POND_DEEP_M.1
                    } else {
                        POND_DEEP_M.0
                    };
                }
            }
            (water.level_m > SEA_BELOW_M).then_some(water)
        })
        .collect()
}

impl Water {
    /// Whether it is a pool that shows in the picture of the ground within `bounds`.
    pub fn stains(&self, bounds: &GeoRect) -> bool {
        let reach = STAINS_WITHIN_M / super::METRES_PER_DEGREE;
        let ground = Box2 {
            west: bounds.west_rad.to_degrees() - 2.0 * reach,
            south: bounds.south_rad.to_degrees() - reach,
            east: bounds.east_rad.to_degrees() + 2.0 * reach,
            north: bounds.north_rad.to_degrees() + reach,
        };
        self.kind == BasinKind::Pool && box_of(&self.ring).touches(&ground)
    }

    /// Whether a place in radians is in it or near enough for its colour to show there in
    /// a picture taken from space.
    pub fn is_by(&self, latitude_rad: f64, longitude_rad: f64) -> bool {
        let at = (longitude_rad.to_degrees(), latitude_rad.to_degrees());
        let metric = Metric::at(at);
        inside(&self.ring, at)
            || self
                .ring
                .iter()
                .any(|corner| metric.distance_m(*corner, at) < STAINS_WITHIN_M)
    }

    /// Its outline, in degrees.
    pub(super) fn ring(&self) -> &[Position] {
        &self.ring
    }

    /// The same water as a tile holds it, if it reaches into that tile and is large
    /// enough to be seen in it.
    pub fn in_tile(&self, id: TileId) -> Option<Basin> {
        let bounds = id.bounds();
        let extent = box_of(&self.ring);
        let (west, south) = (bounds.west_rad.to_degrees(), bounds.south_rad.to_degrees());
        let (wide, high) = (
            bounds.width_rad().to_degrees(),
            bounds.height_rad().to_degrees(),
        );
        // Its rim or its bank reaches a little beyond the water.
        let beside = high * 0.01;
        let tile = Box2 {
            west: west - beside,
            south: south - beside,
            east: west + wide + beside,
            north: south + high + beside,
        };
        let across = (extent.north - extent.south).max(extent.east - extent.west);
        let seen_share = if self.kind == BasinKind::Pool && id.level < FINEST_LEVEL {
            POOL_SEEN_SHARE
        } else {
            SEEN_SHARE
        };
        if id.level < FIRST_DETAILED_LEVEL || !extent.touches(&tile) || across < high * seen_share {
            return None;
        }
        let corners = self.ring.iter().zip(&self.ground_m);
        Some(Basin {
            kind: self.kind,
            corners: corners
                .map(|(at, ground_m)| BasinCorner {
                    u: (at.0 - west) / wide,
                    v: (at.1 - south) / high,
                    ground_m: *ground_m,
                })
                .collect(),
            level_m: self.level_m,
            depth_m: self.depth_m,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use earth_table_parquet::Value;

    const HERE: Position = (-118.52, 34.04);

    /// The bytes of an area with one outline.
    fn area(ring: &[Position]) -> Value {
        let mut bytes = vec![1_u8];
        for number in [3_u32, 1, ring.len() as u32] {
            bytes.extend(number.to_le_bytes());
        }
        for (x, y) in ring {
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
        }
        Value::Bytes(bytes)
    }

    /// A rectangle clockwise from its south-west corner, closed, in metres from `HERE`.
    fn rectangle(east_m: f64, north_m: f64, wide_m: f64, high_m: f64) -> Vec<Position> {
        let metric = Metric::at(HERE);
        [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0), (0.0, 0.0)]
            .map(|(east, north)| {
                (
                    HERE.0 + (east_m + east * wide_m) / metric.east_m_per_degree,
                    HERE.1 + (north_m + north * high_m) / super::super::METRES_PER_DEGREE,
                )
            })
            .to_vec()
    }

    fn row(ring: &[Position], class: &str, notes: &[(&str, &str)]) -> Row {
        let word = |text: &str| Value::Text(text.to_owned());
        let extent = box_of(ring);
        let side = |name: &str, value: f64| (name.to_owned(), Value::Float(value));
        vec![
            ("geometry".to_owned(), area(ring)),
            ("subtype".to_owned(), word(class)),
            ("class".to_owned(), word(class)),
            (
                "source_tags".to_owned(),
                Value::Map(notes.iter().map(|(k, v)| (word(k), word(v))).collect()),
            ),
            (
                "bbox".to_owned(),
                Value::Record(vec![
                    side("xmin", extent.west),
                    side("ymin", extent.south),
                    side("xmax", extent.east),
                    side("ymax", extent.north),
                ]),
            ),
        ]
    }

    fn region() -> GeoRect {
        GeoRect::from_degrees(-118.6, 33.98, -118.44, 34.13)
    }

    #[test]
    fn waters_open_to_the_sky_are_found_once_each() {
        let rows = [
            row(&rectangle(0.0, 0.0, 10.0, 5.0), "swimming_pool", &[]),
            row(&rectangle(1.0, 1.0, 8.0, 3.0), "swimming_pool", &[]),
            row(
                &rectangle(40.0, 0.0, 10.0, 5.0),
                "swimming_pool",
                &[("location", "indoor")],
            ),
            row(&rectangle(80.0, 0.0, 1.0, 1.0), "swimming_pool", &[]),
            row(&rectangle(0.0, 90.0, 60.0, 50.0), "pond", &[]),
            row(
                &rectangle(0.0, 190.0, 60.0, 50.0),
                "reservoir",
                &[("intermittent", "yes")],
            ),
        ];
        let mut found = waters(&rows, &region());
        let kinds: Vec<BasinKind> = found.iter().map(|water| water.kind).collect();
        assert_eq!(kinds, [BasinKind::Pond, BasinKind::Pool]);
        let metric = Metric::at(HERE);
        assert!((area_m2(&found[1].ring, &metric) - 50.0).abs() < 0.5);
        // The sides of the pond are parted for its bank.
        assert!(found[0].ring.len() >= 36);
        keep_open(
            &mut found,
            &[row(&rectangle(8.0, 3.0, 20.0, 20.0), "house", &[])],
        );
        assert_eq!(found.len(), 1);
    }

    #[test]
    fn a_pool_stands_level_on_a_slope_and_a_pond_under_its_bank() {
        let rows = [
            row(&rectangle(0.0, 0.0, 10.0, 5.0), "swimming_pool", &[]),
            row(&rectangle(0.0, 90.0, 60.0, 50.0), "pond", &[]),
        ];
        let found = waters(&rows, &region());
        // The ground rises to the east by so many metres in each.
        let slope = |steep: f64| {
            move |_: f64, longitude: f64| {
                let east_m = (longitude - HERE.0) * Metric::at(HERE).east_m_per_degree;
                Some((50.0 + east_m * steep) as f32)
            }
        };
        let laid = lay(found.clone(), &slope(0.1));
        assert_eq!(laid.len(), 2);
        let (pond, pool) = (&laid[0], &laid[1]);
        assert!((pool.level_m - 50.65).abs() < 0.05, "{}", pool.level_m);
        assert!((pond.level_m - 49.85).abs() < 0.05, "{}", pond.level_m);
        assert_eq!(pond.depth_m, POND_DEEP_M.1);
        // Too steep for a pool.
        assert_eq!(lay(found, &slope(0.5)).len(), 1);
    }

    #[test]
    fn a_tile_has_the_waters_that_reach_into_it() {
        let rows = [row(&rectangle(0.0, 0.0, 10.0, 5.0), "swimming_pool", &[])];
        let laid = lay(waters(&rows, &region()), &|_, _| Some(20.0));
        let pool = laid.first().unwrap();
        let at = |level| TileId::containing(level, HERE.1.to_radians(), HERE.0.to_radians());
        let basin = pool.in_tile(at(15)).unwrap();
        assert!(basin.corners.iter().all(|corner| {
            (-0.1..1.1).contains(&corner.u) && (corner.ground_m - 20.0).abs() < 1e-6
        }));
        assert!(pool.in_tile(at(9)).is_none());
        let far = TileId::containing(15, 34.1_f64.to_radians(), HERE.0.to_radians());
        assert!(pool.in_tile(far).is_none());
    }
}
