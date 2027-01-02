//! Sports grounds, playgrounds and golf courses: the source has their outlines and says of
//! most pitches which game is played there.

use super::barriers::stepped;
use super::car_parks::{Lot, middle_of};
use super::{
    City, Metric, Position, Row, Shape, area_m2, inside, point, primary_name, shape, simplify, tag,
    text,
};
use ow_built::{BuiltTile, PavedArea, PavedKind, RoadPoint};
use ow_geo::{GeoRect, TileId};
use std::collections::BTreeMap;

/// The smallest that is kept, in square metres: a square for a ball game of children.
const LEAST_M2: f64 = 12.0;
/// How far a corner may be from a straight side to be left out, in metres.
const STRAIGHT_M: f64 = 0.3;
/// How far a corner of land that is only mown may be from a straight side to be left out, in
/// metres.
const ROUGHLY_M: f64 = 2.0;
/// The most corners an outline keeps.
const MOST_CORNERS: usize = 400;

/// How far apart the corners of a running track are, and how wide one may be, in metres.
const TRACK_STEP_M: f64 = 5.0;
const TRACK_WIDE_M: std::ops::RangeInclusive<f64> = 1.5..=28.0;
/// One place in so many may be wider: a straight often runs on past the bend.
const TRACK_ODD_ONE_IN: usize = 8;

/// Half as wide as one is that is mapped as a line, in metres.
const TRACK_HALF_M: f64 = 3.7;
/// The least there is inside a line round a field for each metre of it, in square metres.
const TRACK_FIELD_M: f64 = 10.0;

/// The classes of land where the grass is mown.
const MOWN: [&str; 3] = ["golf_course", "grass", "cemetery"];

/// What a land use row is, if it is ground that is laid out for a game or for play. Halls and
/// games that need nothing to be seen are left out.
fn kind_of(row: &Row) -> Option<PavedKind> {
    let kind = match text(row, "class")? {
        "playground" => PavedKind::Playground,
        "fairway" | "driving_range" => PavedKind::Fairway,
        "green" => PavedKind::Green,
        "tee" => PavedKind::Tee,
        "bunker" => PavedKind::Bunker,
        "pitch" => {
            // Where several games are played the first one is laid out.
            let sport = tag(row, "sport").and_then(|games| games.split(';').next());
            match sport.map(str::trim) {
                Some("tennis" | "pickleball" | "padel") => PavedKind::Tennis,
                Some("basketball" | "streetball") => PavedKind::Basketball,
                Some("american_handball" | "handball" | "squash") => PavedKind::Handball,
                Some("four_square") => PavedKind::FourSquare,
                Some("tetherball") => PavedKind::Tetherball,
                Some("beachvolleyball" | "volleyball") => PavedKind::Volleyball,
                Some("soccer" | "football") => PavedKind::Soccer,
                Some("american_football") => PavedKind::Football,
                Some("baseball" | "softball" | "kickball") => PavedKind::Baseball,
                Some("skateboard") => PavedKind::SkatePark,
                Some("equestrian") => PavedKind::Arena,
                None | Some("multi" | "athletics") => PavedKind::Field,
                Some(_) => return None,
            }
        }
        _ => return None,
    };
    let is_paved = tag(row, "surface")
        .is_some_and(|surface| ["asphalt", "concrete", "paved"].contains(&surface));
    // A yard nobody says a game of is not grass if it is paved.
    (kind != PavedKind::Field || !is_paved).then_some(kind)
}

/// Whether soldiers lie in a cemetery: those the country keeps have it in their names.
fn is_for_soldiers(row: &Row) -> bool {
    primary_name(row).is_some_and(|name| name.contains("National Cemetery"))
}

/// The place on a line that is nearest to another.
fn nearest_on(metric: &Metric, line: &[Position], place: Position) -> Position {
    let at = metric.metres(place);
    let mut best = (f64::INFINITY, place);
    for pair in line.windows(2) {
        let [from, to] = pair else { continue };
        let (a, b) = (metric.metres(*from), metric.metres(*to));
        let along = (b.0 - a.0, b.1 - a.1);
        let long_m2 = (along.0 * along.0 + along.1 * along.1).max(1e-9);
        let share = (((at.0 - a.0) * along.0 + (at.1 - a.1) * along.1) / long_m2).clamp(0.0, 1.0);
        let on = (a.0 + along.0 * share, a.1 + along.1 * share);
        let away_m = (on.0 - at.0).hypot(on.1 - at.1);
        if away_m < best.0 {
            let there = (
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
            );
            best = (away_m, there);
        }
    }
    best.1
}

impl City<'_> {
    /// Takes the sports grounds, playgrounds and golf courses among land use rows. Call once
    /// the buildings and the car parks are in and before the trees.
    pub fn add_grounds(&mut self, rows: &[Row]) {
        let mut found = Vec::new();
        let mut tracks = Vec::new();
        for row in rows {
            if text(row, "class").is_some_and(|class| MOWN.contains(&class)) {
                self.add_mown(row);
                continue;
            }
            if text(row, "class") == Some("track") {
                tracks.extend(self.track(row));
                continue;
            }
            let (Some(kind), Some(Shape::Areas(areas))) = (kind_of(row), shape(row)) else {
                continue;
            };
            for ring in areas
                .into_iter()
                .filter_map(|rings| rings.into_iter().next())
            {
                let mut outline = simplify(&self.metric, &ring, STRAIGHT_M);
                if outline.len() > 1 && outline.first() == outline.last() {
                    outline.pop();
                }
                let area_m2 = area_m2(&self.metric, &outline).abs();
                let has_shape = (3..=MOST_CORNERS).contains(&outline.len());
                let Some(middle) = middle_of(&outline).filter(|_| has_shape) else {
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
        // Where two lie over one another, the one a game is known of is kept, and then the
        // larger. What is on a golf course lies in it.
        let is_for_a_game =
            |kind: PavedKind| !matches!(kind, PavedKind::Playground | PavedKind::Field);
        found.sort_by(|a, b| {
            is_for_a_game(b.kind)
                .cmp(&is_for_a_game(a.kind))
                .then(b.area_m2.total_cmp(&a.area_m2))
        });
        let mut kept: Vec<Lot> = Vec::new();
        let buildings = self.buildings_by_cell();
        for lot in found {
            let is_over = |other: &Lot| {
                (other.kind != PavedKind::Fairway || lot.kind == PavedKind::Fairway)
                    && (inside(&other.outline, lot.middle) || inside(&lot.outline, other.middle))
            };
            if !kept.iter().any(is_over) && !self.is_built_over(&lot, &buildings) {
                kept.push(lot);
            }
        }
        // A field lies inside them.
        kept.extend(tracks);
        self.summary.grounds = kept.len();
        self.car_parks.extend(kept);
    }

    /// A running track of a land use row: a strip between the outer and the inner edge of one
    /// that goes round, or the whole of a straight one. One mapped as a line is a path, and of
    /// one with no inner edge that is no strip it is not known where it goes.
    fn track(&self, row: &Row) -> Option<Lot> {
        let Some(Shape::Areas(areas)) = shape(row) else {
            return None;
        };
        let mut rings = areas.into_iter().next()?.into_iter();
        let (outer, inner) = (rings.next()?, rings.next());
        let flat = |at: &Position| self.metric.metres(*at);
        let (one, other): (Vec<Position>, Vec<Position>) = if let Some(inner) = inner {
            let one = stepped(&self.metric, &outer, TRACK_STEP_M);
            let across = one.iter().map(|at| nearest_on(&self.metric, &inner, *at));
            let across = across.collect();
            (one, across)
        } else {
            let corners = simplify(&self.metric, &outer, STRAIGHT_M);
            let [a, b, c, d, _] = corners.as_slice() else {
                return self.track_along(&outer);
            };
            let long_m = |a: &Position, b: &Position| {
                let (a, b) = (flat(a), flat(b));
                (b.0 - a.0).hypot(b.1 - a.1)
            };
            // Along its long sides.
            let [a, b, c, d] = if long_m(a, b) > long_m(b, c) {
                [a, b, c, d]
            } else {
                [b, c, d, a]
            };
            let steps = (long_m(a, b) / TRACK_STEP_M).ceil().max(1.0);
            let along = |from: &Position, to: &Position| -> Vec<Position> {
                let at = |step: u32| {
                    let share = f64::from(step) / steps;
                    (
                        from.0 + (to.0 - from.0) * share,
                        from.1 + (to.1 - from.1) * share,
                    )
                };
                (0..=steps as u32).map(at).collect()
            };
            (along(a, b), along(d, c))
        };
        let widths: Vec<f64> = one
            .iter()
            .zip(&other)
            .map(|(a, b)| {
                let (a, b) = (flat(a), flat(b));
                (b.0 - a.0).hypot(b.1 - a.1)
            })
            .collect();
        let odd = widths
            .iter()
            .filter(|wide_m| !TRACK_WIDE_M.contains(wide_m));
        let is_track = odd.count() * TRACK_ODD_ONE_IN <= widths.len();
        let outline: Vec<Position> = one.into_iter().chain(other.into_iter().rev()).collect();
        let middle = middle_of(&outline)?;
        (is_track && outline.len() <= MOST_CORNERS && self.within(middle)).then(|| Lot {
            kind: PavedKind::Track,
            area_m2: area_m2(&self.metric, &outline).abs(),
            outline,
            middle,
        })
    }

    /// One that is mapped by the line people run along, right round a field.
    fn track_along(&self, ring: &[Position]) -> Option<Lot> {
        let ring = stepped(&self.metric, ring, TRACK_STEP_M);
        let flat: Vec<(f64, f64)> = ring.iter().map(|at| self.metric.metres(*at)).collect();
        let long_m: f64 = ring
            .windows(2)
            .map(|pair| match pair {
                [a, b] => self.metric.distance_m(*a, *b),
                _ => 0.0,
            })
            .sum();
        let field_m2 = area_m2(&self.metric, &ring).abs();
        // The outline of a strip has little within it for its length.
        if ring.first() != ring.last() || field_m2 < long_m * TRACK_FIELD_M {
            return None;
        }
        let count = flat.len() - 1;
        let edge = |aside_m: f64| -> Vec<Position> {
            let at = |index: usize| {
                let index = index % count;
                let (was, now) = (flat[(index + count - 1) % count], flat[index]);
                let next = flat[(index + 1) % count];
                let way = (next.0 - was.0, next.1 - was.1);
                let long_m = way.0.hypot(way.1).max(1e-6);
                self.metric.position((
                    now.0 + way.1 / long_m * aside_m,
                    now.1 - way.0 / long_m * aside_m,
                ))
            };
            (0..=count).map(at).collect()
        };
        let (one, other) = (edge(TRACK_HALF_M), edge(-TRACK_HALF_M));
        let outline: Vec<Position> = one.into_iter().chain(other.into_iter().rev()).collect();
        let middle = middle_of(&ring)?;
        (outline.len() <= MOST_CORNERS && self.within(middle)).then(|| Lot {
            kind: PavedKind::Track,
            area_m2: area_m2(&self.metric, &outline).abs(),
            outline,
            middle,
        })
    }

    fn add_mown(&mut self, row: &Row) {
        let kind = match text(row, "class") {
            Some("cemetery") if is_for_soldiers(row) => PavedKind::SoldiersCemetery,
            Some("cemetery") => PavedKind::Cemetery,
            _ => PavedKind::Mown,
        };
        let Some(Shape::Areas(areas)) = shape(row) else {
            return;
        };
        for ring in areas
            .into_iter()
            .filter_map(|rings| rings.into_iter().next())
        {
            let mut outline = simplify(&self.metric, &ring, ROUGHLY_M);
            if outline.len() > 1 && outline.first() == outline.last() {
                outline.pop();
            }
            if (3..=MOST_CORNERS).contains(&outline.len()) {
                self.mown.push((kind, outline));
            }
        }
    }

    /// Puts the land that is mown in every tile it touches, for nothing is to grow wild there.
    pub(super) fn lay_mown(&self, tiles: &mut BTreeMap<TileId, BuiltTile>) {
        for (kind, outline) in &self.mown {
            let reach = outline.iter().fold(None, |reach: Option<GeoRect>, at| {
                let (east, north) = (at.0.to_radians(), at.1.to_radians());
                Some(reach.map_or(
                    GeoRect {
                        west_rad: east,
                        south_rad: north,
                        east_rad: east,
                        north_rad: north,
                    },
                    |so_far| GeoRect {
                        west_rad: so_far.west_rad.min(east),
                        south_rad: so_far.south_rad.min(north),
                        east_rad: so_far.east_rad.max(east),
                        north_rad: so_far.north_rad.max(north),
                    },
                ))
            });
            let Some(reach) = reach else { continue };
            for tile in tiles.values_mut() {
                if tile.id.bounds().intersects(&reach) {
                    let corners = outline.iter().map(|corner| RoadPoint {
                        point: point(*corner),
                        height_m: self.ground_m(*corner),
                    });
                    tile.areas.push(PavedArea {
                        kind: *kind,
                        outline: corners.collect(),
                    });
                }
            }
        }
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
    fn a_ground_is_kept_once_by_the_game_that_is_played_there() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let pitch = |sport: Option<&str>, east_m: f64, half_m: f64| {
            let mut row = square("pitch", (east_m, 0.0), half_m);
            let tags = sport
                .map(|sport| (Value::Text("sport".into()), Value::Text(sport.into())))
                .into_iter()
                .collect();
            row.push(("source_tags".to_owned(), Value::Map(tags)));
            row
        };
        city.add_grounds(&[
            pitch(None, 0.0, 30.0),
            pitch(Some("baseball;soccer"), 5.0, 25.0),
            pitch(Some("tennis"), 200.0, 12.0),
            pitch(Some("chess"), 300.0, 5.0),
            square("fairway", (400.0, 0.0), 40.0),
            square("bunker", (400.0, 0.0), 6.0),
            square("park", (-300.0, 0.0), 50.0),
            square("golf_course", (400.0, 0.0), 700.0),
        ]);
        let kinds: Vec<PavedKind> = city.car_parks.iter().map(|lot| lot.kind).collect();
        assert_eq!(
            kinds,
            [
                PavedKind::Fairway,
                PavedKind::Baseball,
                PavedKind::Tennis,
                PavedKind::Bunker
            ]
        );
        assert_eq!(city.summary().grounds, 4);
        let straight = city
            .track(&square("track", (0.0, 0.0), 6.0))
            .expect("a track");
        assert_eq!(straight.kind, PavedKind::Track);
        assert_eq!(straight.outline.len() % 2, 0);
        assert!(city.track(&square("track", (0.0, 0.0), 40.0)).is_none());
        // Nothing of it is a reason to plant no tree, and it is in every tile it touches.
        let level = 15;
        let at = |east: u32| {
            let first = TileId::containing(level, 34.05_f64.to_radians(), -118.49_f64.to_radians());
            TileId::new(level, first.x + east, first.y).expect("a tile")
        };
        let ids = [at(0), at(1), at(5)];
        let mut tiles = ids.map(|id| (id, BuiltTile::empty(id))).into();
        city.lay_mown(&mut tiles);
        let count = |id: &TileId| tiles[id].areas.len();
        assert_eq!(ids.each_ref().map(count), [1, 1, 0]);
    }
}
