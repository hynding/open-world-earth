//! The courtyards that buildings stand round, and the ways into them.
//!
//! The map has a court as a hole in the outline of its building. Where a way of the map leads
//! through the building into it, the building is open there. Of many more courts the map does
//! not say how anybody gets in: those of houses are left shut, and those of flats, schools and
//! the like get a passage from the nearest street, with a path along it, which is our estimate.

use super::{
    City, FOUNDATION_M, LEVEL_GROUND_M, Row, Sited, Way, area_m2, inside, point, simplify,
};
use crate::wkb::Position;
use ow_built::{Court, Planned, Purpose, RoadKind, Roof, stand_round};
use std::collections::{BTreeMap, BTreeSet};

/// A place in metres east and north.
type Plan = (f64, f64);
/// A square of the grid that ways and buildings are found by.
type Cell = (i64, i64);

/// The smallest court that is kept, in square metres, and the narrowest, in metres: smaller
/// ones are shafts for light and air.
const LEAST_M2: f64 = 12.0;
const LEAST_WIDE_M: f64 = 2.5;
/// The most courts that one building stands round: the largest of them.
const MOST_COURTS: usize = 12;
/// How wide the way in is for people on foot and for cars, how high it is open, and how high
/// it is at least where the building is low, all in metres.
const ON_FOOT_M: [f32; 3] = [2.4, 2.6, 2.1];
const DRIVEN_M: [f32; 3] = [4.0, 3.4, 2.6];
/// How much of the building is left over the way in at least, in metres.
const LEFT_OVER_M: f32 = 0.35;
/// How far the way in may be from where the map has the way that leads through, in metres.
const OFF_MAP_M: f64 = 4.0;
/// The smallest court that gets a way in which the map does not have, in square metres.
const ENTERED_FROM_M2: f64 = 40.0;
/// A home that the map says no more of is one of flats from so many square metres on.
const FLATS_FROM_M2: f64 = 450.0;
/// The longest such a passage is, and how far off its street or path may be, in metres.
const PASSAGE_MOST_M: f64 = 30.0;
const STREET_WITHIN_M: f64 = 45.0;
/// How much a metre through the building counts for, against one outside it, and how much worse
/// a way through another court is, in metres.
const THROUGH_COSTS: f64 = 0.5;
const BY_COURT_COSTS_M: f64 = 6.0;
/// How wide the path is that leads in, in metres.
const PATH_WIDE_M: f32 = 1.8;
/// How far past each end of a passage a way runs on straight, in metres.
const STRAIGHT_ON_M: f64 = 0.8;
/// How far apart the places are at which streets are looked for, and how large the squares of
/// the grid, in metres.
const LOOKED_M: f64 = 3.0;
const CELL_M: f64 = 60.0;
/// How large the largest court of a building is at least, in square metres, for its courts to
/// be seen from as many levels further off.
const SEEN_FROM_M2: [f64; 4] = [0.0, 60.0, 400.0, 1_500.0];

/// What the map has of the courts of a building.
#[derive(Debug, Clone, Default)]
pub(super) struct Round {
    /// The outline of each court, the largest first.
    courts: Vec<Vec<Position>>,
    /// The outline of the building without them, once they are open.
    outer: Vec<Position>,
    largest_m2: f64,
}

impl Round {
    /// An outline with the courts in it, for telling what is inside: round each in turn, along
    /// lines there and back that have no width.
    pub(super) fn cut_out_of(&self, outline: &[Position]) -> Vec<Position> {
        let mut all = outline.to_vec();
        let first = outline.first().copied();
        for court in &self.courts {
            all.extend(first);
            all.extend(court);
            all.extend(court.first());
        }
        all
    }

    /// The outline without courts of a building that is seen from so many levels further off,
    /// where they are too small to be seen.
    pub(super) fn filled(&self, steps_up: u8) -> Option<&[Position]> {
        let least_m2 = SEEN_FROM_M2.get(usize::from(steps_up));
        let is_seen = least_m2.is_some_and(|least| self.largest_m2 >= *least);
        (!is_seen && !self.outer.is_empty()).then_some(self.outer.as_slice())
    }
}

/// A place on a street or a path that a court may be reached from.
#[derive(Debug, Clone, Copy)]
struct OnWay {
    at: Plan,
    way: usize,
}

/// A way of the map that leads through a wall of a court.
#[derive(Debug, Clone, Copy)]
struct Through {
    /// Whether it is one of those that the map has in a tunnel, and its number.
    is_under: bool,
    way: usize,
    /// Where it leaves the building and where it comes into the court.
    from: Plan,
    to: Plan,
    is_driven: bool,
}

/// A way in that was made: where it leaves the building and where it comes into the court.
struct Made {
    from: Plan,
    to: Plan,
    /// Which court it leads to, and the way of the map it was made for.
    court: usize,
    through: Option<Through>,
}

fn apart_m(a: Plan, b: Plan) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn cell(at: Plan) -> Cell {
    (
        (at.0 / CELL_M).floor() as i64,
        (at.1 / CELL_M).floor() as i64,
    )
}

fn around(square: Cell) -> impl Iterator<Item = Cell> {
    (-1..=1).flat_map(move |x| (-1..=1).map(move |y| (square.0 + x, square.1 + y)))
}

/// Where two stretches cross, as a share of the first.
fn crossing((a, b): (Plan, Plan), (c, d): (Plan, Plan)) -> Option<f64> {
    let (way, side) = ((b.0 - a.0, b.1 - a.1), (d.0 - c.0, d.1 - c.1));
    let cross = way.0 * side.1 - way.1 * side.0;
    let to = (c.0 - a.0, c.1 - a.1);
    let share = (to.0 * side.1 - to.1 * side.0) / cross;
    let on_side = (to.0 * way.1 - to.1 * way.0) / cross;
    let is_met =
        cross.abs() > 1e-9 && (0.0..=1.0).contains(&share) && (0.0..=1.0).contains(&on_side);
    is_met.then_some(share)
}

fn sides(ring: &[Plan]) -> impl Iterator<Item = (Plan, Plan)> + '_ {
    let next = ring.iter().cycle().skip(1);
    ring.iter().copied().zip(next.copied())
}

/// A place well inside a court: of many looked at, the one farthest from its walls.
pub(super) fn middle_of(court: &[Plan]) -> Plan {
    let reach = |of: fn(&Plan) -> f64| {
        let low = court.iter().map(of).fold(f64::INFINITY, f64::min);
        let high = court.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
        (low, high - low)
    };
    let ((west, wide), (south, high)) = (reach(|at| at.0), reach(|at| at.1));
    let places = (1..12).flat_map(|x| (1..12).map(move |y| (x, y)));
    let places = places.map(|(x, y)| {
        (
            west + wide * f64::from(x) / 12.0,
            south + high * f64::from(y) / 12.0,
        )
    });
    let from_walls_m = |at: Plan| {
        sides(court)
            .map(|(a, b)| super::to_stretch(at, a, b).0)
            .fold(f64::INFINITY, f64::min)
    };
    places
        .filter(|at| inside(court, *at))
        .max_by(|a, b| from_walls_m(*a).total_cmp(&from_walls_m(*b)))
        .unwrap_or_else(|| super::centre(court))
}

impl City<'_> {
    /// The courts in the outline of a building that are worth keeping, from the further rings
    /// of its shape, and how large they are together, in square metres.
    pub(super) fn courts_in(&self, holes: &[Vec<Position>]) -> (Round, f64) {
        let mut found: Vec<(f64, Vec<Position>)> = holes
            .iter()
            .filter_map(|hole| {
                let mut ring = hole.clone();
                if ring.first() == ring.last() {
                    ring.pop();
                }
                let ring = simplify(&self.metric, &ring, super::OUTLINE_TOLERANCE_M);
                if ring.len() < 3 {
                    return None;
                }
                let area = area_m2(&self.metric, &ring);
                let around_m: f64 = ring
                    .iter()
                    .zip(ring.iter().cycle().skip(1))
                    .map(|(a, b)| self.metric.distance_m(*a, *b))
                    .sum();
                let wide_m = 4.0 * area / around_m.max(1.0);
                (area >= LEAST_M2 && wide_m >= LEAST_WIDE_M).then_some((area, ring))
            })
            .collect();
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        found.truncate(MOST_COURTS);
        let all_m2 = found.iter().map(|(area, _)| area).sum();
        let round = Round {
            largest_m2: found.first().map_or(0.0, |(area, _)| *area),
            courts: found.into_iter().map(|(_, ring)| ring).collect(),
            outer: Vec::new(),
        };
        (round, all_m2)
    }

    /// Opens the courts of the buildings, with the ways into them. Call once the buildings and
    /// the roads are in, and before the places.
    pub fn open_courts(&mut self) {
        let round: Vec<usize> = (0..self.buildings.len())
            .filter(|index| {
                let sited = &self.buildings[*index];
                !sited.round.courts.is_empty() && sited.building.roof != Roof::Deck
            })
            .collect();
        let squares: BTreeSet<Cell> = round
            .iter()
            .flat_map(|index| self.corners_m(&self.buildings[*index]))
            .flat_map(|at| around(cell(at)))
            .collect();
        let mut streets: BTreeMap<Cell, Vec<OnWay>> = BTreeMap::new();
        for (number, way) in self.ways.iter().enumerate() {
            let is_no_way_in = matches!(
                way.kind,
                RoadKind::Motorway | RoadKind::Rail | RoadKind::Runway
            );
            if is_no_way_in || way.on_pier || !way.bridges.is_empty() {
                continue;
            }
            for pair in way.points.windows(2) {
                let (a, b) = (self.metric.metres(pair[0]), self.metric.metres(pair[1]));
                let steps = (apart_m(a, b) / LOOKED_M).ceil().max(1.0);
                for step in 0..=steps as usize {
                    let share = step as f64 / steps;
                    let at = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
                    if squares.contains(&cell(at)) {
                        let on_way = OnWay { at, way: number };
                        streets.entry(cell(at)).or_default().push(on_way);
                    }
                }
            }
        }
        let mut stand: BTreeMap<Cell, Vec<usize>> = BTreeMap::new();
        for (index, sited) in self.buildings.iter().enumerate() {
            let corners = self.corners_m(sited);
            let cells: BTreeSet<Cell> = corners.iter().map(|at| cell(*at)).collect();
            for square in cells.intersection(&squares) {
                stand.entry(*square).or_default().push(index);
            }
        }
        for index in round {
            self.open_court(index, &streets, &stand);
        }
        // What the map has in a tunnel that no court was opened for stays out.
        self.summary.roads_left_out += self.passages.len() - self.led_under.len();
        self.summary.roads = self.ways.len() + self.under.len();
        self.passages.clear();
        self.furnish_courts();
    }

    /// The ways of the map that lead through a building into one of its courts.
    fn leading_in(&self, outer: &[Plan], court: &[Plan], near: &BTreeSet<usize>) -> Vec<Through> {
        let mut found = Vec::new();
        let ways = near
            .iter()
            .map(|number| (false, *number, &self.ways[*number]));
        let under = self.passages.iter().enumerate();
        let under = under.map(|(number, way)| (true, number, way));
        for (is_under, way, it) in ways.chain(under) {
            if !matches!(it.kind, RoadKind::Path | RoadKind::Service) {
                continue;
            }
            let points: Vec<Plan> = it.points.iter().map(|at| self.metric.metres(*at)).collect();
            // Where it meets the walls, in the order it does.
            let mut met: Vec<(f64, Plan, bool)> = Vec::new();
            for (number, pair) in points.windows(2).enumerate() {
                let stretch = (pair[0], pair[1]);
                for (ring, is_court) in [(outer, false), (court, true)] {
                    for side in sides(ring) {
                        if let Some(share) = crossing(stretch, side) {
                            let at = (
                                pair[0].0 + (pair[1].0 - pair[0].0) * share,
                                pair[0].1 + (pair[1].1 - pair[0].1) * share,
                            );
                            met.push((number as f64 + share, at, is_court));
                        }
                    }
                }
            }
            met.sort_by(|a, b| a.0.total_cmp(&b.0));
            for pair in met.windows(2) {
                let (from, to) = match (pair[0].2, pair[1].2) {
                    (false, true) => (pair[0].1, pair[1].1),
                    (true, false) => (pair[1].1, pair[0].1),
                    _ => continue,
                };
                found.push(Through {
                    is_under,
                    way,
                    from,
                    to,
                    is_driven: it.kind == RoadKind::Service,
                });
            }
        }
        found
    }

    /// Opens the courts of one building.
    fn open_court(
        &mut self,
        index: usize,
        streets: &BTreeMap<Cell, Vec<OnWay>>,
        stand: &BTreeMap<Cell, Vec<usize>>,
    ) {
        let sited = &self.buildings[index];
        let mut outer = self.corners_m(sited);
        if ow_math::polygon::signed_area_m2(&outer) < 0.0 {
            // The first corner stays the first, for the building is known by it.
            outer.reverse();
            outer.rotate_right(1);
        }
        let courts: Vec<Vec<Plan>> = sited
            .round
            .courts
            .iter()
            .map(|court| court.iter().map(|at| self.metric.metres(*at)).collect())
            .collect();
        let squares: BTreeSet<Cell> = outer.iter().flat_map(|at| around(cell(*at))).collect();
        let close: Vec<OnWay> = squares
            .iter()
            .filter_map(|square| streets.get(square))
            .flatten()
            .copied()
            .collect();
        let near_ways: BTreeSet<usize> = close.iter().map(|on| on.way).collect();
        let others: BTreeSet<usize> = squares
            .iter()
            .filter_map(|square| stand.get(square))
            .flatten()
            .copied()
            .filter(|other| *other != index)
            .collect();
        let others: Vec<Vec<Plan>> = others
            .iter()
            .map(|other| &self.buildings[*other])
            .filter(|other| other.building.roof != Roof::Deck)
            .map(|other| self.corners_m(other))
            .collect();
        let is_entered = match sited.building.purpose {
            Purpose::Flats | Purpose::School | Purpose::Office => true,
            // A large one that the map only calls a home is one of flats.
            Purpose::Other => !self.homes.contains(&index) || sited.area_m2 > FLATS_FROM_M2,
            _ => false,
        };
        let top_m = sited.building.base_m + sited.building.height_m;
        let through: Vec<Vec<Through>> = courts
            .iter()
            .map(|court| self.leading_in(&outer, court, &near_ways))
            .collect();
        // The street that somebody at a place outside sees with no building between.
        let street_from = |from: Plan, out: Plan| {
            let start = (from.0 + out.0 * 0.3, from.1 + out.1 * 0.3);
            close
                .iter()
                .filter(|on| {
                    let to = (on.at.0 - from.0, on.at.1 - from.1);
                    to.0 * out.0 + to.1 * out.1 > 0.3 && to.0.hypot(to.1) < STREET_WITHIN_M
                })
                .filter(|on| {
                    let line = (start, on.at);
                    std::iter::once(&outer)
                        .chain(&others)
                        .all(|ring| sides(ring).all(|side| crossing(line, side).is_none()))
                })
                .min_by(|a, b| apart_m(a.at, from).total_cmp(&apart_m(b.at, from)))
                .copied()
        };
        let out_of = |from: Plan, to: Plan| {
            let long_m = apart_m(from, to).max(1e-6);
            ((from.0 - to.0) / long_m, (from.1 - to.1) / long_m)
        };
        let is_on_outer =
            |at: Plan| sides(&outer).any(|(a, b)| super::to_stretch(at, a, b).0 < 0.02);
        let has_mapped = through.iter().any(|ways| !ways.is_empty());
        let place = |court: usize| {
            let (through, area) = (&through[court], area_of(&courts[court]));
            let is_outer = &is_on_outer;
            let (street_from, out_of) = (&street_from, &out_of);
            move |from: Plan, to: Plan| -> Option<f64> {
                if !through.is_empty() {
                    return through
                        .iter()
                        .map(|way| apart_m(way.from, from).max(apart_m(way.to, to)))
                        .filter(|off_m| *off_m < OFF_MAP_M)
                        .min_by(f64::total_cmp);
                }
                let long_m = apart_m(from, to);
                if !is_entered || area < ENTERED_FROM_M2 || long_m > PASSAGE_MOST_M {
                    return None;
                }
                if !is_outer(from) {
                    return Some(long_m * THROUGH_COSTS + BY_COURT_COSTS_M);
                }
                if has_mapped {
                    return None;
                }
                let street = street_from(from, out_of(from, to))?;
                Some(long_m * THROUGH_COSTS + apart_m(street.at, from))
            }
        };
        let places: Vec<_> = (0..courts.len()).map(place).collect();
        // How high the way in is open, over the base it will have. It is known only once the
        // place is, so first as high as it is over the ground there.
        let planned: Vec<Planned<'_>> = courts
            .iter()
            .enumerate()
            .map(|(number, corners)| {
                let is_driven = through[number].iter().any(|way| way.is_driven);
                let [wide_m, high_m, _] = if is_driven { DRIVEN_M } else { ON_FOOT_M };
                Planned {
                    corners,
                    way_m: (f64::from(wide_m), f64::from(high_m)),
                    place: &places[number],
                }
            })
            .collect();
        // A court that crosses the outline or another is left out.
        let mut kept: Vec<usize> = Vec::new();
        let mut joined: Option<(Vec<Plan>, Vec<Court>)> = None;
        let plans = |which: &[usize]| -> Vec<Planned<'_>> {
            which
                .iter()
                .map(|number| {
                    let Planned {
                        corners,
                        way_m,
                        place,
                    } = planned[*number];
                    Planned {
                        corners,
                        way_m,
                        place,
                    }
                })
                .collect()
        };
        let all: Vec<usize> = (0..courts.len()).collect();
        if let Some(whole) = stand_round(&outer, &plans(&all)) {
            (kept, joined) = (all, Some(whole));
        } else {
            for number in all {
                kept.push(number);
                match stand_round(&outer, &plans(&kept)) {
                    Some(more) => joined = Some(more),
                    None => {
                        kept.pop();
                    }
                }
            }
        }
        let Some((corners, mut open)) = joined else {
            self.summary.courts_left_out += courts.len();
            return;
        };
        self.summary.courts_left_out += courts.len() - kept.len();
        self.summary.courts += kept.len();
        let laid = kept
            .iter()
            .filter_map(|number| sited.round.courts.get(*number));
        let laid: Vec<Vec<Position>> = laid.cloned().collect();

        let positions: Vec<Position> = corners.iter().map(|at| self.metric.position(*at)).collect();
        let stands: Vec<f32> = positions.iter().map(|at| self.standing_m(*at)).collect();
        let lowest = stands.iter().copied().fold(f32::INFINITY, f32::min);
        let highest = stands.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let base_m = lowest - FOUNDATION_M;
        let mut made: Vec<Made> = Vec::new();
        for court in &mut open {
            if court.way_m <= 0.0 {
                continue;
            }
            let (into, out) = (usize::from(court.into), usize::from(court.out));
            let middle = |a: usize, b: usize| {
                let (a, b) = (corners[a % corners.len()], corners[b % corners.len()]);
                (f64::midpoint(a.0, b.0), f64::midpoint(a.1, b.1))
            };
            let (from, to) = (middle(into, out + 1), middle(into + 1, out));
            let ground_m = (0..=4)
                .map(|step| {
                    let share = f64::from(step) / 4.0;
                    let at = (
                        from.0 + (to.0 - from.0) * share,
                        from.1 + (to.1 - from.1) * share,
                    );
                    self.standing_m(self.metric.position(at))
                })
                .fold(f32::NEG_INFINITY, f32::max);
            let is_driven = court.way_m > ON_FOOT_M[1];
            let least_m = if is_driven { DRIVEN_M[2] } else { ON_FOOT_M[2] };
            let high_m = court.way_m.min(top_m - LEFT_OVER_M - ground_m);
            if high_m < least_m {
                // Too low to go under. Its sides stay apart, as a gap in the building.
                court.way_m = top_m - base_m;
            } else {
                court.way_m = ground_m + high_m - base_m;
            }
            let own = kept.iter().copied().find(|number| {
                let ahead = out_of(from, to);
                inside(
                    &courts[*number],
                    (to.0 - ahead.0 * 0.3, to.1 - ahead.1 * 0.3),
                )
            });
            let Some(own) = own else { continue };
            let nearest = through[own]
                .iter()
                .copied()
                .filter(|way| apart_m(way.from, from).max(apart_m(way.to, to)) < OFF_MAP_M)
                .min_by(|a, b| apart_m(a.from, from).total_cmp(&apart_m(b.from, from)));
            made.push(Made {
                from,
                to,
                court: own,
                through: nearest,
            });
        }
        // The paths that lead in where the map has none, each with the street it is from.
        let paths: Vec<(Vec<Plan>, Option<OnWay>)> = made
            .iter()
            .filter(|way| way.through.is_none())
            .filter_map(|way| {
                let ahead = out_of(way.from, way.to);
                let past = |at: Plan, far_m: f64| (at.0 + ahead.0 * far_m, at.1 + ahead.1 * far_m);
                let middle = middle_of(&courts[way.court]);
                let (out, within) = (past(way.from, STRAIGHT_ON_M), past(way.to, -STRAIGHT_ON_M));
                if is_on_outer(way.from) {
                    let street = street_from(way.from, ahead)?;
                    Some((vec![street.at, out, within, middle], Some(street)))
                } else {
                    // From the middle of the court that it is reached through.
                    let other = kept
                        .iter()
                        .find(|number| inside(&courts[**number], past(way.from, 0.3)))?;
                    Some((vec![middle_of(&courts[*other]), out, within, middle], None))
                }
            })
            .collect();
        let ground_m = if highest - base_m > LEVEL_GROUND_M {
            stands
                .iter()
                .map(|stand| (stand - base_m).max(0.0))
                .collect()
        } else {
            Vec::new()
        };
        let outer: Vec<Position> = outer.iter().map(|at| self.metric.position(*at)).collect();
        let sited: &mut Sited = &mut self.buildings[index];
        sited.round.outer = outer;
        let building = &mut sited.building;
        building.footprint = positions.iter().map(|at| point(*at)).collect();
        building.ground_m = ground_m;
        building.height_m = top_m - base_m;
        building.base_m = base_m;
        building.courts = open;
        self.open_to_the_sky.extend(laid);
        for way in made {
            self.summary.ways_into_courts += 1;
            if let Some(through) = way.through {
                self.lead_through(through, (way.from, way.to));
            }
        }
        for (line, street) in paths {
            self.summary.passages_guessed += 1;
            let points: Vec<Position> = line.iter().map(|at| self.metric.position(*at)).collect();
            if let (Some(street), Some(first)) = (street, points.first()) {
                self.meet(street.way, *first);
            }
            self.ways.push(Way {
                kind: RoadKind::Path,
                width_m: PATH_WIDE_M,
                points,
                name: None,
                on_pier: false,
                one_way: false,
                bridges: Vec::new(),
                trains: ow_built::Trains::None,
                round: None,
                steps: false,
            });
        }
    }

    /// Gives a way a point where another begins, so that they meet there.
    fn meet(&mut self, way: usize, at: Position) {
        let here = self.metric.metres(at);
        let Some(line) = self.ways.get(way).map(|way| &way.points) else {
            return;
        };
        let metres: Vec<Plan> = line.iter().map(|at| self.metric.metres(*at)).collect();
        let nearest = metres
            .windows(2)
            .enumerate()
            .map(|(number, pair)| (number, super::to_stretch(here, pair[0], pair[1]).0))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let is_there = metres.iter().any(|point| apart_m(*point, here) < 0.05);
        if let (Some((number, _)), false) = (nearest, is_there)
            && let Some(way) = self.ways.get_mut(way)
        {
            way.points.insert(number + 1, at);
        }
    }

    /// Has a way of the map run through the middle of the way in that was made for it. One that
    /// the map has in a tunnel is then a way like others.
    fn lead_through(&mut self, through: Through, (from, to): (Plan, Plan)) {
        let way = if through.is_under {
            self.passages.get(through.way).cloned()
        } else {
            self.ways.get(through.way).cloned()
        };
        let Some(mut way) = way else { return };
        let points: Vec<Plan> = way
            .points
            .iter()
            .map(|at| self.metric.metres(*at))
            .collect();
        let along_of = |at: Plan| {
            let mut best = (f64::INFINITY, 0.0);
            let mut gone_m = 0.0;
            for pair in points.windows(2) {
                let long_m = apart_m(pair[0], pair[1]);
                let (off_m, share) = super::to_stretch(at, pair[0], pair[1]);
                if off_m < best.0 {
                    best = (off_m, gone_m + long_m * share);
                }
                gone_m += long_m;
            }
            best.1
        };
        let long_m = apart_m(from, to).max(1e-6);
        let ahead = ((to.0 - from.0) / long_m, (to.1 - from.1) / long_m);
        let (out, within) = (
            (
                from.0 - ahead.0 * STRAIGHT_ON_M,
                from.1 - ahead.1 * STRAIGHT_ON_M,
            ),
            (
                to.0 + ahead.0 * STRAIGHT_ON_M,
                to.1 + ahead.1 * STRAIGHT_ON_M,
            ),
        );
        let (at_out, at_within) = (along_of(out), along_of(within));
        let (first, last, middle) = if at_out <= at_within {
            (at_out, at_within, [out, within])
        } else {
            (at_within, at_out, [within, out])
        };
        let mut gone_m = 0.0;
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for (number, at) in points.iter().enumerate() {
            if number > 0 {
                gone_m += apart_m(points[number - 1], *at);
            }
            // The ends of a way stay where others meet it.
            if number == 0 || gone_m < first - 0.3 && number + 1 < points.len() {
                before.push(*at);
            } else if gone_m > last + 0.3 || number + 1 == points.len() {
                after.push(*at);
            }
        }
        let line = before.into_iter().chain(middle).chain(after);
        way.points = line.map(|at| self.metric.position(at)).collect();
        way.points.dedup();
        if through.is_under {
            // It may lead through more walls than these.
            if let Some(number) = self.led_under.get(&through.way) {
                if let Some(led) = self.ways.get_mut(*number) {
                    led.points.clone_from(&way.points);
                }
            } else {
                self.led_under.insert(through.way, self.ways.len());
                self.ways.push(way.clone());
            }
            if let Some(kept) = self.passages.get_mut(through.way) {
                *kept = way;
            }
        } else if let Some(kept) = self.ways.get_mut(through.way) {
            *kept = way;
        }
    }

    /// Keeps a way for people or a drive that the map has in a tunnel, for it may lead into a
    /// court. `false` for any other way.
    pub(super) fn is_kept_for_courts(
        &mut self,
        kind: RoadKind,
        row: &Row,
        line: &[Position],
    ) -> bool {
        if !matches!(kind, RoadKind::Path | RoadKind::Service) {
            return false;
        }
        let is_steps = super::text(row, "class") == Some("steps");
        if is_steps {
            return false;
        }
        self.passages.push(Way {
            kind,
            width_m: if kind == RoadKind::Path { 2.0 } else { 4.0 },
            points: line.to_vec(),
            name: None,
            on_pier: false,
            one_way: false,
            bridges: Vec::new(),
            trains: ow_built::Trains::None,
            round: None,
            steps: false,
        });
        true
    }
}

fn area_of(court: &[Plan]) -> f64 {
    ow_math::polygon::signed_area_m2(court).abs()
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::at;
    use super::super::{FINEST_LEVEL, tests::Cutting, tests::segment_at};
    use super::*;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_built::{BuiltTile, PavedKind};
    use ow_geo::GeoRect;

    /// A building of 40 m by 40 m round a court, with what its class is.
    fn round(class: &str, court_m: f64) -> Row {
        let ring = |half_m: f64| {
            [
                at(-half_m, -half_m),
                at(half_m, -half_m),
                at(half_m, half_m),
                at(-half_m, half_m),
                at(-half_m, -half_m),
            ]
        };
        let mut wkb = vec![1, 3, 0, 0, 0, 2, 0, 0, 0];
        for ring in [ring(20.0), ring(court_m * 0.5)] {
            wkb.extend(5_u32.to_le_bytes());
            for (longitude, latitude) in ring {
                wkb.extend(longitude.to_le_bytes());
                wkb.extend(latitude.to_le_bytes());
            }
        }
        vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            ("class".to_owned(), Value::Text(class.to_owned())),
            ("height".to_owned(), Value::Float(9.0)),
        ]
    }

    /// The finest tiles of a city of one such building, a street 35 m south of its middle, and
    /// whatever other ways there are.
    fn built(class: &str, court_m: f64, ways: &[Row]) -> (Vec<BuiltTile>, usize) {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_buildings(&[round(class, court_m)]);
        let mut segments = vec![segment_at(&[at(-90.0, -35.0), at(90.0, -35.0)])];
        segments.extend(ways.iter().cloned());
        city.add_segments(&segments);
        city.open_courts();
        let bands = city.bands(FINEST_LEVEL);
        let tiles = bands.iter().flat_map(|rows| city.tiles(FINEST_LEVEL, rows));
        (tiles.collect(), city.summary().passages_guessed)
    }

    fn only(tiles: &[BuiltTile]) -> &ow_built::Building {
        let mut all = tiles.iter().flat_map(|tile| &tile.buildings);
        all.next().unwrap()
    }

    #[test]
    fn flats_round_a_court_have_a_way_in_from_the_street_and_slabs_there() {
        let (tiles, guessed) = built("apartments", 14.0, &[]);
        let building = only(&tiles);
        assert_eq!((building.courts.len(), guessed), (1, 1));
        let [court] = building.courts[..] else {
            panic!("one court");
        };
        assert!(court.way_m > 2.0 && court.way_m < building.height_m);
        // The passage is on the side of the street, and a path leads in through it.
        let south = building.footprint[usize::from(court.into)].latitude_deg;
        assert!((south - at(0.0, -20.0).1).abs() < 1e-5, "{south}");
        let paths = tiles.iter().flat_map(|tile| &tile.roads);
        let paths: Vec<_> = paths.filter(|it| it.kind == RoadKind::Path).collect();
        assert!(!paths.is_empty());
        let paved = tiles.iter().flat_map(|tile| &tile.areas);
        assert_eq!(
            paved.filter(|it| it.kind == PavedKind::Courtyard).count(),
            1
        );
        assert!(tiles.iter().any(|tile| !tile.standing.is_empty()));
    }

    #[test]
    fn the_court_of_a_house_is_open_to_the_sky_and_shut_all_round() {
        let (tiles, guessed) = built("house", 14.0, &[]);
        let building = only(&tiles);
        assert_eq!((building.courts.len(), guessed), (1, 0));
        assert_eq!(building.courts[0].way_m, 0.0);
    }

    #[test]
    fn a_shaft_for_light_is_no_court() {
        let (tiles, _) = built("apartments", 3.0, &[]);
        assert!(only(&tiles).courts.is_empty());
        assert_eq!(only(&tiles).footprint.len(), 4);
    }

    #[test]
    fn a_path_of_the_map_that_leads_in_is_the_way_in() {
        let mut path = segment_at(&[at(-50.0, 2.0), at(0.0, 2.0)]);
        for (name, value) in &mut path {
            if name == "class" {
                *value = Value::Text("footway".to_owned());
            }
        }
        let (tiles, guessed) = built("apartments", 14.0, &[path]);
        let building = only(&tiles);
        assert_eq!((building.courts.len(), guessed), (1, 0));
        let court = building.courts[0];
        assert!(court.way_m > 2.0);
        let west = building.footprint[usize::from(court.into)].longitude_deg;
        assert!((west - at(-20.0, 0.0).0).abs() < 1e-5, "{west}");
    }
}
