//! Buildings under bridges.
//!
//! Stores, workshops and shelters stand under a city's freeways. A survey from the air sees the
//! freeway over them and not their roofs, and a guess knows of none: either way they would stand
//! through its lanes. Here each ends below the deck, and one that has no room there is left out.

use super::{Cell, City, FOUNDATION_M, Position, RoadKind, Roof, cells, inside};
use std::collections::{BTreeMap, BTreeSet};

/// How far under the surface of a road on a bridge a roof is at the least, in metres.
const DECK_M: f32 = 1.4;
/// The least room between the ground and a roof for a building to be there, in metres.
const ROOM_M: f32 = 2.4;
/// How far apart along a deck it is looked at what stands there, in metres, and how far to its
/// sides, in shares of the road's width.
const EVERY_M: f64 = 2.5;
const BESIDE: [f64; 5] = [-0.5, -0.25, 0.0, 0.25, 0.5];
/// What ends more than this over a deck is a tower beside it, whose outline is a little wrong, in
/// metres.
const TOWER_M: f32 = 18.0;

impl City<'_> {
    /// Has every building that stands through the deck of a bridge end below it. Call after the
    /// roads are in, and before anything that remembers buildings by their numbers.
    pub(super) fn keep_under_decks(&mut self) {
        let lowest = self.decks_over_buildings();
        let mut gone: BTreeSet<usize> = BTreeSet::new();
        for (index, deck_m) in lowest {
            let Some(sited) = self.buildings.get_mut(index) else {
                continue;
            };
            let building = &mut sited.building;
            let rises_m = match building.roof {
                Roof::Flat | Roof::Deck => 0.0,
                _ => building.roof_height_m,
            };
            let top_m = building.base_m + building.height_m + rises_m;
            let may_be_m = deck_m - DECK_M;
            let is_clear = top_m <= may_be_m || top_m > deck_m + TOWER_M;
            if building.roof == Roof::Deck || is_clear {
                continue;
            }
            if may_be_m - building.base_m < ROOM_M + FOUNDATION_M {
                gone.insert(index);
                continue;
            }
            building.height_m = may_be_m - building.base_m;
            building.roof = Roof::Flat;
            building.roof_height_m = 0.0;
        }
        self.leave_out(&gone);
    }

    /// How high the lowest deck is over each building that has one over it, in metres.
    fn decks_over_buildings(&self) -> BTreeMap<usize, f32> {
        let mut lowest: BTreeMap<usize, f32> = BTreeMap::new();
        if self.buildings.is_empty() {
            return lowest;
        }
        let near = self.buildings_by_cell();
        let outlines = |cell: &Cell| near.get(cell).into_iter().flatten().copied();
        for way in &self.ways {
            if way.kind == RoadKind::Path || way.on_pier {
                continue;
            }
            for span in &way.bridges {
                let points = way.points.get(span.first..=span.last).unwrap_or_default();
                let whole_m = self.length_m(points).max(1e-3);
                let mut gone_m = 0.0;
                for pair in points.windows(2) {
                    let &[a, b] = pair else { continue };
                    let long_m = self.metric.distance_m(a, b);
                    let (from, to) = (self.metric.metres(a), self.metric.metres(b));
                    let along = (
                        (to.0 - from.0) / long_m.max(1e-3),
                        (to.1 - from.1) / long_m.max(1e-3),
                    );
                    let steps = (long_m / EVERY_M).ceil().max(1.0) as u32;
                    for step in 0..=steps {
                        let on_m = long_m * f64::from(step) / f64::from(steps);
                        let share = ((gone_m + on_m) / whole_m) as f32;
                        let high_m = span.from_m + (span.to_m - span.from_m) * share;
                        for beside in BESIDE {
                            let out_m = beside * f64::from(way.width_m);
                            let at: Position = self.metric.position((
                                from.0 + along.0 * on_m - along.1 * out_m,
                                from.1 + along.1 * on_m + along.0 * out_m,
                            ));
                            for index in cells(&[at, at]).flat_map(|cell| outlines(&cell)) {
                                let known = lowest.get(&index).is_some_and(|it| *it <= high_m);
                                if !known && self.stands_at(index, at) {
                                    lowest.insert(index, high_m);
                                }
                            }
                        }
                    }
                    gone_m += long_m;
                }
            }
        }
        lowest
    }

    fn stands_at(&self, index: usize, at: Position) -> bool {
        self.buildings.get(index).is_some_and(|sited| {
            let corners = sited.building.footprint.iter();
            let ring: Vec<Position> = corners
                .map(|corner| (corner.longitude_deg, corner.latitude_deg))
                .collect();
            inside(&ring, at)
        })
    }

    /// Takes some buildings away, and has those after them keep what is known of them.
    fn leave_out(&mut self, gone: &BTreeSet<usize>) {
        if gone.is_empty() {
            return;
        }
        let now =
            |index: usize| (!gone.contains(&index)).then(|| index - gone.range(..index).count());
        self.homes = self.homes.iter().filter_map(|index| now(*index)).collect();
        self.halls = std::mem::take(&mut self.halls)
            .into_iter()
            .filter_map(|(index, hall)| Some((now(index)?, hall)))
            .collect();
        let mut index = 0;
        self.buildings.retain(|_| {
            index += 1;
            !gone.contains(&(index - 1))
        });
        self.summary.buildings_absent += gone.len();
        self.summary.buildings = self.buildings.len().saturating_sub(self.summary.piers);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Cutting;
    use super::*;
    use crate::built::METRES_PER_DEGREE;
    use crate::built::clearance::tests::road;
    use crate::built::helipads::tests::square;
    use crate::sources::overture::Row;
    use crate::sources::sentinel2::Mosaic;
    use earth_table_parquet::Value;
    use ow_geo::GeoRect;

    /// A building 12 m square around a place, in metres east and north of the cutting's middle.
    fn house(at: (f64, f64), high_m: f64) -> Row {
        // The helper's own middle is a hundredth of a degree to the east.
        let apart_m = 0.01 * METRES_PER_DEGREE * 34.05_f64.to_radians().cos();
        let mut row = square("house", (at.0 - apart_m, at.1), 6.0);
        row.push(("height".to_owned(), Value::Float(high_m)));
        row
    }

    #[test]
    fn a_building_under_a_bridge_ends_below_it() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        // The bridge is at 30 m and the floor of the cutting at 20 m. The second house stands
        // on the level, where the deck begins, and the last is beside the bridge.
        city.add_buildings(&[
            house((0.0, 0.0), 14.0),
            house((-42.0, 0.0), 5.0),
            house((0.0, 40.0), 14.0),
        ]);
        city.add_segments(&[road((-60.0, 0.0), (60.0, 0.0), &[(0.1, 0.9)])]);
        let tops: Vec<f32> = (city.buildings.iter())
            .map(|sited| sited.building.base_m + sited.building.height_m)
            .collect();
        assert_eq!(tops.len(), 2, "{tops:?}");
        assert!((28.0..29.0).contains(&tops[0]), "{tops:?}");
        assert!(tops[1] > 30.0, "{tops:?}");
    }
}
