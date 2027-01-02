//! The trees along the streets.
//!
//! The source knows few of the trees that stand in pavements, and the picture
//! of the ground is too coarse to show them, so these are ours: most streets
//! of a town are lined with trees of one kind, planted at even distances along
//! both pavements. They keep clear of junctions, buildings and bridges here,
//! and of the lamps and poles of a tile when the tile is made.

use super::measured::{Standing, grown, species_like};
use super::{
    CellSet, City, KEEP_CLEAR_CELL_M, METRES_PER_DEGREE, Position, TREE_MIN_GROUND_M,
    TREE_TRUNK_IN_M, Way, chance, point,
};
use crate::region::{Planted, TreeMix};
use crate::roofs::at_share;
use ow_built::{BuiltTile, GeoPoint, RoadKind, Tree, TreeSpecies, street_lights};
use std::collections::{HashMap, HashSet};

/// The share of streets that are lined with trees, and of the places along one
/// where the tree is missing.
const LINED: f64 = 0.8;
const MISSING: f64 = 0.14;
/// How far beyond the edge of the road the trunks stand, in metres: in the
/// line of the street lights. Along residential streets there is a lane of
/// parked cars between, and they stand in the middle of the planted strip.
const BESIDE_AVENUE_M: f64 = 1.8;
const BESIDE_RESIDENTIAL_M: f64 = 2.9;
/// How far the trunks keep from the edge of any other road, and from their own
/// where it bends, in metres.
const FROM_ROADS_M: f64 = 6.0;
const FROM_OWN_ROAD_M: f64 = 1.2;
/// How far they keep from paths and driveways, in metres.
const FROM_PATHS_M: f64 = 1.5;
/// How far they keep from the ends of their road, in metres: whoever comes to
/// a junction sees the cars on the other road, and the stop sign.
const FROM_ENDS_M: f64 = 16.0;
/// How far they keep from lamps, poles and what else stands on the pavement,
/// in metres.
const FROM_POSTS_M: f64 = 3.0;
/// Streets of one part of the town, so many metres across, that have the same name, or none and
/// run the same way, are lined with trees of the same kind.
const QUARTER_M: f64 = 1_200.0;
/// How far apart the places are at which a street is looked at for the trees measured along it,
/// in metres.
const LOOK_EVERY_M: f64 = 10.0;
/// The narrowest a crown is cut back to where there is no room for a whole one, in metres, and
/// how much of it is left with each cut.
const LEAST_CROWN_M: f64 = 1.6;
const CUT_TO: f64 = 0.75;
/// The size of the cells roads are looked up in, in metres.
const ROAD_CELL_M: f64 = 40.0;

/// What streets, wide medians and gardens have where a region does not say.
const STREET_TREES: [TreeSpecies; 6] = [
    TreeSpecies::FanPalm,
    TreeSpecies::LaurelFig,
    TreeSpecies::Magnolia,
    TreeSpecies::Jacaranda,
    TreeSpecies::Camphor,
    TreeSpecies::QueenPalm,
];
const GARDEN_TREES: [TreeSpecies; 7] = [
    TreeSpecies::Broadleaf,
    TreeSpecies::Broadleaf,
    TreeSpecies::Broadleaf,
    TreeSpecies::FanPalm,
    TreeSpecies::Conifer,
    TreeSpecies::Citrus,
    TreeSpecies::Olive,
];

/// The trees one street is lined with.
#[derive(Debug, Clone, Copy)]
enum Lining<'a> {
    /// All of one kind.
    With(TreeSpecies),
    /// Each drawn by itself.
    Mixed(&'a TreeMix),
}

impl Lining<'_> {
    /// The tree at a place, by its draw from 0 to 1.
    fn species(&self, draw: f64) -> TreeSpecies {
        match self {
            Lining::With(species) => *species,
            Lining::Mixed(mix) => mix.drawn(draw),
        }
    }

    /// How far apart they stand, in metres.
    fn every_m(&self) -> f64 {
        match self {
            Lining::With(species) => species.every_m(),
            Lining::Mixed(mix) => {
                let each = mix.shares.iter().map(|(species, _)| species.every_m());
                each.fold(0.0, f64::max)
            }
        }
    }
}

/// A part of a road, from one point to the next in metres, half its width, and
/// the number of its way.
type Stretch = ((f64, f64), (f64, f64), f64, usize);

/// How far a place is from a stretch of road, in metres.
pub(super) fn from_line_m(at: (f64, f64), (a, b): ((f64, f64), (f64, f64))) -> f64 {
    let way = (b.0 - a.0, b.1 - a.1);
    let long = way.0 * way.0 + way.1 * way.1;
    let share = ((at.0 - a.0) * way.0 + (at.1 - a.1) * way.1) / long.max(1e-9);
    let share = share.clamp(0.0, 1.0);
    (a.0 + way.0 * share - at.0).hypot(a.1 + way.1 * share - at.1)
}

fn cell_of(at: (f64, f64)) -> (i64, i64) {
    (
        (at.0 / ROAD_CELL_M).floor() as i64,
        (at.1 / ROAD_CELL_M).floor() as i64,
    )
}

/// How far the trunks stand from the edge of a road of a kind, in metres.
/// `None` for one with no pavement.
fn beside_m(kind: RoadKind) -> Option<f64> {
    match kind {
        RoadKind::Major | RoadKind::Minor => Some(BESIDE_AVENUE_M),
        RoadKind::Residential => Some(BESIDE_RESIDENTIAL_M),
        _ => None,
    }
}

impl City<'_> {
    /// Says which trees are planted where.
    pub fn plant_with(&mut self, trees: &[TreeMix]) {
        self.tree_mixes = trees.to_vec();
    }

    /// What is planted at a place that is no street with trees of its own, by a draw from 0
    /// to 1.
    pub(super) fn species_at(&self, planted: &Planted, at: Position, draw: f64) -> TreeSpecies {
        let mut mixes = self.tree_mixes.iter();
        if let Some(mix) = mixes.find(|mix| mix.planted == *planted && mix.holds_at(at)) {
            return mix.drawn(draw);
        }
        let usual: &[TreeSpecies] = match planted {
            Planted::Medians => &[TreeSpecies::CoralTree],
            Planted::Gardens => &GARDEN_TREES,
            Planted::On(_) | Planted::Streets => &STREET_TREES,
        };
        let number = (draw * usual.len() as f64) as usize;
        usual.get(number).copied().unwrap_or_default()
    }

    /// What a street is lined with, if it is: the same all along it and, where it has no name,
    /// for all such streets about that run the same way.
    fn lining(&self, way: &Way) -> Option<Lining<'_>> {
        let start = *way.points.first()?;
        if let Some(name) = &way.name {
            let own = self.tree_mixes.iter().find(|mix| {
                matches!(&mix.planted, Planted::On(street) if **street == **name)
                    && mix.holds_at(start)
            });
            if let Some(mix) = own {
                return Some(Lining::Mixed(mix));
            }
        }
        let seed = self.street_seed(way)?;
        if let Some(size) = self.street_sizes.get(&seed) {
            let draw = chance(seed, 32);
            let species = self.species_measured(&Planted::Streets, start, *size, draw);
            return Some(Lining::With(species));
        }
        // Where trees were measured, a street without any has none.
        if self.survey.is_some() || chance(seed, 31) > LINED {
            return None;
        }
        let species = self.species_at(&Planted::Streets, start, chance(seed, 32));
        Some(Lining::With(species))
    }

    /// A number that the streets have in common which are lined with one kind of tree.
    fn street_seed(&self, way: &Way) -> Option<u64> {
        let first = self.metric.metres(*way.points.first()?);
        let last = self.metric.metres(*way.points.last()?);
        let quarter = |metres: f64| (metres / QUARTER_M).floor() as i64 as u64 & 0xFFFF;
        let place = quarter(first.0) << 24 | quarter(first.1) << 8;
        Some(match &way.name {
            Some(name) => name.bytes().fold(place, |seed, byte| {
                seed.rotate_left(7).wrapping_mul(0x100_0193) ^ u64::from(byte)
            }),
            None => {
                let (east, north) = (last.0 - first.0, last.1 - first.1);
                // Which of the two ways of a grid of streets it runs.
                let turn = (north.atan2(east).to_degrees().rem_euclid(180.0) / 90.0).floor();
                place | (turn as u64) << 4 | way.kind as u64
            }
        })
    }

    /// The places on both sides of a street where trees `every_m` metres apart stand, in metres.
    fn places_along(&self, way: &Way, every_m: f64) -> Vec<(f64, f64)> {
        let Some(beside_m) = beside_m(way.kind) else {
            return Vec::new();
        };
        let out_m = f64::from(way.width_m) / 2.0 + beside_m;
        let line: Vec<(f64, f64)> = way.points.iter().map(|p| self.metric.metres(*p)).collect();
        let long_m = |pair: &[(f64, f64)]| match pair {
            [a, b] => (b.0 - a.0).hypot(b.1 - a.1),
            _ => 0.0,
        };
        let whole_m: f64 = line.windows(2).map(long_m).sum();
        let (mut gone_m, mut next_m) = (0.0, FROM_ENDS_M);
        let mut places = Vec::new();
        for (index, pair) in line.windows(2).enumerate() {
            let &[a, b] = pair else { continue };
            let length_m = long_m(pair);
            while next_m < gone_m + length_m {
                let share = (next_m - gone_m) / length_m;
                let along = ((b.0 - a.0) / length_m, (b.1 - a.1) / length_m);
                let at_m = next_m;
                next_m += every_m;
                if at_m > whole_m - FROM_ENDS_M || way.is_bridge(index) {
                    continue;
                }
                places.extend([-1.0, 1.0].map(|side| {
                    (
                        a.0 + (b.0 - a.0) * share - along.1 * out_m * side,
                        a.1 + (b.1 - a.1) * share + along.0 * out_m * side,
                    )
                }));
            }
            gone_m += length_m;
        }
        places
    }

    /// How high and wide the middle one of the trees measured along each street is, in metres.
    fn sizes_along(&self, standing: &Standing) -> HashMap<u64, (f64, f64)> {
        let mut along: HashMap<u64, (Vec<f32>, Vec<f32>)> = HashMap::new();
        for way in &self.ways {
            let Some(seed) = self.street_seed(way) else {
                continue;
            };
            let places = self.places_along(way, LOOK_EVERY_M);
            for at in places {
                if let Some((top, _)) = standing.near(at, LOOK_EVERY_M * 0.5) {
                    let sizes = along.entry(seed).or_default();
                    sizes.0.push(top.height_m);
                    sizes.1.push(top.crown_m);
                }
            }
        }
        let middle = |mut sizes: Vec<f32>| at_share(&mut sizes, 0.5).map(f64::from);
        along
            .into_iter()
            .filter_map(|(seed, (high, wide))| Some((seed, (middle(high)?, middle(wide)?))))
            .collect()
    }

    /// Plants trees along the streets. `built_on` holds the cells of
    /// [`KEEP_CLEAR_CELL_M`] with buildings and water in them, from the corner
    /// of the region, and `town` those of [`super::TOWN_CELL_M`] with
    /// buildings.
    pub(super) fn line_streets(&mut self, built_on: &CellSet, town: &HashSet<(i64, i64)>) {
        // Where trees were measured, a place has one if one stands about there.
        let mut measured = self.measured_trees.take();
        self.street_sizes = measured
            .as_ref()
            .map_or_else(HashMap::new, |standing| self.sizes_along(standing));
        let mut roads: HashMap<(i64, i64), Vec<Stretch>> = HashMap::new();
        for (number, way) in self.ways.iter().enumerate() {
            let half_m = f64::from(way.width_m) / 2.0;
            for pair in way.points.windows(2) {
                let [a, b] = pair else { continue };
                let (a, b) = (self.metric.metres(*a), self.metric.metres(*b));
                let (low, high) = (
                    cell_of((a.0.min(b.0), a.1.min(b.1))),
                    cell_of((a.0.max(b.0), a.1.max(b.1))),
                );
                for y in low.1..=high.1 {
                    for x in low.0..=high.0 {
                        roads
                            .entry((x, y))
                            .or_default()
                            .push((a, b, half_m, number));
                    }
                }
            }
        }
        let corner = (
            self.bounds.west_rad.to_degrees(),
            self.bounds.south_rad.to_degrees(),
        );
        let cell = |at: Position, size_m: f64| {
            (
                ((at.0 - corner.0) * self.metric.east_m_per_degree / size_m).floor() as i64,
                ((at.1 - corner.1) * METRES_PER_DEGREE / size_m).floor() as i64,
            )
        };
        let medians = self.medians_by_cell();
        let has_room = |at: (f64, f64), number: usize, crown_m: f64| {
            // Those have a row of their own.
            if self.is_on_median(&medians, at) || self.is_on_island(at, 1.0) {
                return false;
            }
            let (x, y) = cell_of(at);
            let clear_of_roads = (-1..=1)
                .flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
                .filter_map(|cell| roads.get(&cell))
                .flatten()
                .all(|(a, b, half_m, other)| {
                    let room_m = match self.ways.get(*other).map(|way| way.kind) {
                        _ if *other == number => FROM_OWN_ROAD_M,
                        Some(RoadKind::Path | RoadKind::Service) => FROM_PATHS_M,
                        _ => FROM_ROADS_M,
                    };
                    from_line_m(at, (*a, *b)) > half_m + room_m
                });
            let place = self.metric.position(at);
            let (x, y) = cell(place, KEEP_CLEAR_CELL_M);
            let reach = (crown_m / KEEP_CLEAR_CELL_M).ceil() as i64;
            let clear_of_walls = (-reach..=reach)
                .all(|dy| (-reach..=reach).all(|dx| !built_on.contains(x + dx, y + dy)));
            let (x, y) = cell(place, super::TOWN_CELL_M);
            let in_town = (-1..=1).any(|dy| (-1..=1).any(|dx| town.contains(&(x + dx, y + dy))));
            clear_of_roads && clear_of_walls && in_town
        };
        let mut planted = Vec::new();
        let mut from_survey = 0;
        for (number, way) in self.ways.iter().enumerate() {
            let (true, Some(lining)) = (beside_m(way.kind).is_some(), self.lining(way)) else {
                continue;
            };
            if way.on_pier || way.round.is_some() {
                continue;
            }
            for at in self.places_along(way, lining.every_m()) {
                let seed = (at.0 * 10.0) as i64 as u64 ^ ((at.1 * 10.0) as i64 as u64) << 24;
                let top = measured
                    .as_ref()
                    .map(|it| it.near(at, lining.every_m() * 0.5));
                let (top, is_missing) = match top {
                    Some(top) => (top, top.is_none()),
                    None => (None, chance(seed, 41) < MISSING),
                };
                if is_missing {
                    continue;
                }
                let place = self.metric.position(at);
                let ground = self.ground_m(place);
                let mut tree = match (&lining, &top) {
                    (Lining::Mixed(mix), Some((top, _))) => {
                        let size = (top.height_m.into(), top.crown_m.into());
                        let species = species_like(mix, size, chance(seed, 44));
                        grown(self.or_slender(species, top), top, place, ground)
                    }
                    (Lining::With(species), Some((top, _))) => {
                        grown(self.or_slender(*species, top), top, place, ground)
                    }
                    (lining, None) => {
                        let species = lining.species(chance(seed, 44));
                        Tree {
                            point: point(place),
                            base_m: ground - TREE_TRUNK_IN_M,
                            height_m: species.height_m(chance(seed, 42)) as f32,
                            crown_radius_m: species.crown_m(chance(seed, 43)) as f32,
                            species,
                        }
                    }
                };
                // Where a wall is near, the crown is cut back until it fits.
                let whole_m = f64::from(tree.crown_radius_m);
                let cuts = std::iter::successors(Some(whole_m), |m| Some(m * CUT_TO));
                let mut fits = cuts
                    .take_while(|m| *m == whole_m || *m >= LEAST_CROWN_M)
                    .filter(|crown_m| has_room(at, number, *crown_m));
                let Some(crown_m) = fits.next() else {
                    continue;
                };
                if ground < TREE_MIN_GROUND_M {
                    continue;
                }
                if let (Some(standing), Some((_, index))) = (&mut measured, top) {
                    standing.take(index);
                    from_survey += 1;
                }
                tree.crown_radius_m = crown_m as f32;
                planted.push(tree);
            }
        }
        self.measured_trees = measured;
        self.summary.trees_measured += from_survey;
        self.street_trees = planted;
    }
}

/// Takes the trees out of a tile, from the place `from` in its list on, that
/// would stand in the way of a lamp, a pole or what else stands on the pavement
/// there, or too near another tree. Returns how many are left.
pub(super) fn keep_clear_of_posts(tile: &mut BuiltTile, from: usize) -> usize {
    let mut trees = tile.trees.split_off(from.min(tile.trees.len()));
    let north_m = METRES_PER_DEGREE;
    let east_m = north_m * tile.id.bounds().center().latitude_rad.cos();
    let metres = |point: GeoPoint| (point.longitude_deg * east_m, point.latitude_deg * north_m);
    // The lamps are where they are with the street's trees not yet there.
    let posts: Vec<(f64, f64)> = street_lights(tile)
        .iter()
        .map(|light| light.point)
        .chain(tile.poles.iter().map(|pole| pole.point))
        .chain(tile.standing.iter().map(|thing| thing.point))
        .chain(tile.trees.iter().map(|tree| tree.point))
        .map(metres)
        .collect();
    trees.retain(|tree| {
        let at = metres(tree.point);
        posts
            .iter()
            .all(|post| (post.0 - at.0).hypot(post.1 - at.1) > FROM_POSTS_M)
    });
    let left = trees.len();
    tile.trees.extend(trees);
    left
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

    /// The trees along streets 300 m long that run east and lie 250 m apart,
    /// in metres from the first's beginning, with a wide road across them all
    /// half way.
    fn lined(kind: RoadKind, wall_north_m: Option<f64>) -> Vec<((f64, f64), Tree)> {
        let bounds = GeoRect::from_degrees(-118.52, 34.02, -118.47, 34.07);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Level, &scene);
        let mut way = |from: (f64, f64), to: (f64, f64), kind: RoadKind| {
            let points = [from, to].map(|at| city.metric.position(at)).to_vec();
            city.ways.push(Way {
                round: None,
                kind,
                width_m: 8.0,
                points,
                name: None,
                on_pier: false,
                trains: ow_built::Trains::None,
                one_way: false,
                bridges: Vec::new(),
                steps: false,
            });
        };
        way((150.0, -100.0), (150.0, 5_000.0), RoadKind::Motorway);
        for street in 0..20 {
            let north_m = f64::from(street) * 250.0;
            way((0.0, north_m), (300.0, north_m), kind);
        }
        let mut town = HashSet::new();
        for (x, y) in (0..200).flat_map(|x| (0..200).map(move |y| (x, y))) {
            town.insert((x, y));
        }
        let mut walls = CellSet::new(2_000, 2_000);
        if let Some(north_m) = wall_north_m {
            let west = city.metric.metres((-118.52, 34.02));
            for step in 0..100 {
                let at = (f64::from(step) * 3.0 - west.0, north_m - west.1);
                let cell = |metres: f64| (metres / KEEP_CLEAR_CELL_M).floor() as i64;
                walls.insert(cell(at.0), cell(at.1));
            }
        }
        city.line_streets(&walls, &town);
        let metres = |tree: &Tree| {
            city.metric
                .metres((tree.point.longitude_deg, tree.point.latitude_deg))
        };
        city.street_trees
            .iter()
            .map(|tree| (metres(tree), *tree))
            .collect()
    }

    #[test]
    fn streets_are_lined_with_trees_that_stand_clear_of_the_junction() {
        let trees = lined(RoadKind::Residential, None);
        assert!(trees.len() > 300, "only {}", trees.len());
        for ((east_m, north_m), tree) in &trees {
            let street_m = (north_m / 250.0).round() * 250.0;
            let off_m = (north_m - street_m).abs();
            assert!((off_m - 4.0 - BESIDE_RESIDENTIAL_M).abs() < 0.1, "{off_m}");
            assert!((east_m - 150.0).abs() > 4.0 + FROM_ROADS_M - 0.1);
            assert!((15.9..284.1).contains(east_m), "{east_m}");
            assert!((tree.base_m - 39.8).abs() < 1e-3);
        }
        // One street has one kind, and not all have the same.
        let kinds: HashSet<TreeSpecies> = trees.iter().map(|(_, tree)| tree.species).collect();
        assert!(kinds.len() > 1);
        assert_eq!(trees, lined(RoadKind::Residential, None));
        assert!(lined(RoadKind::Service, None).is_empty());
    }

    #[test]
    fn no_tree_stands_against_a_wall() {
        let count = |trees: &[((f64, f64), Tree)], north_m: f64| {
            let near = trees.iter().filter(|(at, _)| (at.1 - north_m).abs() < 1.0);
            near.count()
        };
        let trees = lined(RoadKind::Residential, None);
        // A street that has trees gets a wall along its north side.
        let side_m = trees
            .iter()
            .map(|(at, _)| at.1)
            .find(|north_m| north_m.rem_euclid(250.0) < 50.0)
            .unwrap();
        assert!(count(&trees, side_m) > 5);
        let walled = lined(RoadKind::Residential, Some(side_m + 2.0));
        assert_eq!(count(&walled, side_m), 0);
    }
}
