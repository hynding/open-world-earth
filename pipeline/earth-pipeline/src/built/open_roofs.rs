//! Buildings that are open at the sides: the roofs on posts of gas stations, markets and car
//! ports, with the pumps under them, and garages for cars on several floors.

use super::platforms::Plan;
use super::{City, Position, Row, Sited, chance, point, seed_of, text};
use ow_built::{FittingKind, PavedKind, Roof, Standing};

/// How thick a roof on posts is, and how much room there is under it at least, in metres.
const ROOF_THICK_M: f32 = 0.55;
const LEAST_UNDER_M: f32 = 2.4;
/// How far posts go into the ground, in metres.
const POST_DEEP_M: f32 = 0.4;
/// The height of a floor of a garage for cars, and of the wall round the edge of each with the
/// floor it stands on, in metres.
const FLOOR_M: f32 = 3.1;
const EDGE_M: f32 = 0.95;
/// The least area of a garage with open floors, in square metres, and the least height of one,
/// in metres.
const GARAGE_FROM_M2: f64 = 300.0;
const GARAGE_FROM_M: f32 = 4.0;
/// The most floors of one.
const MOST_FLOORS: u32 = 9;
/// What roofs on posts are painted at the edge, those of gas stations, and the top of them, as
/// sRGB.
const EDGE_COLOR: [u8; 3] = [214, 212, 206];
const STATION_COLORS: [[u8; 3]; 5] = [
    [196, 38, 34],
    [28, 78, 160],
    [22, 116, 74],
    [226, 174, 34],
    [214, 98, 30],
];
const TOP_COLOR: [u8; 3] = [188, 186, 180];
/// The edges and the floors of garages, as sRGB.
const GARAGE_COLORS: [[u8; 3]; 3] = [[186, 182, 172], [170, 168, 162], [198, 188, 170]];
const DRIVEN_COLOR: [u8; 3] = [112, 112, 112];
/// A roof this near a gas station of the map is over its pumps, in metres.
const STATION_WITHIN_M: f64 = 45.0;
/// The least and the greatest area of such a roof, in square metres.
const STATION_M2: (f64, f64) = (45.0, 700.0);
/// How far apart pumps stand along a roof, how far apart rows of them are, and how far from its
/// edge they keep, in metres.
const PUMPS_EVERY_M: f64 = 6.5;
const ROWS_EVERY_M: f64 = 8.0;
const FROM_EDGE_M: f64 = 1.8;
/// How far beyond the corners of the roof the ground of a gas station is paved, in metres.
const PAVED_BEYOND_M: f64 = 4.0;

/// What a building with open sides is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Roof,
    Garage,
}

/// What the map says of a building, if it is one with open sides.
fn open_as(row: &Row, area_m2: f64, high_m: f32) -> Option<Open> {
    match text(row, "class")? {
        "roof" | "carport" => Some(Open::Roof),
        "parking" if area_m2 >= GARAGE_FROM_M2 && high_m >= GARAGE_FROM_M => Some(Open::Garage),
        _ => None,
    }
}

impl City<'_> {
    /// What a building is made of: itself, or a slab for each floor and roof of one that is
    /// open at the sides. `high_m` is how high it is over the ground, in metres.
    pub(super) fn opened(&self, row: &Row, sited: Sited, high_m: f32) -> Vec<Sited> {
        let Some(open) = open_as(row, sited.area_m2, high_m) else {
            return vec![sited];
        };
        let corners = &sited.building.footprint;
        let stands = corners
            .iter()
            .map(|corner| self.standing_m((corner.longitude_deg, corner.latitude_deg)));
        let (low_m, top_m) = stands.fold((f32::MAX, f32::MIN), |(low, top), at| {
            (low.min(at), top.max(at))
        });
        let slab = |under_m: f32, thick_m: f32, deep_m: f32, colors: [[u8; 3]; 2]| {
            let mut slab = sited.clone();
            slab.building.base_m = under_m;
            slab.building.height_m = thick_m;
            slab.building.roof = Roof::Deck;
            slab.building.roof_height_m = deep_m;
            [slab.building.wall_color, slab.building.roof_color] = colors;
            slab
        };
        match open {
            Open::Roof => {
                let under_m = (low_m + high_m - ROOF_THICK_M).max(top_m + LEAST_UNDER_M);
                let deep_m = under_m - low_m + POST_DEEP_M;
                vec![slab(under_m, ROOF_THICK_M, deep_m, [EDGE_COLOR, TOP_COLOR])]
            }
            Open::Garage => {
                let first_m = top_m + LEAST_UNDER_M;
                let above_m = (low_m + high_m - EDGE_M - first_m).max(0.0);
                let floors = ((above_m / FLOOR_M).round() as u32 + 1).min(MOST_FLOORS);
                let draw = chance(seed_of(sited.centre), 3) * GARAGE_COLORS.len() as f64;
                let edge = GARAGE_COLORS
                    .get(draw as usize)
                    .copied()
                    .unwrap_or(EDGE_COLOR);
                (0..floors)
                    .map(|floor| {
                        let under_m = first_m + floor as f32 * FLOOR_M;
                        let deep_m = if floor == 0 {
                            under_m - low_m + POST_DEEP_M
                        } else {
                            FLOOR_M - EDGE_M
                        };
                        slab(under_m, EDGE_M, deep_m, [edge, DRIVEN_COLOR])
                    })
                    .collect()
            }
        }
    }

    /// Paints the roofs over the pumps of gas stations, and has pumps stand under them. The
    /// buildings are to be in.
    pub(super) fn add_pumps(&mut self, stations: &[Position]) {
        let mut pumps = Vec::new();
        let mut paved = Vec::new();
        for index in 0..self.buildings.len() {
            let Some(sited) = self.buildings.get(index) else {
                continue;
            };
            let building = &sited.building;
            let is_over_pumps = building.roof == Roof::Deck
                && building.wall_color == EDGE_COLOR
                && (STATION_M2.0..STATION_M2.1).contains(&sited.area_m2)
                && stations
                    .iter()
                    .any(|at| self.metric.distance_m(*at, sited.centre) < STATION_WITHIN_M);
            if !is_over_pumps {
                continue;
            }
            let ring: Vec<Position> = building
                .footprint
                .iter()
                .map(|corner| (corner.longitude_deg, corner.latitude_deg))
                .collect();
            pumps.extend(self.pumps_under(&ring));
            let middle = self.metric.metres(sited.centre);
            let beyond = |corner: &Position| {
                let at = self.metric.metres(*corner);
                let (east, north) = (at.0 - middle.0, at.1 - middle.1);
                let share = 1.0 + PAVED_BEYOND_M / east.hypot(north).max(1.0);
                self.metric
                    .position((middle.0 + east * share, middle.1 + north * share))
            };
            paved.push(ring.iter().map(beyond).collect());
            let draw = chance(seed_of(sited.centre), 5) * STATION_COLORS.len() as f64;
            if let (Some(color), Some(sited)) = (
                STATION_COLORS.get(draw as usize),
                self.buildings.get_mut(index),
            ) {
                sited.building.wall_color = *color;
            }
        }
        self.summary.pumps = pumps.len();
        self.standing.extend(pumps);
        for outline in paved {
            self.pave(PavedKind::Forecourt, outline);
        }
    }

    /// Paves the ground under garages with open floors. The buildings are to be in.
    pub(super) fn pave_garages(&mut self) {
        let is_garage = |sited: &&Sited| {
            let building = &sited.building;
            building.roof == Roof::Deck && building.roof_color == DRIVEN_COLOR
        };
        let mut grounds: Vec<Vec<Position>> = Vec::new();
        let mut last = None;
        // The floors of one come one after the other.
        for sited in self.buildings.iter().filter(is_garage) {
            if last.replace(sited.centre) == Some(sited.centre) {
                continue;
            }
            let corners = sited.building.footprint.iter();
            let corners = corners.map(|corner| (corner.longitude_deg, corner.latitude_deg));
            grounds.push(corners.collect());
        }
        for outline in grounds {
            self.pave(PavedKind::Garage, outline);
        }
    }

    /// The pumps under a roof, in rows along its longest side.
    fn pumps_under(&self, ring: &[Position]) -> Vec<Standing> {
        let corners: Vec<Plan> = ring.iter().map(|at| self.metric.metres(*at)).collect();
        let sides = corners.iter().zip(corners.iter().cycle().skip(1));
        let Some((_, way)) = sides
            .map(|(a, b)| {
                let long_m = (b.0 - a.0).hypot(b.1 - a.1);
                (long_m, ((b.0 - a.0) / long_m, (b.1 - a.1) / long_m))
            })
            .filter(|(long_m, _)| *long_m > 1.0)
            .max_by(|a, b| a.0.total_cmp(&b.0))
        else {
            return Vec::new();
        };
        let spread = |of: &dyn Fn(&Plan) -> f64| {
            let all = corners.iter().map(of);
            all.fold((f64::MAX, f64::MIN), |(low, high), at| {
                (low.min(at), high.max(at))
            })
        };
        let along = spread(&|at| at.0 * way.0 + at.1 * way.1);
        let aside = spread(&|at| at.1 * way.0 - at.0 * way.1);
        // The places of a row, evenly to both sides of the middle.
        let places = |(low, high): (f64, f64), every_m: f64| {
            let room_m = (high - low - FROM_EDGE_M * 2.0).max(0.0);
            let steps = (room_m / every_m).floor() as u32;
            let first_m = (low + high) * 0.5 - f64::from(steps) * every_m * 0.5;
            (0..=steps).map(move |step| first_m + f64::from(step) * every_m)
        };
        places(aside, ROWS_EVERY_M)
            .flat_map(|aside_m| places(along, PUMPS_EVERY_M).map(move |along_m| (along_m, aside_m)))
            .map(|(along_m, aside_m)| {
                self.metric.position((
                    way.0 * along_m - way.1 * aside_m,
                    way.1 * along_m + way.0 * aside_m,
                ))
            })
            .filter(|at| super::inside(ring, *at))
            .map(|at| Standing {
                kind: FittingKind::Pump,
                point: point(at),
                base_m: self.standing_m(at),
                heading_rad: None,
            })
            .collect()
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
    fn a_gas_station_has_a_roof_on_posts_over_its_pumps_and_a_garage_has_floors() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let sized = |class: &str, east_m: f64, half_m: f64, high_m: f64| {
            let mut row = square(class, (east_m, 0.0), half_m);
            row.push(("height".to_owned(), Value::Float(high_m)));
            row
        };
        city.add_buildings(&[
            sized("roof", 0.0, 8.0, 5.5),
            sized("roof", 300.0, 8.0, 5.5),
            sized("parking", -300.0, 20.0, 13.0),
            sized("parking", -500.0, 5.0, 13.0),
        ]);
        city.add_car_parks(&[]);
        city.add_pumps(&[at(20.0, 0.0)]);
        // Under the garage and under the pumps.
        assert_eq!(city.car_park_outlines().count(), 2);
        let decks = |east_m: f64| -> Vec<&Sited> {
            let near = |sited: &&Sited| city.metric.distance_m(sited.centre, at(east_m, 0.0)) < 5.0;
            city.buildings.iter().filter(near).collect()
        };
        let (station, market, garage) = (decks(0.0), decks(300.0), decks(-300.0));
        assert_eq!((station.len(), market.len()), (1, 1));
        for roof in [station[0], market[0]] {
            assert_eq!(roof.building.roof, Roof::Deck);
            let under_m = roof.building.base_m - city.standing_m(roof.centre);
            assert!(under_m > 2.0 && roof.building.roof_height_m > under_m - 0.5);
        }
        assert!(STATION_COLORS.contains(&station[0].building.wall_color));
        assert_eq!(market[0].building.wall_color, EDGE_COLOR);
        assert!((3..=5).contains(&garage.len()), "{}", garage.len());
        // A small one is walled, as any other building.
        assert_eq!(decks(-500.0)[0].building.roof, Roof::Flat);
        let pumps: Vec<_> = city
            .standing
            .iter()
            .filter(|thing| thing.kind == FittingKind::Pump)
            .collect();
        assert!((2..=6).contains(&pumps.len()), "{}", pumps.len());
        for pump in pumps {
            let place = (pump.point.longitude_deg, pump.point.latitude_deg);
            assert!(city.metric.distance_m(place, at(0.0, 0.0)) < 8.0);
        }
    }
}
