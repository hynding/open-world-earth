//! Car parks and aprons: the source has their outlines, and says of some what they are paved
//! with. Runways and taxiways it has as lines, which are made as wide here as such are.

use super::{Cell, cells, tag, text};
use super::{
    City, Metric, Position, Row, Shape, Sited, area_m2, centre, inside, point, shape, simplify,
};
use ow_built::{BuiltTile, PavedArea, PavedKind, RoadPoint, Roof};
use ow_geo::TileId;
use std::collections::{BTreeMap, HashMap};

/// The smallest that is kept, in square metres.
const LEAST_M2: f64 = 80.0;
/// The least distance between two places of a line, in metres.
const SAME_M: f64 = 0.01;
/// How far a corner may be from a straight side to be left out, in metres.
const STRAIGHT_M: f64 = 0.3;
/// How far the middle of a building may be from the middle of a car park that is in it or
/// on it, in metres.
const NEAR_M: f64 = 250.0;
/// The share of a car park that a building takes up that it is in or under.
const MOST_BUILT: f64 = 0.5;
/// How wide runways and taxiways are, in metres.
const RUNWAY_M: f64 = 45.0;
const TAXIWAY_M: f64 = 11.0;
/// How long the parts are they are cut into at most, in metres, for each part is in the tile
/// that its middle is in. The marks of a runway come again every 60 m.
const PART_M: f64 = 180.0;
/// The ways to park, by the tag `parking`, that are not on open ground of their own.
const ELSEWHERE: [&str; 9] = [
    "underground",
    "multi-storey",
    "rooftop",
    "street_side",
    "lane",
    "on_kerb",
    "half_on_kerb",
    "carports",
    "garage_boxes",
];
/// The surfaces that are not paved.
const UNPAVED: [&str; 8] = [
    "unpaved",
    "dirt",
    "earth",
    "ground",
    "grass",
    "gravel",
    "sand",
    "fine_gravel",
];

/// A paved area, by its outline.
pub(super) struct Lot {
    pub(super) kind: PavedKind,
    pub(super) outline: Vec<Position>,
    pub(super) middle: Position,
    pub(super) area_m2: f64,
}

/// What a row of the source is, if it is paved ground.
fn kind_of(row: &Row) -> Option<PavedKind> {
    let kind = match text(row, "class")? {
        "parking" => PavedKind::CarPark,
        "apron" => PavedKind::Apron,
        _ => return None,
    };
    let is_one_of =
        |name: &str, those: &[&str]| tag(row, name).is_some_and(|is| those.contains(&is));
    (!is_one_of("parking", &ELSEWHERE) && !is_one_of("surface", &UNPAVED)).then_some(kind)
}

/// A place well inside an outline: its middle, if that is, and if not the middle of the first
/// three corners in a row that has one.
pub(super) fn middle_of(outline: &[Position]) -> Option<Position> {
    let ears = outline.windows(3).map(centre);
    std::iter::once(centre(outline))
        .chain(ears)
        .find(|at| inside(outline, *at))
}

/// The lines of a row of the source that is a runway or a taxiway, with how wide it is in
/// metres.
fn strips_of(row: &Row) -> Option<(PavedKind, f64, Vec<Vec<Position>>)> {
    let (kind, wide_m) = match text(row, "class")? {
        "runway" => (PavedKind::Runway, RUNWAY_M),
        "taxiway" => (PavedKind::Taxiway, TAXIWAY_M),
        _ => return None,
    };
    match shape(row)? {
        Shape::Lines(lines) => Some((kind, wide_m, lines)),
        _ => None,
    }
}

/// Cuts a line into parts no longer than [`PART_M`]. All but the last are that long.
fn cut(metric: &Metric, line: &[Position]) -> Vec<Vec<Position>> {
    let mut parts: Vec<Vec<Position>> = Vec::new();
    let mut part: Vec<Position> = line.first().copied().into_iter().collect();
    let mut room_m = PART_M;
    for pair in line.windows(2) {
        let [a, b] = pair else { continue };
        let mut from = *a;
        let mut long_m = metric.distance_m(from, *b);
        while long_m > room_m {
            let share = room_m / long_m;
            from = (
                from.0 + (b.0 - from.0) * share,
                from.1 + (b.1 - from.1) * share,
            );
            part.push(from);
            parts.push(std::mem::replace(&mut part, vec![from]));
            long_m -= room_m;
            room_m = PART_M;
        }
        if long_m > SAME_M {
            part.push(*b);
            room_m -= long_m;
        }
    }
    if part.len() >= 2 {
        parts.push(part);
    }
    parts
}

/// The outline of a strip along a line: its left side, and then its right side back.
fn strip(metric: &Metric, line: &[Position], wide_m: f64) -> Vec<Position> {
    let flat: &Vec<(f64, f64)> = &line.iter().map(|at| metric.metres(*at)).collect();
    let side = |side_m: f64| {
        (0..flat.len()).filter_map(move |index| {
            let at = flat.get(index)?;
            let before = flat.get(index.saturating_sub(1))?;
            let after = flat.get(index + 1).unwrap_or(at);
            let (east, north) = (after.0 - before.0, after.1 - before.1);
            let long_m = east.hypot(north).max(f64::MIN_POSITIVE);
            let aside = side_m / long_m;
            Some(metric.position((at.0 - north * aside, at.1 + east * aside)))
        })
    };
    let right: Vec<Position> = side(-wide_m / 2.0).collect();
    side(wide_m / 2.0).chain(right.into_iter().rev()).collect()
}

impl City<'_> {
    /// Takes the runways and taxiways among infrastructure rows.
    fn add_strips(&mut self, rows: &[Row]) {
        let strips = rows.iter().filter_map(strips_of);
        let strips = strips.flat_map(|(kind, wide_m, lines)| {
            lines.into_iter().map(move |line| (kind, wide_m, line))
        });
        for (kind, wide_m, line) in strips {
            let mut parts = cut(&self.metric, &simplify(&self.metric, &line, STRAIGHT_M));
            let last = parts.len().saturating_sub(1);
            for (index, part) in parts.iter_mut().enumerate() {
                let is_end = index == 0 || index == last;
                let kind = match kind {
                    PavedKind::Runway if is_end => PavedKind::RunwayEnd,
                    other => other,
                };
                // The end of a runway is where its outline begins.
                if index > 0 && index == last {
                    part.reverse();
                }
                let middle = part.get(part.len() / 2).copied().unwrap_or_default();
                if self.within(middle) {
                    self.car_parks.push(Lot {
                        kind,
                        outline: strip(&self.metric, part, wide_m),
                        middle,
                        area_m2: 0.0,
                    });
                }
            }
        }
    }

    /// Takes the car parks, aprons, runways and taxiways among infrastructure rows. Call once the buildings are
    /// in and before the trees.
    pub fn add_car_parks(&mut self, rows: &[Row]) {
        let mut found = Vec::new();
        for row in rows {
            let (Some(kind), Some(Shape::Areas(areas))) = (kind_of(row), shape(row)) else {
                continue;
            };
            for rings in areas {
                let Some(ring) = rings.into_iter().next() else {
                    continue;
                };
                let mut outline = simplify(&self.metric, &ring, STRAIGHT_M);
                if outline.len() > 1 && outline.first() == outline.last() {
                    outline.pop();
                }
                let area_m2 = area_m2(&self.metric, &outline).abs();
                let Some(middle) = middle_of(&outline).filter(|_| outline.len() >= 3) else {
                    continue;
                };
                if area_m2 >= LEAST_M2 && self.within(middle) {
                    found.push(Lot {
                        kind,
                        outline,
                        middle,
                        area_m2,
                    });
                }
            }
        }
        // The source has some twice, or a part of one beside the whole of it.
        found.sort_by(|a, b| b.area_m2.total_cmp(&a.area_m2));
        let buildings = self.buildings_by_cell();
        for lot in found {
            let known = self
                .car_parks
                .iter()
                .any(|other| inside(&other.outline, lot.middle));
            if !known && !self.is_built_over(&lot, &buildings) {
                self.car_parks.push(lot);
            }
        }
        self.summary.car_parks = self.car_parks.len();
        self.add_strips(rows);
        self.pave_garages();
    }

    /// Paves an outline as ground of the given kind.
    pub(super) fn pave(&mut self, kind: PavedKind, outline: Vec<Position>) {
        let area_m2 = area_m2(&self.metric, &outline).abs();
        if let Some(middle) = middle_of(&outline).filter(|_| outline.len() >= 3) {
            self.car_parks.push(Lot {
                kind,
                outline,
                middle,
                area_m2,
            });
        }
    }

    /// Whether a car park is in a building, under it or on its deck. The buildings are given by
    /// their cells: a city has millions.
    pub(super) fn is_built_over(&self, lot: &Lot, buildings: &HashMap<Cell, Vec<usize>>) -> bool {
        let is_over = |sited: &Sited| {
            let is_deck = sited.building.roof == Roof::Deck;
            let ring = || -> Vec<Position> {
                let corners = sited.building.footprint.iter();
                corners
                    .map(|corner| (corner.longitude_deg, corner.latitude_deg))
                    .collect()
            };
            (is_deck || sited.area_m2 > lot.area_m2 * MOST_BUILT)
                && (is_deck || self.metric.distance_m(sited.centre, lot.middle) < NEAR_M)
                && inside(&ring(), lot.middle)
        };
        cells(&[lot.middle, lot.middle])
            .filter_map(|cell| buildings.get(&cell))
            .flatten()
            .filter_map(|index| self.buildings.get(*index))
            .any(is_over)
    }

    /// The outlines that no tree is planted in.
    pub(super) fn car_park_outlines(&self) -> impl Iterator<Item = &Vec<Position>> {
        self.car_parks.iter().map(|lot| &lot.outline)
    }

    /// The outlines of the runways and taxiways, each back to its first corner.
    pub(super) fn airfield_edges(&self) -> impl Iterator<Item = Vec<Position>> {
        let lots = self.car_parks.iter();
        lots.filter(|lot| lot.kind.is_of_an_airfield()).map(|lot| {
            let corners = lot.outline.iter().chain(lot.outline.first());
            corners.copied().collect()
        })
    }

    /// Puts the car parks in the tiles that their middles are in. Coarser tiles have only
    /// runways and taxiways, which are looked for from the air.
    pub(super) fn lay_car_parks(
        &self,
        tiles: &mut BTreeMap<TileId, BuiltTile>,
        tile_of: &dyn Fn(Position) -> TileId,
        is_finest: bool,
    ) {
        if is_finest {
            self.lay_mown(tiles);
            self.lay_medians(tiles, tile_of);
        }
        for lot in &self.car_parks {
            if !is_finest && !lot.kind.is_of_an_airfield() {
                continue;
            }
            let Some(tile) = tiles.get_mut(&tile_of(lot.middle)) else {
                continue;
            };
            let corners = lot.outline.iter().map(|corner| RoadPoint {
                point: point(*corner),
                height_m: self.ground_m(*corner),
            });
            tile.areas.push(PavedArea {
                kind: lot.kind,
                outline: corners.collect(),
            });
        }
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
    fn a_car_park_on_open_ground_is_kept_once_and_no_tree_grows_in_it() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let tagged = |name: &str, value: &str, east_m: f64| {
            let mut row = square("parking", (east_m, 0.0), 20.0);
            let tags = vec![(Value::Text(name.into()), Value::Text(value.into()))];
            row.push(("source_tags".to_owned(), Value::Map(tags)));
            row
        };
        let rows = [
            tagged("surface", "asphalt", 0.0),
            square("parking", (5.0, 0.0), 10.0),
            tagged("parking", "underground", 200.0),
            tagged("surface", "gravel", -200.0),
            square("parking", (400.0, 0.0), 3.0),
            square("parking", (600.0, 0.0), 20.0),
            square("apron", (0.0, 300.0), 40.0),
            square("bench", (0.0, 500.0), 20.0),
        ];
        let mut block = square("commercial", (600.0, 0.0), 22.0);
        block.push(("height".to_owned(), Value::Float(12.0)));
        city.add_buildings(&[block]);
        city.add_car_parks(&rows);
        let kinds: Vec<_> = city.car_parks.iter().map(|lot| lot.kind).collect();
        assert_eq!(kinds, [PavedKind::Apron, PavedKind::CarPark]);
        assert_eq!(city.car_parks[1].outline.len(), 4);
        assert!(inside(&city.car_parks[1].outline, at(0.0, 0.0)));

        let laid: Vec<PavedArea> = city
            .bands(super::super::FINEST_LEVEL)
            .iter()
            .flat_map(|rows| city.tiles(super::super::FINEST_LEVEL, rows))
            .flat_map(|tile| tile.areas)
            .collect();
        assert_eq!(laid.len(), 2);
        let corner = laid[0].outline[0];
        let place = (corner.point.longitude_deg, corner.point.latitude_deg);
        assert!((corner.height_m - city.ground_m(place)).abs() < 0.01);
    }

    #[test]
    fn a_runway_is_cut_into_parts_with_an_end_at_both_ends() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let mut wkb = vec![1, 2, 0, 0, 0, 2, 0, 0, 0];
        for north_m in [-250.0, 250.0] {
            let end = at(0.0, north_m);
            wkb.extend(end.0.to_le_bytes());
            wkb.extend(end.1.to_le_bytes());
        }
        let row = vec![
            ("geometry".to_owned(), Value::Bytes(wkb)),
            ("class".to_owned(), Value::Text("runway".to_owned())),
        ];
        city.add_car_parks(&[row]);
        let kinds: Vec<_> = city.car_parks.iter().map(|lot| lot.kind).collect();
        let ends = [
            PavedKind::RunwayEnd,
            PavedKind::Runway,
            PavedKind::RunwayEnd,
        ];
        assert_eq!(kinds, ends);
        let areas = city
            .car_parks
            .iter()
            .map(|lot| area_m2(&city.metric, &lot.outline).abs());
        assert!((areas.sum::<f64>() - 500.0 * RUNWAY_M).abs() < 10.0);
        // The last begins at the far end.
        let first = city.metric.metres(city.car_parks[2].outline[0]);
        let far = city.metric.metres(at(0.0, 250.0));
        assert!((first.1 - far.1).abs() < 0.1);
    }
}
