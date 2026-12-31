//! Tunnels, where a road goes under a hill or a street.
//!
//! The map says which stretch of a road is in a tunnel, and the heights say what lies over
//! it. The two roadways of a divided road, which lie side by side, share one tunnel. It
//! runs level from the ground at one end to the ground at the other. Where too little
//! ground is over it for a ceiling, it is a cutting that is open above.

use super::{CUT_SLOPE, CUT_STEP_M, City, LaidPoint, SAME_POINT_M, Way, meeting};
use crate::plan::FIRST_DETAILED_LEVEL;
use crate::wkb::Position;
use ow_built::RoadKind;
use ow_geo::TileId;
use ow_terrain::{Bore, BoreSection};

/// How high the ceiling is over the road, in metres.
const HIGH_M: f64 = 5.0;
/// How much ground there has to be over a ceiling, in metres.
const COVER_M: f64 = 0.6;
/// The shortest ceiling that makes a tunnel, in metres. What the map calls one with less
/// ground over it is a way through under a building.
const LEAST_COVERED_M: f64 = 15.0;
/// How far down a hillside an end of a tunnel is followed at most to where the ground is
/// level, in metres.
const GROWN_MOST_M: f64 = 40.0;
/// How far over the middle of a road the ground beside it may be, in metres, before the
/// road needs the walls of a cutting there.
const SPILLS_M: f64 = 0.3;
/// How far apart the middles of two roadways in one tunnel are at most, in metres.
const TWINS_M: f64 = 18.0;
/// How far apart the sections of a tunnel are, in metres.
const SECTION_M: f64 = 4.0;
/// How far from the edge of the outermost road a wall stands, in metres.
const BESIDE_M: f64 = 1.2;
/// Where across the tunnel, as shares of its width, the ground over it is looked at.
const LOOKS: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

/// A place in metres east and north of the middle of the region.
type Plan = (f64, f64);

/// A road that the map has going through tunnels.
#[derive(Debug, Clone)]
pub(super) struct Bored {
    /// The whole of it, in and out of the tunnels.
    pub(super) way: Way,
    /// How long it is, in metres.
    pub(super) long_m: f64,
    /// Where on it the tunnels are, in metres along it, in order.
    pub(super) spans_m: Vec<(f64, f64)>,
}

impl Bored {
    /// Whether `next` goes on in the tunnel that this road ends in.
    fn goes_on_in(&self, next: &Self) -> bool {
        let ends_in = self
            .spans_m
            .last()
            .is_some_and(|span| span.1 > self.long_m - SAME_POINT_M);
        let begins_in = next
            .spans_m
            .first()
            .is_some_and(|span| span.0 < SAME_POINT_M);
        let end = self.way.points.last().map(|at| meeting(*at));
        ends_in
            && begins_in
            && end == next.way.points.first().map(|at| meeting(*at))
            && (self.way.kind, self.way.one_way) == (next.way.kind, next.way.one_way)
    }

    /// Makes this road and the one it goes on in one.
    fn take_on(&mut self, next: Self) {
        self.way.points.extend(next.way.points.into_iter().skip(1));
        for (from_m, to_m) in next.spans_m {
            let (from_m, to_m) = (from_m + self.long_m, to_m + self.long_m);
            match self.spans_m.last_mut() {
                Some(last) if from_m < last.1 + SAME_POINT_M => last.1 = to_m,
                _ => self.spans_m.push((from_m, to_m)),
            }
        }
        self.long_m += next.long_m;
    }
}

/// A stretch of road in a tunnel.
#[derive(Debug, Clone)]
pub(super) struct Under {
    pub(super) way: Way,
    /// The height of the road at its two ends, in metres.
    pub(super) heights_m: (f32, f32),
}

/// A tunnel cut across.
#[derive(Debug, Clone, Copy)]
struct Section {
    left: Position,
    right: Position,
    floor_m: f64,
    ground_m: [f64; 2],
    is_open: bool,
}

/// A tunnel, for one road or for two side by side.
#[derive(Debug, Clone)]
pub struct Tunnel {
    sections: Vec<Section>,
}

impl Tunnel {
    /// How long it is, in metres, and how much of that has a ceiling.
    pub fn length_m(&self) -> (f64, f64) {
        let middle = |section: &Section| {
            (
                (section.left.0 + section.right.0) * 0.5,
                (section.left.1 + section.right.1) * 0.5,
            )
        };
        let (mut long_m, mut covered_m) = (0.0, 0.0);
        for pair in self.sections.windows(2) {
            let [near, far] = pair else { continue };
            let step_m = super::Metric::at(near.left).distance_m(middle(near), middle(far));
            long_m += step_m;
            covered_m += if near.is_open { 0.0 } else { step_m };
        }
        (long_m, covered_m)
    }

    /// Where its first section is, as longitude and latitude in degrees.
    pub fn begins(&self) -> Position {
        self.sections
            .first()
            .map_or((0.0, 0.0), |section| section.left)
    }

    /// The outlines of the parts that are open above, in degrees.
    pub(super) fn openings(&self) -> impl Iterator<Item = Vec<Position>> + '_ {
        self.sections.windows(2).filter_map(|pair| match pair {
            [near, far] if near.is_open => Some(vec![near.right, far.right, far.left, near.left]),
            _ => None,
        })
    }

    /// The same tunnel as a tile holds it, if it reaches into that tile and the tile is
    /// fine enough to show it.
    pub fn in_tile(&self, id: TileId) -> Option<Bore> {
        let bounds = id.bounds();
        let (west, south) = (bounds.west_rad.to_degrees(), bounds.south_rad.to_degrees());
        let (wide, high) = (
            bounds.width_rad().to_degrees(),
            bounds.height_rad().to_degrees(),
        );
        let share = |at: Position| [(at.0 - west) / wide, (at.1 - south) / high];
        let feet = || {
            let both = |section: &Section| [share(section.left), share(section.right)];
            self.sections.iter().flat_map(both)
        };
        let reaches = |axis: usize| {
            // Its walls reach a little beyond their feet.
            let beside = 0.01;
            feet().any(|at| at[axis] > -beside) && feet().any(|at| at[axis] < 1.0 + beside)
        };
        if id.level < FIRST_DETAILED_LEVEL || !reaches(0) || !reaches(1) {
            return None;
        }
        Some(Bore {
            high_m: HIGH_M,
            sections: self
                .sections
                .iter()
                .map(|section| BoreSection {
                    left: share(section.left),
                    right: share(section.right),
                    floor_m: section.floor_m,
                    ground_m: section.ground_m,
                    is_open: section.is_open,
                })
                .collect(),
        })
    }
}

/// A line with how far along it each of its points is, in metres.
struct Measured {
    points: Vec<(f64, Plan)>,
}

impl Measured {
    fn new(points: impl Iterator<Item = Plan>) -> Self {
        let mut gone_m = 0.0;
        let mut before: Option<Plan> = None;
        let points = points
            .map(|at| {
                gone_m += before.map_or(0.0, |from| (at.0 - from.0).hypot(at.1 - from.1));
                before = Some(at);
                (gone_m, at)
            })
            .collect();
        Self { points }
    }

    fn long_m(&self) -> f64 {
        self.points.last().map_or(0.0, |(along_m, _)| *along_m)
    }

    fn at(&self, along_m: f64) -> Plan {
        let along_m = along_m.clamp(0.0, self.long_m());
        let found = self.points.windows(2).find_map(|pair| {
            let [(near_m, a), (far_m, b)] = pair else {
                return None;
            };
            if along_m > *far_m {
                return None;
            }
            let share = (along_m - near_m) / (far_m - near_m).max(1e-9);
            Some((a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share))
        });
        found
            .or_else(|| self.points.last().map(|(_, at)| *at))
            .unwrap_or_default()
    }

    /// The direction of the line at a place on it, as a unit step.
    fn heading(&self, along_m: f64) -> Plan {
        let (from, to) = (self.at(along_m - 2.0), self.at(along_m + 2.0));
        let step = (to.0 - from.0, to.1 - from.1);
        let long = step.0.hypot(step.1).max(1e-9);
        (step.0 / long, step.1 / long)
    }

    /// How far along the line the place on it nearest to `at` is, and how far off that
    /// is, in metres.
    fn nearest(&self, at: Plan) -> (f64, f64) {
        let mut best = (0.0, f64::INFINITY);
        for pair in self.points.windows(2) {
            let [(near_m, a), (_, b)] = pair else {
                continue;
            };
            let along = (b.0 - a.0, b.1 - a.1);
            let square = (along.0 * along.0 + along.1 * along.1).max(1e-9);
            let share = ((at.0 - a.0) * along.0 + (at.1 - a.1) * along.1) / square;
            let share = share.clamp(0.0, 1.0);
            let off_m = (a.0 + along.0 * share - at.0).hypot(a.1 + along.1 * share - at.1);
            if off_m < best.1 {
                best = (near_m + square.sqrt() * share, off_m);
            }
        }
        best
    }

    /// How far to the left of `at` the line crosses the way straight across `heading`,
    /// in metres, where that is no further than [`TWINS_M`].
    fn aside_m(&self, at: Plan, heading: Plan) -> Option<f64> {
        let crossings = self.points.windows(2).filter_map(|pair| {
            let [(_, a), (_, b)] = pair else { return None };
            let ahead = |place: &Plan| (place.0 - at.0) * heading.0 + (place.1 - at.1) * heading.1;
            let aside = |place: &Plan| (place.1 - at.1) * heading.0 - (place.0 - at.0) * heading.1;
            let (from, to) = (ahead(a), ahead(b));
            if (from > 0.0) == (to > 0.0) {
                return None;
            }
            let share = from / (from - to);
            Some(aside(a) + (aside(b) - aside(a)) * share)
        });
        crossings
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .filter(|aside_m| aside_m.abs() < TWINS_M)
    }

    /// The points of a part of the line, its ends among them.
    fn part(&self, from_m: f64, to_m: f64) -> Vec<Plan> {
        let within =
            |along_m: f64| along_m > from_m + SAME_POINT_M && along_m < to_m - SAME_POINT_M;
        let between = self.points.iter().filter(|(along_m, _)| within(*along_m));
        std::iter::once(self.at(from_m))
            .chain(between.map(|(_, at)| *at))
            .chain([self.at(to_m)])
            .collect()
    }
}

/// A road that goes through, and where that begins and ends along it, in metres.
type Passed = (Through, (f64, f64));

/// Which road goes through a tunnel, and from where to where along it, in metres.
#[derive(Debug, Clone, Copy)]
struct Through {
    road: usize,
    from_m: f64,
    to_m: f64,
}

/// Whether the map's tunnels on a road of this kind may be tunnels for cars.
pub(super) fn may_be_bored(kind: RoadKind) -> bool {
    matches!(
        kind,
        RoadKind::Motorway | RoadKind::Major | RoadKind::Minor | RoadKind::Residential
    )
}

/// Makes one road of two where the first ends in the tunnel that the second begins in.
fn join(mut roads: Vec<Bored>) -> Vec<Bored> {
    let mut joined: Vec<Bored> = Vec::new();
    while let Some(mut road) = roads.pop() {
        loop {
            if let Some(index) = roads.iter().position(|other| road.goes_on_in(other)) {
                road.take_on(roads.remove(index));
            } else if let Some(index) = roads.iter().position(|other| other.goes_on_in(&road)) {
                let mut before = roads.remove(index);
                before.take_on(road);
                road = before;
            } else {
                break;
            }
        }
        joined.push(road);
    }
    joined
}

impl City<'_> {
    /// Digs the tunnels of the roads the map has going through them. The parts of those
    /// roads outside are roads like any other. A road that nothing lies over is left out,
    /// as is one that goes under a building.
    pub(super) fn dig_tunnels(&mut self) {
        let roads = join(std::mem::take(&mut self.bored));
        let lines: Vec<Measured> = roads
            .iter()
            .map(|road| Measured::new(road.way.points.iter().map(|at| self.metric.metres(*at))))
            .collect();
        let mut waiting: Vec<Through> = Vec::new();
        for (index, (road, line)) in roads.iter().zip(&lines).enumerate() {
            for (from_m, to_m) in &road.spans_m {
                let half_m = f64::from(road.way.width_m) * 0.5;
                waiting.push(Through {
                    road: index,
                    from_m: self.level_from_m(line, half_m, *from_m, -1.0),
                    to_m: self.level_from_m(line, half_m, *to_m, 1.0),
                });
            }
        }
        waiting.sort_by(|a, b| (b.to_m - b.from_m).total_cmp(&(a.to_m - a.from_m)));

        // The parts of each road that are under the ground, and how high they lie.
        let mut under: Vec<Vec<Passed>> = vec![Vec::new(); roads.len()];
        while !waiting.is_empty() {
            let spine = waiting.remove(0);
            let Some(line) = lines.get(spine.road) else {
                continue;
            };
            let mut together = vec![spine];
            waiting.retain(|other| {
                let Some(beside) = lines.get(other.road).filter(|_| other.road != spine.road)
                else {
                    return true;
                };
                let (along_m, off_m) = line.nearest(beside.at((other.from_m + other.to_m) * 0.5));
                let is_twin = off_m < TWINS_M && (spine.from_m..spine.to_m).contains(&along_m);
                if is_twin {
                    together.push(*other);
                }
                !is_twin
            });
            let widths_m: Vec<f64> = together
                .iter()
                .filter_map(|one| roads.get(one.road))
                .map(|road| f64::from(road.way.width_m))
                .collect();
            let Some((tunnel, laid)) = self.dig(&lines, &together, &widths_m) else {
                continue;
            };
            for (through, heights_m) in laid {
                if let Some(parts) = under.get_mut(through.road) {
                    parts.push((through, heights_m));
                }
            }
            self.waters.extend(tunnel.openings());
            self.tunnels.push(tunnel);
        }

        for ((road, line), mut parts) in roads.into_iter().zip(&lines).zip(under) {
            if parts.is_empty() {
                self.summary.roads_left_out += 1;
                continue;
            }
            parts.sort_by(|a, b| a.0.from_m.total_cmp(&b.0.from_m));
            let part = |from_m: f64, to_m: f64| Way {
                round: None,
                points: line
                    .part(from_m, to_m)
                    .into_iter()
                    .map(|at| self.metric.position(at))
                    .collect(),
                ..road.way.clone()
            };
            let (mut open, mut deep) = (Vec::new(), Vec::new());
            let mut done_m = 0.0;
            for (through, heights_m) in parts {
                let from_m = through.from_m.max(done_m);
                if through.to_m < from_m + SAME_POINT_M {
                    continue;
                }
                if from_m > done_m + SAME_POINT_M {
                    open.push(part(done_m, from_m));
                }
                let mut way = part(from_m, through.to_m);
                if way.one_way {
                    // Nobody walks or parks there, and no lamps stand along it.
                    way.kind = RoadKind::Motorway;
                }
                deep.push(Under {
                    way,
                    heights_m: (heights_m.0 as f32, heights_m.1 as f32),
                });
                done_m = through.to_m;
            }
            if road.long_m > done_m + SAME_POINT_M {
                open.push(part(done_m, road.long_m));
            }
            self.ways.extend(open);
            self.under.extend(deep);
        }
    }

    /// Where the ground a road lies on comes to be level, going outwards from one end of
    /// a tunnel: `outward` is 1 to go on along the line and -1 to go back. On ground that
    /// is graded for its roads it goes on for as long as the ground beside the road, which
    /// is `half_m` metres wide on each side, would lie over it.
    fn level_from_m(&self, line: &Measured, half_m: f64, end_m: f64, outward: f64) -> f64 {
        let ground_m = |along_m: f64| self.height_at_m(line.at(along_m));
        let spills = |along_m: f64| {
            let (at, heading) = (line.at(along_m), line.heading(along_m));
            self.is_graded
                && [-half_m, half_m].iter().any(|aside_m| {
                    let side = (at.0 - heading.1 * aside_m, at.1 + heading.0 * aside_m);
                    self.height_at_m(side) > ground_m(along_m) + SPILLS_M
                })
        };
        let mut away_m = 0.0;
        while away_m < GROWN_MOST_M {
            let (here_m, next_m) = (end_m + outward * away_m, away_m + CUT_STEP_M);
            let there_m = end_m + outward * next_m;
            let is_line = (0.0..=line.long_m()).contains(&there_m);
            let falls = (ground_m(here_m) - ground_m(there_m)) / CUT_STEP_M;
            if !is_line || (falls < CUT_SLOPE && !spills(here_m)) {
                break;
            }
            away_m = next_m;
        }
        end_m + outward * away_m
    }

    fn height_at_m(&self, at: Plan) -> f64 {
        f64::from(self.ground_m(self.metric.position(at)))
    }

    /// Digs one tunnel for some roads side by side, the longest first, and says from where
    /// to where each is in it and how high it lies at both ends. `None` if there is too
    /// little ground over it.
    fn dig(
        &self,
        lines: &[Measured],
        roads: &[Through],
        widths_m: &[f64],
    ) -> Option<(Tunnel, Vec<Passed>)> {
        let first = roads.first()?;
        let line = lines.get(first.road)?;
        let (mut from_m, mut to_m) = (first.from_m, first.to_m);
        for other in roads.iter().skip(1) {
            let beside = lines.get(other.road)?;
            for end_m in [other.from_m, other.to_m] {
                let (along_m, _) = line.nearest(beside.at(end_m));
                (from_m, to_m) = (from_m.min(along_m), to_m.max(along_m));
            }
        }
        let long_m = to_m - from_m;
        let ends_m = (
            self.height_at_m(line.at(from_m)),
            self.height_at_m(line.at(to_m)),
        );
        let floor_m = |along_m: f64| {
            let share = ((along_m - from_m) / long_m.max(1e-6)).clamp(0.0, 1.0);
            ends_m.0 + (ends_m.1 - ends_m.0) * share
        };

        let steps = (long_m / SECTION_M).ceil().max(1.0);
        let mut sections = Vec::new();
        let mut step = 0.0;
        while step <= steps {
            let along_m = from_m + long_m * step / steps;
            step += 1.0;
            let (at, heading) = (line.at(along_m), line.heading(along_m));
            let (mut right_m, mut left_m) = (0.0_f64, 0.0_f64);
            for (road, width_m) in roads.iter().zip(widths_m) {
                let aside_m = if road.road == first.road {
                    Some(0.0)
                } else {
                    lines.get(road.road)?.aside_m(at, heading)
                };
                if let Some(aside_m) = aside_m {
                    let half_m = width_m * 0.5 + BESIDE_M;
                    right_m = right_m.min(aside_m - half_m);
                    left_m = left_m.max(aside_m + half_m);
                }
            }
            let beside = |aside_m: f64| (at.0 - heading.1 * aside_m, at.1 + heading.0 * aside_m);
            let over_m =
                LOOKS.map(|share| self.height_at_m(beside(right_m + (left_m - right_m) * share)));
            let [ground_right_m, .., ground_left_m] = over_m;
            let floor_m = floor_m(along_m);
            let least_m = over_m.into_iter().fold(f64::INFINITY, f64::min);
            sections.push(Section {
                left: self.metric.position(beside(left_m)),
                right: self.metric.position(beside(right_m)),
                floor_m,
                ground_m: [ground_left_m, ground_right_m],
                is_open: least_m < floor_m + HIGH_M + COVER_M,
            });
        }
        // A ceiling needs ground over both of its ends.
        let next: Vec<bool> = sections
            .iter()
            .skip(1)
            .map(|section| section.is_open)
            .chain([true])
            .collect();
        for (section, next) in sections.iter_mut().zip(next) {
            section.is_open |= next;
        }
        let tunnel = Tunnel { sections };
        if tunnel.length_m().1 < LEAST_COVERED_M {
            return None;
        }
        let laid = roads
            .iter()
            .filter_map(|road| {
                let own = lines.get(road.road)?;
                let ends = [from_m, to_m].map(|along_m| own.nearest(line.at(along_m)).0);
                let through = Through {
                    from_m: ends[0].min(ends[1]),
                    to_m: ends[0].max(ends[1]),
                    ..*road
                };
                let height_m = |along_m: f64| floor_m(line.nearest(own.at(along_m)).0);
                Some((through, (height_m(through.from_m), height_m(through.to_m))))
            })
            .collect();
        Some((tunnel, laid))
    }

    /// The tunnels that were dug.
    pub fn tunnels(&self) -> &[Tunnel] {
        &self.tunnels
    }

    /// A road in a tunnel as points with heights, no further apart than so many metres.
    pub(super) fn laid_under(&self, under: &Under, step_m: f64) -> Vec<LaidPoint> {
        let line = Measured::new(under.way.points.iter().map(|at| self.metric.metres(*at)));
        let (from_m, to_m) = under.heights_m;
        let long_m = line.long_m().max(SAME_POINT_M);
        let mut laid = Vec::new();
        for (index, pair) in line.points.windows(2).enumerate() {
            let [(near_m, a), (far_m, b)] = pair else {
                continue;
            };
            let steps = ((far_m - near_m) / step_m).ceil().max(1.0) as usize;
            for step in usize::from(index > 0)..=steps {
                let share = step as f64 / steps as f64;
                let along_m = near_m + (far_m - near_m) * share;
                let at = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
                laid.push(LaidPoint {
                    at: self.metric.position(at),
                    height_m: from_m + (to_m - from_m) * (along_m / long_m) as f32,
                    on_bridge: false,
                });
            }
        }
        laid
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::built::METRES_PER_DEGREE;
    use crate::built::tests::segment_at;
    use crate::sources::overture::Row;
    use crate::sources::sentinel2::Mosaic;
    use crate::sources::usgs::Heights;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    /// Ground at 20 m with a ridge 12 m high along the meridian of 118.5 degrees west: its
    /// top is 60 m wide and each side 20 m.
    struct Ridge;

    impl Heights for Ridge {
        fn sample(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
            let away_m =
                (longitude_deg + 118.5).abs() * METRES_PER_DEGREE * latitude_deg.to_radians().cos();
            Some(20.0 + (12.0 - (away_m - 30.0) * 0.6).clamp(0.0, 12.0) as f32)
        }
    }

    fn place(east_m: f64, north_m: f64) -> Position {
        let degree_m = METRES_PER_DEGREE * 34.05_f64.to_radians().cos();
        (
            -118.5 + east_m / degree_m,
            34.05 + north_m / METRES_PER_DEGREE,
        )
    }

    /// A one-way road from one place to another, in metres east and north of the middle of
    /// the ridge, in a tunnel between two shares of its length.
    fn bored(from: Plan, to: Plan, between: (f64, f64)) -> Row {
        let mut row = segment_at(&[place(from.0, from.1), place(to.0, to.1)]);
        let flag = Value::List(vec![Value::Text("is_tunnel".to_owned())]);
        let ends = Value::List(vec![Value::Float(between.0), Value::Float(between.1)]);
        let rule = vec![("values".to_owned(), flag), ("between".to_owned(), ends)];
        let denied = Value::Record(vec![
            ("access_type".to_owned(), Value::Text("denied".to_owned())),
            (
                "when".to_owned(),
                Value::Record(vec![(
                    "heading".to_owned(),
                    Value::Text("backward".to_owned()),
                )]),
            ),
        ]);
        row.push((
            "road_flags".to_owned(),
            Value::List(vec![Value::Record(rule)]),
        ));
        row.push(("access_restrictions".to_owned(), Value::List(vec![denied])));
        row
    }

    fn city_with<'a>(rows: &[Row], ground: &'a Ridge, scene: &'a Mosaic) -> City<'a> {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let mut city = City::new(bounds, ground, scene);
        city.add_segments(rows);
        city
    }

    #[test]
    fn two_roads_side_by_side_share_a_tunnel_through_a_ridge() {
        let scene = Mosaic::new(Vec::new());
        let rows = [
            bored((-200.0, 0.0), (200.0, 0.0), (0.4, 0.6)),
            bored((200.0, 11.0), (-200.0, 11.0), (0.4, 0.6)),
        ];
        let city = city_with(&rows, &Ridge, &scene);
        let [tunnel] = city.tunnels() else {
            panic!("{} tunnels", city.tunnels().len());
        };
        let (long_m, covered_m) = tunnel.length_m();
        assert!((98.0..110.0).contains(&long_m), "{long_m}");
        assert!((60.0..85.0).contains(&covered_m), "{covered_m}");
        for section in &tunnel.sections {
            assert!((section.floor_m - 20.0).abs() < 0.5);
            let wide_m = city.metric.distance_m(section.left, section.right);
            // Two roads with their middles 11 m apart, and room beside each.
            let road_m = f64::from(city.ways[0].width_m);
            assert!(
                (wide_m - (11.0 + road_m + 2.0 * BESIDE_M)).abs() < 0.1,
                "{wide_m}"
            );
        }
        // What is outside is two roads on either side, and what is in it two more.
        assert_eq!((city.ways.len(), city.under.len()), (4, 2));
        for under in &city.under {
            let laid = city.laid_under(under, 8.0);
            assert!(laid.iter().all(|at| (at.height_m - 20.0).abs() < 0.5));
            let ends = [laid.first(), laid.last()].map(|at| meeting(at.unwrap().at));
            let meets = |end| {
                city.ways.iter().any(|way| {
                    [way.points.first(), way.points.last()]
                        .iter()
                        .flatten()
                        .any(|at| meeting(**at) == end)
                })
            };
            assert!(ends.into_iter().all(meets));
            assert_eq!(under.way.kind, RoadKind::Motorway);
        }
    }

    #[test]
    fn a_tunnel_in_two_pieces_of_road_is_one_and_one_under_nothing_is_left_out() {
        let scene = Mosaic::new(Vec::new());
        let rows = [
            bored((-200.0, 0.0), (0.0, 0.0), (0.8, 1.0)),
            bored((0.0, 0.0), (200.0, 0.0), (0.0, 0.2)),
        ];
        let city = city_with(&rows, &Ridge, &scene);
        assert_eq!((city.tunnels().len(), city.ways.len()), (1, 2));
        assert_eq!(city.under.len(), 1);
        let flat = [bored((100.0, 0.0), (300.0, 0.0), (0.4, 0.6))];
        let city = city_with(&flat, &Ridge, &scene);
        assert!(city.tunnels().is_empty() && city.ways.is_empty());
        assert_eq!(city.summary().roads_left_out, 1);
    }

    #[test]
    fn each_tile_a_tunnel_reaches_into_holds_it() {
        let scene = Mosaic::new(Vec::new());
        let rows = [bored((-200.0, 0.0), (200.0, 0.0), (0.4, 0.6))];
        let city = city_with(&rows, &Ridge, &scene);
        let tunnel = &city.tunnels()[0];
        let holder = |east_m: f64| {
            let at = place(east_m, 0.0);
            TileId::containing(FIRST_DETAILED_LEVEL, at.1.to_radians(), at.0.to_radians())
        };
        let bore = tunnel.in_tile(holder(0.0)).unwrap();
        assert_eq!(bore.sections.len(), tunnel.sections.len());
        assert!(tunnel.in_tile(holder(5000.0)).is_none());
        assert!(tunnel.in_tile(holder(0.0).parent().unwrap()).is_none());
    }
}
