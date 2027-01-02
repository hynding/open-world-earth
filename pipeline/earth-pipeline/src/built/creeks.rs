//! Creeks and open drains, which run along the ground.

use super::{Metric, Position, Row, Shape, inside, primary_name, shape, tag, text};
use crate::sources::overture::{Box2, row_box};
use ow_geo::{GeoRect, TileId};
use ow_terrain::{Stream, StreamRuns};

/// How far apart the points a creek is worked out at are, in metres.
const STEP_M: f64 = 2.0;
/// The map's line is laid in the bottom of its valley: it may move this many places to
/// either side, each so many metres from the next.
const PLACES_ASIDE: usize = 7;
const PLACE_M: f64 = 2.0;
/// What a place is held to be higher by for lying off the map's line, in metres for each
/// square metre, and for each square of the places it goes aside from one step to the
/// next.
const OFF_LINE_M: f64 = 0.004;
const TURN_ASIDE_M: f64 = 0.15;
/// How many points to either side the line is made smooth over.
const SMOOTH_OVER: usize = 3;
/// How wide the bed is of a creek with a name that runs all year, of another with a name,
/// of one without, and of a drain, in metres.
const NAMED_WIDE_M: f64 = 3.4;
const AFTER_RAIN_WIDE_M: f64 = 2.6;
const UNNAMED_WIDE_M: f64 = 1.8;
const DRAIN_WIDE_M: f64 = 1.4;
/// A creek goes through a pipe under streets, from so far beside the middle of the
/// widest on: half their width and the pavement, in metres; and under tracks and paths.
const UNDER_WIDE_M: f64 = 10.5;
const UNDER_STREET_M: f64 = 7.5;
const UNDER_PATH_M: f64 = 2.2;
/// Ground lower than this is the sea's, in metres.
const SEA_BELOW_M: f64 = 0.9;
/// A piece shorter than so many points is left out.
const LEAST_POINTS: usize = 6;
/// The coarsest tiles with creeks. In coarser ones they are too narrow to be seen.
const FROM_LEVEL: u8 = 14;

/// One creek, or a piece of one between two pipes.
#[derive(Debug, Clone, PartialEq)]
pub struct Creek {
    runs: StreamRuns,
    wide_m: f64,
    from_m: f64,
    /// The way the water goes, in degrees.
    line: Vec<Position>,
    /// The rectangle it lies in with the widest pipe beside it. A large region has thousands of
    /// creeks, each of which is held against every road and building.
    around: Box2,
}

/// When a row of the water collection runs and how wide it is, in metres, if it is a
/// creek or a drain under the open sky.
fn sort_of(row: &Row) -> Option<(StreamRuns, f64)> {
    let is = |name: &str, value: &str| tag(row, name) == Some(value);
    let is_hidden = tag(row, "tunnel").is_some_and(|tunnel| tunnel != "no")
        || is("location", "underground")
        || is("covered", "yes");
    if is_hidden {
        return None;
    }
    let is_dry = is("intermittent", "yes");
    match text(row, "class")? {
        "stream" | "river" => Some(match (primary_name(row).is_some(), is_dry) {
            (true, false) => (StreamRuns::AllYear, NAMED_WIDE_M),
            (true, true) => (StreamRuns::AfterRain, AFTER_RAIN_WIDE_M),
            // Those that are not known by a name are not known to run all year either.
            (false, _) => (StreamRuns::AfterRain, UNNAMED_WIDE_M),
        }),
        "ditch" | "drain" => Some((StreamRuns::AfterRain, DRAIN_WIDE_M)),
        _ => None,
    }
}

/// The rectangle a line lies in, so many metres wider on every side.
fn box_of(line: &[Position], metric: &Metric, more_m: f64) -> Box2 {
    let nothing = Box2 {
        west: f64::INFINITY,
        south: f64::INFINITY,
        east: f64::NEG_INFINITY,
        north: f64::NEG_INFINITY,
    };
    let (east, north) = (
        more_m / metric.east_m_per_degree,
        more_m / super::METRES_PER_DEGREE,
    );
    line.iter().fold(nothing, |all, at| Box2 {
        west: all.west.min(at.0 - east),
        south: all.south.min(at.1 - north),
        east: all.east.max(at.0 + east),
        north: all.north.max(at.1 + north),
    })
}

/// Points along a line, each so many metres from the next, but for the last.
fn stepped(line: &[Position], metric: &Metric) -> Vec<Position> {
    let mut points: Vec<Position> = Vec::new();
    let mut left_m = 0.0;
    for pair in line.windows(2) {
        let [a, b] = pair else { continue };
        let length = metric.distance_m(*a, *b);
        while left_m < length {
            let share = left_m / length;
            points.push((a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share));
            left_m += STEP_M;
        }
        left_m -= length;
    }
    points.extend(line.last());
    points
}

/// A line with each point at the middle of those around it. Its ends stay.
fn smooth(line: &[Position]) -> Vec<Position> {
    let last = line.len().saturating_sub(1);
    (0..line.len())
        .filter_map(|index| {
            let reach = SMOOTH_OVER.min(index).min(last - index);
            let around = line.get(index - reach..=index + reach)?;
            let sum = around
                .iter()
                .fold((0.0, 0.0), |sum, at| (sum.0 + at.0, sum.1 + at.1));
            let count = around.len() as f64;
            Some((sum.0 / count, sum.1 / count))
        })
        .collect()
}

/// The height of the ground in metres at a place in degrees, where it is known.
type GroundM<'a> = &'a dyn Fn(Position) -> Option<f64>;

/// Moves the points of a line to the bottom of the valley they are in, going no farther
/// aside from one to the next than a creek would. Its ends stay, for other creeks may
/// begin there.
fn in_valley(line: &[Position], metric: &Metric, ground_m: GroundM<'_>) -> Option<Vec<Position>> {
    const PLACES: usize = 2 * PLACES_ASIDE + 1;
    let last = line.len().checked_sub(1)?;
    let aside_m = |place: usize| (place as f64 - PLACES_ASIDE as f64) * PLACE_M;
    let place_of = |index: usize, place: usize| -> Option<Position> {
        let (a, b) = (
            metric.metres(*line.get(index.saturating_sub(1))?),
            metric.metres(*line.get((index + 1).min(last))?),
        );
        let (east, north) = (b.0 - a.0, b.1 - a.1);
        let length = east.hypot(north).max(1e-9);
        let at = line.get(index)?;
        let aside = aside_m(place) / length;
        Some((
            at.0 - north * aside / metric.east_m_per_degree,
            at.1 + east * aside / super::METRES_PER_DEGREE,
        ))
    };
    // The best way to each place, from the first point on.
    let mut best = [f64::INFINITY; PLACES];
    best[PLACES_ASIDE] = 0.0;
    let mut came_from: Vec<[usize; PLACES]> = Vec::with_capacity(line.len());
    for index in 1..=last {
        let mut now = [f64::INFINITY; PLACES];
        let mut from = [PLACES_ASIDE; PLACES];
        for (place, (now, from)) in now.iter_mut().zip(&mut from).enumerate() {
            let (cost, before) = best
                .iter()
                .enumerate()
                .map(|(before, cost)| {
                    let turn = place.abs_diff(before) as f64;
                    (cost + turn * turn * TURN_ASIDE_M, before)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))?;
            *now = cost + ground_m(place_of(index, place)?)? + aside_m(place).powi(2) * OFF_LINE_M;
            *from = before;
        }
        best = now;
        came_from.push(from);
    }
    let mut place = PLACES_ASIDE;
    let mut moved = Vec::with_capacity(line.len());
    for index in (0..=last).rev() {
        moved.push(place_of(index, place)?);
        if let Some(from) = index.checked_sub(1).and_then(|step| came_from.get(step)) {
            place = from.get(place).copied()?;
        }
    }
    moved.reverse();
    Some(moved)
}

/// The creeks among rows of the water collection, laid in their valleys.
pub fn creeks(rows: &[Row], bounds: &GeoRect, ground_m: GroundM<'_>) -> Vec<Creek> {
    let mut found = Vec::new();
    for row in rows {
        let (Some((runs, wide_m)), Some(Shape::Lines(lines))) = (sort_of(row), shape(row)) else {
            continue;
        };
        for line in lines {
            let Some(first) = line.first() else { continue };
            let metric = Metric::at(*first);
            let line = smooth(&stepped(&line, &metric));
            let Some(line) = in_valley(&line, &metric, ground_m) else {
                continue;
            };
            let mut line = smooth(&line);
            let height_m = |at: Option<&Position>| at.and_then(|at| ground_m(*at));
            if height_m(line.first()) < height_m(line.last()) {
                line.reverse();
            }
            let creek = Creek {
                runs,
                wide_m,
                from_m: 0.0,
                around: box_of(&line, &metric, UNDER_WIDE_M),
                line,
            };
            let is_open = |at: &Position| {
                bounds.contains(at.1.to_radians(), at.0.to_radians())
                    && ground_m(*at).is_some_and(|height| height > SEA_BELOW_M)
            };
            found.extend(creek.parted(&metric, &is_open));
        }
    }
    found
}

/// How far to either side of the middle of a road or a railway a creek is in a pipe, in
/// metres.
fn pipe_m(row: &Row) -> Option<f64> {
    match (text(row, "subtype")?, text(row, "class").unwrap_or("")) {
        ("rail", _) => Some(UNDER_STREET_M),
        (
            "road",
            "footway" | "path" | "pedestrian" | "steps" | "cycleway" | "track" | "bridleway",
        ) => Some(UNDER_PATH_M),
        ("road", "motorway" | "trunk" | "primary" | "secondary") => Some(UNDER_WIDE_M),
        ("road", _) => Some(UNDER_STREET_M),
        _ => None,
    }
}

/// How far a place is from a line, in metres.
fn from_line_m(line: &[Position], at: Position, metric: &Metric) -> f64 {
    let at = metric.metres(at);
    line.windows(2)
        .map(|pair| {
            let [a, b] = pair else { return f64::INFINITY };
            let (a, b) = (metric.metres(*a), metric.metres(*b));
            let way = (b.0 - a.0, b.1 - a.1);
            let from = (at.0 - a.0, at.1 - a.1);
            let length2 = (way.0 * way.0 + way.1 * way.1).max(1e-12);
            let share = ((from.0 * way.0 + from.1 * way.1) / length2).clamp(0.0, 1.0);
            (from.0 - way.0 * share).hypot(from.1 - way.1 * share)
        })
        .fold(f64::INFINITY, f64::min)
}

/// Has each creek run in pipes, which are not seen, where `is_open` says so of its points
/// against what stands or lies there.
fn part_all(creeks: &mut Vec<Creek>, extent: &Box2, is_open: &dyn Fn(&Metric, &Position) -> bool) {
    if !creeks.iter().any(|creek| creek.around.touches(extent)) {
        return;
    }
    let mut parted = Vec::with_capacity(creeks.len());
    for creek in creeks.drain(..) {
        let Some(first) = creek.line.first() else {
            continue;
        };
        let metric = Metric::at(*first);
        if creek.around.touches(extent) {
            parted.extend(creek.parted(&metric, &|at| is_open(&metric, at)));
        } else {
            parted.push(creek);
        }
    }
    *creeks = parted;
}

/// Leads the creeks under these roads and railways in pipes.
pub fn lead_under(creeks: &mut Vec<Creek>, roads: &[Row]) {
    for row in roads {
        let (Some(pipe_m), Some(extent)) = (pipe_m(row), row_box(row)) else {
            continue;
        };
        let Some(Shape::Lines(lines)) = shape(row) else {
            continue;
        };
        for line in lines {
            part_all(creeks, &extent, &|metric, at| {
                from_line_m(&line, *at, metric) > pipe_m
            });
        }
    }
}

/// Leads the creeks under these buildings.
pub fn keep_out(creeks: &mut Vec<Creek>, buildings: &[Row]) {
    for row in buildings {
        let Some(extent) = row_box(row) else { continue };
        let is_near = creeks.iter().any(|creek| creek.around.touches(&extent));
        if !is_near {
            continue;
        }
        let Some(Shape::Areas(areas)) = shape(row) else {
            continue;
        };
        for outline in areas.iter().filter_map(|rings| rings.first()) {
            part_all(creeks, &extent, &|_, at| !inside(outline, *at));
        }
    }
}

/// Has the creeks end where they come to these ponds, and go on behind them.
pub fn end_at(creeks: &mut Vec<Creek>, waters: &[super::waters::Water]) {
    for water in waters {
        let ring = water.ring();
        let Some(first) = ring.first() else { continue };
        let extent = box_of(ring, &Metric::at(*first), 0.0);
        part_all(creeks, &extent, &|_, at| !inside(ring, *at));
    }
}

impl Creek {
    /// The pieces of it whose points are all open.
    fn parted(self, metric: &Metric, is_open: &dyn Fn(&Position) -> bool) -> Vec<Self> {
        let mut pieces = Vec::new();
        let mut along_m = self.from_m;
        let mut before: Option<Position> = None;
        let mut piece: Vec<Position> = Vec::new();
        let mut from_m = along_m;
        let mut end = |piece: &mut Vec<Position>, from_m: f64| {
            let line = std::mem::take(piece);
            if line.len() >= LEAST_POINTS {
                pieces.push(Self {
                    runs: self.runs,
                    wide_m: self.wide_m,
                    from_m,
                    around: box_of(&line, metric, UNDER_WIDE_M),
                    line,
                });
            }
        };
        for at in &self.line {
            if let Some(before) = before {
                along_m += metric.distance_m(before, *at);
            }
            before = Some(*at);
            if !is_open(at) {
                end(&mut piece, from_m);
                continue;
            }
            if piece.is_empty() {
                from_m = along_m;
            }
            piece.push(*at);
        }
        end(&mut piece, from_m);
        pieces
    }

    /// How long it is, in metres.
    pub fn length_m(&self) -> f64 {
        let metric = Metric::at(self.line.first().copied().unwrap_or_default());
        self.line
            .windows(2)
            .map(|pair| match pair {
                [a, b] => metric.distance_m(*a, *b),
                _ => 0.0,
            })
            .sum()
    }

    /// The parts of it that are in or near a tile, as the tile holds them.
    pub fn in_tile(&self, id: TileId) -> Vec<Stream> {
        if id.level < FROM_LEVEL {
            return Vec::new();
        }
        let bounds = id.bounds();
        let share = |at: &Position| {
            [
                (at.0.to_radians() - bounds.west_rad) / bounds.width_rad(),
                (at.1.to_radians() - bounds.south_rad) / bounds.height_rad(),
            ]
        };
        let is_near = |at: &Position| {
            let beside = 0.02;
            share(at)
                .iter()
                .all(|share| (-beside..1.0 + beside).contains(share))
        };
        let metric = Metric::at(self.line.first().copied().unwrap_or_default());
        // Pieces go on well beyond the edge, so none ends at it.
        self.clone()
            .parted(&metric, &is_near)
            .into_iter()
            .map(|piece| Stream {
                runs: piece.runs,
                wide_m: piece.wide_m,
                from_m: piece.from_m,
                points: piece.line.iter().map(share).collect(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use earth_table_parquet::Value;

    const HERE: Position = (-118.52, 34.04);

    /// A place so many metres east and north of `HERE`.
    fn at(east_m: f64, north_m: f64) -> Position {
        let metric = Metric::at(HERE);
        (
            HERE.0 + east_m / metric.east_m_per_degree,
            HERE.1 + north_m / super::super::METRES_PER_DEGREE,
        )
    }

    fn row(line: &[Position], subtype: &str, class: &str, notes: &[(&str, &str)]) -> Row {
        let word = |text: &str| Value::Text(text.to_owned());
        let mut bytes = vec![1_u8];
        for number in [2_u32, line.len() as u32] {
            bytes.extend(number.to_le_bytes());
        }
        for (x, y) in line {
            bytes.extend(x.to_le_bytes());
            bytes.extend(y.to_le_bytes());
        }
        let extent = box_of(line, &Metric::at(HERE), 0.0);
        let side = |name: &str, value: f64| (name.to_owned(), Value::Float(value));
        vec![
            ("geometry".to_owned(), Value::Bytes(bytes)),
            ("subtype".to_owned(), word(subtype)),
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

    /// A valley that runs down to the south, 8 m east of the map's line.
    fn valley(place: Position) -> Option<f64> {
        let metric = Metric::at(HERE);
        let (east_m, north_m) = metric.metres(place);
        Some(100.0 + north_m * 0.05 + (east_m - 8.0).abs() * 0.4)
    }

    #[test]
    fn a_creek_runs_down_the_bottom_of_its_valley() {
        // Drawn on the map from its mouth up.
        let rows = [
            row(&[at(0.0, 0.0), at(0.0, 300.0)], "stream", "stream", &[]),
            row(
                &[at(90.0, 0.0), at(90.0, 300.0)],
                "stream",
                "stream",
                &[("tunnel", "culvert")],
            ),
        ];
        let found = creeks(&rows, &region(), &valley);
        assert_eq!(found.len(), 1);
        let metric = Metric::at(HERE);
        let line: Vec<(f64, f64)> = found[0].line.iter().map(|at| metric.metres(*at)).collect();
        assert!(line[0].1 > 299.0 && line.last().unwrap().1 < 1.0);
        let middle = line[line.len() / 2];
        assert!((middle.0 - 8.0).abs() < 1.1, "{middle:?}");
        // It does not go back on itself.
        assert!(line.windows(2).all(|pair| pair[1].1 < pair[0].1));
    }

    #[test]
    fn a_creek_goes_under_a_street_in_a_pipe() {
        let rows = [row(
            &[at(8.0, 0.0), at(8.0, 300.0)],
            "stream",
            "stream",
            &[("intermittent", "yes")],
        )];
        let mut found = creeks(&rows, &region(), &valley);
        let street = [row(
            &[at(-60.0, 150.0), at(60.0, 150.0)],
            "road",
            "residential",
            &[],
        )];
        lead_under(&mut found, &street);
        assert_eq!(found.len(), 2);
        let (upper, lower) = (&found[0], &found[1]);
        assert!(
            (upper.length_m() - 142.0).abs() < 4.0,
            "{}",
            upper.length_m()
        );
        assert!((lower.from_m - 158.0).abs() < 4.0, "{}", lower.from_m);
        // Each tile it is in has it, and those for far off do not.
        let tile = |level| TileId::containing(level, HERE.1.to_radians(), HERE.0.to_radians());
        let streams = lower.in_tile(tile(15));
        assert_eq!(streams.len(), 1);
        assert_eq!(streams[0].runs, StreamRuns::AfterRain);
        assert!(lower.in_tile(tile(12)).is_empty());
    }
}
