//! Keeps the trunks of trees out of walls, and off the ways to doors and garages.
//!
//! Trees are planted where a laser saw their crowns. A crown hangs over a roof or a path, but
//! its trunk stands beside that.

use super::avenues::from_line_m;
use super::{METRES_PER_DEGREE, Position, inside, measured::cell_of};
use ow_built::{
    BuiltTile, GeoPoint, HouseDoor, OPEN_DOOR, door_of, flat_doors, home_parts, house_doors,
    shop_awnings, with_garage,
};
use ow_geo::Geodetic;
use ow_math::DVec3;
use std::collections::HashMap;
use std::f64::consts::PI;

/// How far a trunk is from a wall at the least, in metres.
const FROM_WALLS_M: f64 = 0.8;
/// The size of the cells that walls are looked up in, in metres.
const CELL_M: f64 = 10.0;
/// How far the way out of a door is kept free, and how far to each side of its middle, in metres.
const BEFORE_DOORS_M: f64 = 3.0;
const BESIDE_DOORS_M: f64 = 0.9;
/// How far to each side of the middle of its ramp a garage's way out is kept free, and how far
/// out from its sill, in metres.
const BESIDE_RAMPS_M: f64 = 1.7;
const BEFORE_GARAGES_M: f64 = 7.0;
/// How far round the cloth of an awning there is no trunk, in metres.
const ROUND_AWNINGS_M: f64 = 0.3;

/// A place in metres east and north.
type Flat = (f64, f64);

/// The walls of the buildings, in metres.
pub(super) struct Walls {
    outlines: Vec<Vec<Flat>>,
    /// Which outlines reach into each cell.
    by_cell: HashMap<(i64, i64), Vec<usize>>,
}

impl Walls {
    pub(super) fn new(outlines: Vec<Vec<Flat>>) -> Self {
        let mut by_cell: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (index, outline) in outlines.iter().enumerate() {
            let reach = |of: fn(&Flat) -> f64| {
                let low = outline.iter().map(of).fold(f64::INFINITY, f64::min);
                let high = outline.iter().map(of).fold(f64::NEG_INFINITY, f64::max);
                (low - FROM_WALLS_M, high + FROM_WALLS_M)
            };
            let (east, north) = (reach(|at| at.0), reach(|at| at.1));
            if outline.len() < 3 {
                continue;
            }
            let (low, high) = (
                cell_of((east.0, north.0), CELL_M),
                cell_of((east.1, north.1), CELL_M),
            );
            for y in low.1..=high.1 {
                for x in low.0..=high.0 {
                    by_cell.entry((x, y)).or_default().push(index);
                }
            }
        }
        Self { outlines, by_cell }
    }

    /// Whether a trunk may stand there: in no building, and a step from every wall.
    pub(super) fn leave_room_at(&self, at: Flat) -> bool {
        let near = self.by_cell.get(&cell_of(at, CELL_M));
        let mut outlines = near
            .into_iter()
            .flatten()
            .filter_map(|index| self.outlines.get(*index));
        !outlines.any(|outline| {
            let ends = outline.iter().skip(1).chain(outline.first());
            inside(outline, at)
                || outline
                    .iter()
                    .zip(ends)
                    .any(|(from, to)| from_line_m(at, (*from, *to)) < FROM_WALLS_M)
        })
    }
}

/// A way that has to stay free: where it begins, the direction out from there, how far it
/// goes and how far to each side of its middle.
struct Way {
    from: Flat,
    out: Flat,
    long_m: f64,
    beside_m: f64,
}

impl Way {
    fn holds(&self, at: Flat) -> bool {
        let to = (at.0 - self.from.0, at.1 - self.from.1);
        let out_m = to.0 * self.out.0 + to.1 * self.out.1;
        let aside_m = to.0 * self.out.1 - to.1 * self.out.0;
        (0.0..self.long_m).contains(&out_m) && aside_m.abs() < self.beside_m
    }
}

/// The ways of a tile that have to stay free of trunks.
fn ways_of(tile: &BuiltTile, metres: &dyn Fn(Position) -> Flat) -> Vec<Way> {
    let on_the_map = |place: DVec3| {
        let place = Geodetic::from_ecef(place);
        metres((place.longitude_deg(), place.latitude_deg()))
    };
    let out_of = |door: GeoPoint, heading_rad: f64| Way {
        from: metres((door.longitude_deg, door.latitude_deg)),
        out: heading_rad.sin_cos(),
        long_m: BEFORE_DOORS_M,
        beside_m: BESIDE_DOORS_M,
    };
    let of_house = |door: HouseDoor| out_of(door.point, door.outward_rad);
    let places = tile.places.iter().filter_map(|place| door_of(tile, place));
    let mut ways: Vec<Way> = places
        .map(|door| out_of(door.point, door.inward_rad + PI))
        .collect();
    ways.extend(house_doors(tile).into_iter().map(of_house));
    ways.extend(flat_doors(tile).into_iter().map(of_house));
    for awning in shop_awnings(tile) {
        let [side, _, out] = awning.half;
        let (inner, outer) = (
            on_the_map(awning.middle - out),
            on_the_map(awning.middle + out),
        );
        let deep_m = (outer.0 - inner.0).hypot(outer.1 - inner.1);
        ways.push(Way {
            from: inner,
            out: (
                (outer.0 - inner.0) / deep_m.max(0.01),
                (outer.1 - inner.1) / deep_m.max(0.01),
            ),
            long_m: deep_m + ROUND_AWNINGS_M,
            beside_m: side.length() + ROUND_AWNINGS_M,
        });
    }
    for building in 0..tile.buildings.len() as u32 {
        let parts = home_parts(tile, building, with_garage(1 << OPEN_DOOR, 0), 0);
        let Some(garage) = parts.and_then(|parts| parts.garage) else {
            continue;
        };
        ways.push(Way {
            from: on_the_map(garage.door.shut.at),
            out: garage.door.shut.heading_rad.sin_cos(),
            long_m: BEFORE_GARAGES_M,
            beside_m: BESIDE_RAMPS_M,
        });
    }
    ways
}

/// Takes the trees out of a tile whose trunks stand before a door or a garage, or in the cloth
/// of an awning. Returns how many.
pub(super) fn keep_ways_free(tile: &mut BuiltTile) -> usize {
    let east_m = METRES_PER_DEGREE * tile.id.bounds().center().latitude_rad.cos();
    let west = tile.id.bounds().west_rad.to_degrees();
    let south = tile.id.bounds().south_rad.to_degrees();
    let metres = |at: Position| ((at.0 - west) * east_m, (at.1 - south) * METRES_PER_DEGREE);
    let ways = ways_of(tile, &metres);
    let before = tile.trees.len();
    tile.trees.retain(|tree| {
        let at = metres((tree.point.longitude_deg, tree.point.latitude_deg));
        !ways.iter().any(|way| way.holds(at))
    });
    before - tile.trees.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trunk_stands_a_step_from_every_wall() {
        let house = vec![(0.0, 0.0), (10.0, 0.0), (10.0, 8.0), (0.0, 8.0)];
        let walls = Walls::new(vec![house]);
        for at in [(5.0, 4.0), (0.5, 0.5), (-0.5, 4.0), (10.6, 8.2)] {
            assert!(!walls.leave_room_at(at), "{at:?}");
        }
        for at in [(-1.0, 4.0), (5.0, 9.0), (40.0, 4.0)] {
            assert!(walls.leave_room_at(at), "{at:?}");
        }
    }

    #[test]
    fn a_way_out_goes_as_far_as_it_says() {
        // A door that looks east.
        let way = Way {
            from: (2.0, 2.0),
            out: (PI / 2.0).sin_cos(),
            long_m: 3.0,
            beside_m: 0.9,
        };
        assert!(way.holds((4.0, 2.5)));
        for at in [(1.5, 2.0), (5.5, 2.0), (4.0, 3.0), (4.0, 1.0)] {
            assert!(!way.holds(at), "{at:?}");
        }
    }
}
