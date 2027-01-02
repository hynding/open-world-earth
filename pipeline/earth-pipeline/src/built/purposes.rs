//! What buildings are for, as the map says it, and what that changes of them: the steep roof
//! and the tower of a church, the metal walls of a workshop, a greenhouse of glass, and mobile
//! homes with low roofs.

use super::platforms::Plan;
use super::{City, Position, Row, Sited, area_m2, chance, point, seed_of, text};
use ow_built::{Purpose, Roof};

/// The classes of buildings in the source that look like what they are for.
const CLASSES: [(Purpose, &[&str]); 7] = [
    (Purpose::Church, &["church", "chapel", "cathedral"]),
    (
        Purpose::Workshop,
        &["industrial", "warehouse", "factory", "hangar"],
    ),
    (Purpose::Glasshouse, &["greenhouse"]),
    (
        Purpose::School,
        &["school", "college", "university", "kindergarten"],
    ),
    (Purpose::Office, &["office", "government"]),
    (Purpose::Flats, &["apartments", "dormitory"]),
    (
        Purpose::House,
        &["house", "detached", "semidetached_house", "bungalow"],
    ),
];
/// The class of a mobile home.
const MOBILE_HOME: &str = "static_caravan";

/// How far the roof of a church rises, as a share of the width of what it is over, and the most
/// it does, in metres and as a share of all its height.
const CHURCH_RISE: f32 = 0.42;
const CHURCH_RISE_M: f32 = 6.5;
const CHURCH_RISE_SHARE: f32 = 0.5;
/// A church on at least this much ground has a tower, in square metres. Its side is this share
/// of the square root of that, between a least and a most in metres.
const TOWER_FROM_M2: f64 = 240.0;
const TOWER_SIDE: f64 = 0.16;
const TOWER_SIDE_M: (f64, f64) = (3.2, 5.2);
/// How far a tower stands out from the walls at its corner, in metres.
const TOWER_OUT_M: f64 = 0.35;
/// How much higher than the church its walls are, and how steep its roof is: how high that is
/// for each metre of its side.
const TOWER_OVER_M: f32 = 3.2;
const SPIRE_STEEP: f32 = 1.5;
/// The most that the walls of a tower are high, in metres.
const TOWER_MOST_M: f32 = 24.0;

/// Paints of metal walls, and of a greenhouse's panes, as sRGB.
const METAL_COLORS: [[u8; 3]; 7] = [
    [204, 206, 202],
    [186, 190, 188],
    [216, 208, 190],
    [160, 174, 182],
    [196, 184, 164],
    [148, 158, 150],
    [222, 220, 214],
];
const PANES: [u8; 3] = [186, 208, 204];
/// Paints of mobile homes, as sRGB, and how far their roofs rise, in metres.
const MOBILE_COLORS: [[u8; 3]; 5] = [
    [236, 234, 226],
    [214, 220, 222],
    [226, 216, 196],
    [198, 210, 200],
    [228, 222, 206],
];
const MOBILE_RISE_M: f32 = 0.55;

/// What the source says a building is for.
pub(super) fn purpose_of(row: &Row) -> Purpose {
    let class = text(row, "class").unwrap_or_default();
    let named = CLASSES.iter().find(|(_, names)| names.contains(&class));
    named.map_or(Purpose::Other, |(purpose, _)| *purpose)
}

/// Whether the source says that a building is a mobile home.
pub(super) fn is_mobile_home(row: &Row) -> bool {
    text(row, "class") == Some(MOBILE_HOME)
}

/// One of some colours, by where a building is.
fn one_of(colors: &[[u8; 3]], at: Position) -> Option<[u8; 3]> {
    let draw = chance(seed_of(at), 7) * colors.len() as f64;
    colors.get(draw as usize).copied()
}

/// Gives a building another roof that rises `rise_m`, no higher than it was.
fn roofed(sited: &mut Sited, roof: Roof, rise_m: f32) {
    let building = &mut sited.building;
    let was_m = if building.roof == Roof::Flat {
        0.0
    } else {
        building.roof_height_m
    };
    building.height_m += was_m - rise_m;
    building.roof = roof;
    building.roof_height_m = rise_m;
}

impl City<'_> {
    /// Makes a building look like what the source says it is for. `high_m` is how high it is
    /// over the ground, in metres. Returns the tower of a church that has one.
    pub(super) fn made_for(&self, row: &Row, sited: &mut Sited, high_m: f32) -> Option<Sited> {
        let has_roof = sited.is_measured || text(row, "roof_shape").is_some();
        let has_color = text(row, "facade_color").is_some();
        if is_mobile_home(row) {
            if !has_roof {
                roofed(sited, Roof::Gabled, MOBILE_RISE_M);
            }
            if !has_color && let Some(color) = one_of(&MOBILE_COLORS, sited.centre) {
                sited.building.wall_color = color;
            }
            return None;
        }
        let purpose = purpose_of(row);
        sited.building.purpose = purpose;
        match purpose {
            Purpose::Church => {
                if !has_roof {
                    let wide_m = self.narrow_side_m(sited) as f32;
                    let most_m = CHURCH_RISE_M.min(high_m * CHURCH_RISE_SHARE);
                    roofed(sited, Roof::Gabled, (wide_m * CHURCH_RISE).min(most_m));
                }
                self.tower_of(sited, high_m)
            }
            Purpose::Workshop => {
                if !has_color && let Some(color) = one_of(&METAL_COLORS, sited.centre) {
                    sited.building.wall_color = color;
                }
                None
            }
            Purpose::Glasshouse => {
                sited.building.wall_color = PANES;
                sited.building.roof_color = PANES;
                if !has_roof {
                    let wide_m = self.narrow_side_m(sited) as f32;
                    roofed(sited, Roof::Gabled, (wide_m * 0.25).min(high_m * 0.4));
                }
                None
            }
            _ => None,
        }
    }

    /// The corners of a building in metres.
    pub(super) fn corners_m(&self, sited: &Sited) -> Vec<Plan> {
        let corners = sited.building.footprint.iter();
        corners
            .map(|corner| {
                self.metric
                    .metres((corner.longitude_deg, corner.latitude_deg))
            })
            .collect()
    }

    /// About how wide a building is across its longest wall, in metres.
    fn narrow_side_m(&self, sited: &Sited) -> f64 {
        let corners = self.corners_m(sited);
        let sides = corners.iter().zip(corners.iter().cycle().skip(1));
        let longest_m = sides
            .map(|(a, b)| (b.0 - a.0).hypot(b.1 - a.1))
            .fold(1.0, f64::max);
        (sited.area_m2 / longest_m).min(sited.area_m2.sqrt())
    }

    /// The tower at a square corner of a church large enough for one.
    fn tower_of(&self, church: &Sited, high_m: f32) -> Option<Sited> {
        if church.area_m2 < TOWER_FROM_M2 {
            return None;
        }
        let side_m = church.area_m2.sqrt() * TOWER_SIDE;
        let side_m = side_m.clamp(TOWER_SIDE_M.0, TOWER_SIDE_M.1);
        let corners = self.corners_m(church);
        let count = corners.len();
        let first = (chance(seed_of(church.centre), 8) * count as f64) as usize;
        let ring: Vec<Position> = (0..count).find_map(|step| {
            let corner = |by: usize| corners.get((first + step + by) % count).copied();
            let (before, at, after) = (corner(count - 1)?, corner(0)?, corner(1)?);
            let way = |to: Plan| {
                let long_m = (to.0 - at.0).hypot(to.1 - at.1);
                let way = ((to.0 - at.0) / long_m, (to.1 - at.1) / long_m);
                (long_m > side_m * 1.5).then_some(way)
            };
            let (a, b) = (way(before)?, way(after)?);
            // Square, and one that the building is within.
            let is_square = (a.0 * b.0 + a.1 * b.1).abs() < 0.1;
            let place = |along: f64, aside: f64| {
                self.metric.position((
                    at.0 + a.0 * along + b.0 * aside,
                    at.1 + a.1 * along + b.1 * aside,
                ))
            };
            let outline = church.building.footprint.iter();
            let outline: Vec<Position> = outline
                .map(|corner| (corner.longitude_deg, corner.latitude_deg))
                .collect();
            let is_within = super::inside(&outline, place(side_m * 0.5, side_m * 0.5));
            let (low, high) = (-TOWER_OUT_M, side_m - TOWER_OUT_M);
            (is_square && is_within).then(|| {
                vec![
                    place(low, low),
                    place(high, low),
                    place(high, high),
                    place(low, high),
                ]
            })
        })?;
        let mut tower = church.clone();
        tower.area_m2 = area_m2(&self.metric, &ring).abs();
        tower.centre = super::centre(&ring);
        let building = &mut tower.building;
        building.footprint = ring.iter().map(|at| point(*at)).collect();
        // The walls of the church go up from its base; those of its tower go on.
        let over_ground_m = (high_m + TOWER_OVER_M).min(TOWER_MOST_M.max(high_m + 1.0));
        let in_ground_m = building.height_m + building.roof_height_m - high_m;
        building.height_m = over_ground_m + in_ground_m.max(0.0);
        building.roof = Roof::Pyramid;
        building.roof_height_m = side_m as f32 * SPIRE_STEEP;
        Some(tower)
    }
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::square;
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    #[test]
    fn a_church_has_a_tower_and_others_are_what_the_map_says() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let sized = |class: &str, east_m: f64, half_m: f64| {
            let mut row = square(class, (east_m, 0.0), half_m);
            row.push(("height".to_owned(), Value::Float(10.0)));
            row
        };
        city.add_buildings(&[
            sized("church", 0.0, 10.0),
            sized("church", 200.0, 6.0),
            sized("warehouse", 400.0, 20.0),
            sized("greenhouse", -200.0, 6.0),
            sized("house", -400.0, 6.0),
        ]);
        let purposes: Vec<Purpose> = city.buildings.iter().map(|b| b.building.purpose).collect();
        let church = Purpose::Church;
        assert_eq!(
            purposes,
            [
                church,
                church,
                church,
                Purpose::Workshop,
                Purpose::Glasshouse,
                Purpose::House
            ]
        );
        let [nave, tower, small, ..] = city.buildings.as_slice() else {
            panic!("three of churches");
        };
        assert_eq!(
            (nave.building.roof, tower.building.roof),
            (Roof::Gabled, Roof::Pyramid)
        );
        let top = |sited: &Sited| sited.building.height_m + sited.building.roof_height_m;
        // As high as the map has it, and the tower higher.
        assert!((top(nave) - top(small)).abs() < 0.5);
        assert!(top(tower) > top(nave) + TOWER_OVER_M);
        assert!(tower.area_m2 < 30.0, "{}", tower.area_m2);
    }
}
