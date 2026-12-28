//! Sports grounds, playgrounds and golf courses: the source has their outlines and says of
//! most pitches which game is played there.

use super::car_parks::{Lot, middle_of};
use super::{City, Row, Shape, area_m2, inside, point, shape, simplify, tag, text};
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

impl City<'_> {
    /// Takes the sports grounds, playgrounds and golf courses among land use rows. Call once
    /// the buildings and the car parks are in and before the trees.
    pub fn add_grounds(&mut self, rows: &[Row]) {
        let mut found = Vec::new();
        for row in rows {
            if text(row, "class").is_some_and(|class| MOWN.contains(&class)) {
                self.add_mown(row);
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
        for lot in found {
            let is_over = |other: &Lot| {
                (other.kind != PavedKind::Fairway || lot.kind == PavedKind::Fairway)
                    && (inside(&other.outline, lot.middle) || inside(&lot.outline, other.middle))
            };
            if !kept.iter().any(is_over) && !self.is_built_over(&lot) {
                kept.push(lot);
            }
        }
        self.summary.grounds = kept.len();
        self.car_parks.extend(kept);
    }

    fn add_mown(&mut self, row: &Row) {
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
                self.mown.push(outline);
            }
        }
    }

    /// Puts the land that is mown in every tile it touches, for nothing is to grow wild there.
    pub(super) fn lay_mown(&self, tiles: &mut BTreeMap<TileId, BuiltTile>) {
        for outline in &self.mown {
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
                        kind: PavedKind::Mown,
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
