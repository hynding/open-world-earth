//! Picnic tables, which the source does not have: they are put in its parks, a few together,
//! on level grass by the paths.

use super::{
    City, Position, Row, Shape, area_m2, chance, inside, point, seed_of, shape, text, to_stretch,
};
use ow_built::{FittingKind, RoadKind, Standing};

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

/// A place in metres.
type Plan = (f64, f64);

/// What stands in the way in a park, in metres.
struct InTheWay {
    /// The ends of each stretch of road or path, half how wide it is, and whether it is a path.
    ways: Vec<(Plan, Plan, f64, bool)>,
    walls: Vec<Vec<Plan>>,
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
                for at in self.tables_in(park) {
                    self.standing.push(Standing {
                        kind: FittingKind::PicnicTable,
                        point: point(at),
                        base_m: self.standing_m(at),
                    });
                    self.summary.standing += 1;
                    self.summary.picnic_tables += 1;
                }
            }
        }
    }

    /// Where the tables of one park stand.
    fn tables_in(&self, park: &[Position]) -> Vec<Position> {
        let Some(first) = park.first().copied() else {
            return Vec::new();
        };
        let corners: Vec<Plan> = park.iter().map(|at| self.metric.metres(*at)).collect();
        let bound = |of: fn(&Plan) -> f64| {
            let low = corners.iter().map(of).fold(f64::INFINITY, f64::min);
            let high = corners.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
            (low, high)
        };
        let (east, north) = (bound(|at| at.0), bound(|at| at.1));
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
    fn in_the_way(&self, ((west, east), (south, north)): (Plan, Plan)) -> InTheWay {
        let is_by = |at: Plan| {
            (west - PATH_WITHIN_M..=east + PATH_WITHIN_M).contains(&at.0)
                && (south - PATH_WITHIN_M..=north + PATH_WITHIN_M).contains(&at.1)
        };
        let ways = self.ways.iter().flat_map(|way| {
            let half_m = f64::from(way.width_m) * 0.5;
            way.points.windows(2).filter_map(move |pair| {
                let [a, b] = pair else { return None };
                let (a, b) = (self.metric.metres(*a), self.metric.metres(*b));
                let is_past = |a: f64, b: f64, low: f64, high: f64| {
                    a.min(b) < high + PATH_WITHIN_M && a.max(b) > low - PATH_WITHIN_M
                };
                let is_meant = is_past(a.0, b.0, west, east) && is_past(a.1, b.1, south, north);
                is_meant.then_some((a, b, half_m, way.kind == RoadKind::Path))
            })
        });
        let walls = self
            .buildings
            .iter()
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
            && !self.car_parks.iter().any(|lot| inside(&lot.outline, place))
            && !self.waters.iter().any(|water| inside(water, place))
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
        let tables = &city.standing;
        assert!((8..=24).contains(&tables.len()), "{tables:?}");
        for table in tables {
            assert_eq!(table.kind, FittingKind::PicnicTable);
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
