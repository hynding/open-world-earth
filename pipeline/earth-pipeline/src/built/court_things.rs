//! What lies and stands in the courtyards of buildings: slabs, a tree, benches and a flower box.
//!
//! The map has no more of a court than its walls. All of this is our estimate.

use super::{City, chance, inside, point, to_stretch};
use crate::region::Planted;
use ow_built::{FittingKind, OutdoorKind, PavedKind, Standing, Tree};
use std::f64::consts::TAU;

type Plan = (f64, f64);

/// The smallest court that something stands in, in square metres.
const FURNISHED_FROM_M2: f64 = 45.0;
/// How far from the middle of a court the things in it stand, how far they keep from its walls
/// and from the ways in it, and from each other, in metres.
const RINGS_M: [f64; 2] = [2.8, 4.5];
const FROM_WALLS_M: f64 = 1.5;
const FROM_WAYS_M: f64 = 1.9;
const APART_M: f64 = 2.3;
/// The tallest tree that is planted in a court, in metres, and the widest its crown is there.
const TREE_M: (f64, f64) = (7.5, 2.4);
/// A way that begins farther from a court than this does not reach it, in metres.
const WAY_WITHIN_M: f64 = 400.0;

/// What may stand in a court in the place of a flower box, of one bench and of another. A court
/// has one of them less often than the plain thing.
const IN_THE_MIDST: [OutdoorKind; 6] = [
    OutdoorKind::TiledStarFountain,
    OutdoorKind::FountainOfStackedSlate,
    OutdoorKind::WellWithAWheel,
    OutdoorKind::GreatOilJar,
    OutdoorKind::LemonInABluePot,
    OutdoorKind::PlanterInThreeRounds,
];
const TO_SIT_ON: [OutdoorKind; 4] = [
    OutdoorKind::TiledBench,
    OutdoorKind::CafePair,
    OutdoorKind::PairOfRockers,
    OutdoorKind::HangingChairOnAFrame,
];
const BY_A_WAY: [OutdoorKind; 6] = [
    OutdoorKind::IronCandleTree,
    OutdoorKind::FlowerPotsOnStairs,
    OutdoorKind::CalmStoneFace,
    OutdoorKind::WallOfRunningWater,
    OutdoorKind::BallsOfMoss,
    OutdoorKind::TableWithAFlame,
];
/// The share of courts that have one of these.
const RARER: f64 = 0.7;

/// One of the kinds by a draw from 0 to 1, or none past the share of them.
fn one_of(kinds: &[OutdoorKind], drawn: f64) -> Option<FittingKind> {
    let at = (drawn / RARER * kinds.len() as f64) as usize;
    kinds.get(at).map(|kind| FittingKind::Outdoor(*kind))
}

impl City<'_> {
    /// Lays slabs in the courts that are open to the sky, and sets a tree, benches and a flower
    /// box in the larger ones, clear of the ways through them.
    pub(super) fn furnish_courts(&mut self) {
        let ways: Vec<Vec<Plan>> = self
            .ways
            .iter()
            .map(|way| {
                way.points
                    .iter()
                    .map(|at| self.metric.metres(*at))
                    .collect()
            })
            .collect();
        for court in std::mem::take(&mut self.open_to_the_sky) {
            let ring: Vec<Plan> = court.iter().map(|at| self.metric.metres(*at)).collect();
            let middle = super::courts::middle_of(&ring);
            // A school that has painted its court for a game keeps that.
            let has_ground = self.car_parks.iter().any(|lot| {
                inside(&ring, self.metric.metres(lot.middle))
                    || inside(&lot.outline, self.metric.position(middle))
            });
            if has_ground {
                continue;
            }
            self.pave(PavedKind::Courtyard, court);
            if ow_math::polygon::signed_area_m2(&ring).abs() >= FURNISHED_FROM_M2 {
                self.furnish_court(&ring, middle, &ways);
            }
        }
    }

    fn furnish_court(&mut self, ring: &[Plan], middle: Plan, ways: &[Vec<Plan>]) {
        let far_m = |a: Plan, b: Plan| (a.0 - b.0).hypot(a.1 - b.1);
        let close: Vec<&Vec<Plan>> = ways
            .iter()
            .filter(|way| {
                way.first()
                    .is_some_and(|at| far_m(*at, middle) < WAY_WITHIN_M)
            })
            .collect();
        let is_clear = |at: Plan| {
            let walls = ring.iter().zip(ring.iter().cycle().skip(1));
            let mut walls = walls.map(|(a, b)| to_stretch(at, *a, *b).0);
            let mut stretches = close.iter().flat_map(|way| way.windows(2));
            inside(ring, at)
                && walls.all(|off_m| off_m > FROM_WALLS_M)
                && stretches.all(|pair| to_stretch(at, pair[0], pair[1]).0 > FROM_WAYS_M)
        };
        let seed = (middle.0 * 10.0) as i64 as u64 ^ ((middle.1 * 10.0) as i64 as u64) << 24;
        let turn = chance(seed, 61) * TAU;
        let mut stands: Vec<Plan> = Vec::new();
        for radius_m in RINGS_M {
            for eighth in 0..8 {
                // From one side to the other, so that they stand all round.
                let (sin, cos) = (turn + f64::from(eighth * 3) * TAU / 8.0).sin_cos();
                let at = (middle.0 + cos * radius_m, middle.1 + sin * radius_m);
                if is_clear(at) && stands.iter().all(|other| far_m(*other, at) > APART_M) {
                    stands.push(at);
                }
            }
        }
        for (number, at) in stands.into_iter().take(4).enumerate() {
            let place = self.metric.position(at);
            let base_m = self.ground_m(place);
            let kind = match number {
                0 => {
                    let species = self.species_at(&Planted::Medians, place, chance(seed, 54));
                    self.median_trees.push(Tree {
                        point: point(place),
                        base_m: base_m - 0.2,
                        height_m: species.height_m(chance(seed, 52)).min(TREE_M.0) as f32,
                        crown_radius_m: species.crown_m(chance(seed, 53)).min(TREE_M.1) as f32,
                        species,
                    });
                    continue;
                }
                2 => one_of(&IN_THE_MIDST, chance(seed, 55)).unwrap_or(FittingKind::Planter),
                1 => one_of(&TO_SIT_ON, chance(seed, 56)).unwrap_or(FittingKind::Bench),
                _ => one_of(&BY_A_WAY, chance(seed, 57)).unwrap_or(FittingKind::Bench),
            };
            self.standing.push(Standing {
                kind,
                point: point(place),
                base_m,
                // It looks to the middle.
                heading_rad: Some((middle.0 - at.0).atan2(middle.1 - at.1)),
            });
            self.summary.standing += 1;
        }
    }
}
