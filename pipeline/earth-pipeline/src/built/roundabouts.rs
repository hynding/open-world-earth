//! Roundabouts: rings of streets that everybody goes round against the clock.
//!
//! The source does not say which streets make one. Those that close to a small, round ring where
//! at least three others meet it do. Its stretches are made into one road for each way in from
//! one of those to the next, all of one width, and the middle becomes an island with grass and,
//! where there is room, trees.

use super::{City, Position, Way, chance, point};
use crate::region::Planted;
use ow_built::{PavedArea, PavedKind, RoadKind, RoadPoint, Round, Tree};
use std::collections::{BTreeSet, HashMap};
use std::f64::consts::{PI, TAU};

/// The least and the most a ring is long, in metres.
const LONG_M: (f64, f64) = (22.0, 180.0);
/// How many streets it is made of at most.
const PIECES_MOST: usize = 10;
/// How round it is at least: 1 for a circle, about 0.79 for a square block.
const ROUND_LEAST: f64 = 0.88;
/// How far its points are at most nearer to the middle or farther than others, in metres.
const UNEVEN_M: f64 = 3.0;
/// How many streets lead to it at least.
const ARMS_LEAST: usize = 3;
/// How far apart the points are it is drawn through, in metres.
const POINT_EVERY_M: f64 = 2.5;
/// How wide the road round it is, in metres: with a radius below the first number, on
/// residential streets and on others.
const SMALL_BELOW_M: f64 = 6.5;
const WIDE_M: [f32; 3] = [4.6, 5.4, 6.4];
/// How wide the kerb of the island is, and the least radius the island has, in metres.
const KERB_M: f64 = 0.3;
const ISLAND_LEAST_M: f64 = 0.7;
/// How many corners it is laid with.
const ISLAND_CORNERS: u32 = 28;
/// The least radius of an island with a tree, and of one with a ring of them, how far those are
/// from its edge and how far apart, in metres.
const TREE_FROM_M: f64 = 1.8;
const RING_OF_TREES_FROM_M: f64 = 9.0;
const TREES_IN_M: f64 = 3.5;
const TREES_EVERY_M: f64 = 9.0;

/// A place on the plan of the region, in metres.
type Plan = (f64, f64);
/// A place as the ends of streets that meet share it, in ten millionths of a degree.
type Key = (i64, i64);

fn key(at: Position) -> Key {
    ((at.0 * 1.0e7).round() as i64, (at.1 * 1.0e7).round() as i64)
}

/// An island in the middle of a roundabout.
#[derive(Debug, Clone, Copy)]
pub(super) struct Island {
    middle: Plan,
    radius_m: f64,
}

/// A ring of streets, as found.
struct Ring {
    /// The numbers of its streets.
    ways: BTreeSet<usize>,
    middle: Plan,
    radius_m: f64,
    /// Where others meet it, by the angle against the clock from east.
    joints: Vec<(f64, Position)>,
}

/// Whether a street may be part of one.
fn may_be_round(way: &Way) -> bool {
    matches!(
        way.kind,
        RoadKind::Major | RoadKind::Minor | RoadKind::Residential
    ) && !way.on_pier
        && way.bridges.is_empty()
}

impl City<'_> {
    /// Finds the roundabouts among the streets and lays them out. Call when every street is
    /// there and none has been worked on.
    pub(super) fn find_roundabouts(&mut self) {
        let rings = self.rings();
        let gone: BTreeSet<usize> = rings.iter().flat_map(|ring| &ring.ways).copied().collect();
        let mut laid = Vec::new();
        for ring in &rings {
            laid.extend(self.laid_round(ring));
            let wide_m = laid.last().map_or(0.0, |way| f64::from(way.width_m));
            let radius_m = ring.radius_m - wide_m * 0.5 - KERB_M;
            if radius_m >= ISLAND_LEAST_M {
                self.islands.push(Island {
                    middle: ring.middle,
                    radius_m,
                });
            }
        }
        let mut number = 0;
        self.ways.retain(|_| {
            number += 1;
            !gone.contains(&(number - 1))
        });
        self.ways.extend(laid);
        self.summary.roundabouts = rings.len();
    }

    fn rings(&self) -> Vec<Ring> {
        let mut from: HashMap<Key, Vec<(usize, bool)>> = HashMap::new();
        let mut meets: HashMap<Key, BTreeSet<usize>> = HashMap::new();
        let mut long_m = vec![f64::MAX; self.ways.len()];
        for (index, way) in self.ways.iter().enumerate() {
            if !matches!(way.kind, RoadKind::Path | RoadKind::Rail | RoadKind::Runway) {
                for at in &way.points {
                    meets.entry(key(*at)).or_default().insert(index);
                }
            }
            let (Some(first), Some(last)) = (way.points.first(), way.points.last()) else {
                continue;
            };
            let length_m = self.length_m(&way.points);
            if !may_be_round(way) || length_m > LONG_M.1 {
                continue;
            }
            if let Some(long_m) = long_m.get_mut(index) {
                *long_m = length_m;
            }
            from.entry(key(*first)).or_default().push((index, false));
            if !way.one_way {
                from.entry(key(*last)).or_default().push((index, true));
            }
        }
        let mut found: Vec<Ring> = Vec::new();
        let mut known: BTreeSet<Vec<usize>> = BTreeSet::new();
        let mut taken: BTreeSet<usize> = BTreeSet::new();
        for start in 0..self.ways.len() {
            let Some(own_m) = long_m.get(start).copied().filter(|m| *m <= LONG_M.1) else {
                continue;
            };
            let is_one_way = self.ways.get(start).is_some_and(|way| way.one_way);
            for backwards in [false, true] {
                if backwards && is_one_way {
                    continue;
                }
                let mut open = vec![(vec![(start, backwards)], own_m)];
                while let Some((chain, gone_m)) = open.pop() {
                    let (Some(begins), Some(ends)) = (
                        chain.first().and_then(|piece| self.end_of(*piece, false)),
                        chain.last().and_then(|piece| self.end_of(*piece, true)),
                    ) else {
                        continue;
                    };
                    if key(begins) == key(ends) {
                        let mut ways: Vec<usize> = chain.iter().map(|piece| piece.0).collect();
                        ways.sort_unstable();
                        let is_free = ways.iter().all(|way| !taken.contains(way));
                        if gone_m >= LONG_M.0
                            && is_free
                            && !known.contains(&ways)
                            && let Some(ring) = self.ring_of(&chain, gone_m, &meets)
                        {
                            taken.extend(&ring.ways);
                            found.push(ring);
                        }
                        known.insert(ways);
                        continue;
                    }
                    if chain.len() >= PIECES_MOST {
                        continue;
                    }
                    for next in from.get(&key(ends)).into_iter().flatten() {
                        let long_m = long_m.get(next.0).copied().unwrap_or(f64::MAX);
                        // Each ring is begun with the first of its streets.
                        let is_new = next.0 > start && !chain.iter().any(|piece| piece.0 == next.0);
                        if is_new && gone_m + long_m <= LONG_M.1 {
                            let mut longer = chain.clone();
                            longer.push(*next);
                            open.push((longer, gone_m + long_m));
                        }
                    }
                }
            }
        }
        found
    }

    /// Where a street begins, or ends, when it is gone along as told.
    fn end_of(&self, (index, backwards): (usize, bool), at_end: bool) -> Option<Position> {
        let points = &self.ways.get(index)?.points;
        if backwards == at_end {
            points.first().copied()
        } else {
            points.last().copied()
        }
    }

    /// The ring that streets make one after the other, if it is a roundabout.
    fn ring_of(
        &self,
        chain: &[(usize, bool)],
        long_m: f64,
        meets: &HashMap<Key, BTreeSet<usize>>,
    ) -> Option<Ring> {
        let mut line: Vec<Position> = Vec::new();
        for (index, backwards) in chain {
            let points = self.ways.get(*index)?.points.iter().copied();
            let mut points: Vec<Position> = points.collect();
            if *backwards {
                points.reverse();
            }
            line.extend(points.into_iter().skip(usize::from(!line.is_empty())));
        }
        let plan: Vec<Plan> = line.iter().map(|at| self.metric.metres(*at)).collect();
        // More than 0 for a ring that is gone round against the clock.
        let origin = *plan.first()?;
        let (mut twice_m2, mut sum) = (0.0, (0.0, 0.0));
        for pair in plan.windows(2) {
            let [a, b] = pair else { continue };
            let (a, b) = (
                (a.0 - origin.0, a.1 - origin.1),
                (b.0 - origin.0, b.1 - origin.1),
            );
            let cross = a.0 * b.1 - b.0 * a.1;
            twice_m2 += cross;
            sum = (sum.0 + (a.0 + b.0) * cross, sum.1 + (a.1 + b.1) * cross);
        }
        if 2.0 * PI * twice_m2 / (long_m * long_m) < ROUND_LEAST {
            return None;
        }
        let middle = (
            origin.0 + sum.0 / (3.0 * twice_m2),
            origin.1 + sum.1 / (3.0 * twice_m2),
        );
        let ways: BTreeSet<usize> = chain.iter().map(|piece| piece.0).collect();
        let away_m = |at: &Plan| (at.0 - middle.0).hypot(at.1 - middle.1);
        let radius_m = plan.iter().map(away_m).sum::<f64>() / plan.len() as f64;
        if plan
            .iter()
            .any(|at| (away_m(at) - radius_m).abs() > UNEVEN_M.min(radius_m * 0.3))
        {
            return None;
        }
        let mut joints: Vec<(f64, Position)> = Vec::new();
        for (at, place) in plan.iter().zip(&line).skip(1) {
            let met = meets.get(&key(*place));
            if met.is_some_and(|met| met.iter().any(|way| !ways.contains(way))) {
                let angle = (at.1 - middle.1).atan2(at.0 - middle.0).rem_euclid(TAU);
                joints.push((angle, *place));
            }
        }
        joints.sort_by(|a, b| a.0.total_cmp(&b.0));
        (joints.len() >= ARMS_LEAST).then_some(Ring {
            ways,
            middle,
            radius_m,
            joints,
        })
    }

    /// The roads round a ring: one from each place where a street meets it to the next.
    fn laid_round(&self, ring: &Ring) -> Vec<Way> {
        let is_main = ring.ways.iter().any(|way| {
            let way = self.ways.get(*way);
            way.is_some_and(|way| way.kind != RoadKind::Residential)
        });
        let [small, street, main] = WIDE_M;
        let width_m = if ring.radius_m < SMALL_BELOW_M {
            small
        } else if is_main {
            main
        } else {
            street
        };
        let names = ring
            .ways
            .iter()
            .filter_map(|way| self.ways.get(*way)?.name.clone());
        let name = names.min();
        let round = Round {
            center: point(self.metric.position(ring.middle)),
            radius_m: ring.radius_m as f32,
        };
        let joints = ring.joints.iter();
        let after = joints.clone().cycle().skip(1);
        let away_m = |place: Position| {
            let at = self.metric.metres(place);
            (at.0 - ring.middle.0).hypot(at.1 - ring.middle.1)
        };
        joints
            .zip(after)
            .map(|((from_rad, from), (to_rad, to))| {
                let turned = (to_rad - from_rad).rem_euclid(TAU);
                let (near_m, far_m) = (away_m(*from), away_m(*to));
                let pieces = (turned * ring.radius_m / POINT_EVERY_M).ceil().max(1.0) as u32;
                let mut points = vec![*from];
                points.extend((1..pieces).map(|piece| {
                    let share = f64::from(piece) / f64::from(pieces);
                    // As round as it can be with its ends where the streets are.
                    let end_m = near_m + (far_m - near_m) * share;
                    let off = (1.0 - 2.0 * share).abs();
                    let away_m = ring.radius_m + (end_m - ring.radius_m) * off * off;
                    let (sin, cos) = (from_rad + turned * share).sin_cos();
                    self.metric
                        .position((ring.middle.0 + cos * away_m, ring.middle.1 + sin * away_m))
                }));
                points.push(*to);
                Way {
                    kind: RoadKind::Minor,
                    width_m,
                    points,
                    name: name.clone(),
                    on_pier: false,
                    one_way: true,
                    bridges: Vec::new(),
                    trains: ow_built::Trains::None,
                    round: Some(round),
                    steps: false,
                }
            })
            .collect()
    }

    /// Plants the islands: a tree in the middle of the small ones and a ring of palms round it
    /// on the large.
    pub(super) fn plant_islands(&mut self) {
        for island in self.islands.clone() {
            let mut places = Vec::new();
            if island.radius_m >= TREE_FROM_M {
                places.push(island.middle);
            }
            if island.radius_m >= RING_OF_TREES_FROM_M {
                let out_m = island.radius_m - TREES_IN_M;
                let many = (out_m * TAU / TREES_EVERY_M).floor().max(3.0) as u32;
                places.extend((0..many).map(|number| {
                    let (sin, cos) = (f64::from(number) / f64::from(many) * TAU).sin_cos();
                    (island.middle.0 + cos * out_m, island.middle.1 + sin * out_m)
                }));
            }
            for at in places {
                let seed = (at.0 * 10.0) as i64 as u64 ^ ((at.1 * 10.0) as i64 as u64) << 24;
                let place = self.metric.position(at);
                let species = self.species_at(&Planted::Medians, place, chance(seed, 54));
                self.median_trees.push(Tree {
                    point: point(place),
                    base_m: self.ground_m(place) - 0.2,
                    height_m: species.height_m(chance(seed, 52)) as f32,
                    crown_radius_m: species.crown_m(chance(seed, 53)) as f32,
                    species,
                });
            }
        }
    }

    /// Whether a place, in metres, is on an island or within `beside_m` metres of one.
    pub(super) fn is_on_island(&self, at: Plan, beside_m: f64) -> bool {
        self.islands.iter().any(|island| {
            let away_m = (at.0 - island.middle.0).hypot(at.1 - island.middle.1);
            away_m < island.radius_m + beside_m
        })
    }

    /// The islands, each with its middle.
    pub(super) fn laid_islands(&self) -> impl Iterator<Item = (Position, PavedArea)> + '_ {
        self.islands.iter().map(|island| {
            let corner = |number: u32| {
                let (sin, cos) = (f64::from(number) / f64::from(ISLAND_CORNERS) * TAU).sin_cos();
                let place = self.metric.position((
                    island.middle.0 + cos * island.radius_m,
                    island.middle.1 + sin * island.radius_m,
                ));
                RoadPoint {
                    point: point(place),
                    height_m: self.ground_m(place),
                }
            };
            let area = PavedArea {
                kind: PavedKind::Median,
                outline: (0..ISLAND_CORNERS).map(corner).collect(),
            };
            (self.metric.position(island.middle), area)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::sentinel2::Mosaic;
    use ow_geo::GeoRect;

    /// Level ground 40 m up.
    struct Level;

    impl super::super::Heights for Level {
        fn sample(&self, _: f64, _: f64) -> Option<f32> {
            Some(40.0)
        }
    }

    /// The streets and the islands made of a ring of `sides` corners, `radius_m` metres from its
    /// middle, whose streets are gone along against the clock if `against`, with `arms` streets
    /// that lead to it.
    fn made(sides: u32, radius_m: f64, against: bool, arms: u32) -> (Vec<Way>, Vec<Island>) {
        let bounds = GeoRect::from_degrees(-118.52, 34.02, -118.47, 34.07);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Level, &scene);
        let street = |points: Vec<Position>, one_way: bool| Way {
            round: None,
            kind: RoadKind::Residential,
            width_m: 7.5,
            points,
            name: None,
            on_pier: false,
            trains: ow_built::Trains::None,
            one_way,
            bridges: Vec::new(),
            steps: false,
        };
        let metric = &city.metric;
        let corner = |number: u32, away_m: f64| {
            let (sin, cos) = (f64::from(number % sides) / f64::from(sides) * TAU).sin_cos();
            metric.position((cos * away_m, sin * away_m))
        };
        let half = sides / 2;
        let mut ways: Vec<Way> = [(0, half), (half, sides)]
            .map(|(from, to)| {
                let mut line: Vec<Position> =
                    (from..=to).map(|number| corner(number, radius_m)).collect();
                if !against {
                    line.reverse();
                }
                street(line, true)
            })
            .into();
        ways.extend((0..arms).map(|arm| {
            let number = arm * sides / arms;
            street(vec![corner(number, radius_m), corner(number, 90.0)], false)
        }));
        city.ways = ways;
        city.find_roundabouts();
        (city.ways, city.islands)
    }

    #[test]
    fn a_ring_that_streets_lead_to_becomes_a_roundabout_with_an_island() {
        let (ways, islands) = made(16, 20.0, true, 4);
        let round: Vec<&Way> = ways.iter().filter(|way| way.round.is_some()).collect();
        assert_eq!((ways.len(), round.len(), islands.len()), (8, 4, 1));
        assert!((islands[0].radius_m - (20.0 - 2.7 - KERB_M)).abs() < 0.2);
        for (way, next) in round.iter().zip(round.iter().cycle().skip(1)) {
            assert!(way.one_way && way.points.len() > 8, "{}", way.points.len());
            // Each begins where the one before ends.
            assert_eq!(way.points.last(), next.points.first());
            assert!((way.round.unwrap().radius_m - 20.0).abs() < 0.2);
        }
    }

    #[test]
    fn blocks_loops_with_one_way_in_and_rings_gone_round_with_the_clock_are_none() {
        assert_eq!(made(4, 20.0, true, 4).1.len(), 0);
        assert_eq!(made(16, 20.0, true, 1).1.len(), 0);
        assert_eq!(made(16, 20.0, false, 4).1.len(), 0);
        assert_eq!(made(16, 60.0, true, 4).1.len(), 0);
    }
}
