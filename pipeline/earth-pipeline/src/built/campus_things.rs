//! What stands in the yards of schools and of works, round hospitals, among the graves of
//! cemeteries, beside railways, on golf courses and where something is built or grown, which the
//! source does not have: long tables for lunch, a tank of oxygen, tombs as large as a hut, pipes
//! on a rack, old rails, tunnels of film.

use super::picnics::{InTheWay, Plan, bound};
use super::shore_things::reach_m;
use super::{City, Position, Row, Shape, area_m2, chance, inside, seed_of, shape, text};
use ow_built::{FittingKind, OutdoorKind};
use std::f64::consts::FRAC_PI_2;

/// How many places are tried for each thing.
const TRIES: u64 = 60;
/// How far from a wall the nearest of a thing by a building is, from and to, in metres.
const FROM_WALL_M: (f64, f64) = (3.2, 12.0);
/// How many square metres of a piece of land there are to each of its things, and the most of
/// them.
const TO_A_SCHOOL_THING_M2: f64 = 1_300.0;
const TO_A_HOSPITAL_THING_M2: f64 = 1_500.0;
const TO_A_TOMB_M2: f64 = 900.0;
const MOST_BY_WALLS: usize = 14;
const MOST_TOMBS: usize = 60;

/// Where a thing is put.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Where {
    /// By a building, with its back to it.
    ByAWall,
    /// Anywhere, in line with the longest side of the land.
    InRows,
}

/// What schools have, those first that every one has.
const AT_SCHOOL: [OutdoorKind; 12] = [
    OutdoorKind::SchoolMarquee,
    OutdoorKind::LongLunchTable,
    OutdoorKind::BikeCage,
    OutdoorKind::HandballWall,
    OutdoorKind::LongLunchTable,
    OutdoorKind::PortableClassroom,
    OutdoorKind::YardSchoolBell,
    OutdoorKind::HopscotchSquares,
    OutdoorKind::ClassGarden,
    OutdoorKind::BalanceStumps,
    OutdoorKind::LongLunchTable,
    OutdoorKind::PortableClassroom,
];
/// What hospitals have, in the same way.
const AT_HOSPITAL: [OutdoorKind; 10] = [
    OutdoorKind::EmergencySign,
    OutdoorKind::HospitalCanopy,
    OutdoorKind::RowOfWheelchairs,
    OutdoorKind::AmbulanceOnlySign,
    OutdoorKind::OxygenTank,
    OutdoorKind::SmokeFreeSign,
    OutdoorKind::RedWasteBins,
    OutdoorKind::MemorialBench,
    OutdoorKind::FlowersAndBalloons,
    OutdoorKind::RowOfWheelchairs,
];
/// What stands among graves, in the same way.
const AMONG_GRAVES: [OutdoorKind; 12] = [
    OutdoorKind::Mausoleum,
    OutdoorKind::PrayingAngelGrave,
    OutdoorKind::FamilyGrave,
    OutdoorKind::CelticCross,
    OutdoorKind::GraveWithFlowers,
    OutdoorKind::GraveLanterns,
    OutdoorKind::FamilyGrave,
    OutdoorKind::MemorialBench,
    OutdoorKind::GraveWithFlowers,
    OutdoorKind::CelticCross,
    OutdoorKind::WallOfUrns,
    OutdoorKind::GraveWithFlowers,
];

/// What the yards of works have, those first that every one has.
const IN_WORKS: [OutdoorKind; 20] = [
    OutdoorKind::RackOfPipes,
    OutdoorKind::CubesOfLiquid,
    OutdoorKind::TowerOfContainers,
    OutdoorKind::TwoTallSilos,
    OutdoorKind::PalletOfBoxes,
    OutdoorKind::RollsOfSteel,
    OutdoorKind::ChimneyOfBrick,
    OutdoorKind::HeapOfScrap,
    OutdoorKind::BundlesOfPlanks,
    OutdoorKind::RoundTankWithStairs,
    OutdoorKind::ContainerOnWheels,
    OutdoorKind::CarsPressedFlat,
    OutdoorKind::WelderAndBottles,
    OutdoorKind::BeltAndHeap,
    OutdoorKind::MooringHandsHut,
    OutdoorKind::HopperForGrain,
    OutdoorKind::SpreaderInItsStand,
    OutdoorKind::TruckThatLiftsContainers,
    OutdoorKind::LampMastOfAPort,
    OutdoorKind::StackOfPallets,
];
/// What stands where something is built.
const WHERE_IT_IS_BUILT: [OutdoorKind; 12] = [
    OutdoorKind::PumpForConcrete,
    OutdoorKind::ShuttersForConcrete,
    OutdoorKind::CageOfSteelBars,
    OutdoorKind::BoxThatHoldsATrench,
    OutdoorKind::WallHalfBuilt,
    OutdoorKind::BundlesOfPlanks,
    OutdoorKind::GlassThatMeasures,
    OutdoorKind::BridgeOfPlanks,
    OutdoorKind::WelderAndBottles,
    OutdoorKind::BeltAndHeap,
    OutdoorKind::DoorsAndWindowsWaiting,
    OutdoorKind::SiteCabin,
];
/// What stands where plants are grown.
const WHERE_IT_IS_GROWN: [OutdoorKind; 12] = [
    OutdoorKind::TunnelOfFilm,
    OutdoorKind::PottedTreesInRows,
    OutdoorKind::TablesOfSeedlings,
    OutdoorKind::HouseOfShadeCloth,
    OutdoorKind::BaysOfMulch,
    OutdoorKind::CartWithPlants,
    OutdoorKind::ReelOfWaterHose,
    OutdoorKind::CratesOfOranges,
    OutdoorKind::BerriesUnderANet,
    OutdoorKind::SieveAndScreenedSoil,
    OutdoorKind::BarrelThatTurnsCompost,
    OutdoorKind::HeapOfClayPots,
];
/// What stands on a golf course.
const ON_A_COURSE: [OutdoorKind; 7] = [
    OutdoorKind::SandAndARake,
    OutdoorKind::MatsToPractiseOn,
    OutdoorKind::SandAndARake,
    OutdoorKind::NetToDriveInto,
    OutdoorKind::BagOnItsLegs,
    OutdoorKind::SandAndARake,
    OutdoorKind::FirstTee,
];
/// What is left on land that nobody uses.
const ON_WASTE_LAND: [OutdoorKind; 11] = [
    OutdoorKind::HeapOfScrap,
    OutdoorKind::CarsPressedFlat,
    OutdoorKind::WellHead,
    OutdoorKind::OilPump,
    OutdoorKind::HeapOfCutBrush,
    OutdoorKind::SleepersInAStack,
    OutdoorKind::WildMustard,
    OutdoorKind::TallDryGrass,
    OutdoorKind::WagonForGoods,
    OutdoorKind::WheelsOfAWagon,
    OutdoorKind::RailsInAStack,
];
/// What stands in gardens that are open to all, and by churches.
const IN_A_GARDEN: [OutdoorKind; 18] = [
    OutdoorKind::TiledStarFountain,
    OutdoorKind::BenchRoundATree,
    OutdoorKind::ArchOfPaperFlowers,
    OutdoorKind::TiledBench,
    OutdoorKind::IronCandleTree,
    OutdoorKind::GreatOilJar,
    OutdoorKind::LemonInABluePot,
    OutdoorKind::BedOfCactusAndGravel,
    OutdoorKind::WellWithAWheel,
    OutdoorKind::CurtainOfWillow,
    OutdoorKind::FountainOfStackedSlate,
    OutdoorKind::PondWithFrogs,
    OutdoorKind::PlanterInThreeRounds,
    OutdoorKind::BoulderAndGrasses,
    OutdoorKind::RosesInALittleFence,
    OutdoorKind::CalmStoneFace,
    OutdoorKind::HouseOfBirds,
    OutdoorKind::BridgeLikeABow,
];
/// What stands where the smallest children play.
const WHERE_THE_SMALLEST_PLAY: [OutdoorKind; 7] = [
    OutdoorKind::PlayhouseWithAPorch,
    OutdoorKind::KitchenForMud,
    OutdoorKind::MushroomsToHopOn,
    OutdoorKind::TableForWaterPlay,
    OutdoorKind::TortoiseToClimb,
    OutdoorKind::CastleOfBoards,
    OutdoorKind::TentOfBeans,
];
/// How many square metres of the land of a class there are to each of its things, and the most of
/// them.
const TO_A_WORKS_THING_M2: f64 = 900.0;
const MOST_IN_WORKS: usize = 24;
const TO_A_BUILT_THING_M2: f64 = 800.0;
const TO_A_GROWN_THING_M2: f64 = 350.0;
const TO_A_GARDEN_THING_M2: f64 = 450.0;
const MOST_IN_A_GARDEN: usize = 6;
const TO_A_COURSE_THING_M2: f64 = 16_000.0;
const TO_A_WASTE_THING_M2: f64 = 600.0;
const MOST_IN_ROWS: usize = 16;

/// What a piece of land of a class and so many square metres has, and where. Apart from schools,
/// hospitals and cemeteries, each begins with another of them, by `turn` from 0 to 1.
fn belongs_to(class: &str, wide_m2: f64, turn: f64) -> Option<(Where, Vec<OutdoorKind>)> {
    let (at, kinds, to_a_thing_m2, most): (Where, &[OutdoorKind], f64, usize) = match class {
        "school" => (
            Where::ByAWall,
            &AT_SCHOOL,
            TO_A_SCHOOL_THING_M2,
            MOST_BY_WALLS,
        ),
        "hospital" => (
            Where::ByAWall,
            &AT_HOSPITAL,
            TO_A_HOSPITAL_THING_M2,
            MOST_BY_WALLS,
        ),
        "cemetery" => (Where::InRows, &AMONG_GRAVES, TO_A_TOMB_M2, MOST_TOMBS),
        "industrial" | "works" | "port" | "landfill" | "depot" => (
            Where::ByAWall,
            &IN_WORKS,
            TO_A_WORKS_THING_M2,
            MOST_IN_WORKS,
        ),
        "construction" => (
            Where::InRows,
            &WHERE_IT_IS_BUILT,
            TO_A_BUILT_THING_M2,
            MOST_IN_ROWS,
        ),
        "plant_nursery"
        | "greenhouse_horticulture"
        | "allotments"
        | "orchard"
        | "farmland"
        | "farmyard"
        | "vineyard"
        | "garden_centre" => (
            Where::InRows,
            &WHERE_IT_IS_GROWN,
            TO_A_GROWN_THING_M2,
            MOST_IN_ROWS,
        ),
        "garden" | "religious" | "resort" => (
            Where::InRows,
            &IN_A_GARDEN,
            TO_A_GARDEN_THING_M2,
            MOST_IN_A_GARDEN,
        ),
        "kindergarten" => (
            Where::InRows,
            &WHERE_THE_SMALLEST_PLAY,
            TO_A_GARDEN_THING_M2,
            MOST_IN_A_GARDEN,
        ),
        "golf_course" | "driving_range" => (
            Where::InRows,
            &ON_A_COURSE,
            TO_A_COURSE_THING_M2,
            MOST_IN_ROWS,
        ),
        "brownfield" | "greenfield" | "quarry" => (
            Where::InRows,
            &ON_WASTE_LAND,
            TO_A_WASTE_THING_M2,
            MOST_IN_ROWS,
        ),
        _ => return None,
    };
    let count = ((wide_m2 / to_a_thing_m2) as usize).min(most);
    let is_alike = matches!(class, "school" | "hospital" | "cemetery");
    let first = if is_alike {
        0
    } else {
        (turn * kinds.len() as f64) as usize
    };
    let kinds = kinds.iter().cycle().skip(first).take(count);
    Some((at, kinds.copied().collect()))
}

impl City<'_> {
    /// Puts things in the yards of schools, round hospitals and in cemeteries, from land use
    /// rows. Call once the buildings, the roads and everything else that stands about are in.
    pub fn add_campus_things(&mut self, land_use: &[Row]) {
        for row in land_use {
            let Some(class) = text(row, "class") else {
                continue;
            };
            let Some(Shape::Areas(areas)) = shape(row) else {
                continue;
            };
            for land in areas.iter().filter_map(|rings| rings.first()) {
                let wide_m2 = area_m2(&self.metric, land).abs();
                let turn = land.first().map_or(0.0, |at| chance(seed_of(*at), 3));
                let Some((place, kinds)) = belongs_to(class, wide_m2, turn) else {
                    break;
                };
                if !kinds.is_empty() {
                    self.put_about(land, place, &kinds);
                }
            }
        }
    }

    /// Puts things somewhere on a piece of land, those that find room.
    fn put_about(&mut self, land: &[Position], place: Where, kinds: &[OutdoorKind]) {
        let Some(corner) = land.first() else { return };
        let seed = seed_of(*corner).rotate_left(17);
        let corners: Vec<Plan> = land.iter().map(|at| self.metric.metres(*at)).collect();
        let wide = (bound(&corners, |at| at.0), bound(&corners, |at| at.1));
        let there = self.in_the_way(wide);
        let mut taken = self.taken_in(wide);
        for (number, kind) in (0..).zip(kinds) {
            let spot = (0..TRIES).find_map(|attempt| {
                let draw = |salt: u64| chance(seed, (number * TRIES + attempt) * 4 + salt);
                let (at, heading_rad) = match place {
                    Where::ByAWall => by_a_wall(&there, *kind, draw)?,
                    Where::InRows => {
                        let share =
                            |(low, high): (f64, f64), drawn: f64| low + (high - low) * drawn;
                        let turned = if draw(2) < 0.5 { 0.0 } else { 2.0 };
                        let at = (share(wide.0, draw(0)), share(wide.1, draw(1)));
                        (at, longest_rad(&corners) + FRAC_PI_2 * (1.0 + turned))
                    }
                };
                let is_free =
                    inside(&corners, at) && self.can_stand(&there, taken.iter(), *kind, at);
                is_free.then_some((at, heading_rad))
            });
            if let Some((at, heading_rad)) = spot {
                self.stand(*kind, at, heading_rad);
                taken.push((at, reach_m(FittingKind::Outdoor(*kind))));
            }
        }
    }
}

/// A place before one of the walls that are there, with the direction away from it.
fn by_a_wall(
    there: &InTheWay,
    kind: OutdoorKind,
    draw: impl Fn(u64) -> f64,
) -> Option<(Plan, f64)> {
    let pick = |count: usize, drawn: f64| ((drawn * count as f64) as usize).min(count - 1);
    let walls = there.walls();
    let corners = walls.get(pick(walls.len().max(1), draw(0)))?;
    let side = pick(corners.len().max(1), draw(1));
    let (a, b) = (corners.get(side)?, corners.get((side + 1) % corners.len())?);
    let along = (b.0 - a.0, b.1 - a.1);
    let long_m = along.0.hypot(along.1).max(1e-6);
    let foot = (a.0 + along.0 * draw(2), a.1 + along.1 * draw(2));
    let right = (along.1 / long_m, -along.0 / long_m);
    let inward = (foot.0 - right.0 * 0.5, foot.1 - right.1 * 0.5);
    let out = if inside(corners, inward) {
        right
    } else {
        (-right.0, -right.1)
    };
    let (near_m, far_m) = FROM_WALL_M;
    let out_m = near_m + (far_m - near_m) * draw(3) + FittingKind::Outdoor(kind).size_m().1 * 0.5;
    let at = (foot.0 + out.0 * out_m, foot.1 + out.1 * out_m);
    Some((at, out.0.atan2(out.1)))
}

/// The compass direction of the longest side of a piece of land, in radians.
fn longest_rad(corners: &[Plan]) -> f64 {
    (corners.iter().zip(corners.iter().cycle().skip(1)))
        .map(|(a, b)| (b.0 - a.0, b.1 - a.1))
        .max_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)))
        .map_or(0.0, |way| way.0.atan2(way.1))
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::{at, square};
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use ow_geo::GeoRect;

    #[test]
    fn a_cemetery_has_tombs_apart_from_one_another_and_in_line() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_campus_things(&[square("cemetery", (0.0, 0.0), 60.0)]);
        assert!(city.standing.len() > 8, "{}", city.standing.len());
        let middle = city.metric.metres(at(0.0, 0.0));
        let mut places: Vec<(Plan, f64)> = Vec::new();
        for thing in &city.standing {
            let here = (thing.point.longitude_deg, thing.point.latitude_deg);
            let here = city.metric.metres(here);
            let off = (here.0 - middle.0).abs().max((here.1 - middle.1).abs());
            assert!(off < 60.0, "{thing:?}");
            let turns = thing.heading_rad.unwrap_or(0.1) / FRAC_PI_2;
            assert!((turns - turns.round()).abs() < 0.02, "{thing:?}");
            let own_m = reach_m(thing.kind);
            for (other, other_m) in &places {
                let apart_m = (here.0 - other.0).hypot(here.1 - other.1);
                assert!(apart_m > own_m + other_m, "{thing:?}");
            }
            places.push((here, own_m));
        }
    }

    #[test]
    fn a_school_has_its_things_by_its_buildings_and_a_shop_has_none() {
        assert!(belongs_to("retail", 90_000.0, 0.0).is_none());
        let (place, kinds) = belongs_to("school", 6_000.0, 0.9).expect("a school has things");
        assert_eq!((place, kinds.len()), (Where::ByAWall, 4));
        let (_, kinds) = belongs_to("hospital", 900_000.0, 0.5).expect("so has a hospital");
        assert_eq!(kinds.len(), MOST_BY_WALLS);
        // Two works do not begin with the same.
        let of_works = |turn: f64| belongs_to("industrial", 5_000.0, turn);
        assert!(of_works(0.1).is_some_and(|(at, kinds)| at == Where::ByAWall && kinds.len() == 5));
        assert_ne!(of_works(0.1), of_works(0.6));
        // A school with no building has nothing to stand by.
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_campus_things(&[square("school", (0.0, 0.0), 60.0)]);
        assert!(city.standing.is_empty());
    }
}
