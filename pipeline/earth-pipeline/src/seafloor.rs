//! A sea floor where the height sources have none.
//!
//! The detailed heights are flat at the sea's surface, and the global ones
//! are too this close to the shore. So that there is water to swim in, the
//! floor is modelled from the one thing that is known, the shoreline: it
//! deepens with the distance to the nearest land. It is not a survey.

use crate::built::harbours::{HARBOUR_AT_OR_BELOW_M, Harbours};
use ow_geo::{GeoRect, MEAN_RADIUS_M};

/// Heights at or below this, in metres, are the sea in the detailed source,
/// which flattens open water to within a few centimetres of zero.
pub const SEA_AT_OR_BELOW_M: f32 = 0.1;
/// Heights up to this, in metres, are the sea as well where everything round
/// them is this low: here and there the detailed source bridges the water
/// between two surveys with a sheet a little above it.
pub const SHEET_AT_OR_BELOW_M: f32 = 0.3;
/// The spacing of the distance grid, in metres.
const CELL_M: f64 = 10.0;
/// How much deeper the floor gets for each metre from the shore, near it.
const SHORE_SLOPE: f32 = 0.03;
/// The distance from the shore, in metres, where the floor levels off.
const SHELF_STARTS_M: f32 = 300.0;
/// How much deeper the floor gets for each metre from the shore, beyond
/// that.
const SHELF_SLOPE: f32 = 0.008;
/// How much deeper the floor gets for each metre from where the detailed heights end. It is
/// steep, so that no shallows show out at sea from above.
const END_SLOPE: f32 = 0.12;
/// How much deeper the floor of a harbour gets for each metre from its wall, and how deep it is
/// dug, in metres.
const HARBOUR_SLOPE: f32 = 0.4;
const HARBOUR_DEEP_M: f32 = 4.0;
/// The cost of one step along a row or column, and of one diagonal step,
/// in the chamfer distance (3 and 4 approximate 1 and the square root of 2).
const CHAMFER: (u32, u32) = (3, 4);

/// How far every point of the sea is from land, over one area.
#[derive(Debug, Clone)]
pub struct SeaFloor {
    west_deg: f64,
    south_deg: f64,
    /// Degrees of longitude and of latitude between grid points.
    step_deg: (f64, f64),
    columns: usize,
    rows: usize,
    /// Metres to the nearest land for each grid point, in rows from the
    /// south; zero on land.
    from_land_m: Vec<f32>,
    /// The same to the nearest place with no data and to the edge of the area.
    from_end_m: Vec<f32>,
    harbours: Harbours,
}

impl SeaFloor {
    /// Measures the sea inside `area`. `height_m` gives the detailed height
    /// at a latitude and longitude in degrees, or `None` where there is no
    /// data. The floor rises back to the surface at the edge of what is
    /// known, steeply, and meets the flat sea beyond it. The water of `harbours` is sea where a survey
    /// has it a little higher.
    pub fn new(
        area: &GeoRect,
        harbours: Harbours,
        height_m: impl Fn(f64, f64) -> Option<f32>,
    ) -> Self {
        let south_deg = area.south_rad.to_degrees();
        let west_deg = area.west_rad.to_degrees();
        let middle = (area.south_rad + area.north_rad) / 2.0;
        let step_lat = (CELL_M / MEAN_RADIUS_M).to_degrees();
        let step_lon = step_lat / middle.cos().max(0.01);
        let rows = ((area.height_rad().to_degrees() / step_lat).ceil() as usize + 1).max(2);
        let columns = ((area.width_rad().to_degrees() / step_lon).ceil() as usize + 1).max(2);
        let mut land = vec![false; rows * columns];
        let mut end = vec![false; rows * columns];
        let at_most = |row: usize, column: usize, most_m: f32| {
            height_m(
                south_deg + row as f64 * step_lat,
                west_deg + column as f64 * step_lon,
            )
            .is_some_and(|height| height <= most_m)
        };
        for row in 0..rows {
            for column in 0..columns {
                let edge = row == 0 || column == 0 || row == rows - 1 || column == columns - 1;
                let sea = !edge
                    && (at_most(row, column, SEA_AT_OR_BELOW_M)
                        || (at_most(row, column, HARBOUR_AT_OR_BELOW_M)
                            && harbours.holds((
                                west_deg + column as f64 * step_lon,
                                south_deg + row as f64 * step_lat,
                            )))
                        || [
                            (row, column),
                            (row - 1, column),
                            (row + 1, column),
                            (row, column - 1),
                            (row, column + 1),
                        ]
                        .into_iter()
                        .all(|(row, column)| at_most(row, column, SHEET_AT_OR_BELOW_M)));
                let is_known = !edge && at_most(row, column, f32::INFINITY);
                let at = row * columns + column;
                (land[at], end[at]) = (is_known && !sea, !is_known);
            }
        }
        Self {
            west_deg,
            south_deg,
            step_deg: (step_lon, step_lat),
            columns,
            rows,
            from_land_m: distances_m(&land, columns),
            from_end_m: distances_m(&end, columns),
            harbours,
        }
    }

    /// The distance to the nearest land, or to the end of what is known if that is nearer, in
    /// metres at a position in degrees: zero on land and outside the area.
    pub fn distance_m(&self, latitude_deg: f64, longitude_deg: f64) -> f32 {
        let of = |grid| self.distance_in(grid, latitude_deg, longitude_deg);
        of(&self.from_land_m).min(of(&self.from_end_m))
    }

    /// The distance at a position in degrees in one of the grids, in metres: zero outside.
    fn distance_in(&self, grid: &[f32], latitude_deg: f64, longitude_deg: f64) -> f32 {
        let x = (longitude_deg - self.west_deg) / self.step_deg.0;
        let y = (latitude_deg - self.south_deg) / self.step_deg.1;
        if !(x >= 0.0 && y >= 0.0) {
            return 0.0;
        }
        let (column, row) = (x.floor() as usize, y.floor() as usize);
        if column + 1 >= self.columns || row + 1 >= self.rows {
            return 0.0;
        }
        let (u, v) = ((x - x.floor()) as f32, (y - y.floor()) as f32);
        let at = |column: usize, row: usize| {
            grid.get(row * self.columns + column)
                .copied()
                .unwrap_or(0.0)
        };
        let south = at(column, row) + (at(column + 1, row) - at(column, row)) * u;
        let north = at(column, row + 1) + (at(column + 1, row + 1) - at(column, row + 1)) * u;
        south + (north - south) * v
    }

    /// Whether a place whose detailed height is `height_m` metres is the sea.
    pub fn is_sea(&self, height_m: f32, latitude_deg: f64, longitude_deg: f64) -> bool {
        height_m <= SEA_AT_OR_BELOW_M
            || (height_m <= SHEET_AT_OR_BELOW_M
                && f64::from(self.distance_m(latitude_deg, longitude_deg)) >= CELL_M)
            || (height_m <= HARBOUR_AT_OR_BELOW_M
                && self.harbours.holds((longitude_deg, latitude_deg)))
    }

    /// The depth of the modelled floor below the sea's surface in metres,
    /// zero on land and at the water's edge.
    pub fn depth_m(&self, latitude_deg: f64, longitude_deg: f64) -> f32 {
        let of = |grid| self.distance_in(grid, latitude_deg, longitude_deg);
        let distance_m = of(&self.from_land_m);
        let depth_m = depth_at_m(distance_m).min(of(&self.from_end_m) * END_SLOPE);
        if depth_m > 0.0 && self.harbours.holds((longitude_deg, latitude_deg)) {
            // Dug out up to its walls, so that boats float at any tide.
            depth_m.max((distance_m * HARBOUR_SLOPE).min(HARBOUR_DEEP_M))
        } else {
            depth_m
        }
    }
}

/// How far each point of a grid with so many columns is from the nearest that is marked, in
/// metres: a chamfer distance in two sweeps. Very far where none is.
fn distances_m(marked: &[bool], columns: usize) -> Vec<f32> {
    let far = u32::MAX / 2;
    let rows = marked.len() / columns.max(1);
    let mut steps: Vec<u32> = marked.iter().map(|at| if *at { 0 } else { far }).collect();
    let (straight, diagonal) = CHAMFER;
    for row in 1..rows {
        for column in 1..columns - 1 {
            let at = row * columns + column;
            let best = (steps[at - 1] + straight)
                .min(steps[at - columns] + straight)
                .min(steps[at - columns - 1] + diagonal)
                .min(steps[at - columns + 1] + diagonal);
            steps[at] = steps[at].min(best);
        }
    }
    for row in (0..rows - 1).rev() {
        for column in (1..columns - 1).rev() {
            let at = row * columns + column;
            let best = (steps[at + 1] + straight)
                .min(steps[at + columns] + straight)
                .min(steps[at + columns + 1] + diagonal)
                .min(steps[at + columns - 1] + diagonal);
            steps[at] = steps[at].min(best);
        }
    }
    steps
        .into_iter()
        .map(|count| (f64::from(count.min(far)) / f64::from(straight) * CELL_M) as f32)
        .collect()
}

/// The modelled depth, in metres, at a distance from the shore in metres.
pub fn depth_at_m(distance_m: f32) -> f32 {
    let distance = distance_m.max(0.0);
    let near = distance.min(SHELF_STARTS_M);
    near * SHORE_SLOPE + (distance - near) * SHELF_SLOPE
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Land north of 34 degrees, sea south of it.
    fn coast(latitude_deg: f64, _longitude_deg: f64) -> Option<f32> {
        Some(if latitude_deg >= 34.0 { 5.0 } else { 0.0 })
    }

    fn area() -> GeoRect {
        GeoRect::from_degrees(-118.52, 33.98, -118.48, 34.02)
    }

    #[test]
    fn the_floor_deepens_gently_from_the_shore_and_then_levels_off() {
        assert_eq!(depth_at_m(0.0), 0.0);
        assert!((depth_at_m(100.0) - 3.0).abs() < 1e-5);
        assert!((depth_at_m(300.0) - 9.0).abs() < 1e-5);
        assert!((depth_at_m(1_300.0) - 17.0).abs() < 1e-4);
    }

    #[test]
    fn distance_is_measured_from_the_shoreline() {
        let floor = SeaFloor::new(&area(), Harbours::default(), coast);
        let metres_per_degree = MEAN_RADIUS_M.to_radians();
        assert_eq!(floor.distance_m(34.01, -118.5), 0.0, "on land");
        for metres in [50.0, 200.0, 600.0] {
            let found = floor.distance_m(34.0 - metres / metres_per_degree, -118.5);
            assert!(
                (f64::from(found) - metres).abs() < 12.0,
                "{found} m at {metres} m from the shore"
            );
        }
        let depth = floor.depth_m(34.0 - 200.0 / metres_per_degree, -118.5);
        assert!((depth - 6.0).abs() < 0.4, "{depth}");
    }

    #[test]
    fn a_sheet_a_little_above_the_water_is_the_sea_and_a_low_beach_is_not() {
        let with_sheet = |latitude: f64, longitude: f64| {
            let sheet = (33.990..33.995).contains(&latitude) && longitude > -118.5;
            if sheet {
                Some(0.15)
            } else {
                coast(latitude, longitude)
            }
        };
        let floor = SeaFloor::new(&area(), Harbours::default(), with_sheet);
        assert!(floor.is_sea(0.15, 33.9925, -118.49));
        assert!(floor.depth_m(33.9925, -118.49) > 5.0);
        // A strip of beach one step wide, as low as that, stays dry.
        let beach = |latitude: f64, longitude: f64| {
            let strip = (33.9999..34.0).contains(&latitude);
            if strip {
                Some(0.2)
            } else {
                coast(latitude, longitude)
            }
        };
        let floor = SeaFloor::new(&area(), Harbours::default(), beach);
        assert!(!floor.is_sea(0.2, 33.99995, -118.5));
    }

    #[test]
    fn the_floor_comes_back_up_at_the_edge_of_what_is_known() {
        let floor = SeaFloor::new(&area(), Harbours::default(), coast);
        // Just inside the southern edge, far from the coast, it is shallow.
        assert!(floor.depth_m(33.98005, -118.5) < 1.5);
        // But not from far off: 300 m inside it is nearly as deep as the coast has it.
        assert!(floor.depth_m(33.9827, -118.5) > 20.0);
        // Outside the area there is none.
        assert_eq!(floor.depth_m(33.9, -118.5), 0.0);
        assert_eq!(floor.depth_m(34.0, -118.6), 0.0);
        // Where the source has no data it counts as land.
        let gaps = SeaFloor::new(&area(), Harbours::default(), |_, _| None);
        assert_eq!(gaps.depth_m(33.99, -118.5), 0.0);
    }
}
