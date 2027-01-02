//! Streets for people on foot, as wide as they are.
//!
//! The source has the line of such a street and not its width, and a path as narrow as others
//! left the ground between the shops bare. Here it is laid from wall to wall, and stays
//! narrow where it crosses a road for cars.

use super::yards::from_side_m;
use super::{City, Way, chance, point};
use ow_built::{FittingKind, OutdoorKind, RoadKind, Standing, Tree, TreeSpecies};

/// How far apart a line is looked at, in metres.
const STEP_M: f64 = 3.0;
/// How far to either side a wall is looked for, and what is kept free before it, in metres.
const WALL_WITHIN_M: f64 = 24.0;
const BEFORE_WALL_M: f64 = 0.3;
/// How far it reaches to either side where there is no wall, in metres.
const OPEN_M: f64 = 3.0;
/// How far beyond the edge of a road for cars it begins, in metres.
const FROM_ROADS_M: f64 = 3.0;
/// A stretch shorter than this, in metres, stays narrow.
const SHORTEST_M: f64 = 9.0;
/// The share of the places along a stretch where the walls may be nearer than its edge, for
/// a stall or a porch that juts out.
const JUTS: f64 = 0.4;
/// The least share of the places along a side that must have a wall, for it to be a street
/// between walls there.
const WALLED: f64 = 0.4;

/// How wide the strip in the middle is, which people walk on, and how wide those beside it
/// are, in metres. open-world tells them apart by this.
const WALK_M: f64 = 3.3;
const STRIP_M: f64 = 2.8;
/// How far apart the middles of those are, in metres. They lie over one another a little, so
/// that no ground shows between them.
const STRIP_EVERY_M: f64 = 2.68;
/// A gap at the wall narrower than this, in metres, is left.
const GAP_M: f64 = 0.4;
/// How far beyond a line walls and roads are looked at, in metres.
const NEAR_M: f64 = 60.0;
/// The share of a line that must be laid already for it to be the same street again.
const MOSTLY: f64 = 0.7;
/// A street wider than this, in metres, has trees and benches along it.
const PLANTED_FROM_M: f64 = 14.0;
/// How far each is from the next in its row, and how far from walls they keep, in metres.
const HALF_APART_M: f64 = 9.0;
const FROM_WALLS_M: f64 = 2.8;
/// How far from the middle of the street stalls reach, with room for the crown of a tree, in
/// metres.
const BEYOND_STALLS_M: f64 = 5.6;
/// The share of the trees there that are palms.
const PALM_SHARE: f64 = 0.35;

/// The share of the places between the trees that have a bench, and what is at the others.
const BENCH_SHARE: f64 = 0.35;
const BETWEEN_TREES: [OutdoorKind; 51] = [
    OutdoorKind::FruitCart,
    OutdoorKind::FruitStand,
    OutdoorKind::PottedOlive,
    OutdoorKind::SouvenirCart,
    OutdoorKind::CutFlowerStall,
    OutdoorKind::CurvedBench,
    OutdoorKind::OneManBand,
    OutdoorKind::PretzelCart,
    OutdoorKind::HoneyStand,
    OutdoorKind::HangingBaskets,
    OutdoorKind::HatCart,
    OutdoorKind::GlobeStreetLamp,
    OutdoorKind::SortingBins,
    OutdoorKind::ChalkDrawing,
    OutdoorKind::CoffeeCart,
    OutdoorKind::VegetableStand,
    OutdoorKind::PottedPalm,
    OutdoorKind::BookCart,
    OutdoorKind::BreadStand,
    OutdoorKind::StreetPiano,
    OutdoorKind::BucketDrums,
    OutdoorKind::IceCreamCart,
    OutdoorKind::PumpkinPile,
    OutdoorKind::WayPillar,
    OutdoorKind::PaintersStand,
    OutdoorKind::MarketCanopy,
    OutdoorKind::PottedOrangeTree,
    OutdoorKind::MagiciansTable,
    OutdoorKind::JuiceCart,
    OutdoorKind::EggStand,
    OutdoorKind::ChargingBench,
    OutdoorKind::PlantStall,
    OutdoorKind::PhotoBooth,
    OutdoorKind::CubeSculpture,
    OutdoorKind::PhotoLightAndBackdrop,
    OutdoorKind::CottonCandyCart,
    OutdoorKind::SpunSugarCart,
    OutdoorKind::BougainvilleaPot,
    OutdoorKind::ShirtStand,
    OutdoorKind::MarketScale,
    OutdoorKind::WaterRefillPost,
    OutdoorKind::ChalkDrawing,
    OutdoorKind::TacoStand,
    OutdoorKind::BusBench,
    OutdoorKind::IronBench,
    OutdoorKind::LemonadeStand,
    OutdoorKind::PartyStage,
    OutdoorKind::Pedicab,
    OutdoorKind::ScatteredLitter,
    OutdoorKind::SteelFlower,
    OutdoorKind::PlanterBarrier,
];

/// A place in metres.
type Metres = (f64, f64);
/// A line in metres and how wide a thing is along it, in metres.
type Laid = (Vec<Metres>, f64);

/// How far from `at` along the unit direction `way` the nearest of `walls` is met, in metres.
fn wall_m(at: Metres, way: Metres, walls: &[(Metres, Metres)]) -> Option<f64> {
    walls
        .iter()
        .filter_map(|(a, b)| {
            let side = (b.0 - a.0, b.1 - a.1);
            let to = (a.0 - at.0, a.1 - at.1);
            let across = way.0 * side.1 - way.1 * side.0;
            if across.abs() < 1e-9 {
                return None;
            }
            let far = (to.0 * side.1 - to.1 * side.0) / across;
            let along = (to.0 * way.1 - to.1 * way.0) / across;
            (far >= 0.0 && (0.0..=1.0).contains(&along)).then_some(far)
        })
        .min_by(f64::total_cmp)
}

/// The value so far up in the sorted values, as a share of them.
fn quantile(mut values: Vec<f64>, share: f64) -> f64 {
    values.sort_by(f64::total_cmp);
    let at = (values.len() as f64 * share) as usize;
    values.get(at).copied().unwrap_or(0.0)
}

/// The points every so far along a line, both ends among them, and the unit direction there.
fn every_step(line: &[Metres]) -> Vec<(Metres, Metres)> {
    let mut points = Vec::new();
    let mut way = (1.0, 0.0);
    for pair in line.windows(2) {
        let [a, b] = pair else { continue };
        let long = (b.0 - a.0).hypot(b.1 - a.1);
        if long < 1e-6 {
            continue;
        }
        way = ((b.0 - a.0) / long, (b.1 - a.1) / long);
        let steps = (long / STEP_M).ceil().max(1.0);
        for step in 0..steps as u32 {
            let on = f64::from(step) / steps * long;
            points.push(((a.0 + way.0 * on, a.1 + way.1 * on), way));
        }
    }
    points.extend(line.last().map(|end| (*end, way)));
    points
}

/// One stretch: its line, in metres, and its width in metres where it is laid wide.
type Stretch = (Vec<Metres>, Option<f64>);

/// Cuts a line into its wide and its narrow stretches. `on_road` says whether a place is on
/// or beside a road for cars.
fn stretches(
    line: &[Metres],
    walls: &[(Metres, Metres)],
    on_road: impl Fn(Metres) -> bool,
) -> Vec<Stretch> {
    let points = every_step(line);
    let mut cut: Vec<(bool, Vec<(Metres, Metres)>)> = Vec::new();
    for point in points {
        let is_wide = !on_road(point.0);
        match cut.last_mut() {
            Some((was_wide, run)) if *was_wide == is_wide => run.push(point),
            _ => cut.push((is_wide, vec![point])),
        }
    }
    let mut found: Vec<Stretch> = Vec::new();
    for (is_wide, run) in cut {
        let long_m = run.len().saturating_sub(1) as f64 * STEP_M;
        let middle: Vec<Metres> = run.iter().map(|(at, _)| *at).collect();
        if !is_wide || long_m < SHORTEST_M {
            // With the narrow one before it, if there is one.
            match found.last_mut() {
                Some((line, None)) => line.extend(middle),
                _ => found.push((middle, None)),
            }
            continue;
        }
        let reaches = |sign: f64| {
            let met: Vec<f64> = run
                .iter()
                .filter_map(|(at, way)| wall_m(*at, (way.1 * sign, -way.0 * sign), walls))
                .filter(|far_m| *far_m < WALL_WITHIN_M)
                .collect();
            // Gaps between the houses do not count, unless there is little else.
            if (met.len() as f64) < run.len() as f64 * WALLED {
                return OPEN_M;
            }
            (quantile(met, JUTS) - BEFORE_WALL_M).max(1.0)
        };
        let (right_m, left_m) = (reaches(1.0), reaches(-1.0));
        let shift_m = (right_m - left_m) * 0.5;
        let laid = run
            .iter()
            .map(|(at, way)| (at.0 + way.1 * shift_m, at.1 - way.0 * shift_m))
            .collect();
        found.push((laid, Some(right_m + left_m)));
    }
    // A narrow stretch goes on to the next one, so that there is no gap.
    for index in 1..found.len() {
        let (before, after) = found.split_at_mut(index);
        if let (Some((line, was)), Some((next, is))) = (before.last_mut(), after.first_mut()) {
            match (was, is) {
                (None, Some(_)) => line.extend(next.first().copied()),
                (Some(_), None) => {
                    if let Some(end) = line.last() {
                        next.insert(0, *end);
                    }
                }
                _ => {}
            }
        }
    }
    found.retain(|(line, _)| line.len() >= 2);
    found
}

/// Cuts what lies beside the middle strip of a wide stretch into strips side by side, so that
/// every one lies on the ground under it. The last may go on under the wall.
fn strips(line: &[Metres], wide_m: f64) -> Vec<Vec<Metres>> {
    let count = ((wide_m - WALK_M) * 0.5 - GAP_M) / STRIP_EVERY_M;
    let count = count.ceil().max(0.0) as u32;
    let ways: Vec<Metres> = (0..line.len())
        .map(|index| {
            let from = line.get(index.saturating_sub(1)).or(line.first());
            let to = line.get(index + 1).or(line.last());
            let (from, to) = from
                .zip(to)
                .map_or_else(Default::default, |(a, b)| (*a, *b));
            let way = (to.0 - from.0, to.1 - from.1);
            let long = way.0.hypot(way.1);
            if long < 1e-6 {
                return (0.0, 0.0);
            }
            (way.0 / long, way.1 / long)
        })
        .collect();
    let places = (0..count).flat_map(|index| [(index, 1.0), (index, -1.0)]);
    places
        .map(|(index, side)| {
            let aside_m = (WALK_M * 0.5 + (f64::from(index) + 0.5) * STRIP_EVERY_M) * side;
            let moved = line.iter().zip(&ways);
            let moved = moved.map(|(at, way)| (at.0 + way.1 * aside_m, at.1 - way.0 * aside_m));
            moved.collect()
        })
        .collect()
}

/// Whether a place is inside the rings that sides of walls make up.
fn is_inside(walls: &[(Metres, Metres)], at: Metres) -> bool {
    let crossed = walls.iter().filter(|(a, b)| {
        (a.1 > at.1) != (b.1 > at.1) && at.0 < a.0 + (at.1 - a.1) / (b.1 - a.1) * (b.0 - a.0)
    });
    crossed.count() % 2 == 1
}

/// What stands along the middle of a wide stretch, on the seams between its strips: the
/// places of trees and of benches, a tree first and then a bench, by turns, each with the
/// compass direction of the middle of the street from there, in radians.
fn rows(line: &[Metres], wide_m: f64) -> Vec<(Metres, bool, f64)> {
    // The first seam beyond where stalls stand on market days, if that is not at the wall, or
    // the one nearest to half way there.
    let seam = |out_m: f64| (out_m - WALK_M * 0.5) / STRIP_EVERY_M;
    let mut seam_m = WALK_M * 0.5 + seam(BEYOND_STALLS_M).ceil() * STRIP_EVERY_M;
    if seam_m > wide_m * 0.5 - FROM_WALLS_M {
        seam_m = WALK_M * 0.5 + seam(wide_m * 0.25).round() * STRIP_EVERY_M;
    }
    let points = every_step(line);
    let every = (HALF_APART_M / STEP_M).round() as usize;
    let mut found = Vec::new();
    for (count, (at, way)) in points.iter().skip(every).step_by(every).enumerate() {
        for (row, side) in [(0, 1.0), (1, -1.0)] {
            let place = (at.0 + way.1 * seam_m * side, at.1 - way.0 * seam_m * side);
            let inward = (-way.1 * side, way.0 * side);
            found.push((place, (count + row) % 2 == 0, inward.0.atan2(inward.1)));
        }
    }
    found
}

/// Whether most of a line lies on what is laid wide already, each a line and its width in
/// metres.
fn is_laid(line: &[Metres], wide: &[Laid]) -> bool {
    let points = every_step(line);
    let on = points.iter().filter(|(at, _)| {
        wide.iter().any(|(line, wide_m)| {
            line.windows(2).any(|pair| match pair {
                [a, b] => from_side_m(*a, *b, *at) < wide_m * 0.5,
                _ => false,
            })
        })
    });
    on.count() as f64 > points.len() as f64 * MOSTLY
}

impl City<'_> {
    /// Lays the streets for people on foot from wall to wall, with trees and
    /// benches along those that are wide enough.
    pub(super) fn widen_malls(&mut self) {
        let malls = std::mem::take(&mut self.malls);
        let length_m = |way: &Way| {
            let pairs = way.points.windows(2);
            let sides = pairs.map(|pair| match pair {
                [a, b] => self.metric.distance_m(*a, *b),
                _ => 0.0,
            });
            sides.sum::<f64>()
        };
        // The longest first: a short one along it is the same street again.
        let mut order: Vec<(f64, usize)> = self
            .ways
            .iter()
            .enumerate()
            .filter(|(_, way)| way.kind == RoadKind::Path && malls.contains(&way.points))
            .map(|(index, way)| (length_m(way), index))
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut again: Vec<usize> = Vec::new();
        let mut laid: Vec<Way> = Vec::new();
        let mut wide: Vec<Laid> = Vec::new();
        let mut stands: Vec<(Metres, bool, f64)> = Vec::new();
        for (_, index) in order {
            let Some(way) = self.ways.get(index) else {
                continue;
            };
            let line: Vec<Metres> = way.points.iter().map(|p| self.metric.metres(*p)).collect();
            if is_laid(&line, &wide) {
                again.push(index);
                continue;
            }
            let (walls, roads) = self.beside(&line);
            let on_road = |at: Metres| {
                roads.iter().any(|(points, half_m)| {
                    points.windows(2).any(|pair| {
                        let [a, b] = pair else { return false };
                        from_side_m(*a, *b, at) < half_m + FROM_ROADS_M
                    })
                })
            };
            // The middle strip goes on from end to end.
            let mut walk: Vec<Metres> = Vec::new();
            for (line, width_m) in stretches(&line, &walls, on_road) {
                walk.extend(&line);
                let Some(wide_m) = width_m else { continue };
                for line in strips(&line, wide_m) {
                    laid.push(Way {
                        round: None,
                        kind: RoadKind::Path,
                        width_m: STRIP_M as f32,
                        points: line.iter().map(|p| self.metric.position(*p)).collect(),
                        name: None,
                        on_pier: false,
                        trains: ow_built::Trains::None,
                        one_way: false,
                        bridges: Vec::new(),
                        steps: false,
                    });
                }
                if wide_m > PLANTED_FROM_M {
                    stands.extend(rows(&line, wide_m).into_iter().filter(|(at, ..)| {
                        let from_wall = |(a, b): &(Metres, Metres)| from_side_m(*a, *b, *at);
                        !is_inside(&walls, *at)
                            && walls.iter().map(from_wall).all(|m| m > FROM_WALLS_M)
                    }));
                }
                wide.push((line, wide_m));
            }
            walk.dedup();
            let walk = walk.iter().map(|p| self.metric.position(*p)).collect();
            if let Some(way) = self.ways.get_mut(index) {
                way.points = walk;
                way.width_m = WALK_M as f32;
            }
        }
        self.summary.malls = wide.len();
        again.sort_unstable();
        for index in again.into_iter().rev() {
            self.ways.remove(index);
        }
        self.ways.append(&mut laid);
        for (at, is_tree, inward_rad) in stands {
            self.furnish(at, is_tree, inward_rad);
        }
    }

    /// Sets a tree, or a bench or something else between the trees, down in a street for people
    /// on foot, whose middle is the way `inward_rad` from there.
    fn furnish(&mut self, at: Metres, is_tree: bool, inward_rad: f64) {
        let place = self.metric.position(at);
        let base_m = self.ground_m(place);
        let seed = (at.0 * 10.0) as i64 as u64 ^ ((at.1 * 10.0) as i64 as u64) << 24;
        if !is_tree {
            let other = (chance(seed, 53) * BETWEEN_TREES.len() as f64) as usize;
            let other = BETWEEN_TREES.get(other);
            let (kind, heading_rad) = match other.filter(|_| chance(seed, 54) > BENCH_SHARE) {
                Some(other) => (FittingKind::Outdoor(*other), Some(inward_rad)),
                None => (FittingKind::Bench, None),
            };
            self.standing.push(Standing {
                kind,
                point: point(place),
                base_m,
                heading_rad,
            });
            self.summary.standing += 1;
            return;
        }
        let (species, height_m, crown_m) = if chance(seed, 51) < PALM_SHARE {
            (TreeSpecies::FanPalm, 11.0 + 5.0 * chance(seed, 52), 1.9)
        } else {
            (TreeSpecies::Jacaranda, 6.0 + 2.5 * chance(seed, 52), 2.3)
        };
        self.mall_trees.push(Tree {
            point: point(place),
            base_m: base_m - 0.2,
            height_m: height_m as f32,
            crown_radius_m: crown_m,
            species,
        });
    }

    /// The walls near a line, and the roads for cars there with half their widths, in
    /// metres.
    fn beside(&self, line: &[Metres]) -> (Vec<(Metres, Metres)>, Vec<Laid>) {
        let start = (f64::INFINITY, f64::INFINITY);
        let low = line.iter().fold(start, |l, p| (l.0.min(p.0), l.1.min(p.1)));
        let start = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        let high = line.iter().fold(start, |h, p| (h.0.max(p.0), h.1.max(p.1)));
        let near = |at: &Metres| {
            let (east, north) = (
                low.0 - NEAR_M..high.0 + NEAR_M,
                low.1 - NEAR_M..high.1 + NEAR_M,
            );
            east.contains(&at.0) && north.contains(&at.1)
        };
        let mut walls = Vec::new();
        for sited in &self.buildings {
            let corners = sited.building.footprint.iter();
            let ring: Vec<Metres> = corners
                .map(|at| self.metric.metres((at.longitude_deg, at.latitude_deg)))
                .collect();
            if ring.iter().any(near) {
                let sides = ring.iter().zip(ring.iter().cycle().skip(1));
                walls.extend(sides.map(|(a, b)| (*a, *b)));
            }
        }
        let mut roads = Vec::new();
        for road in &self.ways {
            if matches!(road.kind, RoadKind::Path | RoadKind::Rail) {
                continue;
            }
            // One that only passes through still has a side near.
            let points: Vec<Metres> = road.points.iter().map(|p| self.metric.metres(*p)).collect();
            if every_step(&points).iter().any(|(at, _)| near(at)) {
                roads.push((points, f64::from(road.width_m) * 0.5));
            }
        }
        (walls, roads)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_street_for_people_goes_from_wall_to_wall_and_is_narrow_on_a_road() {
        // Along the x axis, a wall 8 m to the left, one 4 m to the right, and a road across.
        let walls = [((0.0, 8.0), (100.0, 8.0)), ((0.0, -4.0), (100.0, -4.0))];
        let line = [(0.0, 0.0), (100.0, 0.0)];
        let found = stretches(&line, &walls, |at| (40.0..55.0).contains(&at.0));
        assert_eq!(found.len(), 3, "{found:?}");
        let widths: Vec<bool> = found.iter().map(|(_, width_m)| width_m.is_some()).collect();
        assert_eq!(widths, [true, false, true]);
        let (first, width_m) = &found[0];
        assert!((width_m.unwrap() - 11.4).abs() < 1e-9);
        // Its middle is half way between the walls.
        assert!(
            first.iter().all(|at| (at.1 - 2.0).abs() < 1e-9),
            "{first:?}"
        );
        // The narrow one begins where the wide one ends.
        assert_eq!(found[1].0.first(), first.last());
    }

    #[test]
    fn in_the_open_it_is_a_walk() {
        let found = stretches(&[(0.0, 0.0), (60.0, 0.0)], &[], |_| false);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1, Some(6.0));
    }

    #[test]
    fn a_wide_street_is_laid_in_strips_side_by_side() {
        // Beside the middle one of 3.3 m, two to each side.
        let laid = strips(&[(0.0, 0.0), (10.0, 0.0)], 12.0);
        let across: Vec<f64> = laid.iter().map(|line| line[0].1).collect();
        assert_eq!(across.len(), 4);
        for (at, expected) in across.iter().zip([-2.99, 2.99, -5.67, 5.67]) {
            assert!((at - expected).abs() < 1e-9, "{across:?}");
        }
        assert!(strips(&[(0.0, 0.0), (10.0, 0.0)], 2.0).is_empty());
        // One 12 m wide, or one beside it, is the same street again and one across is not.
        let wide = [(vec![(0.0, 0.0), (100.0, 0.0)], 12.0)];
        assert!(is_laid(&[(10.0, 4.0), (60.0, 5.0)], &wide));
        assert!(!is_laid(&[(50.0, -40.0), (50.0, 40.0)], &wide));
    }

    #[test]
    fn trees_and_benches_stand_by_turns_on_the_seams() {
        let found = rows(&[(0.0, 0.0), (90.0, 0.0)], 21.0);
        // There are seams at 4.33 m, where stalls would stand, and at 7.01 m.
        assert!(
            found
                .iter()
                .all(|(at, ..)| (at.1.abs() - 7.01).abs() < 1e-9)
        );
        let trees = found.iter().filter(|(_, is_tree, _)| *is_tree).count();
        assert_eq!((found.len(), trees), (20, 10), "{found:?}");
        // What looks north is south of the middle.
        assert!((found.iter()).all(|(at, _, inward_rad)| inward_rad.cos() * at.1 < -6.9));
    }

    #[test]
    fn inside_a_ring_of_walls_is_told() {
        let ring = [(0.0, 0.0), (6.0, 0.0), (6.0, 6.0), (0.0, 6.0), (0.0, 0.0)];
        let walls: Vec<(Metres, Metres)> = ring.windows(2).map(|w| (w[0], w[1])).collect();
        assert!(is_inside(&walls, (3.0, 3.0)) && !is_inside(&walls, (9.0, 3.0)));
    }
}
