//! Flagpoles, which the source does not have: they are put where it has places of the kind
//! that fly a flag, between the building and the street.

use super::{City, Position, Row, Shape, Sited, inside, point, shape, to_stretch};
use crate::sources::overture::column;
use earth_table_parquet::Value;
use ow_built::{FittingKind, RoadKind, Standing};

/// The categories of the places that have a flagpole.
const FLY_A_FLAG: [&str; 17] = [
    "car_dealer",
    "central_government_office",
    "courthouse",
    "elementary_school",
    "fire_department",
    "high_school",
    "hotel",
    "library",
    "local_and_state_government_offices",
    "middle_school",
    "museum",
    "police_department",
    "post_office",
    "public_school",
    "school",
    "town_hall",
    "veterans_organization",
];

/// How near two poles may be, in metres: one campus is often several places.
const APART_M: f64 = 90.0;
/// How far a street may be from the place, in metres.
const STREET_WITHIN_M: f64 = 90.0;
/// How far from the edge of the street poles are tried, in metres: past its pavement.
const OUT_M: [f64; 4] = [5.5, 7.0, 9.0, 12.0];
/// How far along the street from the place they are tried, in metres.
const ALONG_M: [f64; 7] = [0.0, 6.0, -6.0, 12.0, -12.0, 20.0, -20.0];
/// How far a pole is from any wall, and from the edge of any road, at least, in metres.
const FROM_WALLS_M: f64 = 1.5;
const FROM_ROADS_M: f64 = 1.0;
/// How far from one building's middle its walls are looked at, in metres.
const NEAR_M: f64 = 250.0;

/// A place in metres.
type Plan = (f64, f64);

fn flies_a_flag(row: &Row) -> bool {
    column(row, "categories")
        .and_then(|categories| categories.get("primary"))
        .and_then(Value::as_str)
        .is_some_and(|kind| FLY_A_FLAG.contains(&kind))
}

impl City<'_> {
    /// Puts up the flagpoles, from place rows. Call after the buildings and the roads.
    pub fn add_flagpoles(&mut self, rows: &[Row]) {
        let mut poles: Vec<Position> = Vec::new();
        for row in rows.iter().filter(|row| flies_a_flag(row)) {
            let Some(Shape::Point(place)) = shape(row) else {
                continue;
            };
            let is_near = |pole: &Position| self.metric.distance_m(*pole, place) < APART_M;
            if !self.within(place) || poles.iter().any(is_near) {
                continue;
            }
            poles.extend(self.pole_for(place));
        }
        for at in poles {
            self.standing.push(Standing {
                kind: FittingKind::FlagPole,
                point: point(at),
                base_m: self.standing_m(at),
                heading_rad: None,
            });
            self.summary.standing += 1;
            self.summary.flagpoles += 1;
        }
    }

    /// Where the pole of a place stands, if there is room for one by its street.
    fn pole_for(&self, place: Position) -> Option<Position> {
        let here = self.metric.metres(place);
        let near = |at: &Position| self.metric.distance_m(*at, place) < NEAR_M;
        let by = |far: f64| self.metric.position((here.0 + far, here.1 + far));
        let (stretches, buildings) = self.near().within([by(-NEAR_M), by(NEAR_M)]);
        let mut ways: Vec<usize> = stretches.into_iter().map(|(way, _)| way).collect();
        ways.dedup();
        let roads: Vec<(Plan, Plan, f64, bool)> = ways
            .into_iter()
            .filter_map(|way| self.ways.get(way))
            .filter(|way| way.points.iter().any(near))
            .flat_map(|way| {
                let is_street = matches!(
                    way.kind,
                    RoadKind::Major | RoadKind::Minor | RoadKind::Residential
                );
                let half_m = f64::from(way.width_m) * 0.5;
                way.points.windows(2).filter_map(move |pair| match pair {
                    [a, b] => Some((
                        self.metric.metres(*a),
                        self.metric.metres(*b),
                        half_m,
                        is_street,
                    )),
                    _ => None,
                })
            })
            .collect();
        let edge_m =
            |at: Plan, road: &(Plan, Plan, f64, bool)| to_stretch(at, road.0, road.1).0 - road.2;
        let street = roads
            .iter()
            .filter(|road| road.3)
            .min_by(|a, b| edge_m(here, a).total_cmp(&edge_m(here, b)))
            .filter(|street| edge_m(here, street) < STREET_WITHIN_M)?;
        let (from, to, half_m, _) = *street;
        let long_m = (to.0 - from.0).hypot(to.1 - from.1).max(1e-6);
        let way = ((to.0 - from.0) / long_m, (to.1 - from.1) / long_m);
        let along_m = (here.0 - from.0) * way.0 + (here.1 - from.1) * way.1;
        let along_m = along_m.clamp(0.0, long_m);
        let is_left = way.0 * (here.1 - from.1) - way.1 * (here.0 - from.0) > 0.0;
        let side = if is_left { 1.0 } else { -1.0 };
        let walls: Vec<Vec<Position>> = buildings
            .into_iter()
            .filter_map(|building| self.buildings.get(building))
            .filter(|sited| self.metric.distance_m(sited.centre, place) < NEAR_M)
            .map(|sited: &Sited| {
                let corners = sited.building.footprint.iter();
                corners
                    .map(|corner| (corner.longitude_deg, corner.latitude_deg))
                    .collect()
            })
            .chain(self.aprons())
            .collect();
        let is_clear = |at: Plan| {
            let place = self.metric.position(at);
            roads.iter().all(|road| edge_m(at, road) > FROM_ROADS_M)
                && walls.iter().all(|ring| {
                    let ends = ring.iter().zip(ring.iter().cycle().skip(1));
                    let mut away_m = ends.map(|(a, b)| {
                        to_stretch(at, self.metric.metres(*a), self.metric.metres(*b)).0
                    });
                    away_m.all(|away_m| away_m > FROM_WALLS_M) && !inside(ring, place)
                })
        };
        ALONG_M
            .iter()
            .flat_map(|along| OUT_M.map(|out_m| (along_m + along, (half_m + out_m) * side)))
            .map(|(along_m, out_m)| {
                (
                    from.0 + way.0 * along_m - way.1 * out_m,
                    from.1 + way.1 * along_m + way.0 * out_m,
                )
            })
            .find(|at| is_clear(*at))
            .map(|at| self.metric.position(at))
    }
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::{at, square};
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use ow_geo::GeoRect;

    fn place(kind: &str, (east_m, north_m): Plan) -> Row {
        let position = at(east_m, north_m);
        let mut wkb = vec![1, 1, 0, 0, 0];
        wkb.extend(position.0.to_le_bytes());
        wkb.extend(position.1.to_le_bytes());
        let kinds = vec![("primary".to_owned(), Value::Text(kind.to_owned()))];
        vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            ("categories".to_owned(), Value::Record(kinds)),
        ]
    }

    #[test]
    fn a_school_has_a_pole_between_its_walls_and_its_street() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        city.add_buildings(&[square("school", (0.0, 40.0), 20.0)]);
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
            ("class".to_owned(), text("residential")),
        ]]);
        let before = city.standing.len();
        city.add_flagpoles(&[
            place("elementary_school", (0.0, 40.0)),
            // The same one again under another name.
            place("school", (10.0, 45.0)),
            place("bakery", (150.0, 20.0)),
        ]);
        let poles = &city.standing[before..];
        assert_eq!(poles.len(), 1, "{poles:?}");
        assert_eq!(poles[0].kind, FittingKind::FlagPole);
        let north_m = (poles[0].point.latitude_deg - 34.05) * 110_900.0;
        assert!(north_m > 6.0 && north_m < 19.0, "{north_m}");
    }
}
