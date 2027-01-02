//! What stands round sports grounds, playgrounds, riding arenas, car parks and gas stations, and
//! where trails begin and along them, which the source does not have: benches for whoever
//! watches, scoreboards, things to climb on, hay and troughs, lamps and pay booths, the prices of
//! fuel, and boards with a map.

use super::picnics::{InTheWay, Plan, bound};
use super::{City, Position, chance, inside, seed_of};
use ow_built::{FittingKind, OutdoorKind, PavedKind, RoadKind};

/// How many places are tried for each thing.
const TRIES: u64 = 40;
/// How far beyond the edge of a ground its things are, from and to, in metres.
const BEYOND_EDGE_M: (f64, f64) = (0.8, 12.0);
/// A field for any game that is smaller than this is a school's yard and has nothing, in square
/// metres.
const FIELD_FROM_M2: f64 = 3_500.0;
/// How much of a playground there is to each of its things, in square metres, and the most of
/// them.
const TO_A_PLAYTHING_M2: f64 = 130.0;
const MOST_PLAYTHINGS: usize = 5;
/// How much of an arena there is to each fence for jumping, in square metres, the most of them,
/// how far they are from its edge and from one another, in metres.
const TO_A_JUMP_M2: f64 = 320.0;
const MOST_JUMPS: u64 = 6;
const JUMP_OFF_EDGE_M: f64 = 4.0;
const JUMPS_APART_M: f64 = 9.0;
/// The share of tees that have a washer for balls.
const WASHER_SHARE: f64 = 0.4;
/// Those up to here, past the former, have a map of the hole, and those up to the next a bag that
/// somebody has put down.
const SIGN_SHARE: f64 = 0.7;
const BAG_SHARE: f64 = 0.85;

/// A path from here on is long enough to be a trail, in metres.
const TRAIL_FROM_M: f64 = 350.0;
/// How near a road a trail begins, by the middle of both, and how far its things are from
/// there, from and to, in metres.
const BY_A_ROAD_M: f64 = 15.0;
const FROM_ITS_HEAD_M: (f64, f64) = (3.0, 22.0);
/// How far buildings keep from the middle of a trail, in metres.
const WILD_M: f64 = 60.0;
/// How far apart two places are where trails begin, in metres.
const HEADS_APART_M: f64 = 120.0;
/// How many things there are where one begins, apart from its board.
const BY_A_HEAD: u64 = 3;

/// A car park smaller than this has nothing, one larger than the next is paid for, and one larger
/// than the last belongs to a large shop, in square metres.
const CAR_PARK_FROM_M2: f64 = 350.0;
const PAID_FROM_M2: f64 = 1_200.0;
const CARTS_FROM_M2: f64 = 2_500.0;
/// How much of a car park there is to each lamp, in square metres, and the most of them.
const TO_A_LOT_LAMP_M2: f64 = 900.0;
const MOST_LOT_LAMPS: usize = 6;
/// How far apart what lies and grows along a trail is, in metres, and how far from the edge of it,
/// from and to.
const ALONG_TRAIL_M: f64 = 70.0;
const BESIDE_TRAIL_M: (f64, f64) = (1.0, 7.0);

/// How far apart things stand along a railway, in metres, and how far from the edge of its bed,
/// from and to.
const ALONG_RAILS_M: f64 = 140.0;
const BESIDE_RAILS_M: (f64, f64) = (3.1, 9.0);
/// What stands and lies beside railways.
const BY_RAILS: [OutdoorKind; 9] = [
    OutdoorKind::SignalOfARailway,
    OutdoorKind::SleepersInAStack,
    OutdoorKind::RailsInAStack,
    OutdoorKind::LeverOfASwitch,
    OutdoorKind::SignalOfARailway,
    OutdoorKind::HutOfASignalman,
    OutdoorKind::WheelsOfAWagon,
    OutdoorKind::CartWithAPumpHandle,
    OutdoorKind::EndOfTheLine,
];

/// What lies, grows and lives beside trails.
const WILD: [OutdoorKind; 31] = [
    OutdoorKind::HollowLog,
    OutdoorKind::ThistlePatch,
    OutdoorKind::EucalyptusBark,
    OutdoorKind::PackRatNest,
    OutdoorKind::DeadTree,
    OutdoorKind::DryCreekStones,
    OutdoorKind::SpiderWeb,
    OutdoorKind::UprootedTree,
    OutdoorKind::PineCones,
    OutdoorKind::AcornTree,
    OutdoorKind::MushroomLog,
    OutdoorKind::FallenPalmFronds,
    OutdoorKind::WaspNest,
    OutdoorKind::WildMustard,
    OutdoorKind::BlueLupins,
    OutdoorKind::StickyMonkeyFlowers,
    OutdoorKind::ToyonWithBerries,
    OutdoorKind::WildBuckwheat,
    OutdoorKind::CoyoteBrush,
    OutdoorKind::TallDryGrass,
    OutdoorKind::WildCucumberVine,
    OutdoorKind::OakSeedlingInATube,
    OutdoorKind::CoyoteDen,
    OutdoorKind::BleachedSkull,
    OutdoorKind::BurntTree,
    OutdoorKind::FallenOakOverAStream,
    OutdoorKind::SnakeWarningSign,
    OutdoorKind::StoneWithGrindingHoles,
    OutdoorKind::BoulderAndGrasses,
    OutdoorKind::RestingStones,
    OutdoorKind::UphillStepsOfLogs,
];
/// What a gas station has besides the prices, and air and water.
const BY_PUMPS: [OutdoorKind; 6] = [
    OutdoorKind::WindowWashStand,
    OutdoorKind::IceBoxOutside,
    OutdoorKind::CarVacuum,
    OutdoorKind::OilCanShelf,
    OutdoorKind::FirewoodStand,
    OutdoorKind::BottledGasCage,
];
/// What stands by the places where aeroplanes are parked.
const BY_AN_APRON: [OutdoorKind; 15] = [
    OutdoorKind::AeroplaneTiedDown,
    OutdoorKind::FuelBowser,
    OutdoorKind::PilotsBench,
    OutdoorKind::MaintenanceSteps,
    OutdoorKind::BaggageTug,
    OutdoorKind::LoadedBaggageCart,
    OutdoorKind::ApronFloodlights,
    OutdoorKind::GroundPowerCart,
    OutdoorKind::FireBottleOnWheels,
    OutdoorKind::JetEngineOnStand,
    OutdoorKind::AircraftStairs,
    OutdoorKind::PropellerOnAStand,
    OutdoorKind::AirfieldRadar,
    OutdoorKind::TowBar,
    OutdoorKind::WheelChocks,
];
/// How much of an apron there is to each of its things, in square metres, and the most of them.
const TO_AN_APRON_THING_M2: f64 = 1_500.0;
const MOST_BY_AN_APRON: usize = 14;
const PLAYTHINGS: [OutdoorKind; 18] = [
    OutdoorKind::SpinningRoundabout,
    OutdoorKind::MonkeyBars,
    OutdoorKind::CrawlTunnel,
    OutdoorKind::SpiralSlide,
    OutdoorKind::GamePanel,
    OutdoorKind::ClimbingDome,
    OutdoorKind::SandDigger,
    OutdoorKind::RopePyramid,
    OutdoorKind::HangingTire,
    OutdoorKind::ShipToClimb,
    OutdoorKind::BasketSwing,
    OutdoorKind::MushroomsToHopOn,
    OutdoorKind::RocketToClimb,
    OutdoorKind::PipesThatSing,
    OutdoorKind::TortoiseToClimb,
    OutdoorKind::SailsOverTheSand,
    OutdoorKind::PumpAndWaterRun,
    OutdoorKind::TubeToTalkThrough,
];
const BY_AN_ARENA: [OutdoorKind; 16] = [
    OutdoorKind::WaterTrough,
    OutdoorKind::HitchingRail,
    OutdoorKind::HayRack,
    OutdoorKind::MountingBlock,
    OutdoorKind::RoundHayBale,
    OutdoorKind::SaddleStand,
    OutdoorKind::ManureCart,
    OutdoorKind::HayWagon,
    OutdoorKind::HorseWashPost,
    OutdoorKind::FarmTractor,
    OutdoorKind::FarmToolRack,
    OutdoorKind::FarmWindmill,
    OutdoorKind::MilkChurns,
    OutdoorKind::StallForAPony,
    OutdoorKind::HitchedDogCart,
    OutdoorKind::PenWithGoats,
];
const BY_A_TRAIL: [OutdoorKind; 28] = [
    OutdoorKind::BearProofBin,
    OutdoorKind::FoodStorageLocker,
    OutdoorKind::FallenLogSeat,
    OutdoorKind::DeadTree,
    OutdoorKind::FireDangerBoard,
    OutdoorKind::RangerBooth,
    OutdoorKind::HitchingRail,
    OutdoorKind::HollowLog,
    OutdoorKind::TrailToilet,
    OutdoorKind::BirdBlind,
    OutdoorKind::CampGrill,
    OutdoorKind::DryCreekStones,
    OutdoorKind::ViewpointSign,
    OutdoorKind::HotCoalBin,
    OutdoorKind::SageBrush,
    OutdoorKind::PackedTentSite,
    OutdoorKind::SnakeWarningSign,
    OutdoorKind::BigCatSign,
    OutdoorKind::CanyonGate,
    OutdoorKind::BoxWithAVisitorsBook,
    OutdoorKind::RestingStones,
    OutdoorKind::LookerForACoin,
    OutdoorKind::StepsOfRoughStone,
    OutdoorKind::HeapOfCutBrush,
    OutdoorKind::BoulderWithChalkMarks,
    OutdoorKind::JumpForMountainBikes,
    OutdoorKind::BridgeOfLogs,
    OutdoorKind::WayOutInAFireSign,
];

/// What stands by a car park of so many square metres: more by a larger one.
fn by_a_car_park(area_m2: f64, turn: f64) -> Vec<OutdoorKind> {
    use OutdoorKind as Kind;
    if area_m2 < CAR_PARK_FROM_M2 {
        return Vec::new();
    }
    let lamps = ((area_m2 / TO_A_LOT_LAMP_M2) as usize).clamp(1, MOST_LOT_LAMPS);
    let mut things = vec![Kind::LotEntranceSign];
    things.extend(std::iter::repeat_n(Kind::LotLamp, lamps));
    if area_m2 > PAID_FROM_M2 {
        things.push(if turn < 0.5 {
            Kind::LotPayBooth
        } else {
            Kind::TicketBarrierPost
        });
        things.extend([Kind::MotorbikeStand, Kind::BumperRail, Kind::ParkingIsland]);
    }
    if area_m2 > CARTS_FROM_M2 {
        things.extend([Kind::CartReturn, Kind::RowOfCarts, Kind::RowOfCarts]);
    }
    // Something somebody has left.
    things.push(match turn {
        ..0.3 => Kind::ScatteredLitter,
        0.3..0.5 => Kind::TrashBagHeap,
        0.5..0.7 => Kind::RowOfCarts,
        0.7..0.85 => Kind::BumperRail,
        _ => Kind::CoveredCar,
    });
    things
}

/// What stands round a ground of this kind and size, `turn` being a share of its own.
fn round_about(kind: PavedKind, area_m2: f64, turn: f64) -> Vec<OutdoorKind> {
    use OutdoorKind as Kind;
    let from = |kinds: &[OutdoorKind], count: usize| -> Vec<OutdoorKind> {
        let first = (turn * kinds.len() as f64) as usize;
        kinds
            .iter()
            .cycle()
            .skip(first)
            .take(count)
            .copied()
            .collect()
    };
    match kind {
        PavedKind::Baseball => vec![
            Kind::Grandstand,
            Kind::TeamShelter,
            Kind::TeamShelter,
            Kind::BallScoreboard,
            Kind::PitchingMachine,
        ],
        PavedKind::Football | PavedKind::Soccer => vec![
            Kind::Grandstand,
            Kind::Grandstand,
            Kind::BallScoreboard,
            Kind::TeamShelter,
            Kind::TeamShelter,
        ],
        PavedKind::Field if area_m2 > FIELD_FROM_M2 => vec![Kind::Grandstand, Kind::TeamShelter],
        PavedKind::Tennis => vec![Kind::UmpireChair],
        PavedKind::Track => vec![Kind::HighJump, Kind::TrackHurdle, Kind::TrackHurdle],
        PavedKind::SkatePark => vec![Kind::GrindRail, Kind::KickerRamp, Kind::BikePumpTrack],
        PavedKind::Playground => {
            let count = (area_m2 / TO_A_PLAYTHING_M2).ceil() as usize;
            from(&PLAYTHINGS, count.clamp(1, MOST_PLAYTHINGS))
        }
        PavedKind::Arena => from(&BY_AN_ARENA, if area_m2 > 1_000.0 { 8 } else { 5 }),
        PavedKind::CarPark => by_a_car_park(area_m2, turn),
        PavedKind::Forecourt => {
            let few = from(&BY_PUMPS, 4);
            // A car wash needs a way through it, and is put up with the things of yards.
            let first = [Kind::FuelPriceSign, Kind::AirAndWaterPost];
            first.into_iter().chain(few).collect()
        }
        PavedKind::Apron => {
            let count = (area_m2 / TO_AN_APRON_THING_M2).ceil() as usize;
            from(&BY_AN_APRON, count.clamp(2, MOST_BY_AN_APRON))
        }
        PavedKind::Runway => vec![
            Kind::AirfieldWindsock,
            Kind::WindTeeAndCircle,
            Kind::RunwayEdgeLights,
            Kind::RunwayEdgeLights,
            Kind::RunwayEdgeLights,
            Kind::RunwayEdgeLights,
            Kind::TaxiwaySign,
            Kind::TaxiwaySign,
        ],
        PavedKind::Taxiway => vec![Kind::TaxiwaySign],
        PavedKind::Tee if turn < WASHER_SHARE => vec![Kind::BallWasher],
        PavedKind::Tee if turn < SIGN_SHARE => vec![Kind::FirstTee],
        PavedKind::Tee if turn < BAG_SHARE => vec![Kind::BagOnItsLegs],
        _ => Vec::new(),
    }
}

impl City<'_> {
    /// Puts things round the sports grounds, the playgrounds and the arenas, and where trails
    /// begin. Call once the buildings, the roads and everything else that stands about are in.
    pub fn add_ground_things(&mut self) {
        let grounds: Vec<(PavedKind, Vec<Position>, f64)> = (self.car_parks.iter())
            .map(|lot| (lot.kind, lot.outline.clone(), lot.area_m2))
            .collect();
        for (kind, outline, area_m2) in grounds {
            let Some(first) = outline.first() else {
                continue;
            };
            let seed = seed_of(*first).rotate_left(29);
            let things = round_about(kind, area_m2, chance(seed, 0));
            if things.is_empty() {
                continue;
            }
            let corners: Vec<Plan> = outline.iter().map(|at| self.metric.metres(*at)).collect();
            let wide = (bound(&corners, |at| at.0), bound(&corners, |at| at.1));
            let there = self.in_the_way(wide);
            let mut taken = self.taken_in(wide);
            for (number, thing) in things.into_iter().enumerate() {
                self.stand_by_edge(&corners, thing, (&there, &mut taken), (seed, number as u64));
            }
            if kind == PavedKind::Arena {
                self.put_up_jumps(&outline, wide, (seed, area_m2));
            }
        }
        self.furnish_trails();
        self.strew_trails();
        self.furnish_railways();
    }

    /// Puts a thing beyond the edge of a ground, with its front to it.
    fn stand_by_edge(
        &mut self,
        corners: &[Plan],
        kind: OutdoorKind,
        (there, taken): (&InTheWay, &mut Vec<(Plan, f64)>),
        (seed, number): (u64, u64),
    ) {
        let deep_m = FittingKind::Outdoor(kind).size_m().1;
        for attempt in 0..TRIES {
            let draw = |salt: u64| chance(seed, (number * TRIES + attempt) * 8 + salt + 1);
            let side = (draw(1) * corners.len() as f64) as usize;
            let (Some(a), Some(b)) = (corners.get(side), corners.get((side + 1) % corners.len()))
            else {
                continue;
            };
            let (share, along) = (draw(2), (b.0 - a.0, b.1 - a.1));
            let long_m = along.0.hypot(along.1).max(1e-6);
            let (near, far) = BEYOND_EDGE_M;
            let out_m = near + (far - near) * draw(3) + deep_m * 0.5;
            let foot = (a.0 + along.0 * share, a.1 + along.1 * share);
            let right = (along.1 / long_m, -along.0 / long_m);
            // Whichever side of its edge is outside.
            let inward = (foot.0 - right.0 * 0.5, foot.1 - right.1 * 0.5);
            let out = if inside(corners, inward) {
                right
            } else {
                (-right.0, -right.1)
            };
            let at = (foot.0 + out.0 * out_m, foot.1 + out.1 * out_m);
            if self.can_stand(there, taken.iter(), kind, at) && self.is_off_grounds(kind, at) {
                self.stand(kind, at, (-out.0).atan2(-out.1));
                taken.push((at, super::shore_things::reach_m(FittingKind::Outdoor(kind))));
                return;
            }
        }
    }

    /// Whether no part of a thing reaches on a ground: a field may have a track right round it.
    fn is_off_grounds(&self, kind: OutdoorKind, at: Plan) -> bool {
        let reach_m = super::shore_things::reach_m(FittingKind::Outdoor(kind));
        (0..8).all(|part| {
            let (sin, cos) = (f64::from(part) * std::f64::consts::FRAC_PI_4).sin_cos();
            let edge = (at.0 + sin * reach_m, at.1 + cos * reach_m);
            let place = self.metric.position(edge);
            !self.is_on_a_ground(place)
        })
    }

    /// Puts fences for horses to jump on an arena.
    fn put_up_jumps(
        &mut self,
        outline: &[Position],
        wide: (Plan, Plan),
        (seed, area_m2): (u64, f64),
    ) {
        let corners: Vec<Plan> = outline.iter().map(|at| self.metric.metres(*at)).collect();
        let (east, north) = wide;
        // They stand across the longer way it goes.
        let along_rad = if east.1 - east.0 > north.1 - north.0 {
            std::f64::consts::FRAC_PI_2
        } else {
            0.0
        };
        let mut jumps: Vec<Plan> = Vec::new();
        for number in 0..((area_m2 / TO_A_JUMP_M2) as u64).min(MOST_JUMPS) {
            for attempt in 0..TRIES {
                let draw = |salt: u64| chance(!seed, (number * TRIES + attempt) * 4 + salt);
                let at = (
                    east.0 + (east.1 - east.0) * draw(1),
                    north.0 + (north.1 - north.0) * draw(2),
                );
                let is_well_inside = inside(&corners, at)
                    && corners
                        .iter()
                        .zip(corners.iter().cycle().skip(1))
                        .all(|(a, b)| super::to_stretch(at, *a, *b).0 > JUMP_OFF_EDGE_M);
                let is_apart = (jumps.iter())
                    .all(|other| (other.0 - at.0).hypot(other.1 - at.1) > JUMPS_APART_M);
                if is_well_inside && is_apart && self.within(self.metric.position(at)) {
                    let turn = along_rad + (draw(3) - 0.5) * 0.8;
                    self.stand(OutdoorKind::ShowJump, at, turn);
                    jumps.push(at);
                    break;
                }
            }
        }
    }

    /// Puts a board and a few other things where long paths through wild land begin at a road.
    fn furnish_trails(&mut self) {
        let long_m = |points: &[Position]| -> f64 {
            let pairs = points.windows(2).filter_map(|pair| match pair {
                [a, b] => Some(self.metric.distance_m(*a, *b)),
                _ => None,
            });
            pairs.sum()
        };
        let paths = self.ways.iter().filter(|way| way.kind == RoadKind::Path);
        let long = paths.filter(|way| long_m(&way.points) > TRAIL_FROM_M);
        let ends: Vec<(Plan, Plan)> = long
            .flat_map(|way| {
                let at = |index: usize| way.points.get(index).map(|at| self.metric.metres(*at));
                let (last, middle) = (way.points.len() - 1, at(way.points.len() / 2));
                [at(0), at(last)]
                    .into_iter()
                    .filter_map(move |end| Some((end?, middle?)))
            })
            .collect();
        let mut heads: Vec<Plan> = Vec::new();
        for (head, middle) in ends {
            let far = FROM_ITS_HEAD_M.1;
            let is_apart = (heads.iter())
                .all(|other| (other.0 - head.0).hypot(other.1 - head.1) > HEADS_APART_M);
            if !is_apart || !self.within(self.metric.position(head)) {
                continue;
            }
            let round = |at: Plan, far: f64| ((at.0 - far, at.0 + far), (at.1 - far, at.1 + far));
            let there = self.in_the_way(round(head, far));
            if there.nearest_road_m(head) > BY_A_ROAD_M
                || !self.in_the_way(round(middle, WILD_M)).is_wild()
            {
                continue;
            }
            let mut taken = self.taken_in(round(head, far));
            let seed = seed_of(self.metric.position(head)).rotate_left(31);
            let first = (chance(seed, 0) * BY_A_TRAIL.len() as f64) as usize;
            let others = BY_A_TRAIL.iter().cycle().skip(first);
            let things = std::iter::once(&OutdoorKind::TrailMapBoard).chain(others);
            let mut has_any = false;
            for (number, kind) in things.take(BY_A_HEAD as usize + 1).enumerate() {
                for attempt in 0..TRIES {
                    let draw =
                        |salt: u64| chance(seed, (number as u64 * TRIES + attempt) * 4 + salt + 1);
                    let (sin, cos) = (draw(1) * std::f64::consts::TAU).sin_cos();
                    let (near, far) = FROM_ITS_HEAD_M;
                    let out_m = near + (far - near) * draw(2);
                    let at = (head.0 + sin * out_m, head.1 + cos * out_m);
                    if self.can_stand(&there, taken.iter(), *kind, at) {
                        self.stand(*kind, at, self.looks_at_a_path(&there, at));
                        taken.push((
                            at,
                            super::shore_things::reach_m(FittingKind::Outdoor(*kind)),
                        ));
                        has_any = true;
                        break;
                    }
                }
            }
            if has_any {
                heads.push(head);
            }
        }
    }

    /// Places so far apart along every way of a kind, each with the direction the way goes in
    /// there and half how wide it is, all in metres.
    fn along(&self, kind: RoadKind, step_m: f64) -> Vec<(Plan, Plan, f64)> {
        let mut places: Vec<(Plan, Plan, f64)> = Vec::new();
        for way in self.ways.iter().filter(|way| way.kind == kind) {
            let line: Vec<Plan> = way
                .points
                .iter()
                .map(|at| self.metric.metres(*at))
                .collect();
            let mut left_m = step_m * 0.5;
            for pair in line.windows(2) {
                let [a, b] = pair else { continue };
                let long_m = (b.0 - a.0).hypot(b.1 - a.1);
                let along = ((b.0 - a.0) / long_m, (b.1 - a.1) / long_m);
                while left_m < long_m {
                    let at = (a.0 + along.0 * left_m, a.1 + along.1 * left_m);
                    places.push((at, along, f64::from(way.width_m) * 0.5));
                    left_m += step_m;
                }
                left_m -= long_m;
            }
        }
        places
    }

    /// Puts signals, old rails and sleepers beside the railways, where there is room.
    fn furnish_railways(&mut self) {
        for (at, along, half_m) in self.along(RoadKind::Rail, ALONG_RAILS_M) {
            let far = BESIDE_RAILS_M.1 + half_m + 12.0;
            let wide = ((at.0 - far, at.0 + far), (at.1 - far, at.1 + far));
            let (there, taken) = (self.in_the_way(wide), self.taken_in(wide));
            let seed = seed_of(self.metric.position(at)).rotate_left(7);
            let place = (0..TRIES).find_map(|attempt| {
                let draw = |salt: u64| chance(seed, attempt * 3 + salt);
                let kind = *BY_RAILS.get((draw(0) * BY_RAILS.len() as f64) as usize)?;
                let reach_m = super::shore_things::reach_m(FittingKind::Outdoor(kind));
                let (near, far) = BESIDE_RAILS_M;
                let out_m = half_m + reach_m + near + (far - near) * draw(1);
                let side = if draw(2) < 0.5 { 1.0 } else { -1.0 };
                let out = (along.1 * side, -along.0 * side);
                let there_at = (at.0 + out.0 * out_m, at.1 + out.1 * out_m);
                // A signal is read by who comes along the track, all else lies along it.
                let way_rad = along.0.atan2(along.1);
                self.can_stand(&there, taken.iter(), kind, there_at)
                    .then_some((kind, there_at, way_rad))
            });
            if let Some((kind, at, way_rad)) = place {
                self.stand(kind, at, way_rad);
            }
        }
    }

    /// Puts logs, stones, nests and thistles along long paths through wild land.
    fn strew_trails(&mut self) {
        let places = self.along(RoadKind::Path, ALONG_TRAIL_M);
        for (at, along, half_m) in places {
            let round = |far: f64| ((at.0 - far, at.0 + far), (at.1 - far, at.1 + far));
            let there = self.in_the_way(round(WILD_M));
            if !there.is_wild() || there.nearest_road_m(at) < WILD_M * 0.5 {
                continue;
            }
            let seed = seed_of(self.metric.position(at)).rotate_left(11);
            let kind = WILD.get((chance(seed, 0) * WILD.len() as f64) as usize);
            let taken = self.taken_in(round(BESIDE_TRAIL_M.1));
            let place = kind.and_then(|kind| {
                let reach_m = super::shore_things::reach_m(FittingKind::Outdoor(*kind));
                (0..TRIES / 4).find_map(|attempt| {
                    let draw = |salt: u64| chance(seed, attempt * 2 + salt + 1);
                    let (near, far) = BESIDE_TRAIL_M;
                    let out_m = half_m + reach_m + near + (far - near) * draw(0);
                    let side = if draw(1) < 0.5 { out_m } else { -out_m };
                    let there_at = (at.0 + along.1 * side, at.1 - along.0 * side);
                    let way_rad = (at.0 - there_at.0).atan2(at.1 - there_at.1);
                    self.can_stand(&there, taken.iter(), *kind, there_at)
                        .then_some((*kind, there_at, way_rad))
                })
            });
            if let Some((kind, at, way_rad)) = place {
                self.stand(kind, at, way_rad);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::{at, square};
    use super::super::tests::Cutting;
    use super::*;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    #[test]
    fn a_ground_has_its_things_beyond_its_edge_and_they_look_at_it() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let text = |value: &str| Value::Text(value.to_owned());
        let mut field = square("pitch", (0.0, 0.0), 60.0);
        field.push((
            "source_tags".to_owned(),
            Value::Map(vec![(text("sport"), text("baseball"))]),
        ));
        city.add_grounds(&[field, square("playground", (200.0, 0.0), 20.0)]);
        city.add_ground_things();
        let middle = |east_m: f64| city.metric.metres(at(east_m, 0.0));
        let (field, play) = (middle(0.0), middle(200.0));
        let mut by_field = 0;
        for thing in &city.standing {
            let here = (thing.point.longitude_deg, thing.point.latitude_deg);
            let here = city.metric.metres(here);
            let (from, half_m) = if here.0 < 100.0 + field.0 {
                by_field += 1;
                (field, 60.0)
            } else {
                (play, 20.0)
            };
            let off = (here.0 - from.0, here.1 - from.1);
            assert!(off.0.abs().max(off.1.abs()) > half_m / 2.0, "{thing:?}");
            let way = thing.heading_rad.unwrap();
            assert!(way.sin() * off.0 + way.cos() * off.1 < 0.0, "{thing:?}");
        }
        assert!(by_field >= 3, "{by_field}");
        assert!(city.standing.len() - by_field >= 2);
    }
}
