//! Harbours for boats: their water, their floating docks and the boats kept there.
//!
//! The source has the outline of a harbour's water and a line for each dock. It does not say
//! where boats lie, so one is put on each side of the docks that end in the water, wherever
//! there is room between them.

use super::{City, Row, box_around, inside, point, shape, tag, text};
use crate::wkb::{Position, Shape};
use ow_built::{BuiltTile, PavedArea, PavedKind, RoadPoint};
use ow_geo::TileId;
use ow_math::SeededRng;
use std::collections::BTreeMap;

/// Ground at or below this inside a harbour, in metres, is its water: a survey that was flown
/// at high tide has the water higher than the sea, and docks and boats on it higher still.
pub const HARBOUR_AT_OR_BELOW_M: f32 = 2.6;
/// How high over the water the deck of a dock floats, and how high over the ground a gangway
/// ends on the shore, in metres.
const DECK_M: (f32, f32) = (0.5, 0.06);
/// The steps in which a dock follows the shore, in metres.
const STEP_M: f64 = 4.0;
/// How wide a dock that boats lie at is, and one that others lead off, in metres.
const DOCK_WIDE_M: (f64, f64) = (1.0, 2.4);
/// How long the docks are that boats lie at, from the shortest to the longest, in metres.
const FINGER_M: (f64, f64) = (4.5, 32.0);
/// How near another dock the end of one is that leads off it, in metres.
const JOINS_M: f64 = 2.5;
/// How wide a boat is: what it has at least, and for each metre of its length, and at most, in
/// metres.
const BEAM_M: (f64, f64, f64) = (1.1, 0.23, 5.4);
/// The narrowest boat there is, in metres: a gap between two docks that has no room for it
/// stays empty.
const NARROWEST_M: f64 = 1.8;
/// How long a boat is for each metre of the dock it lies at.
const BOAT_SHARE: (f64, f64) = (0.78, 1.02);
/// How far a boat lies from its dock, from the dock across its bow, and from another boat or
/// another dock, in metres.
const APART_M: (f64, f64, f64) = (0.3, 0.7, 0.35);
/// The share of the berths that have a boat.
const TAKEN_SHARE: f64 = 0.78;

type Plan = (f64, f64);

/// The water of the harbours of a region.
#[derive(Debug, Clone, Default)]
pub struct Harbours {
    /// Of each its least and its greatest longitude and latitude, and its rings.
    waters: Vec<([f64; 4], Vec<Vec<Position>>)>,
}

impl Harbours {
    /// The harbours among rows of water. A marina that is not mapped as water may have its
    /// buildings in its outline and is left out.
    pub fn of(rows: &[Row]) -> Self {
        let is_harbour = |row: &&Row| {
            tag(row, "natural") == Some("water")
                && (tag(row, "leisure") == Some("marina")
                    || tag(row, "seamark:type") == Some("harbour"))
        };
        let mut waters = Vec::new();
        for row in rows.iter().filter(is_harbour) {
            let Some(Shape::Areas(areas)) = shape(row) else {
                continue;
            };
            for rings in areas {
                if let Some(around) = rings.first().and_then(|ring| box_around(ring)) {
                    waters.push((around, rings));
                }
            }
        }
        Self { waters }
    }

    /// Whether a place, by its longitude and latitude in degrees, is on the water of a
    /// harbour.
    pub fn holds(&self, at: Position) -> bool {
        self.waters
            .iter()
            .any(|([west, south, east, north], rings)| {
                (*west..=*east).contains(&at.0)
                    && (*south..=*north).contains(&at.1)
                    && rings.iter().filter(|ring| inside(ring, at)).count() % 2 == 1
            })
    }
}

/// A dock or a berth, with the height of its deck or of the water at each corner.
pub(super) struct Afloat {
    pub(super) kind: PavedKind,
    middle: Position,
    pub(super) outline: Vec<(Position, f32)>,
}

/// How far a place is from a line between two others, in metres.
fn off_m(at: Plan, (a, b): (Plan, Plan)) -> f64 {
    let way = (b.0 - a.0, b.1 - a.1);
    let long2 = way.0 * way.0 + way.1 * way.1;
    let on = ((at.0 - a.0) * way.0 + (at.1 - a.1) * way.1) / long2.max(1e-9);
    let on = on.clamp(0.0, 1.0);
    (a.0 + way.0 * on - at.0).hypot(a.1 + way.1 * on - at.1)
}

/// Whether two lines between places do not cross and are further from one another than so many
/// metres.
fn is_apart(a: (Plan, Plan), b: (Plan, Plan), room_m: f64) -> bool {
    let side = |(from, to): (Plan, Plan), at: Plan| {
        (to.0 - from.0) * (at.1 - from.1) - (to.1 - from.1) * (at.0 - from.0) > 0.0
    };
    let do_cross = side(a, b.0) != side(a, b.1) && side(b, a.0) != side(b, a.1);
    let ends = [(a.0, b), (a.1, b), (b.0, a), (b.1, a)];
    !do_cross
        && ends
            .into_iter()
            .all(|(end, line)| off_m(end, line) > room_m)
}

/// The sides of what has four corners.
fn round(corners: &[Plan; 4]) -> impl Iterator<Item = (Plan, Plan)> {
    let [a, b, c, d] = *corners;
    [(a, b), (b, c), (c, d), (d, a)].into_iter()
}

fn long_m(line: &[Plan]) -> f64 {
    let pairs = line.iter().zip(line.iter().skip(1));
    pairs.map(|(a, b)| (b.0 - a.0).hypot(b.1 - a.1)).sum()
}

/// A line with more points in it, no two of them further apart than a step.
fn in_steps(line: &[Plan]) -> Vec<Plan> {
    let mut points: Vec<Plan> = line.first().copied().into_iter().collect();
    for (a, b) in line.iter().zip(line.iter().skip(1)) {
        let steps = ((b.0 - a.0).hypot(b.1 - a.1) / STEP_M).ceil().max(1.0);
        for step in 1..=steps as u32 {
            let share = f64::from(step) / steps;
            points.push((a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share));
        }
    }
    points
}

impl City<'_> {
    /// Adds the docks of harbours from infrastructure rows, and the boats that lie at them.
    pub fn add_docks(&mut self, rows: &[Row], harbours: &Harbours) {
        let mut lines: Vec<Vec<Plan>> = Vec::new();
        for row in rows.iter().filter(|row| text(row, "class") == Some("pier")) {
            let Some(Shape::Lines(found)) = shape(row) else {
                continue;
            };
            for line in found {
                let is_here = line.iter().any(|at| harbours.holds(*at));
                if is_here && line.iter().all(|at| self.within(*at)) {
                    let mut line: Vec<Plan> =
                        line.iter().map(|at| self.metric.metres(*at)).collect();
                    line.dedup_by(|a, b| (a.0 - b.0).hypot(a.1 - b.1) < 0.2);
                    if line.len() > 1 {
                        lines.push(line);
                    }
                }
            }
        }
        let lines = cut_at_crossings(lines);
        let fingers: Vec<Option<(Plan, Plan)>> = (0..lines.len())
            .map(|index| finger(&lines, index))
            .collect();
        for (line, finger) in lines.iter().zip(&fingers) {
            let wide_m = if finger.is_some() {
                DOCK_WIDE_M.0
            } else {
                DOCK_WIDE_M.1
            };
            // It begins where it leads off another.
            match finger {
                Some((root, _)) if line.last() == Some(root) => {
                    let line: Vec<Plan> = line.iter().rev().copied().collect();
                    self.lay_dock(&line, wide_m, harbours);
                }
                _ => self.lay_dock(line, wide_m, harbours),
            }
        }
        self.summary.docks = lines.len();
        self.moor_boats(&lines, &fingers, harbours);
    }

    /// The height of the ground at a place, in metres, or `None` on the water of a harbour.
    fn shore_m(&self, at: Plan, harbours: &Harbours) -> Option<f32> {
        let at = self.metric.position(at);
        let ground_m = self.ground_m(at);
        (ground_m > HARBOUR_AT_OR_BELOW_M || (ground_m > 0.0 && !harbours.holds(at)))
            .then_some(ground_m)
    }

    fn lay_dock(&mut self, line: &[Plan], wide_m: f64, harbours: &Harbours) {
        let points = in_steps(line);
        let deck_m = |at: &Plan| {
            let shore_m = self.shore_m(*at, harbours);
            shore_m.map_or(DECK_M.0, |ground_m| DECK_M.0.max(ground_m + DECK_M.1))
        };
        let heights: Vec<f32> = points.iter().map(deck_m).collect();
        let last = points.len() - 1;
        let mut sides: Vec<[(Plan, f32); 2]> = Vec::new();
        for (index, (at, height_m)) in points.iter().zip(&heights).enumerate() {
            let (before, after) = (index.saturating_sub(1), (index + 1).min(last));
            let is_level = heights[before..=after].iter().all(|h| h == height_m);
            let is_straight = off_m(*at, (points[before], points[after])) < 0.05;
            if index > 0 && index < last && is_level && is_straight {
                continue;
            }
            let along = unit(points[before], points[after]);
            let left = (-along.1 * wide_m * 0.5, along.0 * wide_m * 0.5);
            sides.push([
                ((at.0 + left.0, at.1 + left.1), *height_m),
                ((at.0 - left.0, at.1 - left.1), *height_m),
            ]);
        }
        let place = |(at, height_m): (Plan, f32)| (self.metric.position(at), height_m);
        let left = sides.iter().map(|[left, _]| place(*left));
        let right = sides.iter().rev().map(|[_, right]| place(*right));
        self.afloat.push(Afloat {
            kind: PavedKind::Dock,
            middle: self.metric.position(points[points.len() / 2]),
            outline: left.chain(right).collect(),
        });
    }

    fn moor_boats(
        &mut self,
        lines: &[Vec<Plan>],
        fingers: &[Option<(Plan, Plan)>],
        harbours: &Harbours,
    ) {
        // The corners of each boat.
        let mut moored: Vec<[Plan; 4]> = Vec::new();
        let on_docks: Vec<((Plan, Plan), usize)> = lines
            .iter()
            .enumerate()
            .flat_map(|(index, line)| {
                let pairs = line.iter().zip(line.iter().skip(1));
                pairs.map(move |(a, b)| ((*a, *b), index))
            })
            .collect();
        for (index, finger) in fingers.iter().enumerate() {
            let Some((root, tip)) = *finger else {
                continue;
            };
            let along = unit(root, tip);
            let seed = (root.0 * 8.0).abs() as u64 ^ ((root.1 * 8.0).abs() as u64) << 24;
            let mut rng = SeededRng::new(seed);
            for side in [1.0, -1.0] {
                let share = rng.range(BOAT_SHARE.0, BOAT_SHARE.1);
                let is_taken = rng.next_f64() < TAKEN_SHARE;
                let long = (root.0 - tip.0).hypot(root.1 - tip.1) * share;
                let gap_m = gap_m(&on_docks, index, (root, tip), side);
                let room_m = gap_m - DOCK_WIDE_M.0 - APART_M.0 - APART_M.2 - 0.05;
                let wide_m = (BEAM_M.0 + BEAM_M.1 * long).min(BEAM_M.2).min(room_m);
                if wide_m < NARROWEST_M {
                    continue;
                }
                let half_m = wide_m * 0.5;
                let out_m = side * (DOCK_WIDE_M.0 * 0.5 + APART_M.0 + half_m);
                let on = |ahead_m: f64, aside_m: f64| {
                    (
                        root.0 + along.0 * ahead_m - along.1 * aside_m,
                        root.1 + along.1 * ahead_m + along.0 * aside_m,
                    )
                };
                let from_m = DOCK_WIDE_M.1 * 0.5 + APART_M.1;
                let sides = [
                    on(from_m, out_m - half_m),
                    on(from_m, out_m + half_m),
                    on(from_m + long, out_m + half_m),
                    on(from_m + long, out_m - half_m),
                ];
                let is_clear = on_docks.iter().all(|(dock, of)| {
                    let wide_m = if fingers[*of].is_some() {
                        DOCK_WIDE_M.0
                    } else {
                        DOCK_WIDE_M.1
                    };
                    let room_m = wide_m * 0.5 + APART_M.2;
                    *of == index || round(&sides).all(|side| is_apart(side, *dock, room_m))
                }) && moored.iter().all(|other| {
                    round(&sides)
                        .all(|side| round(other).all(|theirs| is_apart(side, theirs, APART_M.2)))
                });
                let is_afloat = [0.0, 0.5, 1.0].iter().all(|share| {
                    [-half_m, half_m].iter().all(|aside_m| {
                        let at = on(from_m + long * share, out_m + aside_m);
                        self.shore_m(at, harbours).is_none()
                            && harbours.holds(self.metric.position(at))
                    })
                });
                if !is_clear || !is_afloat {
                    continue;
                }
                // The water between two docks is one boat's, taken or not.
                moored.push(sides);
                if !is_taken {
                    continue;
                }
                let corner = |ahead_m: f64, aside_m: f64| {
                    let at = on(from_m + ahead_m, out_m + aside_m);
                    (self.metric.position(at), 0.0)
                };
                self.afloat.push(Afloat {
                    kind: PavedKind::Berth,
                    middle: self.metric.position(on(from_m + long * 0.5, out_m)),
                    outline: vec![
                        corner(long, -half_m),
                        corner(0.0, -half_m),
                        corner(0.0, half_m),
                        corner(long, half_m),
                    ],
                });
                self.summary.boats += 1;
            }
        }
    }

    /// Puts the docks and the boats in the tiles their middles are in.
    pub(super) fn lay_afloat(
        &self,
        tiles: &mut BTreeMap<TileId, BuiltTile>,
        tile_of: &dyn Fn(Position) -> TileId,
    ) {
        for afloat in &self.afloat {
            let Some(tile) = tiles.get_mut(&tile_of(afloat.middle)) else {
                continue;
            };
            let corners = afloat.outline.iter().map(|(at, height_m)| RoadPoint {
                point: point(*at),
                height_m: *height_m,
            });
            tile.areas.push(PavedArea {
                kind: afloat.kind,
                outline: corners.collect(),
            });
        }
    }
}

/// How far the next dock beside one is to its left, or to its right where `side` is -1, in
/// metres: the nearest that runs the same way.
fn gap_m(
    docks: &[((Plan, Plan), usize)],
    index: usize,
    (root, tip): (Plan, Plan),
    side: f64,
) -> f64 {
    let along = unit(root, tip);
    let middle = ((root.0 + tip.0) * 0.5, (root.1 + tip.1) * 0.5);
    let half_m = (root.0 - tip.0).hypot(root.1 - tip.1) * 0.5;
    let beside = docks.iter().filter_map(|((a, b), of)| {
        let other = unit(*a, *b);
        let is_beside = *of != index && (other.0 * along.0 + other.1 * along.1).abs() > 0.95;
        let place = |at: Plan| {
            let to = (at.0 - middle.0, at.1 - middle.1);
            (
                to.0 * along.0 + to.1 * along.1,
                (to.1 * along.0 - to.0 * along.1) * side,
            )
        };
        let (a, b) = (place(*a), place(*b));
        let is_level = a.0.min(b.0) < half_m && a.0.max(b.0) > -half_m;
        let off_m = a.1.min(b.1);
        (is_beside && is_level && off_m > 0.5).then_some(off_m)
    });
    beside.fold(f64::INFINITY, f64::min)
}

/// The place where two lines between places cross, if they do.
fn crossing((a, b): (Plan, Plan), (c, d): (Plan, Plan)) -> Option<Plan> {
    let (one, two) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1));
    let across = one.0 * two.1 - one.1 * two.0;
    if across.abs() < 1e-9 {
        return None;
    }
    let from = (c.0 - a.0, c.1 - a.1);
    let on_one = (from.0 * two.1 - from.1 * two.0) / across;
    let on_two = (from.0 * one.1 - from.1 * one.0) / across;
    let is_on_both = (0.0..=1.0).contains(&on_one) && (0.0..=1.0).contains(&on_two);
    is_on_both.then_some((a.0 + one.0 * on_one, a.1 + one.1 * on_one))
}

/// The docks with each straight one that goes across a longer one cut in two there: boats lie
/// at both ends of it.
fn cut_at_crossings(lines: Vec<Vec<Plan>>) -> Vec<Vec<Plan>> {
    let mut cut = Vec::new();
    for line in &lines {
        let ends = match line.as_slice() {
            &[a, b] if long_m(line) <= FINGER_M.1 * 2.0 + DOCK_WIDE_M.1 => (a, b),
            _ => {
                cut.push(line.clone());
                continue;
            }
        };
        let others = lines.iter().filter(|other| long_m(other) > long_m(line));
        let mut pairs = others.flat_map(|other| other.iter().zip(other.iter().skip(1)));
        let is_within = |at: &Plan| {
            let to = |end: Plan| (end.0 - at.0).hypot(end.1 - at.1);
            to(ends.0) > FINGER_M.0 && to(ends.1) > FINGER_M.0
        };
        match pairs.find_map(|(c, d)| crossing(ends, (*c, *d)).filter(is_within)) {
            Some(at) => cut.extend([vec![at, ends.0], vec![at, ends.1]]),
            None => cut.push(line.clone()),
        }
    }
    cut
}

fn unit(a: Plan, b: Plan) -> Plan {
    let long_m = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
    ((b.0 - a.0) / long_m, (b.1 - a.1) / long_m)
}

/// The two ends of a dock that boats lie at: where it leads off another and where it ends in
/// the water.
fn finger(lines: &[Vec<Plan>], index: usize) -> Option<(Plan, Plan)> {
    let line = lines.get(index)?;
    let (first, last) = (*line.first()?, *line.last()?);
    let long = long_m(line);
    let is_straight = (first.0 - last.0).hypot(first.1 - last.1) > long * 0.98;
    if !is_straight || !(FINGER_M.0..=FINGER_M.1).contains(&long) {
        return None;
    }
    let joins = |at: Plan| {
        let others = lines
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index);
        others
            .flat_map(|(_, line)| line.iter().zip(line.iter().skip(1)))
            .any(|(a, b)| off_m(at, (*a, *b)) < JOINS_M)
    };
    match (joins(first), joins(last)) {
        (true, false) => Some((first, last)),
        (false, true) => Some((last, first)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::Metric;
    use super::super::tests::segment_at;
    use super::*;
    use crate::sources::sentinel2::Mosaic;
    use crate::sources::usgs::Heights;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    /// Water south of 34.05 degrees that a survey has 40 cm too high, and a shore north of it.
    struct Basin;

    impl Heights for Basin {
        fn sample(&self, latitude_deg: f64, _longitude_deg: f64) -> Option<f32> {
            Some(if latitude_deg < 34.05 { 0.4 } else { 3.0 })
        }
    }

    const ORIGIN: Position = (-118.5, 34.05);

    fn at(east_m: f64, north_m: f64) -> Position {
        Metric::at(ORIGIN).position((east_m, north_m))
    }

    fn water() -> Row {
        let ring = [
            at(-200.0, -200.0),
            at(200.0, -200.0),
            at(200.0, 0.0),
            at(-200.0, 0.0),
            at(-200.0, -200.0),
        ];
        let mut wkb = vec![1, 3, 0, 0, 0, 1, 0, 0, 0, 5, 0, 0, 0];
        for (longitude, latitude) in ring {
            wkb.extend(longitude.to_le_bytes());
            wkb.extend(latitude.to_le_bytes());
        }
        let tag = |key: &str, value: &str| (Value::Text(key.into()), Value::Text(value.into()));
        vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            (
                "source_tags".to_owned(),
                Value::Map(vec![tag("natural", "water"), tag("leisure", "marina")]),
            ),
        ]
    }

    fn pier(line: &[Position]) -> Row {
        let mut row = segment_at(line);
        row.retain(|(name, _)| name == "geometry");
        row.push(("class".to_owned(), Value::Text("pier".to_owned())));
        row
    }

    #[test]
    fn boats_lie_at_the_docks_that_end_in_the_water_with_room_between_them() {
        let harbours = Harbours::of(&[water()]);
        assert!(harbours.holds(at(0.0, -10.0)) && !harbours.holds(at(0.0, 10.0)));
        let mut rows = vec![
            // From the shore out, with docks to both sides, and one on dry land.
            pier(&[at(0.0, 8.0), at(0.0, -120.0)]),
            pier(&[at(100.0, 20.0), at(100.0, 40.0)]),
        ];
        for number in 1..8 {
            let north_m = -f64::from(number) * 14.0;
            rows.push(pier(&[at(0.0, north_m), at(12.0, north_m)]));
            rows.push(pier(&[at(-12.0, north_m), at(0.0, north_m)]));
        }
        // One goes right across.
        rows.push(pier(&[at(-12.0, -116.0), at(12.0, -116.0)]));
        let scene = Mosaic::new(Vec::new());
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let mut city = City::new(bounds, &Basin, &scene);
        city.add_docks(&rows, &harbours);
        assert_eq!(city.summary.docks, 17);
        assert!(
            (16..=32).contains(&city.summary.boats),
            "{}",
            city.summary.boats
        );
        let tiles: Vec<PavedArea> = city
            .bands(super::super::FINEST_LEVEL)
            .iter()
            .flat_map(|rows| city.tiles(super::super::FINEST_LEVEL, rows))
            .flat_map(|tile| tile.areas)
            .collect();
        let of = |kind: PavedKind| tiles.iter().filter(move |area| area.kind == kind);
        assert_eq!(of(PavedKind::Dock).count(), 17);
        assert_eq!(of(PavedKind::Berth).count(), city.summary.boats);
        let highest = of(PavedKind::Dock)
            .flat_map(|dock| &dock.outline)
            .fold(0.0_f32, |most, corner| most.max(corner.height_m));
        assert!(
            (highest - 3.06).abs() < 0.01,
            "a gangway ends ashore: {highest}"
        );
        // No two of them lie on one another.
        let metric = Metric::at(ORIGIN);
        let middles: Vec<Plan> = of(PavedKind::Berth)
            .map(|berth| {
                let sum = berth.outline.iter().fold((0.0, 0.0), |sum, corner| {
                    let at = metric.metres((corner.point.longitude_deg, corner.point.latitude_deg));
                    (sum.0 + at.0 / 4.0, sum.1 + at.1 / 4.0)
                });
                assert!(sum.1 < -2.0, "{sum:?}");
                sum
            })
            .collect();
        for (index, a) in middles.iter().enumerate() {
            for b in &middles[index + 1..] {
                assert!((a.0 - b.0).hypot(a.1 - b.1) > 3.5, "{a:?} {b:?}");
            }
        }
    }
}
