//! A sea floor where the height sources have none.
//!
//! The detailed heights are flat at the sea's surface, and the global ones are too this close to
//! the shore. Where a region names a survey of the floor, that is what lies under the water. Where
//! it does not, or the survey ends, the floor is modelled from the one thing that is known, the
//! shoreline: it deepens with the distance to the nearest land.

use crate::built::harbours::{HARBOUR_AT_OR_BELOW_M, Harbours};
use crate::sources::coned::MeasuredFloor;
use crate::sources::usgs::Heights;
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

/// Of the points of the grid one in so many is asked whether its floor was measured.
const LOOKED_AT_EVERY: usize = 7;

/// How far every point of the sea is from land, over one area.
#[derive(Debug)]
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
    /// The floor as it was measured, if the region has a survey of it.
    measured: Option<MeasuredFloor>,
    /// Of the points of the grid that are sea, how many have a modelled floor.
    modelled_share: f64,
}

impl SeaFloor {
    /// Measures the sea inside `area`. `height_m` gives the detailed height
    /// at a latitude and longitude in degrees, or `None` where there is no
    /// data. The floor rises back to the surface at the edge of what is
    /// known, steeply, and meets the flat sea beyond it. The water of `harbours` is sea where a survey
    /// has it a little higher. Where `measured` has the floor, it is what was measured.
    pub fn new(
        area: &GeoRect,
        harbours: Harbours,
        measured: Option<MeasuredFloor>,
        height_m: impl Fn(f64, f64) -> Option<f32> + Sync,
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
        let place = |row: usize, column: usize| {
            (
                south_deg + row as f64 * step_lat,
                west_deg + column as f64 * step_lon,
            )
        };
        let surveyed = |(latitude, longitude): (f64, f64)| {
            let measured = measured.as_ref()?;
            measured.sample(latitude, longitude)
        };
        // Out at sea the detailed heights end, and the survey of the floor goes on.
        let mut heights_m = vec![f32::NAN; rows * columns];
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        let share = rows.div_ceil(threads);
        let known_m = |row, column| {
            let at = place(row, column);
            height_m(at.0, at.1).or_else(|| surveyed(at))
        };
        std::thread::scope(|scope| {
            for (part, heights_m) in heights_m.chunks_mut(share * columns).enumerate() {
                let known_m = &known_m;
                scope.spawn(move || {
                    for (index, into) in heights_m.iter_mut().enumerate() {
                        let found = known_m(part * share + index / columns, index % columns);
                        *into = found.unwrap_or(f32::NAN);
                    }
                });
            }
        });
        // What is not known is not at most anything.
        let at_most = |row: usize, column: usize, most_m: f32| {
            let known = heights_m.get(row * columns + column);
            known.is_some_and(|height_m| *height_m <= most_m)
        };
        let (mut seen, mut modelled) = (0_usize, 0_usize);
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
                if sea && (row + column).is_multiple_of(LOOKED_AT_EVERY) {
                    seen += 1;
                    modelled += usize::from(surveyed(place(row, column)).is_none());
                }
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
            measured,
            modelled_share: modelled as f64 / seen.max(1) as f64,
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
            // A sheet again, as the survey of the floor shows.
            || (height_m <= SHEET_AT_OR_BELOW_M
                && self
                    .measured_m(latitude_deg, longitude_deg)
                    .is_some_and(|floor_m| floor_m < -SHEET_AT_OR_BELOW_M))
    }

    fn measured_m(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
        let measured = self.measured.as_ref()?;
        measured.sample(latitude_deg, longitude_deg)
    }

    /// The share of the sea, from 0 to 1, under which the floor is modelled and not measured.
    pub fn modelled_share(&self) -> f64 {
        self.modelled_share
    }

    /// How high the floor is at a place in the sea, in metres above its surface: less than zero
    /// but for the sand that a low tide bares and for breakwaters. `None` where the sea has no
    /// floor but its surface.
    pub fn floor_m(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
        let Some(measured_m) = self.measured_m(latitude_deg, longitude_deg) else {
            let depth_m = self.depth_m(latitude_deg, longitude_deg);
            return (depth_m > 0.0).then_some(-depth_m);
        };
        let of = |grid| self.distance_in(grid, latitude_deg, longitude_deg);
        let from_end_m = of(&self.from_end_m);
        let floor_m = measured_m.max(-from_end_m * END_SLOPE);
        let floor_m = if self.harbours.holds((longitude_deg, latitude_deg)) {
            floor_m.min(-harbour_depth_m(of(&self.from_land_m)))
        } else {
            floor_m
        };
        (from_end_m > 0.0).then_some(floor_m)
    }

    /// The depth of the modelled floor below the sea's surface in metres,
    /// zero on land and at the water's edge.
    pub fn depth_m(&self, latitude_deg: f64, longitude_deg: f64) -> f32 {
        let of = |grid| self.distance_in(grid, latitude_deg, longitude_deg);
        let distance_m = of(&self.from_land_m);
        let depth_m = depth_at_m(distance_m).min(of(&self.from_end_m) * END_SLOPE);
        if depth_m > 0.0 && self.harbours.holds((longitude_deg, latitude_deg)) {
            // Dug out up to its walls, so that boats float at any tide.
            depth_m.max(harbour_depth_m(distance_m))
        } else {
            depth_m
        }
    }
}

/// The ground with the floor of the sea, as the tiles have it but for what roads change.
#[derive(Debug)]
pub struct WithFloor<'a, H> {
    /// The detailed heights.
    pub land: &'a H,
    /// The sea and its floor.
    pub sea: &'a SeaFloor,
}

impl<H: Heights> Heights for WithFloor<'_, H> {
    fn sample(&self, latitude_deg: f64, longitude_deg: f64) -> Option<f32> {
        let height_m = self.land.sample(latitude_deg, longitude_deg)?;
        let is_sea = self.sea.is_sea(height_m, latitude_deg, longitude_deg);
        let floor_m = is_sea.then(|| self.sea.floor_m(latitude_deg, longitude_deg));
        Some(floor_m.flatten().unwrap_or(height_m))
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

/// How deep a harbour is dug at so many metres from its wall, in metres.
fn harbour_depth_m(from_wall_m: f32) -> f32 {
    (from_wall_m * HARBOUR_SLOPE).min(HARBOUR_DEEP_M)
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
        let floor = SeaFloor::new(&area(), Harbours::default(), None, coast);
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
        let floor = SeaFloor::new(&area(), Harbours::default(), None, with_sheet);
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
        let floor = SeaFloor::new(&area(), Harbours::default(), None, beach);
        assert!(!floor.is_sea(0.2, 33.99995, -118.5));
    }

    #[test]
    fn the_floor_comes_back_up_at_the_edge_of_what_is_known() {
        let floor = SeaFloor::new(&area(), Harbours::default(), None, coast);
        // Just inside the southern edge, far from the coast, it is shallow.
        assert!(floor.depth_m(33.98005, -118.5) < 1.5);
        // But not from far off: 300 m inside it is nearly as deep as the coast has it.
        assert!(floor.depth_m(33.9827, -118.5) > 20.0);
        // Outside the area there is none.
        assert_eq!(floor.depth_m(33.9, -118.5), 0.0);
        assert_eq!(floor.depth_m(34.0, -118.6), 0.0);
        // Where the source has no data it counts as land.
        let gaps = SeaFloor::new(&area(), Harbours::default(), None, |_, _| None);
        assert_eq!(gaps.depth_m(33.99, -118.5), 0.0);
    }

    #[test]
    fn a_measured_floor_is_as_it_was_measured_and_the_rest_is_modelled() {
        // A reef 600 m out, and nothing measured in the west.
        let measured = MeasuredFloor::made_up(&area(), |latitude, longitude| {
            let is_reef = (33.9935..33.9955).contains(&latitude);
            (longitude > -118.505).then_some(if is_reef { -2.0 } else { -20.0 })
        });
        let floor = SeaFloor::new(&area(), Harbours::default(), Some(measured), coast);
        assert_eq!(floor.floor_m(33.9945, -118.495), Some(-2.0));
        assert_eq!(floor.floor_m(33.997, -118.495), Some(-20.0));
        let modelled = floor.floor_m(33.9945, -118.513).unwrap();
        assert_eq!(modelled, -floor.depth_m(33.9945, -118.513));
        assert!((-12.0..-10.0).contains(&modelled), "{modelled}");
        let share = floor.modelled_share();
        assert!((0.25..0.45).contains(&share), "{share}");
        // It comes up at the edge of the area all the same.
        assert!(floor.floor_m(33.98005, -118.49).unwrap() > -1.5);
        assert_eq!(floor.floor_m(33.9, -118.49), None);
    }

    #[test]
    fn the_sea_goes_on_where_only_its_floor_was_measured() {
        let measured = MeasuredFloor::made_up(&area(), |latitude, _| {
            Some(if latitude < 34.0 { -30.0 } else { 4.0 })
        });
        let shore_only = |latitude: f64, longitude: f64| {
            let is_near = latitude > 33.995;
            is_near.then(|| coast(latitude, longitude)).flatten()
        };
        let floor = SeaFloor::new(&area(), Harbours::default(), Some(measured), shore_only);
        assert_eq!(floor.floor_m(33.988, -118.5), Some(-30.0));
        assert_eq!(floor.modelled_share(), 0.0);
        // A sheet over the water is the sea where the floor is deep under it.
        assert!(floor.is_sea(0.14, 33.9999, -118.5) && !floor.is_sea(0.14, 34.01, -118.5));
    }
}
