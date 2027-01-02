//! Fences, hedges and walls between gardens, which the source does not have.
//!
//! Between two houses that stand near each other one runs half way between their walls, along
//! their street or square to it. It ends where the garden of a third begins, and where the front
//! of either house is: gardens toward the street are open. A small building by a house is its
//! garage, and has no garden of its own.

use super::barriers::{Near, stepped, unbroken};
use super::platforms::Plan;
use super::{City, Position, Sited, cells, chance, inside, seed_of, to_stretch};
use ow_built::{BarrierKind, RoadKind};

/// Up to how much ground a building covers it is a house that has a garden, and from how much
/// on it is more than a shed, in square metres.
const HOUSE_M2: f64 = 450.0;
const LEAST_M2: f64 = 45.0;
/// How far the middles of two houses are apart at most to be neighbours, in metres.
const NEIGHBOURS_M: f64 = 46.0;
/// How much of the sides of two houses are next to each other at the least, in metres.
const SHARED_M: f64 = 2.0;
/// How far a garden reaches from the walls where no other begins, in metres.
const ALONE_M: f64 = 5.0;
/// Up to how much ground a building covers it may be the garage of a house, in square metres,
/// and how far apart the middles of the two are then at most, in metres.
const GARAGE_M2: f64 = 80.0;
const GARAGE_WITHIN_M: f64 = 24.0;
/// The least room between two houses for something to stand there, in metres.
const ROOM_M: f64 = 1.6;
/// How far from a wall it ends, in metres.
const FROM_WALLS_M: f64 = 0.35;
/// How far behind the front of a house it begins, in metres.
const BEHIND_FRONT_M: f64 = 1.5;
/// How far a house may be from its street, in metres.
const STREET_WITHIN_M: f64 = 45.0;
/// How far from the middle between two houses a pool may begin and be in the way, in metres.
const WATERS_WITHIN_M: f64 = 60.0;
/// How far it keeps from the edge of a street, a path and any other road, in metres.
const FROM_STREETS_M: f64 = 5.4;
const FROM_PATHS_M: f64 = 1.0;
const FROM_ROADS_M: f64 = 0.8;
/// How finely the line is looked along for what is in the way, and the shortest piece that is
/// kept, in metres.
const LOOK_M: f64 = 0.5;
const SHORTEST_M: f64 = 3.0;
/// How many of all neighbours have something between them, and what: up to which draw it is a
/// fence and up to which a hedge. The others have a wall.
const HAVE_ONE: f64 = 0.88;
const FENCES: f64 = 0.62;
const HEDGES: f64 = 0.8;
/// How high fences, hedges and walls between gardens are, in metres.
const FENCE_M: f32 = 1.8;
const HEDGE_M: f32 = 1.7;
const WALL_M: f32 = 1.6;

/// A house on the plan.
struct House {
    index: usize,
    middle: Plan,
    corners: Vec<Plan>,
    has_garden: bool,
}

/// The street before a house: the ends of its nearest stretch, half how wide that is, and how
/// far the front of the house is from its edge, in metres.
type Street = (Plan, Plan, f64, f64);

/// A line across the plan: where it is one way, and from where to where it reaches the other, in
/// metres.
type Line = (f64, (f64, f64));

/// How the plan is turned to look at a house from its street: where along the street is, and
/// where away from it is.
#[derive(Clone, Copy)]
struct Turned {
    along: Plan,
    away: Plan,
}

/// The ground a house covers, turned: from where to where along the street and away from it, in
/// metres.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Covers {
    along: (f64, f64),
    away: (f64, f64),
}

fn dot(a: Plan, b: Plan) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

/// How much of two stretches is in both, in metres. Below zero, how far they are apart.
fn shared_m(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.1.min(b.1) - a.0.max(b.0)
}

impl Turned {
    /// Turned to a street, with a house on the side of it that is away.
    fn to(street: &Street, house: Plan) -> Option<Self> {
        let (a, b) = (street.0, street.1);
        let to = (b.0 - a.0, b.1 - a.1);
        let far_m = dot(to, to).sqrt();
        if far_m < 0.1 {
            return None;
        }
        let along = (to.0 / far_m, to.1 / far_m);
        let away = (-along.1, along.0);
        let is_other = dot((house.0 - a.0, house.1 - a.1), away) < 0.0;
        let away = if is_other { (along.1, -along.0) } else { away };
        Some(Self { along, away })
    }

    fn covers(&self, corners: &[Plan]) -> Covers {
        let reach = |way: Plan| {
            corners.iter().map(|at| dot(*at, way)).fold(
                (f64::INFINITY, f64::NEG_INFINITY),
                |reach: (f64, f64), at_m| (reach.0.min(at_m), reach.1.max(at_m)),
            )
        };
        Covers {
            along: reach(self.along),
            away: reach(self.away),
        }
    }

    fn back(&self, at: Plan) -> Plan {
        (
            self.along.0 * at.0 + self.away.0 * at.1,
            self.along.1 * at.0 + self.away.1 * at.1,
        )
    }
}

impl Covers {
    /// The same with the two ways in each other's place.
    fn swapped(self) -> Self {
        Self {
            along: self.away,
            away: self.along,
        }
    }

    /// Where half way to another beside this one is, if it is beside it, in metres along the
    /// street.
    fn half_way(&self, other: &Self) -> Option<f64> {
        (shared_m(self.away, other.away) > SHARED_M && shared_m(self.along, other.along) < -ROOM_M)
            .then(|| {
                if self.along.0 < other.along.0 {
                    f64::midpoint(self.along.1, other.along.0)
                } else {
                    f64::midpoint(self.along.0, other.along.1)
                }
            })
    }

    /// From where to where the garden of this one reaches away from the street: half way to
    /// the nearest before and behind it, or where there is none, so far from its walls.
    fn garden(&self, others: &[Self]) -> (f64, f64) {
        let turned = self.swapped();
        let mut reach = (self.away.0 - ALONE_M, self.away.1 + ALONE_M);
        let mut found = (false, false);
        for half_m in others
            .iter()
            .filter_map(|other| turned.half_way(&other.swapped()))
        {
            if half_m < self.away.0 {
                reach.0 = if found.0 { reach.0.max(half_m) } else { half_m };
                found.0 = true;
            } else {
                reach.1 = if found.1 { reach.1.min(half_m) } else { half_m };
                found.1 = true;
            }
        }
        reach
    }

    /// Whether one of the others stands between this one and another beside it.
    fn is_parted(&self, other: &Self, others: &[Self]) -> bool {
        let gap = (
            self.along.1.min(other.along.1),
            self.along.0.max(other.along.0),
        );
        let both = (self.away.0.max(other.away.0), self.away.1.min(other.away.1));
        others.iter().any(|third| {
            let middle_m = f64::midpoint(third.along.0, third.along.1);
            middle_m > gap.0 && middle_m < gap.1 && shared_m(third.away, both) > 0.0
        })
    }

    /// The line between the gardens of this one and another beside it: where along the street
    /// it is, and from where to where away from it.
    ///
    /// Beside each other it goes on as far as the longer of the two gardens. Before and behind
    /// each other, which is this with the ways `swapped`, only as far as both go.
    fn line_to(&self, other: &Self, others: &[Self], as_far_as_both: bool) -> Option<Line> {
        let half_m = self.half_way(other)?;
        if self.is_parted(other, others) {
            return None;
        }
        let (a, b) = (self.garden(others), other.garden(others));
        let reach = if as_far_as_both {
            (a.0.max(b.0), a.1.min(b.1))
        } else {
            (a.0.min(b.0), a.1.max(b.1))
        };
        (reach.1 - reach.0 >= SHORTEST_M).then_some((half_m, reach))
    }
}

impl City<'_> {
    /// Puts up what stands between the gardens of houses. Call once the buildings, the roads and
    /// the pools are in.
    pub(super) fn add_garden_fences(&mut self, near: &Near) {
        let mut found = Vec::new();
        for index in 0..self.buildings.len() {
            let Some(house) = self.house(index, near).filter(|house| house.has_garden) else {
                continue;
            };
            let neighbours = self.neighbours_of(&house, near);
            let is_before = |other: &&House| other.index > index && other.has_garden;
            if !neighbours.iter().any(|other| is_before(&other)) {
                continue;
            }
            let Some(street) = self.street_of(&house, near) else {
                continue;
            };
            for other in neighbours.iter().filter(is_before) {
                found.extend(self.between(&house, &neighbours, &street, other, near));
            }
        }
        self.summary.garden_fences = found.len();
        for (kind, high_m, line) in found {
            self.put_up(kind, high_m, &line);
        }
    }

    fn house(&self, index: usize, near: &Near) -> Option<House> {
        let sited = self.buildings.get(index)?;
        (sited.area_m2 >= LEAST_M2 && !self.is_garage(sited, near)).then(|| House {
            index,
            middle: self.metric.metres(sited.centre),
            corners: sited
                .building
                .footprint
                .iter()
                .map(|at| self.metric.metres((at.longitude_deg, at.latitude_deg)))
                .collect(),
            has_garden: sited.area_m2 <= HOUSE_M2,
        })
    }

    /// Whether a building is small and by a larger one, as a garage is.
    fn is_garage(&self, sited: &Sited, near: &Near) -> bool {
        let middle = self.metric.metres(sited.centre);
        sited.area_m2 <= GARAGE_M2
            && cells(&self.around(middle, GARAGE_WITHIN_M))
                .filter_map(|cell| near.buildings.get(&cell))
                .flatten()
                .filter_map(|other| self.buildings.get(*other))
                .any(|other| {
                    other.area_m2 > GARAGE_M2
                        && self.metric.distance_m(other.centre, sited.centre) < GARAGE_WITHIN_M
                })
    }

    /// Two corners of a square that reaches so many metres from a place.
    fn around(&self, at: Plan, within_m: f64) -> [Position; 2] {
        [
            self.metric.position((at.0 - within_m, at.1 - within_m)),
            self.metric.position((at.0 + within_m, at.1 + within_m)),
        ]
    }

    fn neighbours_of(&self, house: &House, near: &Near) -> Vec<House> {
        let mut indices: Vec<usize> = cells(&self.around(house.middle, NEIGHBOURS_M))
            .filter_map(|cell| near.buildings.get(&cell))
            .flatten()
            .copied()
            .collect();
        indices.sort_unstable();
        indices.dedup();
        indices
            .into_iter()
            .filter(|other| *other != house.index)
            .filter_map(|other| self.house(other, near))
            .filter(|other| {
                let apart = (
                    other.middle.0 - house.middle.0,
                    other.middle.1 - house.middle.1,
                );
                dot(apart, apart) < NEIGHBOURS_M * NEIGHBOURS_M
            })
            .collect()
    }

    fn street_of(&self, house: &House, near: &Near) -> Option<Street> {
        let stretches = cells(&self.around(house.middle, STREET_WITHIN_M))
            .filter_map(|cell| near.roads.get(&cell))
            .flatten()
            .filter_map(|(way, number)| {
                let way = self.ways.get(*way)?;
                let is_street = matches!(
                    way.kind,
                    RoadKind::Major | RoadKind::Minor | RoadKind::Residential
                );
                let [a, b] = way.points.get(*number..number + 2)? else {
                    return None;
                };
                is_street.then(|| {
                    let ends = (self.metric.metres(*a), self.metric.metres(*b));
                    (ends.0, ends.1, f64::from(way.width_m) * 0.5)
                })
            });
        let (a, b, half_m) = stretches
            .map(|street| (to_stretch(house.middle, street.0, street.1).0, street))
            .filter(|(far_m, _)| *far_m < STREET_WITHIN_M)
            .min_by(|a, b| a.0.total_cmp(&b.0))?
            .1;
        let front_m = house
            .corners
            .iter()
            .map(|corner| to_stretch(*corner, a, b).0)
            .fold(f64::INFINITY, f64::min);
        Some((a, b, half_m, front_m))
    }

    /// What stands between a house and another: its kind, its height in metres and its line.
    fn between(
        &self,
        house: &House,
        neighbours: &[House],
        street: &Street,
        other: &House,
        near: &Near,
    ) -> Vec<(BarrierKind, f32, Vec<Position>)> {
        let draw = |salt: u64| {
            let pair = [house, other].map(|of| seed_of(self.metric.position(of.middle)));
            chance(pair[0] ^ pair[1].rotate_left(17), salt)
        };
        if draw(0x6761_7264) > HAVE_ONE {
            return Vec::new();
        }
        let (Some(their_street), Some(turned)) = (
            self.street_of(other, near),
            Turned::to(street, house.middle),
        ) else {
            return Vec::new();
        };
        let (ours, theirs) = (turned.covers(&house.corners), turned.covers(&other.corners));
        let others: Vec<Covers> = neighbours
            .iter()
            .filter(|third| third.index != other.index)
            .map(|third| turned.covers(&third.corners))
            .collect();
        let ends = if let Some((along_m, (from_m, to_m))) = ours.line_to(&theirs, &others, false) {
            [(along_m, from_m), (along_m, to_m)]
        } else {
            let others: Vec<Covers> = others.into_iter().map(Covers::swapped).collect();
            let line = ours.swapped().line_to(&theirs.swapped(), &others, true);
            let Some((away_m, (from_m, to_m))) = line else {
                return Vec::new();
            };
            [(from_m, away_m), (to_m, away_m)]
        };
        let ends = ends.map(|end| self.metric.position(turned.back(end)));
        let half = house.middle;
        let drawn = draw(0x6b69_6e64);
        let (kind, high_m) = if drawn < FENCES {
            (BarrierKind::Fence, FENCE_M)
        } else if drawn < HEDGES {
            (BarrierKind::Hedge, HEDGE_M)
        } else {
            (BarrierKind::Wall, WALL_M)
        };
        let line = stepped(&self.metric, &ends, LOOK_M);
        let waters: Vec<&Vec<Position>> = self
            .waters
            .iter()
            .filter(|water| {
                water.first().is_some_and(|edge| {
                    let (edge, far_m) = (self.metric.metres(*edge), WATERS_WITHIN_M);
                    (edge.0 - half.0).abs() < far_m && (edge.1 - half.1).abs() < far_m
                })
            })
            .collect();
        unbroken(line, |place| {
            waters.iter().any(|water| inside(water, place))
                || self.is_open_there(place, [street, &their_street], near)
        })
        .into_iter()
        .filter_map(|part| Some(vec![*part.first()?, *part.last()?]))
        .filter(|part| self.length_m(part) >= SHORTEST_M)
        .map(|part| (kind, high_m, part))
        .collect()
    }

    /// Whether nothing is to stand between gardens at a place: before the front of either
    /// house, on a road or by a wall.
    fn is_open_there(&self, place: Position, streets: [&Street; 2], near: &Near) -> bool {
        let here = self.metric.metres(place);
        if !self.within(place)
            || streets
                .iter()
                .any(|(a, b, _, front_m)| to_stretch(here, *a, *b).0 < front_m + BEHIND_FRONT_M)
        {
            return true;
        }
        let mut roads = cells(&self.around(here, FROM_STREETS_M))
            .filter_map(|cell| near.roads.get(&cell))
            .flatten();
        let in_road = roads.any(|&(index, number)| {
            let Some(way) = self.ways.get(index) else {
                return false;
            };
            let clear_m = match way.kind {
                RoadKind::Path => FROM_PATHS_M,
                RoadKind::Major | RoadKind::Minor | RoadKind::Residential => FROM_STREETS_M,
                _ => FROM_ROADS_M,
            };
            self.away_from_m(place, way, number) < f64::from(way.width_m) * 0.5 + clear_m
        });
        in_road
            || near.buildings(place).any(|index| {
                self.buildings.get(index).is_some_and(|sited| {
                    let corners: Vec<Plan> = sited
                        .building
                        .footprint
                        .iter()
                        .map(|at| self.metric.metres((at.longitude_deg, at.latitude_deg)))
                        .collect();
                    let mut sides = corners.iter().zip(corners.iter().cycle().skip(1));
                    inside(&corners, here)
                        || sides.any(|(a, b)| to_stretch(here, *a, *b).0 < FROM_WALLS_M)
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn house(along: (f64, f64), away: (f64, f64)) -> Covers {
        Covers { along, away }
    }

    #[test]
    fn a_line_goes_half_way_between_two_houses_to_the_end_of_the_longer_garden() {
        // Two beside each other, and one behind the first.
        let (a, b) = (
            house((0.0, 10.0), (8.0, 20.0)),
            house((14.0, 24.0), (8.0, 18.0)),
        );
        let behind = house((0.0, 10.0), (40.0, 52.0));
        let (at_m, (from_m, to_m)) = a.line_to(&b, &[behind], false).unwrap();
        assert_eq!((at_m, from_m, to_m), (12.0, 3.0, 30.0));
        // The other way round it is the same line.
        assert_eq!(
            b.line_to(&a, &[behind], false),
            a.line_to(&b, &[behind], false)
        );
        // They are not one behind the other.
        assert_eq!(a.swapped().line_to(&b.swapped(), &[], true), None);
    }

    #[test]
    fn a_line_between_two_back_to_back_is_as_wide_as_both() {
        let (a, behind) = (
            house((0.0, 10.0), (8.0, 20.0)),
            house((4.0, 16.0), (40.0, 52.0)),
        );
        let beside = house((14.0, 24.0), (8.0, 18.0));
        assert_eq!(a.line_to(&behind, &[beside], false), None);
        let others = [beside.swapped()];
        let line = a.swapped().line_to(&behind.swapped(), &others, true);
        assert_eq!(line, Some((30.0, (-1.0, 12.0))));
    }

    #[test]
    fn nothing_goes_between_two_with_a_third_between_them_or_wall_to_wall() {
        let (a, c) = (
            house((0.0, 10.0), (8.0, 20.0)),
            house((28.0, 38.0), (8.0, 20.0)),
        );
        let b = house((14.0, 24.0), (8.0, 20.0));
        assert_eq!(a.line_to(&c, &[b], false), None);
        assert!(a.line_to(&c, &[], false).is_some());
        assert_eq!(
            a.line_to(&house((11.0, 20.0), (8.0, 20.0)), &[], false),
            None
        );
    }

    #[test]
    fn a_house_is_seen_from_its_street_on_either_side_of_it() {
        let street = ((0.0, 0.0), (100.0, 0.0), 4.0, 6.0);
        for side in [1.0, -1.0] {
            let turned = Turned::to(&street, (50.0, 15.0 * side)).unwrap();
            let covers = turned.covers(&[(45.0, 10.0 * side), (55.0, 20.0 * side)]);
            assert_eq!(covers, house((45.0, 55.0), (10.0, 20.0)));
            assert_eq!(turned.back((45.0, 10.0)), (45.0, 10.0 * side));
        }
    }
}
