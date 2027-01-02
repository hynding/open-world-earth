//! Helipads: the source has them as outlines or points, without saying what
//! they are on. Most are on a roof.

use super::{City, Position, Row, Shape, Sited, centre, inside, point, shape, text};
use ow_built::{FittingKind, PAD_RADIUS_M, Roof, Standing};

/// How near two pads may lie, by their middles, in metres.
const APART_M: f64 = 2.0 * PAD_RADIUS_M;

/// How far the middle of a building may be from a pad on its roof, in metres.
const NEAR_M: f64 = 250.0;

impl City<'_> {
    /// Takes the helipads among infrastructure rows.
    pub fn find_helipads(&mut self, rows: &[Row]) {
        for row in rows {
            if text(row, "class") != Some("helipad") {
                continue;
            }
            let middles: Vec<Position> = match shape(row) {
                Some(Shape::Point(at)) => vec![at],
                Some(Shape::Areas(areas)) => areas
                    .iter()
                    .filter_map(|rings| Some(centre(rings.first()?)))
                    .collect(),
                _ => Vec::new(),
            };
            for at in middles {
                let alone = self
                    .helipads
                    .iter()
                    .all(|other| self.metric.distance_m(*other, at) > APART_M);
                if alone && self.within(at) {
                    self.helipads.push(at);
                }
            }
        }
    }

    /// Puts the helipads on what is under them. A roof with a pad on it is
    /// flat, whatever else was made up for it. Call once the buildings are in
    /// and before the roads.
    pub fn add_helipads(&mut self) {
        for at in std::mem::take(&mut self.helipads) {
            let mut base_m = self.standing_m(at);
            let metric = self.metric;
            let under = self
                .buildings
                .iter_mut()
                .filter(|sited| sited.building.roof != Roof::Deck)
                .filter(|sited| metric.distance_m(sited.centre, at) < NEAR_M)
                .filter(|sited| {
                    let ring: Vec<Position> = sited
                        .building
                        .footprint
                        .iter()
                        .map(|corner| (corner.longitude_deg, corner.latitude_deg))
                        .collect();
                    inside(&ring, at)
                })
                .max_by(|a, b| {
                    let top = |sited: &&mut Sited| sited.building.base_m + sited.building.height_m;
                    top(a).total_cmp(&top(b))
                });
            if let Some(sited) = under {
                sited.building.roof = Roof::Flat;
                sited.building.roof_height_m = 0.0;
                base_m = sited.building.base_m + sited.building.height_m;
            }
            self.standing.push(Standing {
                kind: FittingKind::Helipad,
                point: point(at),
                base_m,
                heading_rad: None,
            });
            self.summary.standing += 1;
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    /// A place by metres east and north of the middle of the tests.
    pub(in crate::built) fn at(east_m: f64, north_m: f64) -> Position {
        let metre = 1.0 / super::super::METRES_PER_DEGREE;
        (
            -118.49 + east_m * metre / 34.05_f64.to_radians().cos(),
            34.05 + north_m * metre,
        )
    }

    /// A square area `half_m` metres from its middle to each side.
    pub(in crate::built) fn square(class: &str, middle: (f64, f64), half_m: f64) -> Row {
        let mut wkb = vec![1, 3, 0, 0, 0, 1, 0, 0, 0, 5, 0, 0, 0];
        for (east, north) in [
            (-1.0, -1.0),
            (1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
            (-1.0, -1.0),
        ] {
            let corner = at(middle.0 + east * half_m, middle.1 + north * half_m);
            wkb.extend(corner.0.to_le_bytes());
            wkb.extend(corner.1.to_le_bytes());
        }
        vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            ("class".to_owned(), Value::Text(class.to_owned())),
        ]
    }

    #[test]
    fn a_helipad_is_on_the_roof_under_it_or_on_the_ground() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let pads = [
            square("helipad", (0.0, 0.0), 6.0),
            // The same one again, as the source sometimes has it.
            square("helipad", (3.0, 0.0), 8.0),
            square("helipad", (200.0, 0.0), 6.0),
            square("bench", (400.0, 0.0), 1.0),
        ];
        city.find_helipads(&pads);
        let mut tower = square("hospital", (0.0, 0.0), 20.0);
        tower.push(("height".to_owned(), Value::Float(40.0)));
        tower.push(("roof_shape".to_owned(), Value::Text("hipped".to_owned())));
        city.add_buildings(&[tower]);
        city.add_helipads();
        let sited = &city.buildings[0].building;
        assert_eq!((sited.roof, sited.roof_height_m), (Roof::Flat, 0.0));
        let top_m = sited.base_m + sited.height_m;
        let made: Vec<_> = city
            .standing
            .iter()
            .map(|pad| (pad.kind, pad.base_m))
            .collect();
        assert_eq!(made.len(), 2, "{made:?}");
        assert!(made.iter().all(|pad| pad.0 == FittingKind::Helipad));
        assert_eq!(made[0].1, top_m);
        assert!((made[1].1 - city.standing_m(at(200.0, 0.0))).abs() < 0.01);
    }
}
