//! Building what was measured: how high a building is and what its roof is like, and the trees
//! where they really stand.
//!
//! The map knows how high most buildings were when somebody last looked, hardly any roofs, and
//! no trees. A region with a survey has all three from that. What the map does say of a roof's
//! shape still wins, as somebody looked at it.

use super::courts::Round;
use super::trunks::Walls;
use super::{
    CellSet, City, HOUSE_MAX_CORNERS, KEEP_CLEAR_CELL_M, KNOWN_HOUSE_M2, Position,
    TREE_MIN_GROUND_M, TREE_TRUNK_IN_M, chance, point,
};
use crate::region::{Planted, TreeMix};
use crate::roofs::{RoofSeen, roof_seen};
use crate::sources::overture::{Row, column};
use crate::survey::Survey;
use crate::treetops::Treetop;
use earth_table_parquet::Value;
use ow_built::{Roof, Tree, TreeSpecies};
use std::collections::HashMap;

/// What stands less than this over the ground is no building, in metres, if it covers at least
/// this much ground, in square metres: the corner of a shed may be missed.
const STANDS_LEAST_M: f32 = 1.2;
const ABSENT_FROM_M2: f64 = 20.0;
/// The lowest a building is made over the highest ground beside it, in metres, and one that is
/// more than a shed, from so many square metres on: a door has to fit.
const LOWEST_M: f32 = 2.2;
const LOWEST_HOUSE_M: f32 = 2.9;
const SHED_M2: f64 = 40.0;
/// A roof on less ground than this is drawn flat, in square metres.
const PITCHED_FROM_M2: f64 = 25.0;
/// What a building on less ground than this, in square metres, is measured higher than the map
/// has it by more than this, in metres, is a tree over it, unless this share of it is smooth.
const TREE_OVER_M2: f64 = 400.0;
const TREE_OVER_M: f32 = 5.0;
const SMOOTH_LEAST: f64 = 0.3;
/// How well a species fits a tree: how far its usual shape (how high it is for its width) and
/// its usual height may be from the tree's for it to be likely still, as natural logarithms.
const SHAPE_WITHIN: f64 = 0.45;
const HEIGHT_WITHIN: f64 = 0.8;
/// From how many times as high as the highest of a species a tree is less likely to be one, and
/// how soon.
const OUTGROWN: f64 = 1.25;
const OUTGROWN_WITHIN: f64 = 0.2;
/// How likely the least likely is, so that there is always one.
const UNFIT: f64 = 1e-6;
/// By how much a tree may be lower or narrower than the least of its species, and higher or
/// wider than the most.
const SMALLER: f64 = 0.6;
const HIGHER: f64 = 1.9;
const WIDER: f64 = 1.9;
/// The same for how wide palms are, whose trunks grow with their crowns.
const WIDER_PALM: f64 = 1.2;
/// A tree from so high on, in metres, that is so many times as high as its crown is wide from the
/// middle is slender.
const SLENDER_FROM_M: f32 = 12.0;
const SLENDER: f32 = 6.0;
/// How near two trunks may be, in metres.
const TRUNKS_APART_M: f64 = 2.2;
/// How far the trunk is looked for from under the middle of a crown that hangs over a wall or
/// a street, in metres.
const ASIDE_M: [f64; 4] = [0.0, 2.5, 4.5, 6.5];
/// The trees in squares this wide, in metres, are so many at the most: those that fill
/// most of the sky. All of them would not fit in a browser's memory.
const PLOT_M: f64 = 100.0;
/// The narrowest crown a tree of its own is made for, in metres.
const CROWN_LEAST_M: f32 = 1.2;

/// The measured roof of a building as it is built.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Measured {
    /// How high it is to its top, over the highest ground beside it, in metres.
    pub(super) total_m: f32,
    pub(super) roof: Roof,
    /// How far the roof rises, in metres.
    pub(super) rise_m: f32,
}

/// What the survey says of an outline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Found {
    /// Nothing: it was not measured, or trees hide it.
    Unknown,
    /// That nothing stands there.
    Nothing,
    Roof(Measured),
}

/// How a measured roof is built over an outline of so many corners and square metres, on ground
/// that is `highest_m` at its highest corner.
fn built_as(seen: RoofSeen, corners: usize, area_m2: f64, highest_m: f32) -> Found {
    let stands_m = seen.ground_m.map(|ground| seen.top_m - ground);
    if area_m2 >= ABSENT_FROM_M2 && stands_m.is_some_and(|it| it < STANDS_LEAST_M) {
        return Found::Nothing;
    }
    let is_pitched = seen.is_pitched
        && corners <= HOUSE_MAX_CORNERS
        && (PITCHED_FROM_M2..=KNOWN_HOUSE_M2).contains(&area_m2);
    let (roof, rise_m) = match (is_pitched, seen.is_gabled) {
        (false, _) => (Roof::Flat, 0.0),
        (true, true) => (Roof::Gabled, seen.rise_m),
        (true, false) => (Roof::Hipped, seen.rise_m),
    };
    // A sloping roof that is drawn flat is as high as its middle.
    let flattened_m = if is_pitched { 0.0 } else { seen.rise_m * 0.5 };
    let lowest_m = if area_m2 < SHED_M2 {
        LOWEST_M
    } else {
        LOWEST_HOUSE_M
    };
    Found::Roof(Measured {
        total_m: (seen.top_m - flattened_m - highest_m).max(lowest_m),
        roof,
        rise_m,
    })
}

/// How likely a species is to look like a tree that is so high and wide, 0 to 1.
fn fits(species: TreeSpecies, height_m: f64, crown_m: f64) -> f64 {
    let (high, wide) = (species.height_m(0.5), species.crown_m(0.5));
    let shape = ((height_m / crown_m.max(0.5)) / (high / wide)).ln() / SHAPE_WITHIN;
    let height = (height_m / high).ln() / HEIGHT_WITHIN;
    // Few trees outgrow the highest of their kind: an orange tree as high as a house is another.
    let over = (height_m / species.height_m(1.0) - OUTGROWN).max(0.0) / OUTGROWN_WITHIN;
    (-shape * shape - height * height - over * over)
        .exp()
        .max(UNFIT)
}

/// The species of a tree that is so high and wide, out of a mix, by a draw from 0 to 1.
pub(super) fn species_like(
    mix: &TreeMix,
    (height_m, crown_m): (f64, f64),
    draw: f64,
) -> TreeSpecies {
    let fitting = TreeMix {
        shares: mix
            .shares
            .iter()
            .map(|(species, share)| (*species, share * fits(*species, height_m, crown_m)))
            .collect(),
        ..mix.clone()
    };
    fitting.drawn(draw)
}

/// A tree of a species as high and wide as one was measured, as far as the species goes.
pub(super) fn grown(species: TreeSpecies, top: &Treetop, at: Position, ground_m: f32) -> Tree {
    let within = |measured: f32, range: [f64; 2], more: f64| {
        f64::from(measured).clamp(range[0] * SMALLER, range[1] * more) as f32
    };
    let wider = match species {
        TreeSpecies::Palm
        | TreeSpecies::FanPalm
        | TreeSpecies::QueenPalm
        | TreeSpecies::DatePalm => WIDER_PALM,
        _ => WIDER,
    };
    let range = |of: fn(TreeSpecies, f64) -> f64| [of(species, 0.0), of(species, 1.0)];
    Tree {
        point: point(at),
        base_m: ground_m - TREE_TRUNK_IN_M,
        height_m: within(top.height_m, range(TreeSpecies::height_m), HIGHER),
        crown_radius_m: within(top.crown_m, range(TreeSpecies::crown_m), wider),
        species,
    }
}

/// Whether somebody drew or changed a building of the map after a day, given as YYYY-MM-DD.
fn changed_after(row: &Row, day: &str) -> bool {
    let sources = column(row, "sources").map_or(&[][..], Value::items);
    sources.iter().any(|source| {
        let changed = source.get("update_time").and_then(Value::as_str);
        // Days that begin with the year compare as text.
        changed.is_some_and(|changed| changed.get(..day.len()) > Some(day))
    })
}

/// The trees of a survey, by where they are.
pub(super) struct Standing {
    /// Each in metres, and whether it was planted already.
    tops: Vec<(Treetop, (f64, f64), bool)>,
    /// The cell of each and its number, in order: a city has too many cells for a map of them.
    by_cell: Vec<((i32, i32), u32)>,
}

/// The size of the cells they are looked up in, in metres.
const CELL_M: f64 = 10.0;

pub(super) fn cell_of(at: (f64, f64), size_m: f64) -> (i64, i64) {
    (
        (at.0 / size_m).floor() as i64,
        (at.1 / size_m).floor() as i64,
    )
}

impl Standing {
    pub(super) fn new(tops: Vec<(Treetop, (f64, f64))>) -> Self {
        let cells = tops.iter().zip(0_u32..).map(|((_, at), index)| {
            let (x, y) = cell_of(*at, CELL_M);
            ((x as i32, y as i32), index)
        });
        let mut by_cell: Vec<((i32, i32), u32)> = cells.collect();
        by_cell.sort_unstable();
        Self {
            tops: tops.into_iter().map(|(top, at)| (top, at, false)).collect(),
            by_cell,
        }
    }

    /// The nearest tree within `within_m` of a place that none has taken, and its number.
    pub(super) fn near(&self, at: (f64, f64), within_m: f64) -> Option<(Treetop, usize)> {
        let (x, y) = cell_of(at, CELL_M);
        let reach = (within_m / CELL_M).ceil() as i64;
        let (_, index) = (-reach..=reach)
            .flat_map(|dy| (-reach..=reach).map(move |dx| (x + dx, y + dy)))
            .flat_map(|(x, y)| {
                let cell = (x as i32, y as i32);
                let first = self.by_cell.partition_point(|(other, _)| *other < cell);
                let from = self.by_cell.get(first..).unwrap_or_default();
                from.iter().take_while(move |(other, _)| *other == cell)
            })
            .filter_map(|(_, index)| {
                let index = *index as usize;
                let (_, there, taken) = self.tops.get(index)?;
                let far_m = (there.0 - at.0).hypot(there.1 - at.1);
                (!taken && far_m <= within_m).then_some((far_m, index))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))?;
        Some((self.tops.get(index)?.0, index))
    }

    /// Takes a tree, so that no other place has it.
    pub(super) fn take(&mut self, index: usize) {
        if let Some((_, _, taken)) = self.tops.get_mut(index) {
            *taken = true;
        }
    }

    fn left(&self) -> impl Iterator<Item = (Treetop, (f64, f64))> {
        let left = self.tops.iter().filter(|(_, _, taken)| !taken);
        left.map(|(top, at, _)| (*top, *at))
    }
}

impl<'a> City<'a> {
    /// Gives the city what was measured of the region.
    ///
    /// `date` is the day it was measured, as YYYY-MM-DD.
    pub fn measured_by(
        &mut self,
        (survey, date): (&'a Survey, &str),
        trees: Vec<Treetop>,
        most_trees: usize,
    ) {
        self.survey = Some(survey);
        date.clone_into(&mut self.survey_date);
        let metric = self.metric;
        let tops = trees.into_iter().map(|top| (top, metric.metres(top.at)));
        self.measured_trees = Some(Standing::new(tops.collect()));
        self.most_trees = most_trees;
    }

    /// Whether a building of the map may have been built since the survey.
    pub(super) fn is_newer_than_survey(&self, row: &Row) -> bool {
        changed_after(row, &self.survey_date)
    }

    /// What was measured of a building that the map has `told_m` high, if it says so.
    pub(super) fn measured(
        &self,
        (ring, round): (&[Position], &Round),
        area_m2: f64,
        highest_m: f32,
        told_m: Option<f64>,
    ) -> Found {
        let roof = round.cut_out_of(ring);
        let seen = self.survey.and_then(|survey| roof_seen(survey, &roof));
        let found = seen.map_or(Found::Unknown, |seen| {
            built_as(seen, ring.len(), area_m2, highest_m)
        });
        let is_smooth = seen.is_some_and(|seen| seen.smooth >= SMOOTH_LEAST);
        let is_tree = |high_m: f32| {
            !is_smooth
                && area_m2 < TREE_OVER_M2
                && told_m.is_some_and(|told| high_m > told as f32 + TREE_OVER_M)
        };
        match found {
            Found::Roof(measured) if is_tree(measured.total_m) => Found::Unknown,
            found => found,
        }
    }

    /// Says what a tree is that is far higher than it is wide.
    pub fn slender_trees_are(&mut self, species: Option<TreeSpecies>) {
        self.slender_trees = species;
    }

    /// The species drawn for a measured tree, or the region's slender one where it is that.
    pub(super) fn or_slender(&self, drawn: TreeSpecies, top: &Treetop) -> TreeSpecies {
        let is_slender = top.height_m >= SLENDER_FROM_M && top.height_m > top.crown_m * SLENDER;
        self.slender_trees.filter(|_| is_slender).unwrap_or(drawn)
    }

    /// The mix of trees at a place, for those that are so high and wide.
    pub(super) fn species_measured(
        &self,
        planted: &Planted,
        at: Position,
        size: (f64, f64),
        draw: f64,
    ) -> TreeSpecies {
        let mut mixes = self.tree_mixes.iter();
        match mixes.find(|mix| mix.planted == *planted && mix.holds_at(at)) {
            Some(mix) => species_like(mix, size, draw),
            None => self.species_at(planted, at, draw),
        }
    }

    /// Plants the measured trees that no street took, the largest first, clear of what `taken`
    /// has and of the trees that stand.
    pub(super) fn plant_measured(&mut self, taken: &CellSet) {
        let Some(standing) = self.measured_trees.take() else {
            return;
        };
        let corner = self.metric.metres((
            self.bounds.west_rad.to_degrees(),
            self.bounds.south_rad.to_degrees(),
        ));
        let outline = |sited: &super::Sited| {
            let corners = sited.building.footprint.iter();
            corners
                .map(|p| self.metric.metres((p.longitude_deg, p.latitude_deg)))
                .collect()
        };
        let walls = Walls::new(self.buildings.iter().map(outline).collect());
        let is_free = |at: (f64, f64)| {
            let (x, y) = cell_of((at.0 - corner.0, at.1 - corner.1), KEEP_CLEAR_CELL_M);
            !taken.contains(x, y) && walls.leave_room_at(at)
        };
        let mut trunks: HashMap<(i64, i64), Vec<(f64, f64)>> = HashMap::new();
        let mut in_plot: HashMap<(i64, i64), usize> = HashMap::new();
        for tree in &self.street_trees {
            let at = self
                .metric
                .metres((tree.point.longitude_deg, tree.point.latitude_deg));
            trunks.entry(cell_of(at, CELL_M)).or_default().push(at);
            *in_plot.entry(cell_of(at, PLOT_M)).or_default() += 1;
        }
        let mut left: Vec<(Treetop, (f64, f64))> = standing
            .left()
            .filter(|(top, _)| top.crown_m >= CROWN_LEAST_M)
            .collect();
        drop(standing);
        // By how much of the sky each fills, seen from the street.
        let fills = |top: &Treetop| top.crown_m * top.height_m;
        left.sort_by(|a, b| fills(&b.0).total_cmp(&fills(&a.0)));
        for (top, middle) in left {
            let plot = in_plot.entry(cell_of(middle, PLOT_M)).or_default();
            if *plot >= self.most_trees {
                continue;
            }
            // The trunk of a tree whose crown hangs over a wall or a street is beside that.
            let reach_m = f64::from(top.crown_m);
            let places = ASIDE_M.iter().flat_map(|far_m| {
                let turns = (0..8).map(|turn| f64::from(turn) * std::f64::consts::FRAC_PI_4);
                turns.map(move |turn| (*far_m, turn))
            });
            let mut places = places
                .filter(|(far_m, _)| *far_m <= reach_m)
                .map(|(far_m, turn)| {
                    (middle.0 + far_m * turn.cos(), middle.1 + far_m * turn.sin())
                });
            let Some(at) = places.find(|at| is_free(*at)) else {
                continue;
            };
            let (x, y) = cell_of(at, CELL_M);
            let is_crowded = (-1..=1)
                .flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy)))
                .filter_map(|cell| trunks.get(&cell))
                .flatten()
                .any(|it| (it.0 - at.0).hypot(it.1 - at.1) < TRUNKS_APART_M);
            let place = self.metric.position(at);
            let ground_m = self.ground_m(place);
            if is_crowded || ground_m < TREE_MIN_GROUND_M || !self.within(place) {
                continue;
            }
            let size = (f64::from(top.height_m), f64::from(top.crown_m));
            let seed = super::seed_of(place);
            let species = self.species_measured(&Planted::Gardens, place, size, chance(seed, 13));
            let species = self.or_slender(species, &top);
            self.trees.push(grown(species, &top, place, ground_m));
            trunks.entry((x, y)).or_default().push(at);
            *plot += 1;
        }
        self.summary.trees_measured += self.trees.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(top_m: f32, rise_m: f32) -> RoofSeen {
        RoofSeen {
            top_m,
            rise_m,
            is_pitched: rise_m > 0.0,
            is_gabled: false,
            smooth: 1.0,
            ground_m: Some(50.0),
        }
    }

    #[test]
    fn a_roof_is_built_as_it_was_measured() {
        let roof = |seen, corners, area_m2| match built_as(seen, corners, area_m2, 51.0) {
            Found::Roof(measured) => (measured.roof, measured.total_m, measured.rise_m),
            other => panic!("{other:?}"),
        };
        assert_eq!(roof(seen(57.0, 1.5), 4, 180.0), (Roof::Hipped, 6.0, 1.5));
        assert_eq!(roof(seen(61.0, 0.0), 4, 900.0), (Roof::Flat, 10.0, 0.0));
        // Too large a roof to draw its slopes is flat at half their height.
        assert_eq!(roof(seen(61.0, 3.0), 4, 9_000.0), (Roof::Flat, 8.5, 0.0));
        // Ground that is cut away behind a house leaves room for a door.
        assert_eq!(roof(seen(52.0, 0.0), 4, 180.0).1, LOWEST_HOUSE_M);
        assert_eq!(built_as(seen(50.4, 0.0), 4, 180.0, 51.0), Found::Nothing);
    }

    #[test]
    fn a_building_drawn_after_the_survey_may_be_new() {
        let row = |time: &str| {
            let source = Value::Record(vec![
                ("dataset".to_owned(), Value::Text("a map".to_owned())),
                ("update_time".to_owned(), Value::Text(time.to_owned())),
            ]);
            vec![("sources".to_owned(), Value::List(vec![source]))]
        };
        assert!(changed_after(
            &row("2024-05-02T10:00:00.000Z"),
            "2023-12-08"
        ));
        assert!(!changed_after(
            &row("2023-12-08T10:00:00.000Z"),
            "2023-12-08"
        ));
        assert!(!changed_after(
            &row("2018-04-13T06:50:56.000Z"),
            "2023-12-08"
        ));
        assert!(!changed_after(&Vec::new(), "2023-12-08"));
    }

    #[test]
    fn a_tree_is_of_a_species_that_looks_like_it() {
        let mix = TreeMix {
            planted: Planted::Gardens,
            within: None,
            shares: vec![(TreeSpecies::FanPalm, 1.0), (TreeSpecies::LiveOak, 1.0)],
        };
        for draw in [0.05, 0.5, 0.95] {
            assert_eq!(species_like(&mix, (18.0, 1.6), draw), TreeSpecies::FanPalm);
            assert_eq!(species_like(&mix, (8.0, 4.5), draw), TreeSpecies::LiveOak);
        }
    }

    #[test]
    fn a_tree_as_high_as_a_house_is_no_orange_tree() {
        let high = TreeSpecies::Citrus.height_m(1.0);
        assert!(fits(TreeSpecies::Citrus, high, 3.0) > 0.01);
        assert!(fits(TreeSpecies::Citrus, high * 2.0, 4.5) < 0.001);
    }

    #[test]
    fn a_measured_tree_is_taken_once_by_what_is_nearest() {
        let top = |height_m| Treetop {
            at: (0.0, 0.0),
            height_m,
            crown_m: 2.0,
        };
        let mut standing = Standing::new(vec![(top(5.0), (3.0, 0.0)), (top(9.0), (14.0, 0.0))]);
        assert_eq!(standing.near((12.0, 0.0), 4.0), Some((top(9.0), 1)));
        standing.take(1);
        assert_eq!(standing.near((12.0, 0.0), 4.0), None);
        assert_eq!(standing.left().count(), 1);
    }
}
