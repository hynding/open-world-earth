//! Where a road leaves another.
//!
//! A ramp and the freeway that it leaves are one surface until there is ground between them. By
//! the map each has its own line and so its own height from the point where they part, and where
//! either is on a bridge the one soon stands beside the other like a wall across its lanes. Here
//! the narrower one is as high as the wider for as long as they lie over each other, and goes
//! over to its own height after that.

use super::{City, Meeting, Plan, Position, RoadKind, Way, meeting};
use std::collections::{BTreeMap, BTreeSet};

/// How far from where they part two roads are looked at, in metres, and how far apart the places
/// are that are.
const LOOKS_M: f64 = 240.0;
const EVERY_M: f64 = 1.5;
/// How far along its direction is taken from, in metres, and the least cosine of the angle
/// between two that leave together.
const AIMS_AT_M: f64 = 20.0;
const TOGETHER: f64 = 0.82;
/// What lies beside a place is about as far along the other road: to so many metres, and so much
/// of the way from where they part.
const BESIDE_M: f64 = 12.0;
const BESIDE_SHARE: f64 = 0.25;
/// How much room there is between two roads that no longer lie over each other, in metres.
const APART_M: f64 = 0.8;
/// How steeply the narrower goes on from there to its own height, as metres down or up for each
/// along. What joins it on the way goes over to its own at most so much more steeply than it was,
/// over at least so many metres.
const GOES_DOWN: f64 = 0.06;
const GOES_OVER: f64 = 0.04;
const GOES_OVER_LEAST_M: f64 = 20.0;
/// How far beyond half the width of the widest street a crossing on a deck is level, in metres,
/// and how much higher or lower that is than a street was for it to count, in metres.
const CORNER_M: f64 = 2.0;
const CORNER_LEAST_M: f64 = 0.2;
/// Less than this is no wall, in metres.
const LEAST_M: f64 = 0.05;

/// A piece of a way as it is gone along: the way, where it is come to and left, in metres along
/// it.
#[derive(Debug, Clone, Copy)]
struct Leg {
    way: usize,
    from_m: f64,
    to_m: f64,
}

/// A road from where it parts from another: its pieces, one after the other.
type Course = Vec<Leg>;

/// Which ways have a point at each place where several do.
type Joined = BTreeMap<Meeting, Vec<usize>>;

fn is_driven(way: &Way) -> bool {
    !matches!(way.kind, RoadKind::Rail | RoadKind::Path) && !way.on_pier
}

impl City<'_> {
    /// Has roads that part lie at one height until they are beside each other.
    pub(super) fn level_forks(&mut self) {
        let mut joined: Joined = BTreeMap::new();
        for (index, way) in self
            .ways
            .iter()
            .enumerate()
            .filter(|(_, way)| is_driven(way))
        {
            for at in &way.points {
                let ways = joined.entry(meeting(*at)).or_default();
                if ways.last() != Some(&index) {
                    ways.push(index);
                }
            }
        }
        joined.retain(|_, ways| ways.len() > 1);
        let forks: Vec<Meeting> = joined
            .iter()
            .filter(|(at, ways)| self.has_deck_at(ways, **at))
            .map(|(at, _)| *at)
            .collect();
        for at in forks {
            let Some(ways) = joined.get(&at) else {
                continue;
            };
            let mut leave: Vec<(Course, Plan)> = ways
                .iter()
                .flat_map(|way| [(*way, 1.0), (*way, -1.0)])
                .filter_map(|(way, sign)| {
                    let course = self.course(at, way, sign, &joined)?;
                    let aims = self.aims(&course)?;
                    Some((course, aims))
                })
                .collect();
            // The widest first, which the others go by.
            let width_m = |course: &Course| {
                let way = course.first().and_then(|leg| self.ways.get(leg.way));
                way.map_or(0.0, |way| way.width_m)
            };
            leave.sort_by(|a, b| width_m(&b.0).total_cmp(&width_m(&a.0)));
            self.level_corner(&leave, &joined);
            for number in 1..leave.len() {
                let Some((course, aims)) = leave.get(number) else {
                    continue;
                };
                let leads = leave
                    .iter()
                    .take(number)
                    .find(|(_, other)| aims.0 * other.0 + aims.1 * other.1 > TOGETHER);
                if let Some((lead, _)) = leads {
                    self.go_by(course, lead, &joined);
                }
            }
        }
    }

    /// Whether any of some ways is on a bridge within reach of a place.
    fn has_deck_at(&self, ways: &[usize], at: Meeting) -> bool {
        let at: Position = (at.0 as f64 / 1e7, at.1 as f64 / 1e7);
        ways.iter()
            .filter_map(|way| self.ways.get(*way))
            .any(|way| {
                way.bridges
                    .iter()
                    .flat_map(|span| [span.first, span.last])
                    .filter_map(|index| way.points.get(index))
                    .any(|end| self.metric.distance_m(*end, at) < LOOKS_M)
                    || way.bridges.iter().any(|span| {
                        let points = way.points.get(span.first..=span.last).unwrap_or_default();
                        points.iter().any(|point| meeting(*point) == meeting(at))
                    })
            })
    }

    /// The road that begins at a place with a way, gone along it or against it, and goes on as
    /// straight as it can. `None` for a way that ends there.
    fn course(&self, at: Meeting, way: usize, sign: f64, joined: &Joined) -> Option<Course> {
        let mut course = Course::new();
        let (mut at, mut way, mut sign) = (at, way, sign);
        let mut gone_m = 0.0;
        while gone_m < LOOKS_M {
            let along = self.ways.get(way)?;
            let alongs = self.alongs(along);
            let number = along
                .points
                .iter()
                .position(|point| meeting(*point) == at)?;
            let from_m = *alongs.get(number)?;
            let end_m = if sign > 0.0 { *alongs.last()? } else { 0.0 };
            if (end_m - from_m).abs() < 0.5 {
                break;
            }
            let left_m = LOOKS_M - gone_m;
            let to_m = from_m + (end_m - from_m).clamp(-left_m, left_m);
            course.push(Leg { way, from_m, to_m });
            gone_m += (to_m - from_m).abs();
            // On to the next, unless it ends or only side streets go on.
            let (_, heads) = self.place_along(&along.points, &alongs, end_m)?;
            let heads = (heads.0 * sign, heads.1 * sign);
            let end = if sign > 0.0 {
                along.points.last()
            } else {
                along.points.first()
            };
            at = meeting(*end?);
            let others = joined.get(&at).into_iter().flatten();
            let next = others
                .filter(|other| !course.iter().any(|leg| leg.way == **other))
                .flat_map(|other| [(*other, 1.0), (*other, -1.0)])
                .filter_map(|(other, sign)| {
                    let way = self.ways.get(other)?;
                    let number = way.points.iter().position(|point| meeting(*point) == at)?;
                    let next = if sign > 0.0 {
                        number + 1
                    } else {
                        number.checked_sub(1)?
                    };
                    let (a, b) = (*way.points.get(number)?, *way.points.get(next)?);
                    let (a, b) = (self.metric.metres(a), self.metric.metres(b));
                    let long_m = (b.0 - a.0).hypot(b.1 - a.1).max(1e-6);
                    let straight = ((b.0 - a.0) * heads.0 + (b.1 - a.1) * heads.1) / long_m;
                    (straight > TOGETHER).then_some((straight, other, sign))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, next, turn)) = next else { break };
            (way, sign) = (next, turn);
        }
        (!course.is_empty()).then_some(course)
    }

    /// Where a course is so far along it, on the plan, and how high, both in metres.
    fn place_on(&self, course: &Course, along_m: f64) -> Option<(Plan, f64, usize)> {
        let mut gone_m = 0.0;
        for (number, leg) in course.iter().enumerate() {
            let long_m = (leg.to_m - leg.from_m).abs();
            if along_m <= gone_m + long_m || number + 1 == course.len() {
                let on_m = (along_m - gone_m).clamp(0.0, long_m);
                let at_m = leg.from_m + on_m * (leg.to_m - leg.from_m).signum();
                let way = self.ways.get(leg.way)?;
                let alongs = self.alongs(way);
                let (at, _) = self.place_along(&way.points, &alongs, at_m)?;
                let stretch = alongs.partition_point(|next_m| *next_m <= at_m);
                let stretch = stretch.clamp(1, way.points.len().max(2) - 1) - 1;
                return Some((at, self.way_height_m(way, &alongs, stretch, at_m), leg.way));
            }
            gone_m += long_m;
        }
        None
    }

    fn aims(&self, course: &Course) -> Option<Plan> {
        let (from, ..) = self.place_on(course, 0.0)?;
        let (to, ..) = self.place_on(course, AIMS_AT_M)?;
        let long_m = (to.0 - from.0).hypot(to.1 - from.1);
        (long_m > 1.0).then(|| ((to.0 - from.0) / long_m, (to.1 - from.1) / long_m))
    }

    /// Has a road go by the height of the one it parts from for as long as it lies over it.
    fn go_by(&mut self, course: &Course, lead: &Course, joined: &Joined) {
        let long_m: f64 = course.iter().map(|leg| (leg.to_m - leg.from_m).abs()).sum();
        let steps = (long_m / EVERY_M).floor() as usize;
        let places = |course: &Course| -> Vec<(Plan, f64, f64)> {
            (0..=(LOOKS_M / EVERY_M) as usize)
                .filter_map(|step| self.place_on(course, step as f64 * EVERY_M))
                .map(|(at, high_m, way)| {
                    let wide_m = self.ways.get(way).map_or(0.0, |way| f64::from(way.width_m));
                    (at, high_m, wide_m)
                })
                .collect()
        };
        let (own, leads) = (places(course), places(lead));
        // How much higher the other is beside each place, as far as they lie over each other.
        let mut by_m: Vec<(f64, f64)> = Vec::new();
        for (step, (at, high_m, wide_m)) in own.iter().enumerate().take(steps + 1) {
            // A ramp that winds comes back under itself, which is not beside this one.
            let gone_m = step as f64 * EVERY_M;
            let near_m = BESIDE_M + gone_m * BESIDE_SHARE;
            let (first, last) = (
                ((gone_m - near_m) / EVERY_M).max(0.0) as usize,
                ((gone_m + near_m) / EVERY_M) as usize,
            );
            let as_far = leads.get(first..=last.min(leads.len().saturating_sub(1)));
            let beside = as_far.unwrap_or_default().windows(2).filter_map(|pair| {
                let &[(a, a_m, lead_m), (b, b_m, _)] = pair else {
                    return None;
                };
                let along = (b.0 - a.0, b.1 - a.1);
                let square = (along.0 * along.0 + along.1 * along.1).max(1e-6);
                let share = ((at.0 - a.0) * along.0 + (at.1 - a.1) * along.1) / square;
                let share = share.clamp(0.0, 1.0);
                let off = (at.0 - a.0 - along.0 * share, at.1 - a.1 - along.1 * share);
                Some((off.0.hypot(off.1), a_m + (b_m - a_m) * share, lead_m))
            });
            let Some((off_m, level_m, lead_m)) = beside.min_by(|a, b| a.0.total_cmp(&b.0)) else {
                return;
            };
            if off_m > (wide_m + lead_m) * 0.5 + APART_M {
                break;
            }
            by_m.push((step as f64 * EVERY_M, level_m - high_m));
        }
        // From there it goes on evenly until it is where it was by the map.
        if let (Some((from_m, moved_m)), Some((_, own_m, _))) =
            (by_m.last().copied(), own.get(by_m.len().saturating_sub(1)))
        {
            let (leaves_m, sign) = (own_m + moved_m, moved_m.signum());
            for (step, (_, high_m, _)) in own.iter().enumerate().take(steps + 1).skip(by_m.len()) {
                let gone_m = step as f64 * EVERY_M;
                let line_m = leaves_m - sign * GOES_DOWN * (gone_m - from_m);
                let left_m = ((line_m - high_m) * sign).max(0.0) * sign;
                by_m.push((gone_m, left_m));
                if left_m.abs() < LEAST_M {
                    break;
                }
            }
        }
        if by_m.iter().all(|(_, by_m)| by_m.abs() < LEAST_M) {
            return;
        }
        let stays: BTreeSet<usize> = course.iter().chain(lead).map(|leg| leg.way).collect();
        self.move_by(course, &by_m, &stays, joined);
    }

    /// Has the middle of a crossing of streets on a deck lie level as far as they lie over each
    /// other, or one that goes down from it is a step beside the others.
    fn level_corner(&mut self, leave: &[(Course, Plan)], joined: &Joined) {
        let is_freeway = |(course, _): &(Course, Plan)| {
            let way = course.first().and_then(|leg| self.ways.get(leg.way));
            way.is_none_or(|way| way.kind == RoadKind::Motorway)
        };
        if leave.len() < 3 || leave.iter().all(is_freeway) {
            return;
        }
        let widths = leave.iter().filter_map(|(course, _)| course.first());
        let widths = widths.filter_map(|leg| self.ways.get(leg.way));
        let wide_m = widths.map(|way| f64::from(way.width_m)).fold(0.0, f64::max);
        let steps = ((wide_m * 0.5 + CORNER_M) / EVERY_M).ceil() as usize;
        for (course, _) in leave {
            let heights = (0..=steps).filter_map(|step| {
                let gone_m = step as f64 * EVERY_M;
                Some((gone_m, self.place_on(course, gone_m)?.1))
            });
            let heights: Vec<(f64, f64)> = heights.collect();
            let Some((_, middle_m)) = heights.first().copied() else {
                continue;
            };
            let by_m: Vec<(f64, f64)> = (heights.iter())
                .map(|(gone_m, high_m)| (*gone_m, middle_m - high_m))
                .collect();
            if by_m.iter().any(|(_, by_m)| by_m.abs() > CORNER_LEAST_M) {
                self.move_by(course, &by_m, &BTreeSet::new(), joined);
            }
        }
    }

    /// Moves a course up or down by so much at each of some places along it, in metres, [`EVERY_M`]
    /// apart from its beginning on, and has it go over to its own height after the last.
    fn move_by(
        &mut self,
        course: &Course,
        by_m: &[(f64, f64)],
        stays: &BTreeSet<usize>,
        joined: &Joined,
    ) {
        let Some((until_m, last_m)) = by_m.last().copied() else {
            return;
        };
        let moves_m = |gone_m: f64| {
            if gone_m >= until_m {
                return Away::new(last_m, gone_m - until_m).left_m(0.0);
            }
            let place = (gone_m / EVERY_M).max(0.0);
            let (number, share) = (place.floor() as usize, place.fract());
            let at = |number: usize| by_m.get(number).map_or(last_m, |(_, by_m)| *by_m);
            at(number) + (at(number + 1) - at(number)) * share
        };
        // What meets it on the way goes with it, and so does what goes on where it ends.
        let mut reached: BTreeMap<Meeting, Away> = BTreeMap::new();
        let mut gone_m = 0.0;
        for leg in course {
            let Some(way) = self.ways.get(leg.way) else {
                return;
            };
            let (low_m, high_m) = (leg.from_m.min(leg.to_m), leg.from_m.max(leg.to_m));
            for (at, at_m) in way.points.iter().zip(self.alongs(way)) {
                let on_m = gone_m + (at_m - leg.from_m).abs();
                let is_on = at_m > low_m - 0.01 && at_m < high_m + 0.01;
                if is_on && on_m > 0.01 && joined.contains_key(&meeting(*at)) {
                    let away = if on_m >= until_m {
                        Away::new(last_m, on_m - until_m)
                    } else {
                        Away::new(moves_m(on_m), 0.0)
                    };
                    reached.insert(meeting(*at), away);
                }
            }
            gone_m += high_m - low_m;
        }
        let mut stays = stays.clone();
        stays.extend(course.iter().map(|leg| leg.way));
        let others = self.moved_with(reached, &stays, joined);
        let mut moved: Vec<(usize, Way)> = others;
        let mut gone_m = 0.0;
        for leg in course {
            let (low_m, high_m) = (leg.from_m.min(leg.to_m), leg.from_m.max(leg.to_m));
            if let Some(way) = self.ways.get(leg.way) {
                let way = self.moved(way, &self.alongs(way), |_, _, at_m| {
                    if at_m < low_m - 1e-6 || at_m > high_m + 1e-6 {
                        return 0.0;
                    }
                    moves_m(gone_m + (at_m - leg.from_m).abs())
                });
                moved.push((leg.way, way));
            }
            gone_m += high_m - low_m;
        }
        for (index, way) in moved {
            if let Some(old) = self.ways.get_mut(index) {
                *old = way;
            }
        }
    }

    /// The ways that go up or down with places that do, but for those that `stays` names.
    fn moved_with(
        &self,
        mut reached: BTreeMap<Meeting, Away>,
        stays: &BTreeSet<usize>,
        joined: &Joined,
    ) -> Vec<(usize, Way)> {
        let mut moves: BTreeMap<usize, Vec<(f64, Away)>> = BTreeMap::new();
        let mut open: Vec<Meeting> = reached.keys().copied().collect();
        while let Some(at) = open.pop() {
            let Some(from) = reached.get(&at).copied() else {
                continue;
            };
            for index in joined.get(&at).into_iter().flatten() {
                let Some(way) = self.ways.get(*index).filter(|_| !stays.contains(index)) else {
                    continue;
                };
                let alongs = self.alongs(way);
                let number = way.points.iter().position(|point| meeting(*point) == at);
                let Some(at_m) = number.and_then(|number| alongs.get(number)).copied() else {
                    continue;
                };
                let known = moves.entry(*index).or_default();
                known.push((at_m, from));
                for (point, next_m) in way.points.iter().zip(&alongs) {
                    let next = Away::new(from.by_m, from.away_m + (next_m - at_m).abs());
                    let point = meeting(*point);
                    let is_nearer = reached
                        .get(&point)
                        .is_none_or(|known| next.away_m < known.away_m - 0.01);
                    if next.is_within_reach() && is_nearer && joined.contains_key(&point) {
                        reached.insert(point, next);
                        open.push(point);
                    }
                }
            }
        }
        moves
            .into_iter()
            .filter_map(|(index, moves)| {
                let way = self.ways.get(index)?;
                // Of a place that was reached from several sides the nearest counts.
                let by_m = |at_m: f64| {
                    let nearest = moves.iter().min_by(|a, b| {
                        let away_m = |it: &(f64, Away)| it.1.away_m + (it.0 - at_m).abs();
                        away_m(a).total_cmp(&away_m(b))
                    });
                    nearest.map_or(0.0, |(from_m, away)| away.left_m((from_m - at_m).abs()))
                };
                Some((
                    index,
                    self.moved(way, &self.alongs(way), |_, _, at_m| by_m(at_m)),
                ))
            })
            .collect()
    }
}

/// How far a place is from where roads stopped lying over each other, and how much higher the one
/// went there than by the map, both in metres.
#[derive(Debug, Clone, Copy)]
struct Away {
    by_m: f64,
    away_m: f64,
}

impl Away {
    fn new(by_m: f64, away_m: f64) -> Self {
        Self { by_m, away_m }
    }

    /// Over how many metres it goes over to its own height.
    fn over_m(self) -> f64 {
        (1.5 * self.by_m.abs() / GOES_OVER).max(GOES_OVER_LEAST_M)
    }

    fn is_within_reach(self) -> bool {
        self.away_m < self.over_m()
    }

    /// How much higher a place is that is so many metres farther, in metres.
    fn left_m(self, farther_m: f64) -> f64 {
        let left = (1.0 - (self.away_m + farther_m) / self.over_m()).clamp(0.0, 1.0);
        self.by_m * left * left * (3.0 - 2.0 * left)
    }
}

#[cfg(test)]
mod tests {
    use crate::built::clearance::tests::{city_of, height_at};

    #[test]
    fn a_road_that_leaves_a_bridge_stays_up_while_it_lies_over_it() {
        // One goes over the cutting, which is 10 m deep, and another leaves it there and goes
        // down into it.
        let found = city_of(&[
            ((60.0, 0.0), (-100.0, 0.0), &[(0.0, 1.0)]),
            ((60.0, 0.0), (-100.0, -25.0), &[]),
        ]);
        for along_m in [20.0, 45.0, 60.0] {
            let (one, other) = (height_at(&found[0], along_m), height_at(&found[1], along_m));
            assert!(
                (one - other).abs() < 0.3,
                "{one} and {other} at {along_m} m"
            );
        }
        // A good way on it is where the ground is.
        assert!((height_at(&found[1], 161.0) - 30.0).abs() < 0.1);
    }
}
