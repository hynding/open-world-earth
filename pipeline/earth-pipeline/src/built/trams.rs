//! The tracks that trams run on: which they are, which way trams go along
//! each, where they stop, and the platforms beside them.
//!
//! The map says where trams stop, on the very track, and no more. A track
//! with stops on it, and whatever goes straight on from it, is one that
//! trams run along. What joins two of those from the side is a crossover.

use super::{
    City, LaidPoint, Meeting, OUTLINE_TOLERANCE_M, Position, Row, Shape, Way, centre, meeting,
    point, shape, simplify, tag, text,
};
use ow_built::{FittingKind, RoadKind, Standing, Trains};
use std::collections::BTreeMap;

/// The most a track turns where it goes straight on into the next, as the
/// cosine of the angle.
const STRAIGHT_ON: f64 = 0.94;
/// How far from a joint it is seen which way a track goes, in metres.
const WAY_WITHIN_M: f64 = 12.0;
/// How far the track for the other way is from a track, in metres: at the
/// least, and at the most, with a platform between them.
const BESIDE_M: (f64, f64) = (2.5, 14.0);
/// How often along a track it is asked what is beside it, in metres.
const LOOK_EVERY_M: f64 = 25.0;
/// How far from a track a platform may be and be that track's, in metres.
const PLATFORM_WITHIN_M: f64 = 8.0;

/// How a platform is to a track.
#[derive(Debug, Clone, Copy)]
pub(super) struct Berth {
    /// How far it is from the middle of the track at least, in metres.
    pub(super) clear_m: f64,
    /// How high it is above the track, in metres: as high as the floor of what stops there.
    pub(super) above_m: f64,
}

/// What stops at platforms: on which tracks it runs, what marks its stops and how its
/// platforms are.
struct Kind {
    runs_on: fn(&Way) -> bool,
    stop: FittingKind,
    berth: Berth,
}

const OF_TRAMS: Kind = Kind {
    runs_on: |way| way.one_way,
    stop: FittingKind::TramStop,
    berth: Berth {
        clear_m: 1.42,
        above_m: 1.0,
    },
};
/// Trains are wider, and have a low floor between their wheels.
const OF_TRAINS: Kind = Kind {
    runs_on: |way| way.trains == Trains::Passengers,
    stop: FittingKind::TrainStop,
    berth: Berth {
        clear_m: 1.66,
        above_m: 0.5,
    },
};

/// What the map says of trams, or of trains, beside the tracks themselves.
#[derive(Default)]
pub(super) struct Trams {
    stops: Vec<Position>,
    platforms: Vec<Vec<Position>>,
}

impl Trams {
    /// Takes the stops and platforms of trams among infrastructure rows, or with `of_trains`
    /// those of trains that go to other cities.
    pub(super) fn add(&mut self, rows: &[Row], of_trains: bool) {
        for row in rows {
            // The trains under the ground are neither.
            let is_under = tag(row, "subway") == Some("yes")
                || (of_trains && tag(row, "location") == Some("underground"));
            if is_under || (tag(row, "train") == Some("yes")) != of_trains {
                continue;
            }
            match (text(row, "class"), tag(row, "railway"), shape(row)) {
                // At a terminus the map has only where the track ends.
                (_, Some("buffer_stop"), Some(Shape::Point(at))) if of_trains => {
                    self.stops.push(at);
                }
                (_, Some("stop"), Some(Shape::Point(at))) => self.stops.push(at),
                (Some("platform"), Some("platform"), Some(Shape::Areas(areas))) => {
                    let outlines = areas
                        .into_iter()
                        .filter_map(|rings| rings.into_iter().next());
                    self.platforms.extend(outlines);
                }
                _ => {}
            }
        }
    }
}

/// An end of a track: its number and whether it is the last of its points.
pub(super) type End = (usize, bool);

/// An end of a track and which way it goes on from there, one metre east and
/// north.
type Leaving = (End, (f64, f64));

impl City<'_> {
    /// Finds the tracks that trams run on and has their points run the way
    /// the trams go. Trams keep right, as cars do.
    pub(super) fn run_trams(&mut self) {
        let lines = self.straight_lines();
        let served: Vec<Vec<End>> = lines
            .into_iter()
            .filter(|line| {
                line.iter().any(|(track, _)| {
                    self.ways.get(*track).is_some_and(|way| {
                        let mut stops = self.trams.stops.iter();
                        stops.any(|stop| self.metric.along_m(&way.points, *stop).is_some())
                    })
                })
            })
            .collect();
        let tracks: Vec<usize> = served.iter().flatten().map(|(track, _)| *track).collect();
        for line in served {
            // How much more there is of other tracks to the left of the line
            // than to the right.
            let to_the_left: i64 = line
                .iter()
                .map(|(track, forward)| {
                    let votes = self.to_the_left(*track, &tracks);
                    if *forward { votes } else { -votes }
                })
                .sum();
            // The map mostly has them the way the trams go already.
            let as_drawn = line.iter().filter(|(_, forward)| *forward).count() * 2 >= line.len();
            let with = match to_the_left {
                0 => as_drawn,
                votes => votes > 0,
            };
            for (track, forward) in line {
                if let Some(way) = self.ways.get_mut(track) {
                    if forward != with {
                        way.turn_round();
                    }
                    way.one_way = true;
                }
            }
        }
    }

    /// The tracks in lines that each go straight on from one to the next,
    /// with whether each track's points run the way of its line.
    pub(super) fn straight_lines(&self) -> Vec<Vec<End>> {
        let mut meets: BTreeMap<Meeting, Vec<Leaving>> = BTreeMap::new();
        let mut left: Vec<usize> = Vec::new();
        for (index, way) in self.ways.iter().enumerate() {
            if way.kind != RoadKind::Rail || way.points.len() < 2 {
                continue;
            }
            left.push(index);
            for last in [false, true] {
                if let Some((at, out)) = self.leaves(way, last) {
                    meets
                        .entry(meeting(at))
                        .or_default()
                        .push(((index, last), out));
                }
            }
        }
        // Two ends go on into each other if neither has a straighter way.
        let mut goes_on: BTreeMap<End, End> = BTreeMap::new();
        for ends in meets.values() {
            let straightest = |of: usize| {
                let (_, out) = ends.get(of)?;
                ends.iter()
                    .enumerate()
                    .filter(|(other, _)| *other != of)
                    .map(|(other, (_, way))| (other, -(out.0 * way.0 + out.1 * way.1)))
                    .filter(|(_, straight)| *straight > STRAIGHT_ON)
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(other, _)| other)
            };
            for (index, (end, _)) in ends.iter().enumerate() {
                if let Some(other) = straightest(index)
                    && straightest(other) == Some(index)
                    && let Some((next, _)) = ends.get(other)
                {
                    goes_on.insert(*end, *next);
                }
            }
        }
        let mut lines = Vec::new();
        let mut taken = vec![false; self.ways.len()];
        let mut take = |track: usize| {
            taken
                .get_mut(track)
                .is_some_and(|taken| !std::mem::replace(taken, true))
        };
        for first in left {
            if !take(first) {
                continue;
            }
            let mut line = vec![(first, true)];
            // On from the end of the first, and then back from its start.
            for ahead in [true, false] {
                let mut end = (first, ahead);
                while let Some((next, at_last)) = goes_on.get(&end).copied() {
                    if !take(next) {
                        break;
                    }
                    if ahead {
                        line.push((next, !at_last));
                    } else {
                        line.insert(0, (next, at_last));
                    }
                    end = (next, !at_last);
                }
            }
            lines.push(line);
        }
        lines
    }

    /// Where a track ends and which way it goes from there, east and north,
    /// one metre long.
    fn leaves(&self, way: &Way, last: bool) -> Option<(Position, (f64, f64))> {
        let points: Vec<Position> = if last {
            way.points.iter().rev().copied().collect()
        } else {
            way.points.clone()
        };
        let at = points.first().copied()?;
        let next = points
            .iter()
            .skip(1)
            .find(|next| self.metric.distance_m(at, **next) >= WAY_WITHIN_M)
            .or(points.last())?;
        let (a, b) = (self.metric.metres(at), self.metric.metres(*next));
        let long_m = (b.0 - a.0).hypot(b.1 - a.1);
        (long_m > 0.0).then(|| (at, ((b.0 - a.0) / long_m, (b.1 - a.1) / long_m)))
    }

    /// How many more of the places along a track have the nearest of the
    /// others on the left than on the right.
    fn to_the_left(&self, track: usize, others: &[usize]) -> i64 {
        let Some(way) = self.ways.get(track) else {
            return 0;
        };
        let mut votes = 0;
        let mut due_m = LOOK_EVERY_M * 0.5;
        for pair in way.points.windows(2) {
            let &[from, to] = pair else { continue };
            let (a, b) = (self.metric.metres(from), self.metric.metres(to));
            let (east, north) = (b.0 - a.0, b.1 - a.1);
            let long_m = east.hypot(north);
            while due_m < long_m {
                let share = due_m / long_m;
                due_m += LOOK_EVERY_M;
                let at = (a.0 + east * share, a.1 + north * share);
                let beside = others
                    .iter()
                    .filter(|other| **other != track)
                    .filter_map(|other| self.ways.get(*other))
                    .filter_map(|other| self.nearest_on(&other.points, at))
                    .map(|(_, off)| off)
                    // Not one that goes on ahead or crosses.
                    .filter(|off| {
                        let ahead_m = (off.0 * east + off.1 * north) / long_m;
                        let away_m = off.0.hypot(off.1);
                        ahead_m.abs() < away_m * 0.3 && (BESIDE_M.0..BESIDE_M.1).contains(&away_m)
                    })
                    .min_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
                if let Some(off) = beside {
                    votes += if east * off.1 - north * off.0 > 0.0 {
                        1
                    } else {
                        -1
                    };
                }
            }
            due_m -= long_m;
        }
        votes
    }

    /// The nearest place on a line to a place given in metres: how far along
    /// the line's points it is, as a number of points and a share of the way
    /// to the next, and the way there, in metres east and north.
    pub(super) fn nearest_on(
        &self,
        line: &[Position],
        at: (f64, f64),
    ) -> Option<(f64, (f64, f64))> {
        line.windows(2)
            .enumerate()
            .filter_map(|(index, pair)| {
                let &[a, b] = pair else { return None };
                let (a, b) = (self.metric.metres(a), self.metric.metres(b));
                let (east, north) = (b.0 - a.0, b.1 - a.1);
                let squared = (east * east + north * north).max(1e-9);
                let share = ((at.0 - a.0) * east + (at.1 - a.1) * north) / squared;
                let share = share.clamp(0.0, 1.0);
                let off = (a.0 + east * share - at.0, a.1 + north * share - at.1);
                Some((index as f64 + share, off))
            })
            .min_by(|a, b| a.1.0.hypot(a.1.1).total_cmp(&b.1.0.hypot(b.1.1)))
    }

    /// Puts the stops of trams and trains on the tracks and the platforms
    /// beside them, once the tracks are in.
    pub fn add_platforms(&mut self) {
        let trams = std::mem::take(&mut self.trams);
        let (stops, platforms) = self.stand_beside(trams, &OF_TRAMS);
        self.summary.tram_stops += stops;
        self.summary.platforms += platforms;
        let trains = std::mem::take(&mut self.trains);
        let (stops, platforms) = self.stand_beside(trains, &OF_TRAINS);
        self.summary.train_stops += stops;
        self.summary.platforms += platforms;
    }

    /// Whether any stop of trains is on a track.
    pub(super) fn has_train_stop(&self, way: &Way) -> bool {
        let mut stops = self.trains.stops.iter();
        stops.any(|stop| self.metric.along_m(&way.points, *stop).is_some())
    }

    /// Puts the stops and platforms of one kind in, and returns how many of each.
    fn stand_beside(&mut self, trams: Trams, kind: &Kind) -> (usize, usize) {
        let tracks: Vec<(Vec<Position>, Vec<LaidPoint>)> = self
            .ways
            .iter()
            .filter(|way| way.kind == RoadKind::Rail && (kind.runs_on)(way))
            .map(|way| {
                let laid = self.laid(way, 0.0);
                (laid.iter().map(|point| point.at).collect(), laid)
            })
            .collect();
        // The nearest track to a place, as the way there, its height and
        // which way it goes.
        let nearest = |at: Position| {
            tracks
                .iter()
                .filter_map(|(line, laid)| {
                    let (along, off) = self.nearest_on(line, self.metric.metres(at))?;
                    let height = |index: usize| laid.get(index).map(|point| point.height_m);
                    let from = height(along as usize)?;
                    let to = height(along as usize + 1).unwrap_or(from);
                    let height_m = from + (to - from) * along.fract() as f32;
                    // At the very end of the track, the way it came.
                    let index = (along as usize).min(line.len().checked_sub(2)?);
                    let a = self.metric.metres(*line.get(index)?);
                    let b = self.metric.metres(*line.get(index + 1)?);
                    let long_m = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
                    let way = ((b.0 - a.0) / long_m, (b.1 - a.1) / long_m);
                    Some((off, height_m, way))
                })
                .min_by(|a, b| a.0.0.hypot(a.0.1).total_cmp(&b.0.0.hypot(b.0.1)))
        };
        let mut stops = Vec::new();
        for stop in trams.stops.iter().filter(|stop| self.within(**stop)) {
            if let Some((off, height_m, _)) = nearest(*stop)
                && off.0.hypot(off.1) < super::ON_TRACK_M
            {
                stops.push(Standing {
                    kind: kind.stop,
                    point: point(*stop),
                    base_m: height_m,
                    heading_rad: None,
                });
            }
        }
        let lines: Vec<Vec<Position>> = tracks.iter().map(|(line, _)| line.clone()).collect();
        let (mut platforms, mut made) = (0, Vec::new());
        for mut ring in trams.platforms {
            if ring.first() == ring.last() {
                ring.pop();
            }
            let mut ring = simplify(&self.metric, &ring, OUTLINE_TOLERANCE_M);
            if ring.len() < 3 || !self.within(centre(&ring)) {
                continue;
            }
            let middle = centre(&ring);
            let Some((off, track_m, way)) = nearest(middle) else {
                continue;
            };
            if off.0.hypot(off.1) > PLATFORM_WITHIN_M {
                continue;
            }
            for corner in &mut ring {
                if let Some((off, ..)) = nearest(*corner) {
                    let away_m = off.0.hypot(off.1);
                    if away_m > 0.01 && away_m < kind.berth.clear_m {
                        let back = (kind.berth.clear_m - away_m) / away_m;
                        corner.0 -= off.0 * back / self.metric.east_m_per_degree;
                        corner.1 -= off.1 * back / super::METRES_PER_DEGREE;
                    }
                }
            }
            platforms += 1;
            made.extend(self.platform(&ring, (f64::from(track_m), way), (&lines, kind.berth)));
        }
        let count = (stops.len(), platforms);
        self.standing.extend(stops);
        self.buildings.extend(made);
        count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::built::tests::{Cutting, segment_at};
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    /// Metres to a degree of longitude at the tests' latitude.
    fn east(m: f64) -> f64 {
        -118.49 + m / (super::super::METRES_PER_DEGREE * 34.05_f64.to_radians().cos())
    }

    fn north(m: f64) -> f64 {
        34.05 + m / super::super::METRES_PER_DEGREE
    }

    fn row(class: &str, railway: &str, wkb: Vec<u8>) -> Row {
        let tags = vec![(
            Value::Text("railway".to_owned()),
            Value::Text(railway.to_owned()),
        )];
        vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            ("class".to_owned(), Value::Text(class.to_owned())),
            ("source_tags".to_owned(), Value::Map(tags)),
        ]
    }

    fn stop(at: (f64, f64)) -> Row {
        let mut wkb = vec![1, 1, 0, 0, 0];
        wkb.extend(east(at.0).to_le_bytes());
        wkb.extend(north(at.1).to_le_bytes());
        row("stop_position", "stop", wkb)
    }

    fn platform(corners: &[(f64, f64)]) -> Row {
        let mut wkb = vec![1, 3, 0, 0, 0, 1, 0, 0, 0];
        wkb.extend((corners.len() as u32 + 1).to_le_bytes());
        for at in corners.iter().chain(corners.first()) {
            wkb.extend(east(at.0).to_le_bytes());
            wkb.extend(north(at.1).to_le_bytes());
        }
        row("platform", "platform", wkb)
    }

    fn track(points: &[(f64, f64)]) -> Row {
        let line: Vec<Position> = points.iter().map(|p| (east(p.0), north(p.1))).collect();
        let mut row = segment_at(&line);
        for (name, value) in &mut row {
            match name.as_str() {
                "subtype" => *value = Value::Text("rail".to_owned()),
                "class" => *value = Value::Null,
                _ => {}
            }
        }
        row
    }

    /// Two tracks with a crossover between them and a siding nobody uses.
    /// The far one is drawn the wrong way for trams that keep right.
    #[test]
    fn trams_run_on_the_tracks_with_stops_and_keep_right() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_infrastructure(&[
            stop((300.0, 0.0)),
            stop((300.0, 4.0)),
            platform(&[(250.0, 5.0), (350.0, 5.0), (350.0, 8.0), (250.0, 8.0)]),
            platform(&[(250.0, 95.0), (350.0, 95.0), (350.0, 98.0), (250.0, 98.0)]),
        ]);
        city.add_segments(&[
            // East along the south.
            track(&[(100.0, 0.0), (150.0, 0.0)]),
            track(&[(150.0, 0.0), (400.0, 0.0)]),
            // East along the north too, which is against the traffic.
            track(&[(100.0, 4.0), (190.0, 4.0)]),
            track(&[(190.0, 4.0), (400.0, 4.0)]),
            track(&[(150.0, 0.0), (190.0, 4.0)]),
            track(&[(100.0, 60.0), (400.0, 60.0)]),
        ]);
        let at = |position: Position| {
            let (east_m, north_m) = city.metric.metres(position);
            let from = city.metric.metres((east(0.0), north(0.0)));
            ((east_m - from.0).round(), (north_m - from.1).round())
        };
        let found: Vec<_> = city
            .ways
            .iter()
            .map(|way| {
                (
                    at(way.points[0]),
                    at(way.points[way.points.len() - 1]),
                    way.one_way,
                )
            })
            .collect();
        for wanted in [
            ((100.0, 0.0), (150.0, 0.0), true),
            ((150.0, 0.0), (400.0, 0.0), true),
            ((190.0, 4.0), (100.0, 4.0), true),
            ((400.0, 4.0), (190.0, 4.0), true),
            ((150.0, 0.0), (190.0, 4.0), false),
            ((100.0, 60.0), (400.0, 60.0), false),
        ] {
            assert!(found.contains(&wanted), "{wanted:?} is not in {found:?}");
        }
        city.add_platforms();
        assert_eq!((city.summary.tram_stops, city.summary.platforms), (2, 1));
        // Steps go down to the ground at both ends, and a roof stands on it.
        let made: Vec<_> = city.buildings.iter().map(|sited| &sited.building).collect();
        assert_eq!(made.len(), 1 + 1 + 2 * 3);
        assert!(made[1].base_m > 33.5);
        for step in &made[2..] {
            let top_m = step.base_m + step.height_m;
            assert!(
                (30.2..30.8).contains(&top_m) && step.base_m < 30.0,
                "{step:?}"
            );
        }
        let platform = made[0];
        assert!((platform.base_m + platform.height_m - 31.0).abs() < 0.01);
        // It is moved back from the track it would have touched.
        let nearest = platform
            .footprint
            .iter()
            .map(|p| (p.latitude_deg - north(4.0)) * super::super::METRES_PER_DEGREE)
            .fold(f64::MAX, f64::min);
        assert!((nearest - OF_TRAMS.berth.clear_m).abs() < 0.01, "{nearest}");
    }
}
