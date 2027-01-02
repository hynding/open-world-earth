//! Picnic tables and the other things of parks, which the source does not have: they are put in
//! its parks, the tables a few together, on level grass by the paths.

use super::{
    City, Position, Row, Shape, area_m2, chance, inside, point, seed_of, shape, text, to_stretch,
};
use ow_built::{FittingKind, OutdoorKind, RoadKind, Standing};

/// The classes of land that have some.
const HAVE_TABLES: [&str; 2] = ["park", "recreation_ground"];
/// How much of a park there is to each group of tables, in square metres, and the most groups
/// there are in one.
const TO_A_GROUP_M2: f64 = 5_000.0;
const MOST_GROUPS: usize = 8;
/// How many tables a group has at most, and how far apart they are, in metres.
const IN_A_GROUP: u64 = 3;
const APART_M: f64 = 4.5;
/// How far a group is from the tables of the next at least, in metres.
const GROUPS_APART_M: f64 = 12.0;
/// How many places are tried for each group there is room for.
const TRIES: u64 = 40;
/// How near a path or a street has to be, by its middle, in metres.
const PATH_WITHIN_M: f64 = 25.0;
/// How far a table is from the edge of a path, from that of a road and from a wall at least, in
/// metres.
const FROM_PATHS_M: f64 = 1.8;
const FROM_ROADS_M: f64 = 7.0;
const FROM_WALLS_M: f64 = 4.0;
/// How far apart the ground is looked at to see whether it is level, in metres, and how much it
/// may rise between.
const LEVEL_OVER_M: f64 = 2.0;
const LEVEL_WITHIN_M: f32 = 0.15;

/// What else there is in a park, in the order in which it is put there: the largest parks have
/// all of it, and smaller ones begin at a place in the list that is their own.
const IN_PARKS: [OutdoorKind; 107] = [
    OutdoorKind::FlowerBed,
    OutdoorKind::HeroStatue,
    OutdoorKind::PicnicShelter,
    OutdoorKind::GardenGazebo,
    OutdoorKind::StoneChessTable,
    OutdoorKind::PicnicBlanket,
    OutdoorKind::TrailSigns,
    OutdoorKind::TrailMapBoard,
    OutdoorKind::BocceLane,
    OutdoorKind::BearStatue,
    OutdoorKind::ShelterSeat,
    OutdoorKind::ParkToilets,
    OutdoorKind::Foxgloves,
    OutdoorKind::FieldStone,
    OutdoorKind::InsectHotel,
    OutdoorKind::StonePingPong,
    OutdoorKind::CampGrill,
    OutdoorKind::HollowLog,
    OutdoorKind::FlowerBed,
    OutdoorKind::WaveSculpture,
    OutdoorKind::DiscBasket,
    OutdoorKind::FallenLogSeat,
    OutdoorKind::ParkMapStone,
    OutdoorKind::PicnicBlanket,
    OutdoorKind::DolphinFountain,
    OutdoorKind::SpinningRoundabout,
    OutdoorKind::StoneGrill,
    OutdoorKind::CurvedBench,
    OutdoorKind::SphereSculpture,
    OutdoorKind::FourInARow,
    OutdoorKind::HedgeArch,
    OutdoorKind::ReadingStatue,
    OutdoorKind::FallenPalmFronds,
    OutdoorKind::FallenLog,
    OutdoorKind::Dahlias,
    OutdoorKind::RangerBooth,
    OutdoorKind::BalancedStones,
    OutdoorKind::RockGroup,
    OutdoorKind::HorseshoeStakes,
    OutdoorKind::RopePyramid,
    OutdoorKind::StoneFountain,
    OutdoorKind::BatHouse,
    OutdoorKind::PottedOlive,
    OutdoorKind::BearProofBin,
    OutdoorKind::PicnicShelter,
    OutdoorKind::ArchSculpture,
    OutdoorKind::IceCreamCart,
    OutdoorKind::GiantTumblingTower,
    OutdoorKind::SpiralTopiary,
    OutdoorKind::HorseStatue,
    OutdoorKind::EucalyptusBark,
    OutdoorKind::FlowerBed,
    OutdoorKind::MonkeyBars,
    OutdoorKind::HotCoalBin,
    OutdoorKind::BallFountain,
    OutdoorKind::DeerStatue,
    OutdoorKind::BirdBlind,
    OutdoorKind::AfricanLilies,
    OutdoorKind::SwingBench,
    OutdoorKind::PicnicBlanket,
    OutdoorKind::MoonGate,
    OutdoorKind::ArcheryTarget,
    OutdoorKind::MushroomLog,
    OutdoorKind::MusicianStatue,
    OutdoorKind::CubeSculpture,
    OutdoorKind::ChalkDrawing,
    OutdoorKind::KoiPond,
    OutdoorKind::StoneSeats,
    OutdoorKind::DogDrinkingPost,
    OutdoorKind::ElephantStatue,
    OutdoorKind::Marigolds,
    OutdoorKind::PineCones,
    OutdoorKind::SpiralSculpture,
    OutdoorKind::AngelStatue,
    OutdoorKind::CroquetSet,
    OutdoorKind::ClimbingDome,
    OutdoorKind::OwlPost,
    OutdoorKind::LadderToss,
    OutdoorKind::WindSpinner,
    OutdoorKind::RabbitTopiary,
    OutdoorKind::AcornTree,
    OutdoorKind::KnotSculpture,
    OutdoorKind::ExplorerStatue,
    OutdoorKind::ThistlePatch,
    OutdoorKind::HangingTire,
    OutdoorKind::GroundJets,
    OutdoorKind::DiscBasket,
    OutdoorKind::RunnerStatue,
    OutdoorKind::SpunSugarCart,
    OutdoorKind::UprootedTree,
    OutdoorKind::SailSculpture,
    OutdoorKind::MemorialWall,
    OutdoorKind::SweptLeaves,
    OutdoorKind::IrisBed,
    OutdoorKind::StoneLantern,
    OutdoorKind::WaspNest,
    OutdoorKind::MosaicBench,
    OutdoorKind::CrawlTunnel,
    OutdoorKind::DancerStatue,
    OutdoorKind::TortoiseStatue,
    OutdoorKind::ViewpointSign,
    OutdoorKind::SteelFlower,
    OutdoorKind::EagleStatue,
    OutdoorKind::WallFountain,
    OutdoorKind::WaterRefillPost,
    OutdoorKind::MistArch,
    OutdoorKind::StreetPiano,
];
/// How much of a park there is to each of these, in square metres, and how far each is from
/// anything else that stands there at least, in metres.
const TO_A_THING_M2: f64 = 1_800.0;
const THINGS_APART_M: f64 = 6.0;

/// A place in metres.
pub(super) type Plan = (f64, f64);

/// What stands in the way in a park, in metres.
pub(super) struct InTheWay {
    /// The ends of each stretch of road or path, half how wide it is, and whether it is a path.
    ways: Vec<(Plan, Plan, f64, bool)>,
    walls: Vec<Vec<Plan>>,
}

impl InTheWay {
    /// The corners of each building that is there.
    pub(super) fn walls(&self) -> &[Vec<Plan>] {
        &self.walls
    }

    /// How far the middle of the nearest path is, in metres.
    pub(super) fn nearest_path_m(&self, at: Plan) -> f64 {
        let paths = self.ways.iter().filter(|(.., is_path)| *is_path);
        let away = paths.map(|(a, b, ..)| to_stretch(at, *a, *b).0);
        away.fold(f64::INFINITY, f64::min)
    }

    /// How far the middle of the nearest road that is no path is, in metres.
    pub(super) fn nearest_road_m(&self, at: Plan) -> f64 {
        let roads = self.ways.iter().filter(|(.., is_path)| !is_path);
        let away = roads.map(|(a, b, ..)| to_stretch(at, *a, *b).0);
        away.fold(f64::INFINITY, f64::min)
    }

    /// How far beyond the edge of the nearest road that is no path a place is, in metres, and the
    /// place on its middle that is nearest.
    pub(super) fn nearest_street(&self, at: Plan) -> Option<(f64, Plan)> {
        let streets = self.ways.iter().filter(|(.., is_path)| !is_path);
        streets
            .map(|(a, b, half_m, _)| {
                let (off_m, share) = to_stretch(at, *a, *b);
                let foot = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
                (off_m - half_m, foot)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Whether no building stands between two places.
    pub(super) fn is_in_sight(&self, at: Plan, from: Plan) -> bool {
        let steps = (at.0 - from.0).hypot(at.1 - from.1).ceil().max(1.0) as usize;
        (0..=steps).all(|step| {
            let share = step as f64 / steps as f64;
            let here = (
                at.0 + (from.0 - at.0) * share,
                at.1 + (from.1 - at.1) * share,
            );
            !self.walls.iter().any(|walls| inside(walls, here))
        })
    }

    /// Whether there is no building there.
    pub(super) fn is_wild(&self) -> bool {
        self.walls.is_empty()
    }

    /// Whether what reaches so far about a place keeps so far off the edge of every path, that
    /// of every road, and every wall, all in metres.
    pub(super) fn is_clear(
        &self,
        at: Plan,
        reach_m: f64,
        (paths_m, roads_m, walls_m): (f64, f64, f64),
    ) -> bool {
        self.ways.iter().all(|(a, b, half_m, is_path)| {
            let off_m = if *is_path { paths_m } else { roads_m };
            to_stretch(at, *a, *b).0 > half_m + reach_m + off_m
        }) && self.walls.iter().all(|walls| {
            let mut ends = walls.iter().zip(walls.iter().cycle().skip(1));
            !inside(walls, at) && ends.all(|(a, b)| to_stretch(at, *a, *b).0 > reach_m + walls_m)
        })
    }
}

/// The least and the most of something of these places.
pub(super) fn bound(corners: &[Plan], of: fn(&Plan) -> f64) -> (f64, f64) {
    let low = corners.iter().map(of).fold(f64::INFINITY, f64::min);
    let high = corners.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
    (low, high)
}

impl City<'_> {
    /// Puts tables in the parks, from land use rows. Call once the buildings, the sports
    /// grounds and the roads are in.
    pub fn add_picnic_tables(&mut self, rows: &[Row]) {
        for row in rows {
            if !text(row, "class").is_some_and(|class| HAVE_TABLES.contains(&class)) {
                continue;
            }
            let Some(Shape::Areas(areas)) = shape(row) else {
                continue;
            };
            for park in areas.iter().filter_map(|rings| rings.first()) {
                let first = self.standing.len();
                for at in self.tables_in(park) {
                    self.standing.push(Standing {
                        kind: FittingKind::PicnicTable,
                        point: point(at),
                        base_m: self.standing_m(at),
                        heading_rad: None,
                    });
                    self.summary.standing += 1;
                    self.summary.picnic_tables += 1;
                }
                self.add_park_things(park, first);
            }
        }
    }

    /// Puts the other things of a park there. Its tables are those that stand from `first` on.
    fn add_park_things(&mut self, park: &[Position], first: usize) {
        let Some(corner) = park.first().copied() else {
            return;
        };
        let corners: Vec<Plan> = park.iter().map(|at| self.metric.metres(*at)).collect();
        let (east, north) = (bound(&corners, |at| at.0), bound(&corners, |at| at.1));
        let there = self.in_the_way((east, north));
        let wanted = (area_m2(&self.metric, park).abs() / TO_A_THING_M2).ceil() as usize;
        let seed = seed_of(corner).rotate_left(17);
        let from = (chance(seed, 0) * IN_PARKS.len() as f64) as usize;
        let kinds = IN_PARKS.iter().cycle().skip(from);
        for (number, kind) in kinds.take(wanted.min(IN_PARKS.len())).enumerate() {
            let place = (0..TRIES).find_map(|attempt| {
                let draw = |salt: u64| chance(seed, (number as u64 * TRIES + attempt) * 4 + salt);
                let at = (
                    east.0 + (east.1 - east.0) * draw(1),
                    north.0 + (north.1 - north.0) * draw(2),
                );
                let place = self.metric.position(at);
                let is_apart = self.standing.iter().skip(first).all(|other| {
                    let other = (other.point.longitude_deg, other.point.latitude_deg);
                    self.metric.distance_m(other, place) > THINGS_APART_M
                });
                let reach_m = super::shore_things::reach_m(FittingKind::Outdoor(*kind));
                let has_room = is_apart
                    && self.has_room_for_a_table(park, &there, at)
                    && there.is_clear(at, reach_m, (0.0, FROM_ROADS_M, FROM_PATHS_M));
                has_room.then(|| (place, self.looks_at_a_path(&there, at)))
            });
            if let Some((at, heading_rad)) = place {
                self.standing.push(Standing {
                    kind: FittingKind::Outdoor(*kind),
                    point: point(at),
                    base_m: self.standing_m(at),
                    heading_rad: Some(heading_rad),
                });
                self.summary.standing += 1;
            }
        }
    }

    /// The compass direction from a place toward the nearest path or road, in radians.
    pub(super) fn looks_at_a_path(&self, there: &InTheWay, at: Plan) -> f64 {
        let nearest = (there.ways.iter())
            .map(|(a, b, ..)| (to_stretch(at, *a, *b), a, b))
            .min_by(|a, b| a.0.0.total_cmp(&b.0.0));
        nearest.map_or(0.0, |((_, share), a, b)| {
            let foot = (a.0 + (b.0 - a.0) * share, a.1 + (b.1 - a.1) * share);
            (foot.0 - at.0).atan2(foot.1 - at.1)
        })
    }

    /// Where the tables of one park stand.
    fn tables_in(&self, park: &[Position]) -> Vec<Position> {
        let Some(first) = park.first().copied() else {
            return Vec::new();
        };
        let corners: Vec<Plan> = park.iter().map(|at| self.metric.metres(*at)).collect();
        let (east, north) = (bound(&corners, |at| at.0), bound(&corners, |at| at.1));
        let there = self.in_the_way((east, north));
        let groups = (area_m2(&self.metric, park).abs() / TO_A_GROUP_M2).ceil() as usize;
        let groups = groups.min(MOST_GROUPS);
        let mut found = Vec::new();
        let mut placed = 0;
        for number in 0..TRIES * groups as u64 {
            if placed >= groups {
                break;
            }
            let seed = seed_of(first) ^ (number + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let draw = |salt: u64| chance(seed, salt);
            let middle = (
                east.0 + (east.1 - east.0) * draw(1),
                north.0 + (north.1 - north.0) * draw(2),
            );
            let turn = draw(3) * std::f64::consts::TAU;
            let count = 1 + (draw(4) * IN_A_GROUP as f64) as u64;
            let group: Vec<Position> = (0..count)
                .map(|table| {
                    // In a triangle about the middle.
                    let way = turn + table as f64 / count as f64 * std::f64::consts::TAU;
                    let out_m = if count > 1 { APART_M * 0.6 } else { 0.0 };
                    (middle.0 + way.sin() * out_m, middle.1 + way.cos() * out_m)
                })
                .filter(|at| self.has_room_for_a_table(park, &there, *at))
                .map(|at| self.metric.position(at))
                .collect();
            let is_by_another = found.iter().any(|at| {
                self.metric.distance_m(*at, self.metric.position(middle)) < GROUPS_APART_M
            });
            if group.len() as u64 == count && !is_by_another {
                found.extend(group);
                placed += 1;
            }
        }
        found
    }

    /// The roads and the walls in and by a park between these places.
    pub(super) fn in_the_way(&self, ((west, east), (south, north)): (Plan, Plan)) -> InTheWay {
        let is_by = |at: Plan| {
            (west - PATH_WITHIN_M..=east + PATH_WITHIN_M).contains(&at.0)
                && (south - PATH_WITHIN_M..=north + PATH_WITHIN_M).contains(&at.1)
        };
        let near = self.near();
        let low = self
            .metric
            .position((west - PATH_WITHIN_M, south - PATH_WITHIN_M));
        let high = self
            .metric
            .position((east + PATH_WITHIN_M, north + PATH_WITHIN_M));
        let (stretches, buildings) = near.within([low, high]);
        let ways = stretches.into_iter().filter_map(|(way, stretch)| {
            let way = self.ways.get(way)?;
            let [a, b] = [stretch, stretch + 1].map(|end| way.points.get(end));
            let (a, b) = (self.metric.metres(*a?), self.metric.metres(*b?));
            let is_past = |a: f64, b: f64, low: f64, high: f64| {
                a.min(b) < high + PATH_WITHIN_M && a.max(b) > low - PATH_WITHIN_M
            };
            let is_meant = is_past(a.0, b.0, west, east) && is_past(a.1, b.1, south, north);
            let half_m = f64::from(way.width_m) * 0.5;
            is_meant.then_some((a, b, half_m, way.kind == RoadKind::Path))
        });
        let walls = buildings
            .into_iter()
            .filter_map(|building| self.buildings.get(building))
            .map(|sited| {
                let corners = sited.building.footprint.iter();
                corners
                    .map(|corner| {
                        self.metric
                            .metres((corner.longitude_deg, corner.latitude_deg))
                    })
                    .collect::<Vec<Plan>>()
            })
            .filter(|walls| walls.iter().any(|at| is_by(*at)));
        InTheWay {
            ways: ways.collect(),
            walls: walls.collect(),
        }
    }

    fn has_room_for_a_table(&self, park: &[Position], there: &InTheWay, at: Plan) -> bool {
        let place = self.metric.position(at);
        if !self.within(place) || !inside(park, place) {
            return false;
        }
        let mut path_m = f64::INFINITY;
        for (a, b, half_m, is_path) in &there.ways {
            let away_m = to_stretch(at, *a, *b).0;
            let least_m = if *is_path { FROM_PATHS_M } else { FROM_ROADS_M };
            if away_m < half_m + least_m {
                return false;
            }
            path_m = path_m.min(away_m);
        }
        let is_level = || {
            let height_m = self.ground_m(place);
            [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)]
                .into_iter()
                .all(|(east, north)| {
                    let beside = (at.0 + east * LEVEL_OVER_M, at.1 + north * LEVEL_OVER_M);
                    let beside_m = self.ground_m(self.metric.position(beside));
                    (beside_m - height_m).abs() < LEVEL_WITHIN_M
                })
        };
        path_m < PATH_WITHIN_M
            && !self.is_on_a_ground(place)
            && !self.is_on_water(place)
            && there.walls.iter().all(|walls| {
                let mut ends = walls.iter().zip(walls.iter().cycle().skip(1));
                // Rings of metres are tested as those of degrees are.
                !inside(walls, at) && ends.all(|(a, b)| to_stretch(at, *a, *b).0 > FROM_WALLS_M)
            })
            && is_level()
    }
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::{at, square};
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    #[test]
    fn a_park_has_tables_by_its_path_and_none_on_it_or_in_the_building() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_buildings(&[square("school", (0.0, 20.0), 20.0)]);
        let mut wkb = vec![1, 2, 0, 0, 0, 2, 0, 0, 0];
        for east_m in [-200.0, 200.0] {
            let end = at(east_m, 0.0);
            wkb.extend(end.0.to_le_bytes());
            wkb.extend(end.1.to_le_bytes());
        }
        let text = |value: &str| Value::Text(value.to_owned());
        city.add_segments(&[vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            ("subtype".to_owned(), text("road")),
            ("class".to_owned(), text("footway")),
        ]]);
        city.add_picnic_tables(&[
            square("park", (0.0, 0.0), 120.0),
            square("golf_course", (150.0, 0.0), 60.0),
        ]);
        let is_table = |thing: &&Standing| thing.kind == FittingKind::PicnicTable;
        let tables: Vec<&Standing> = city.standing.iter().filter(is_table).collect();
        // The other things keep apart from those and from one another, and look at the path.
        let others: Vec<&Standing> = city.standing.iter().filter(|t| !is_table(t)).collect();
        assert!((5..=IN_PARKS.len()).contains(&others.len()), "{others:?}");
        for thing in &others {
            let here = (thing.point.longitude_deg, thing.point.latitude_deg);
            for other in city.standing.iter().filter(|other| other != thing) {
                let there = (other.point.longitude_deg, other.point.latitude_deg);
                assert!(city.metric.distance_m(here, there) > THINGS_APART_M);
            }
            let north_m = city.metric.metres(here).1 - city.metric.metres(at(0.0, 0.0)).1;
            let toward = thing.heading_rad.map(f64::cos).unwrap();
            assert!(toward * north_m.signum() < -0.99, "{thing:?}");
        }
        assert!((8..=24).contains(&tables.len()), "{tables:?}");
        for table in tables {
            let place = (table.point.longitude_deg, table.point.latitude_deg);
            let (middle, here) = (city.metric.metres(at(0.0, 0.0)), city.metric.metres(place));
            let (east_m, north_m) = (here.0 - middle.0, here.1 - middle.1);
            assert!(north_m.abs() > 2.0 && north_m.abs() < 25.0, "{north_m}");
            assert!(east_m.abs() < 121.0, "{east_m}");
            let in_school = east_m.abs() < 10.0 && (north_m - 20.0).abs() < 10.0;
            assert!(!in_school, "{east_m} {north_m}");
        }
    }
}
