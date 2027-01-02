//! The grass in the middle of wide streets.
//!
//! The source has the two halves of such a street as two roads, one for each way, and nothing
//! between them. Where they lie side by side and nothing crosses, what is between is grass from
//! kerb to kerb, with a row of trees along it, as on San Vicente Boulevard. Where a track runs
//! there is none: it lies in its bed, as on Colorado Avenue.

use super::{
    CellSet, City, KEEP_CLEAR_CELL_M, METRES_PER_DEGREE, Position, Way, chance, inside, point,
};
use crate::region::Planted;
use ow_built::{BuiltTile, PavedArea, PavedKind, RoadKind, RoadPoint, Tree};
use ow_geo::TileId;
use std::collections::{BTreeMap, HashMap};

/// The least and the most room between the two halves, from edge to edge, in metres. Less is
/// paved or painted.
const WIDE_M: (f64, f64) = (3.5, 28.0);
/// How long the pieces are it is laid in, in metres.
const PIECE_M: f64 = 10.0;
/// How nearly the two halves run opposite ways, as the cosine of the angle between them.
const OPPOSITE: f64 = -0.94;
/// How much two sides of a piece may differ in width, in metres.
const EVEN_M: f64 = 3.0;
/// How far it ends before a road that crosses and before a path, in metres.
const FROM_ROADS_M: f64 = 1.5;
const FROM_PATHS_M: f64 = 0.5;
/// How far apart, across a piece, the places are at which a track is looked for, in metres: less
/// than a track is wide.
const TRACKS_EVERY_M: f64 = 2.5;
/// How far apart the trees stand, how far from the nearest road that crosses, the least and how
/// much more their height and the radius of their crowns are, in metres, and the share that is
/// missing.
const TREES_EVERY_M: f64 = 14.0;
const TREES_FROM_ENDS_M: f64 = 14.0;
/// How wide the grass is where trees stand on it, in metres, so that no car that strays a little
/// meets one.
const TREES_WIDE_M: f64 = 6.0;
const MISSING: f64 = 0.12;
/// The size of the cells roads are looked up in, in metres.
const CELL_M: f64 = 40.0;

/// A place on the plan of the region, in metres.
type Plan = (f64, f64);

/// A straight part of a road.
#[derive(Clone, Copy)]
struct Stretch {
    from: Plan,
    to: Plan,
    /// The number of its way.
    way: usize,
}

impl Stretch {
    /// One metre along it, and how long it is.
    fn along(&self) -> (Plan, f64) {
        let way = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        let long_m = way.0.hypot(way.1);
        let one = long_m.max(1e-9);
        ((way.0 / one, way.1 / one), long_m)
    }

    /// How far a place is from it, in metres.
    fn away_m(&self, at: Plan) -> f64 {
        let ((east, north), long_m) = self.along();
        let to = (at.0 - self.from.0, at.1 - self.from.1);
        let on = (to.0 * east + to.1 * north).clamp(0.0, long_m);
        (to.0 - east * on).hypot(to.1 - north * on)
    }
}

/// Whether a road is one half of a wide street, for all it says of itself.
fn is_half(way: &Way) -> bool {
    way.one_way
        && way.round.is_none()
        && !way.on_pier
        && matches!(way.kind, RoadKind::Major | RoadKind::Minor)
}

/// The cells within some metres of a place.
fn cells(at: Plan, reach_m: f64) -> impl Iterator<Item = (i64, i64)> {
    let cell = |metres: f64| (metres / CELL_M).floor() as i64;
    let (x, y) = (cell(at.0 - reach_m)..=cell(at.0 + reach_m), at.1);
    x.flat_map(move |x| (cell(y - reach_m)..=cell(y + reach_m)).map(move |y| (x, y)))
}

/// Whether a place is in an outline whose corners go round to the left.
fn is_within(corners: &[Plan; 4], at: Plan) -> bool {
    let sides = corners.iter().zip(corners.iter().cycle().skip(1));
    let mut turns = sides.map(|(a, b)| (b.0 - a.0) * (at.1 - a.1) - (b.1 - a.1) * (at.0 - a.0));
    turns.all(|turn| turn >= 0.0)
}

impl City<'_> {
    /// Finds the grass between the halves of wide streets. Call when the roads and the car parks
    /// are all there. `built_on` holds the cells of [`KEEP_CLEAR_CELL_M`] with buildings and water
    /// in them, from the corner of the region.
    pub(super) fn find_medians(&mut self, built_on: &CellSet) {
        let corner = (
            self.bounds.west_rad.to_degrees(),
            self.bounds.south_rad.to_degrees(),
        );
        let is_free = |at: Plan| {
            let place = self.metric.position(at);
            let east_m = (place.0 - corner.0) * self.metric.east_m_per_degree;
            let north_m = (place.1 - corner.1) * METRES_PER_DEGREE;
            let cell = |metres: f64| (metres / KEEP_CLEAR_CELL_M).floor() as i64;
            !built_on.contains(cell(east_m), cell(north_m))
                && !self.car_park_outlines().any(|lot| inside(lot, place))
        };
        let mut roads: HashMap<(i64, i64), Vec<Stretch>> = HashMap::new();
        for (number, way) in self.ways.iter().enumerate() {
            let line: Vec<Plan> = way.points.iter().map(|p| self.metric.metres(*p)).collect();
            for pair in line.windows(2) {
                let &[from, to] = pair else { continue };
                let stretch = Stretch {
                    from,
                    to,
                    way: number,
                };
                let middle = (f64::midpoint(from.0, to.0), f64::midpoint(from.1, to.1));
                let reach_m = (to.0 - from.0).abs().max((to.1 - from.1).abs()) * 0.5;
                for cell in cells(middle, reach_m) {
                    roads.entry(cell).or_default().push(stretch);
                }
            }
        }
        let near = |at: Plan, reach_m: f64| {
            cells(at, reach_m)
                .filter_map(|cell| roads.get(&cell))
                .flatten()
        };
        let half_m = |number: usize| {
            let way = self.ways.get(number);
            way.map_or(0.0, |way| f64::from(way.width_m) * 0.5)
        };
        // Where the other half begins, straight to the left of a place, by the number of its way
        // and how far that is.
        let across = |at: Plan, along: Plan, own: usize| {
            let left = (-along.1, along.0);
            let reach_m = WIDE_M.1 + 20.0;
            let met = |stretch: &Stretch| {
                let (way, long_m) = stretch.along();
                let is_other =
                    stretch.way != own && self.ways.get(stretch.way).is_some_and(is_half);
                if !is_other || way.0 * along.0 + way.1 * along.1 > OPPOSITE {
                    return None;
                }
                let to = (stretch.from.0 - at.0, stretch.from.1 - at.1);
                let cross = left.0 * way.1 - left.1 * way.0;
                let ahead_m = (to.0 * way.1 - to.1 * way.0) / cross;
                let on_m = (to.0 * left.1 - to.1 * left.0) / cross;
                ((0.0..=long_m).contains(&on_m) && ahead_m > 0.0).then_some((ahead_m, stretch.way))
            };
            near(at, reach_m)
                .filter_map(met)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(ahead_m, way)| (ahead_m - half_m(way), way))
        };
        let mut found: Vec<[Plan; 4]> = Vec::new();
        let mut planted = Vec::new();
        for (own, way) in self.ways.iter().enumerate().filter(|(_, way)| is_half(way)) {
            let line: Vec<Plan> = way.points.iter().map(|p| self.metric.metres(*p)).collect();
            // How far it is to the next tree.
            let mut tree_m = TREES_EVERY_M * 0.5;
            for (index, pair) in line.windows(2).enumerate() {
                let &[from, to] = pair else { continue };
                let (along, long_m) = Stretch { from, to, way: own }.along();
                if long_m < 0.5 || way.is_bridge(index) {
                    continue;
                }
                let left = (-along.1, along.0);
                let place = |along_m: f64, left_m: f64| {
                    (
                        from.0 + along.0 * along_m + left.0 * left_m,
                        from.1 + along.1 * along_m + left.1 * left_m,
                    )
                };
                let edge_m = half_m(own);
                let pieces = (long_m / PIECE_M).ceil().max(1.0);
                for piece in 0..pieces as usize {
                    let ends = [piece as f64, piece as f64 + 1.0].map(|at| at / pieces * long_m);
                    let far = ends.map(|along_m| across(place(along_m, 0.0), along, own));
                    let [Some((near_far_m, one)), Some((far_far_m, two))] = far else {
                        continue;
                    };
                    let wide_m = [near_far_m - edge_m, far_far_m - edge_m];
                    let is_even = (wide_m[0] - wide_m[1]).abs() < EVEN_M;
                    let is_wide = wide_m.iter().all(|m| (WIDE_M.0..WIDE_M.1).contains(m));
                    // Either half finds it, and the one with the lesser number lays it.
                    if !is_even || !is_wide || own > one.min(two) {
                        continue;
                    }
                    let corners = [
                        place(ends[0], edge_m),
                        place(ends[1], edge_m),
                        place(ends[1], far_far_m),
                        place(ends[0], near_far_m),
                    ];
                    // Places along the middle of it.
                    let middles = [0.0, 0.25, 0.5, 0.75, 1.0].map(|share| {
                        let along_m = ends[0] + (ends[1] - ends[0]) * share;
                        let far_m = near_far_m + (far_far_m - near_far_m) * share;
                        place(along_m, f64::midpoint(edge_m, far_m))
                    });
                    if !middles.iter().chain(&corners).all(|at| is_free(*at)) {
                        continue;
                    }
                    // How far the nearest road is that is neither half, from its edge to there.
                    let room_m = middles
                        .into_iter()
                        .flat_map(|at| near(at, WIDE_M.1).map(move |stretch| (at, stretch)))
                        .filter(|(_, stretch)| {
                            let is_half = stretch.way == own
                                || stretch.way == one
                                || stretch.way == two
                                || self.ways.get(stretch.way).is_some_and(|other| {
                                    let (way, _) = stretch.along();
                                    let runs = way.0 * along.0 + way.1 * along.1;
                                    is_half(other) && runs.abs() > -OPPOSITE
                                });
                            !is_half
                        })
                        .map(|(at, stretch)| {
                            let kind = self.ways.get(stretch.way).map(|way| way.kind);
                            let keeps_m = if kind == Some(RoadKind::Path) {
                                FROM_PATHS_M
                            } else {
                                FROM_ROADS_M
                            };
                            stretch.away_m(at) - half_m(stretch.way) - keeps_m
                        })
                        .fold(f64::INFINITY, f64::min);
                    if room_m < 0.0 {
                        continue;
                    }
                    // A track may run along beside the middle.
                    let steps = (wide_m[0].max(wide_m[1]) / TRACKS_EVERY_M).ceil().max(1.0);
                    let has_track = (0..=steps as usize)
                        .map(|step| step as f64 / steps)
                        .flat_map(|share| {
                            [0.0, 0.5, 1.0].map(|on| {
                                let along_m = ends[0] + (ends[1] - ends[0]) * on;
                                let far_m = near_far_m + (far_far_m - near_far_m) * on;
                                place(along_m, edge_m + (far_m - edge_m) * share)
                            })
                        })
                        .any(|at| {
                            let mut tracks = near(at, TRACKS_EVERY_M).filter(|stretch| {
                                let way = self.ways.get(stretch.way);
                                way.is_some_and(|way| way.kind == RoadKind::Rail)
                            });
                            tracks.any(|stretch| stretch.away_m(at) < half_m(stretch.way))
                        });
                    if has_track {
                        continue;
                    }
                    found.push(corners);
                    tree_m -= ends[1] - ends[0];
                    let has_room =
                        room_m > TREES_FROM_ENDS_M && wide_m.iter().all(|m| *m > TREES_WIDE_M);
                    if tree_m <= 0.0 && has_room {
                        tree_m += TREES_EVERY_M;
                        planted.push(place(
                            f64::midpoint(ends[0], ends[1]),
                            f64::midpoint(edge_m, f64::midpoint(near_far_m, far_far_m)),
                        ));
                    }
                }
            }
        }
        for at in planted {
            let seed = (at.0 * 10.0) as i64 as u64 ^ ((at.1 * 10.0) as i64 as u64) << 24;
            if chance(seed, 51) < MISSING {
                continue;
            }
            let place = self.metric.position(at);
            let species = self.species_at(&Planted::Medians, place, chance(seed, 54));
            self.median_trees.push(Tree {
                point: point(place),
                base_m: self.ground_m(place) - 0.2,
                height_m: species.height_m(chance(seed, 52)) as f32,
                crown_radius_m: species.crown_m(chance(seed, 53)) as f32,
                species,
            });
        }
        self.medians = found;
    }

    /// Whether a place, in metres, is on the grass in the middle of a wide street, by those of
    /// `near`.
    pub(super) fn is_on_median(&self, near: &HashMap<(i64, i64), Vec<usize>>, at: Plan) -> bool {
        cells(at, 0.0)
            .filter_map(|cell| near.get(&cell))
            .flatten()
            .filter_map(|index| self.medians.get(*index))
            .any(|corners| is_within(corners, at))
    }

    /// The numbers of the pieces of that grass by the cells they are in.
    pub(super) fn medians_by_cell(&self) -> HashMap<(i64, i64), Vec<usize>> {
        let mut near: HashMap<(i64, i64), Vec<usize>> = HashMap::new();
        for (index, corners) in self.medians.iter().enumerate() {
            for cell in cells(corners[0], WIDE_M.1) {
                near.entry(cell).or_default().push(index);
            }
        }
        near
    }

    /// Puts each piece of that grass in the tile it is in.
    pub(super) fn lay_medians(
        &self,
        tiles: &mut BTreeMap<TileId, BuiltTile>,
        tile_of: &dyn Fn(Position) -> TileId,
    ) {
        for (middle, area) in self.laid_islands() {
            if let Some(tile) = tiles.get_mut(&tile_of(middle)) {
                tile.areas.push(area);
            }
        }
        for corners in &self.medians {
            let sum = corners
                .iter()
                .fold((0.0, 0.0), |sum, at| (sum.0 + at.0, sum.1 + at.1));
            let middle = self.metric.position((sum.0 * 0.25, sum.1 * 0.25));
            if let Some(tile) = tiles.get_mut(&tile_of(middle)) {
                tile.areas.push(PavedArea {
                    kind: PavedKind::Median,
                    outline: corners
                        .iter()
                        .map(|corner| {
                            let place = self.metric.position(*corner);
                            RoadPoint {
                                point: point(place),
                                height_m: self.ground_m(place),
                            }
                        })
                        .collect(),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::sentinel2::Mosaic;
    use ow_geo::GeoRect;

    /// Level ground 40 m up.
    struct Level;

    impl super::super::Heights for Level {
        fn sample(&self, _: f64, _: f64) -> Option<f32> {
            Some(40.0)
        }
    }

    /// The pieces of grass, and how many trees are on them, between a road that runs 300 m east
    /// and one that runs back `apart_m` metres north of it, with a road across them at 150 m.
    /// `one_way` says whether they are for one way each.
    fn between(apart_m: f64, one_way: bool, built_at: Option<Plan>) -> (Vec<[Plan; 4]>, usize) {
        with_track(apart_m, one_way, built_at, None)
    }

    /// The same with a track so many metres north of the first road, as long as that.
    fn with_track(
        apart_m: f64,
        one_way: bool,
        built_at: Option<Plan>,
        track_m: Option<f64>,
    ) -> (Vec<[Plan; 4]>, usize) {
        let bounds = GeoRect::from_degrees(-118.52, 34.02, -118.47, 34.07);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Level, &scene);
        let mut lay = |from: Plan, to: Plan, one_way: bool, (kind, width_m): (RoadKind, f32)| {
            let points = [from, to].map(|at| city.metric.position(at)).to_vec();
            city.ways.push(Way {
                round: None,
                kind,
                width_m,
                points,
                name: None,
                on_pier: false,
                trains: ow_built::Trains::None,
                one_way,
                bridges: Vec::new(),
                steps: false,
            });
        };
        if let Some(north_m) = track_m {
            lay(
                (0.0, north_m),
                (300.0, north_m),
                true,
                (RoadKind::Rail, 3.0),
            );
        }
        let mut road = |from, to, one_way| lay(from, to, one_way, (RoadKind::Minor, 8.0));
        road((0.0, 0.0), (300.0, 0.0), one_way);
        road((300.0, apart_m), (0.0, apart_m), one_way);
        road((150.0, -50.0), (150.0, 90.0), false);
        let mut built_on = CellSet::new(2_000, 2_000);
        if let Some(at) = built_at {
            let west = city.metric.metres((-118.52, 34.02));
            let cell = |metres: f64| (metres / KEEP_CLEAR_CELL_M).floor() as i64;
            built_on.insert(cell(at.0 - west.0), cell(at.1 - west.1));
        }
        city.find_medians(&built_on);
        let near = city.medians_by_cell();
        assert_eq!(
            city.is_on_median(&near, (52.0, apart_m * 0.5)),
            !city.medians.is_empty()
        );
        assert!(!city.is_on_median(&near, (52.0, -8.0)));
        (city.medians.clone(), city.median_trees.len())
    }

    #[test]
    fn no_grass_lies_over_a_track_between_the_halves() {
        // Beside the middle, as one of two tracks does; and in the road itself.
        assert!(with_track(20.0, true, None, Some(6.0)).0.is_empty());
        assert!(with_track(20.0, true, None, Some(14.5)).0.is_empty());
        assert!(!with_track(20.0, true, None, Some(0.0)).0.is_empty());
    }

    #[test]
    fn the_halves_of_a_wide_street_have_grass_between_them_but_where_a_road_crosses() {
        let (pieces, trees) = between(20.0, true, None);
        assert!((24..=28).contains(&pieces.len()), "{}", pieces.len());
        assert!((8..=20).contains(&trees), "{trees}");
        for corners in &pieces {
            for (east_m, north_m) in corners {
                // From kerb to kerb.
                let is_at_kerb = (north_m - 4.0).abs() < 0.01 || (north_m - 16.0).abs() < 0.01;
                assert!(is_at_kerb, "{north_m}");
                assert!((east_m - 150.0).abs() > 4.0 + FROM_ROADS_M, "{east_m}");
            }
            let middle = (corners[0].0 + 1.0, 10.0);
            assert!(is_within(corners, middle));
        }
    }

    #[test]
    fn there_is_none_where_the_halves_are_too_near_too_far_or_run_both_ways() {
        for (apart_m, one_way) in [(10.0, true), (40.0, true), (20.0, false)] {
            assert!(between(apart_m, one_way, None).0.is_empty(), "{apart_m}");
        }
    }

    #[test]
    fn there_is_none_where_something_is_built() {
        let (free, _) = between(20.0, true, None);
        let (around, _) = between(20.0, true, Some((105.0, 10.0)));
        assert!(around.len() < free.len() && around.len() + 2 >= free.len());
    }
}
