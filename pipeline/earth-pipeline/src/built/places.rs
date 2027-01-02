//! What was put on the map, looked up by where it is: a city has too many things to go through
//! them all for each place.

use super::picnics::Plan;
use super::{Cell, City, Position, cells, inside};
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

/// A list that only ever grows, by the cells of the map that what is in it reaches into.
#[derive(Debug, Default)]
pub(super) struct Places(Mutex<Known>);

#[derive(Debug, Default)]
struct Known {
    /// How many of the list are in the cells.
    many: usize,
    cells: HashMap<Cell, Vec<usize>>,
}

/// Lakes, parks and the sea are large, so a cell here is so many times as wide as others are.
const TIMES_WIDER: f64 = 10.0;

/// The wide cells a box reaches into.
fn wide_cells(corners: [Position; 2]) -> impl Iterator<Item = Cell> {
    cells(&corners.map(|at| (at.0 / TIMES_WIDER, at.1 / TIMES_WIDER)))
}

impl Places {
    /// The numbers of those of a `list` that may be in a box, in order. `corners_of` says between
    /// which corners one of them is.
    fn within<T>(
        &self,
        list: &[T],
        corners_of: impl Fn(&T) -> [Position; 2],
        corners: [Position; 2],
    ) -> Vec<usize> {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if known.many > list.len() {
            *known = Known::default();
        }
        for (number, of) in list.iter().enumerate().skip(known.many) {
            for cell in wide_cells(corners_of(of)) {
                known.cells.entry(cell).or_default().push(number);
            }
        }
        known.many = list.len();
        let found = wide_cells(corners).filter_map(|cell| known.cells.get(&cell));
        let mut found: Vec<usize> = found.flatten().copied().collect();
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// The corners of the box round an outline.
fn round(outline: &[Position]) -> [Position; 2] {
    let first = outline.first().copied().unwrap_or_default();
    outline.iter().fold([first, first], |[low, high], at| {
        [
            (low.0.min(at.0), low.1.min(at.1)),
            (high.0.max(at.0), high.1.max(at.1)),
        ]
    })
}

/// The lists of a city by where they are.
#[derive(Debug, Default)]
pub(super) struct Whereabouts {
    grounds: Places,
    waters: Places,
    standing: Places,
}

impl City<'_> {
    /// Whether a place is on a car park, a sports ground or anything else with an outline of its
    /// own.
    pub(super) fn is_on_a_ground(&self, place: Position) -> bool {
        let near = self.whereabouts.grounds.within(
            &self.car_parks,
            |lot| round(&lot.outline),
            [place, place],
        );
        let mut near = near.into_iter().filter_map(|lot| self.car_parks.get(lot));
        near.any(|lot| inside(&lot.outline, place))
    }

    /// Whether a place is in a lake, a pool or a creek.
    pub(super) fn is_on_water(&self, place: Position) -> bool {
        let waters = &self.whereabouts.waters;
        let near = waters.within(&self.waters, |water| round(water), [place, place]);
        let mut near = near.into_iter().filter_map(|water| self.waters.get(water));
        near.any(|water| inside(water, place))
    }

    /// What stands between these places already: its middle and how far it reaches, in metres.
    pub(super) fn taken_in(
        &self,
        ((west, east), (south, north)): (Plan, Plan),
    ) -> Vec<(Plan, f64)> {
        let corner = |at: Plan, by: f64| self.metric.position((at.0 + by, at.1 + by));
        let near = self.whereabouts.standing.within(
            &self.standing,
            |thing| [(thing.point.longitude_deg, thing.point.latitude_deg); 2],
            [
                corner((west, south), -MORE_M),
                corner((east, north), MORE_M),
            ],
        );
        let things = near.into_iter().filter_map(|thing| {
            let thing = self.standing.get(thing)?;
            let at = (thing.point.longitude_deg, thing.point.latitude_deg);
            let at = self.metric.metres(at);
            let is_near = (west - MORE_M..east + MORE_M).contains(&at.0)
                && (south - MORE_M..north + MORE_M).contains(&at.1);
            is_near.then(|| (at, super::shore_things::reach_m(thing.kind)))
        });
        things.collect()
    }
}

/// So far beyond a box, in metres, what stands may still reach into it.
const MORE_M: f64 = 10.0;
