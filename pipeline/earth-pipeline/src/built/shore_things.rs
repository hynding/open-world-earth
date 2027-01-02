//! What stands on beaches and on the quays of harbours, which the source does not have: cabanas,
//! loungers, parasols and castles on the sand, huts, racks and carts by the path behind it, and
//! cranes, traps and nets by the docks.

use super::harbours::{HARBOUR_AT_OR_BELOW_M, Harbours};
use super::picnics::{InTheWay, Plan, bound};
use super::{City, Position, Row, Shape, area_m2, chance, inside, point, seed_of, shape, text};
use ow_built::{FittingKind, OutdoorKind, PavedKind, Standing};
use std::f64::consts::TAU;

/// How much of a beach there is to each of its things, in square metres, and how many places
/// are tried for each.
const TO_A_THING_M2: f64 = 1_300.0;
const TRIES: u64 = 30;
/// The share of the places tried on the open sand that are taken: there is less than by the
/// path and the water.
const OPEN_SHARE: f64 = 0.35;
/// How far apart things keep that do not belong together, in metres, from the edge of each.
const APART_M: f64 = 2.5;
/// How high over the sea the sand is that stays dry, where castles are built, and where people
/// lie, in metres.
const BY_THE_SEA_M: (f32, f32) = (2.1, 3.0);
const ON_THE_SAND_M: (f32, f32) = (2.4, 5.5);
/// How near a path what stands behind the beach is, in metres, and how far from the edge of it
/// everything is at least.
const BY_A_PATH_M: f64 = 16.0;
const OFF_PATHS_M: f64 = 0.9;
/// How far everything is from the edge of a road and from a wall at least, in metres.
const OFF_ROADS_M: f64 = 3.0;
const OFF_WALLS_M: f64 = 2.5;
/// How much the ground may rise under a thing for each metre, and over what distance it is
/// looked at which way the sea is, in metres.
const STEEPEST: f32 = 0.09;
const SLOPE_OVER_M: f64 = 9.0;
/// How many things there are ashore by each gangway, and how far from it they are, in metres.
const BY_A_GANGWAY: u64 = 4;
const QUAY_TRIES: u64 = 80;
const FROM_A_GANGWAY_M: (f64, f64) = (4.0, 26.0);
/// A dock that is higher than this over the water, in metres, has come ashore there.
const ASHORE_M: f32 = 0.7;

/// How likely a thing is among those of its place.
type Shares = &'static [(f64, OutdoorKind)];

/// By the path behind the beach.
const BY_THE_PATH: Shares = &[
    (0.09, OutdoorKind::BeachBins),
    (0.07, OutdoorKind::FootWash),
    (0.07, OutdoorKind::SurfboardRack),
    (0.06, OutdoorKind::ChangingHut),
    (0.05, OutdoorKind::BeachSnackBar),
    (0.04, OutdoorKind::BeachLockerWall),
    (0.03, OutdoorKind::FirstAidHut),
    (0.05, OutdoorKind::IceCreamCart),
    (0.04, OutdoorKind::CornCart),
    (0.03, OutdoorKind::FruitCart),
    (0.03, OutdoorKind::LemonadeStand),
    (0.03, OutdoorKind::SouvenirCart),
    (0.03, OutdoorKind::HatCart),
    (0.03, OutdoorKind::ShirtStand),
    (0.03, OutdoorKind::WetsuitRail),
    (0.04, OutdoorKind::SandFence),
    (0.05, OutdoorKind::DuneGrass),
    (0.04, OutdoorKind::IcePlant),
    (0.03, OutdoorKind::SurferStatue),
    (0.03, OutdoorKind::BeachWaySign),
    (0.03, OutdoorKind::SagoPalm),
    (0.03, OutdoorKind::ParadiseClump),
    (0.02, OutdoorKind::SpunSugarCart),
    (0.015, OutdoorKind::PhotoBooth),
    (0.02, OutdoorKind::DolphinStatue),
    (0.02, OutdoorKind::BeachTractor),
    (0.02, OutdoorKind::HangingRings),
    (0.02, OutdoorKind::ParallelBars),
    (0.02, OutdoorKind::HighBars),
    (0.01, OutdoorKind::ClimbingRopeFrame),
    (0.02, OutdoorKind::BalanceBeam),
    (0.015, OutdoorKind::SitUpBench),
    (0.015, OutdoorKind::StepPosts),
    (0.01, OutdoorKind::OutdoorRower),
    (0.01, OutdoorKind::StretchPost),
    (0.03, OutdoorKind::BoardsAndAChalkSign),
    (0.025, OutdoorKind::WaterBikeOnItsTrailer),
    (0.02, OutdoorKind::GroundThatSprays),
    (0.02, OutdoorKind::StallOfPaperStars),
    (0.015, OutdoorKind::GiantSurfer),
    (0.02, OutdoorKind::SmallWindmillHole),
    (0.02, OutdoorKind::WallOfPaintedBirds),
];

/// On the dry sand.
const ON_THE_SAND: Shares = &[
    (0.08, OutdoorKind::StrawParasol),
    (0.1, OutdoorKind::LoungerPair),
    (0.05, OutdoorKind::BeachCabana),
    (0.06, OutdoorKind::HoodedBeachChair),
    (0.07, OutdoorKind::LowBeachChair),
    (0.09, OutdoorKind::TowelAndBag),
    (0.05, OutdoorKind::SunShelter),
    (0.04, OutdoorKind::BeachWagon),
    (0.05, OutdoorKind::BeachFireRing),
    (0.05, OutdoorKind::BeanBagBoards),
    (0.04, OutdoorKind::BounceNet),
    (0.04, OutdoorKind::BeachGoal),
    (0.03, OutdoorKind::RingToss),
    (0.11, OutdoorKind::DuneGrass),
    (0.05, OutdoorKind::KiteAndItsBoard),
    (0.04, OutdoorKind::QuadOfTheLifeguards),
    (0.04, OutdoorKind::HutOfDriftwood),
    (0.03, OutdoorKind::FinderOfLostCoins),
];

/// Near the water.
const BY_THE_SEA: Shares = &[
    (0.35, OutdoorKind::SandCastleLarge),
    (0.12, OutdoorKind::SandDolphins),
    (0.15, OutdoorKind::WarningFlags),
    (0.14, OutdoorKind::RescueBoard),
    (0.14, OutdoorKind::LowBeachChair),
    (0.1, OutdoorKind::BounceNet),
    (0.12, OutdoorKind::HeapOfSeaweed),
    (0.1, OutdoorKind::MermaidOfSand),
    (0.04, OutdoorKind::QuadOfTheLifeguards),
];

/// Kinds that are set out in a row, side by side: how many at least and at most.
const IN_A_ROW: [(OutdoorKind, (f64, f64)); 3] = [
    (OutdoorKind::StrawParasol, (2.0, 5.0)),
    (OutdoorKind::LoungerPair, (2.0, 5.0)),
    (OutdoorKind::BeachCabana, (2.0, 4.0)),
];
/// How much room there is between two in a row, in metres.
const ROW_GAP_M: f64 = 1.6;

/// On the quays.
const ON_QUAYS: Shares = &[
    (0.1, OutdoorKind::LobsterTrapStack),
    (0.08, OutdoorKind::KayakRack),
    (0.08, OutdoorKind::DinghyTrailer),
    (0.07, OutdoorKind::BoatOnStands),
    (0.07, OutdoorKind::TicketHut),
    (0.06, OutdoorKind::QuayCrane),
    (0.06, OutdoorKind::BuoyHeap),
    (0.06, OutdoorKind::NetRack),
    (0.05, OutdoorKind::PaddleRack),
    (0.05, OutdoorKind::TideBoard),
    (0.05, OutdoorKind::RopeBarrel),
    (0.04, OutdoorKind::GiantPropeller),
    (0.04, OutdoorKind::ShipAnchor),
    (0.04, OutdoorKind::SailRack),
    (0.03, OutdoorKind::ChainHeap),
    (0.03, OutdoorKind::OysterBaskets),
    (0.03, OutdoorKind::SailingDinghy),
    (0.02, OutdoorKind::SignalMast),
    (0.01, OutdoorKind::HarborLight),
    (0.01, OutdoorKind::HarborBell),
    (0.01, OutdoorKind::FishermanStatue),
    (0.01, OutdoorKind::BoatHoist),
    (0.06, OutdoorKind::RopesAsThickAsArms),
    (0.03, OutdoorKind::MooringHandsHut),
    (0.02, OutdoorKind::CubesOfLiquid),
    (0.02, OutdoorKind::WaterBikeOnItsTrailer),
];

pub(super) fn pick(shares: Shares, share: f64) -> Option<OutdoorKind> {
    let all: f64 = shares.iter().map(|(share, _)| share).sum();
    let mut left = share * all;
    let found = shares.iter().find(|(share, _)| {
        left -= share;
        left < 0.0
    });
    found.or(shares.last()).map(|(_, kind)| *kind)
}

/// How far a thing reaches from its middle, in metres.
pub(super) fn reach_m(kind: FittingKind) -> f64 {
    let (long, deep, _) = kind.size_m();
    long.hypot(deep) * 0.5
}

impl City<'_> {
    /// Puts things on the beaches, from land rows. Call once the buildings, the roads and
    /// everything else that stands about are in.
    pub fn add_beach_things(&mut self, land: &[Row]) {
        for row in land {
            if text(row, "class") != Some("beach") {
                continue;
            }
            let Some(Shape::Areas(areas)) = shape(row) else {
                continue;
            };
            for rings in &areas {
                self.furnish_beach(rings);
            }
        }
    }

    fn furnish_beach(&mut self, rings: &[Vec<Position>]) {
        let Some((outline, first)) = rings.first().and_then(|ring| Some((ring, ring.first()?)))
        else {
            return;
        };
        let corners: Vec<Plan> = outline.iter().map(|at| self.metric.metres(*at)).collect();
        let (east, north) = (bound(&corners, |at| at.0), bound(&corners, |at| at.1));
        let there = self.in_the_way((east, north));
        let mut taken = self.taken_in((east, north));
        let wanted = (area_m2(&self.metric, outline).abs() / TO_A_THING_M2) as u64;
        let seed = seed_of(*first).rotate_left(23);
        let is_sand = |at: Position| {
            inside(outline, at) && !rings.iter().skip(1).any(|hole| inside(hole, at))
        };
        for number in 0..wanted {
            for attempt in 0..TRIES {
                let draw = |salt: u64| chance(seed, (number * TRIES + attempt) * 8 + salt);
                let at = (
                    east.0 + (east.1 - east.0) * draw(1),
                    north.0 + (north.1 - north.0) * draw(2),
                );
                let place = self.metric.position(at);
                if !self.within(place) || !is_sand(place) {
                    continue;
                }
                let height_m = self.ground_m(place);
                let path_m = there.nearest_path_m(at);
                let is_between = |(low, high): (f32, f32)| (low..high).contains(&height_m);
                let shares = if path_m < BY_A_PATH_M {
                    BY_THE_PATH
                } else if is_between(BY_THE_SEA_M) && draw(3) < 0.5 {
                    BY_THE_SEA
                } else if is_between(ON_THE_SAND_M) && draw(7) < OPEN_SHARE {
                    ON_THE_SAND
                } else {
                    continue;
                };
                let Some(kind) = pick(shares, draw(4)) else {
                    continue;
                };
                let Some(to_sea_rad) = self.downhill(at) else {
                    continue;
                };
                let heading_rad = if path_m < BY_A_PATH_M {
                    self.looks_at_a_path(&there, at)
                } else {
                    to_sea_rad + (draw(5) - 0.5) * 0.3
                };
                let row = IN_A_ROW.iter().find(|(of, _)| *of == kind);
                let count = row.map_or(1.0, |(_, (least, most))| {
                    (least + (most + 1.0 - least) * draw(6)).floor()
                });
                let step_m = kind.size_m().0 + ROW_GAP_M;
                // Along the sea, to the right of the way they face.
                let along = (heading_rad.cos(), -heading_rad.sin());
                let before = taken.len();
                for index in 0..count as u32 {
                    let on_m = step_m * f64::from(index);
                    let at = (at.0 + along.0 * on_m, at.1 + along.1 * on_m);
                    let has_room = is_sand(self.metric.position(at))
                        && self.can_stand(&there, taken.iter().take(before), kind, at);
                    if has_room {
                        self.stand(kind, at, heading_rad);
                        taken.push((at, reach_m(FittingKind::Outdoor(kind))));
                    }
                }
                if taken.len() > before {
                    break;
                }
            }
        }
    }

    /// Puts things ashore by the gangways of the docks. Call once the buildings and the roads
    /// are in.
    pub fn add_quay_things(&mut self, harbours: &Harbours) {
        let docks = self.afloat.iter().filter(|it| it.kind == PavedKind::Dock);
        let mut gangways: Vec<(Plan, Plan)> = Vec::new();
        for dock in docks {
            let half = dock.outline.len() / 2;
            let end = |left: usize| {
                let (a, b) = (
                    dock.outline.get(left)?,
                    dock.outline.get(dock.outline.len() - 1 - left)?,
                );
                let (from, to) = (self.metric.metres(a.0), self.metric.metres(b.0));
                let middle = ((from.0 + to.0) * 0.5, (from.1 + to.1) * 0.5);
                Some((middle, a.1))
            };
            for (end, other) in [
                (end(0), end(half.max(1) - 1)),
                (end(half.max(1) - 1), end(0)),
            ] {
                if let (Some((shore, height_m)), Some((sea, _))) = (end, other)
                    && height_m > ASHORE_M
                {
                    gangways.push((shore, sea));
                }
            }
        }
        for (shore, sea) in gangways {
            let (far, seed) = (FROM_A_GANGWAY_M.1, seed_of(self.metric.position(shore)));
            let around = (
                (shore.0 - far, shore.0 + far),
                (shore.1 - far, shore.1 + far),
            );
            let there = self.in_the_way(around);
            let mut taken = self.taken_in(around);
            for number in 0..BY_A_GANGWAY {
                let Some(kind) = pick(ON_QUAYS, chance(seed, number ^ 0x7175_6179)) else {
                    continue;
                };
                for attempt in 0..QUAY_TRIES {
                    let draw = |salt: u64| chance(seed, (number * QUAY_TRIES + attempt) * 8 + salt);
                    let turn = draw(1) * TAU;
                    let (near, far) = FROM_A_GANGWAY_M;
                    let out_m = near + (far - near) * draw(2);
                    let at = (shore.0 + turn.sin() * out_m, shore.1 + turn.cos() * out_m);
                    let is_ashore = self.ground_m(self.metric.position(at)) > HARBOUR_AT_OR_BELOW_M
                        && self.is_ashore(at, reach_m(FittingKind::Outdoor(kind)), harbours);
                    if is_ashore && self.can_stand(&there, taken.iter(), kind, at) {
                        // It looks at the docks.
                        let heading_rad = (sea.0 - at.0).atan2(sea.1 - at.1);
                        self.stand(kind, at, heading_rad);
                        taken.push((at, reach_m(FittingKind::Outdoor(kind))));
                        break;
                    }
                }
            }
        }
    }

    pub(super) fn stand(&mut self, kind: OutdoorKind, at: Plan, heading_rad: f64) {
        let place = self.metric.position(at);
        self.standing.push(Standing {
            kind: FittingKind::Outdoor(kind),
            point: point(place),
            base_m: self.standing_m(place),
            heading_rad: Some(heading_rad),
        });
        self.summary.standing += 1;
        self.summary.set_out += 1;
    }

    /// Whether all round a place there is land: no dock, no boat and no water of a harbour.
    fn is_ashore(&self, at: Plan, reach_m: f64, harbours: &Harbours) -> bool {
        (0..8).all(|turn| {
            let (sin, cos) = (f64::from(turn) * TAU / 8.0).sin_cos();
            let place = (self.metric).position((at.0 + sin * reach_m, at.1 + cos * reach_m));
            let is_on = |dock: &super::harbours::Afloat| {
                let outline: Vec<Position> = dock.outline.iter().map(|(at, _)| *at).collect();
                inside(&outline, place)
            };
            !harbours.holds(place) && !self.afloat.iter().any(is_on)
        })
    }

    /// The compass direction the ground falls in at a place, in radians, unless it is too steep
    /// for anything to stand there.
    fn downhill(&self, at: Plan) -> Option<f64> {
        let rises = |way: Plan| {
            let end = |sign: f64| {
                let out_m = SLOPE_OVER_M * 0.5 * sign;
                self.ground_m((self.metric).position((at.0 + way.0 * out_m, at.1 + way.1 * out_m)))
            };
            (end(1.0) - end(-1.0)) / SLOPE_OVER_M as f32
        };
        let (east, north) = (rises((1.0, 0.0)), rises((0.0, 1.0)));
        (east.hypot(north) < STEEPEST).then(|| f64::from(-east).atan2(f64::from(-north)))
    }

    pub(super) fn can_stand<'a>(
        &self,
        there: &InTheWay,
        mut taken: impl Iterator<Item = &'a (Plan, f64)>,
        kind: OutdoorKind,
        at: Plan,
    ) -> bool {
        let place = self.metric.position(at);
        let reach_m = reach_m(FittingKind::Outdoor(kind));
        self.within(place)
            && self.downhill(at).is_some()
            && taken.all(|(other, theirs_m)| {
                (other.0 - at.0).hypot(other.1 - at.1) > reach_m + theirs_m + APART_M
            })
            && there.is_clear(at, reach_m, (OFF_PATHS_M, OFF_ROADS_M, OFF_WALLS_M))
            && !self.on_pier(place)
            && !self.is_on_a_ground(place)
            && !self.is_on_water(place)
    }
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::{at, square};
    use super::*;
    use crate::sources::sentinel2::Mosaic;
    use crate::sources::usgs::Heights;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    /// Sand that rises from the sea in the south, 4 cm for each metre.
    struct Shore;

    impl Heights for Shore {
        fn sample(&self, latitude_deg: f64, _longitude_deg: f64) -> Option<f32> {
            let north_m = (latitude_deg - at(0.0, -70.0).1) * super::super::METRES_PER_DEGREE;
            Some((north_m * 0.04).max(0.0) as f32)
        }
    }

    #[test]
    fn a_beach_has_things_on_dry_sand_that_keep_off_the_path_and_one_another() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Shore, &scene);
        let mut wkb = vec![1, 2, 0, 0, 0, 2, 0, 0, 0];
        for east_m in [-200.0, 200.0] {
            let end = at(east_m, 60.0);
            wkb.extend(end.0.to_le_bytes());
            wkb.extend(end.1.to_le_bytes());
        }
        let text = |value: &str| Value::Text(value.to_owned());
        city.add_segments(&[vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            ("subtype".to_owned(), text("road")),
            ("class".to_owned(), text("footway")),
        ]]);
        city.add_beach_things(&[square("beach", (0.0, 0.0), 80.0)]);
        let count = city.standing.len();
        assert!((20..120).contains(&count), "{count}");
        let middle = city.metric.metres(at(0.0, 0.0));
        let place = |thing: &Standing| {
            let here = (thing.point.longitude_deg, thing.point.latitude_deg);
            let here = city.metric.metres(here);
            (here.0 - middle.0, here.1 - middle.1)
        };
        for thing in &city.standing {
            let here = place(thing);
            assert!(thing.base_m >= BY_THE_SEA_M.0, "{thing:?}");
            assert!((here.1 - 60.0).abs() > OFF_PATHS_M, "{thing:?}");
            if here.1 < 40.0 {
                // What is on the open sand looks at the sea.
                assert!(thing.heading_rad.map(f64::cos).unwrap() < -0.9, "{thing:?}");
            }
            for other in city.standing.iter().filter(|other| *other != thing) {
                let there = place(other);
                let apart_m = (here.0 - there.0).hypot(here.1 - there.1);
                let deep_m = thing.kind.size_m().1.min(other.kind.size_m().1);
                assert!(apart_m > deep_m * 0.5, "{thing:?} {other:?}");
            }
        }
    }
}
