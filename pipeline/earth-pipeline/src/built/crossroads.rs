//! Where streets with different names cross, for the signs on the corners.

use super::{City, Position, point};
use ow_built::{BuiltTile, Crossroads};
use ow_geo::TileId;
use std::collections::{BTreeMap, HashMap};

/// Two crossings of the same streets nearer than this are one, in metres. A street with a
/// middle strip is two lines on the map, and is crossed twice.
const SAME_CROSSING_M: f64 = 45.0;
/// The least angle between streets that cross, in radians. Less, and one goes on as the other.
const LEAST_TURN_RAD: f64 = 0.4;
/// Points of the map are told apart by this many parts of a degree, about a centimetre.
const PARTS_OF_A_DEGREE: f64 = 1e7;

/// A street through a point of the map: how much it matters, the less the more, its name, and
/// the way it runs there in radians clockwise from north.
type Through = (u8, String, f64);

/// The points of named streets, gathered until all streets are in.
#[derive(Debug, Default)]
pub(super) struct Corners {
    through: HashMap<(i64, i64), (Position, Vec<Through>)>,
}

/// The angle between two lines, from 0 to a right angle, in radians.
fn turn_rad(a: f64, b: f64) -> f64 {
    let half_turn = std::f64::consts::PI;
    let apart = (a - b).rem_euclid(half_turn);
    apart.min(half_turn - apart)
}

impl City<'_> {
    /// Notes the points of a street on the ground that has a name.
    pub(super) fn note_corners(&mut self, line: &[Position], rank: u8, name: &str) {
        for (index, at) in line.iter().enumerate() {
            let before = index.checked_sub(1).and_then(|before| line.get(before));
            let (from, to) = (before.unwrap_or(at), line.get(index + 1).unwrap_or(at));
            let wide = at.1.to_radians().cos();
            let heading = ((to.0 - from.0) * wide).atan2(to.1 - from.1);
            let part = |degrees: f64| (degrees * PARTS_OF_A_DEGREE).round() as i64;
            let entry = self.corners.through.entry((part(at.0), part(at.1)));
            let (_, streets) = entry.or_insert_with(|| (*at, Vec::new()));
            if !streets.iter().any(|(_, known, _)| known == name) {
                streets.push((rank, name.to_owned(), heading));
            }
        }
    }

    /// Finds the crossings among the points noted, each once.
    pub(super) fn find_crossroads(&mut self) {
        let mut found: Vec<_> = std::mem::take(&mut self.corners.through)
            .into_iter()
            .filter(|(_, (_, streets))| streets.len() > 1)
            .collect();
        found.sort_by_key(|(key, _)| *key);
        let mut known: BTreeMap<[String; 2], Vec<Position>> = BTreeMap::new();
        for (_, (at, mut streets)) in found {
            streets.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
            let mut streets = streets.into_iter();
            let Some((_, name, heading)) = streets.next() else {
                continue;
            };
            let Some((_, other, across)) =
                streets.find(|(_, _, across)| turn_rad(heading, *across) > LEAST_TURN_RAD)
            else {
                continue;
            };
            let mut pair = [name.clone(), other.clone()];
            pair.sort();
            let before = known.entry(pair).or_default();
            if !self.within(at)
                || before
                    .iter()
                    .any(|had| self.metric.distance_m(*had, at) < SAME_CROSSING_M)
            {
                continue;
            }
            before.push(at);
            self.crossroads.push(Crossroads {
                point: point(at),
                height_m: self.standing_m(at),
                names: [(name, heading), (other, across)],
            });
        }
    }

    /// Puts the crossings in the tiles they are in.
    pub(super) fn lay_crossroads(
        &self,
        tiles: &mut BTreeMap<TileId, BuiltTile>,
        tile_of: &dyn Fn(Position) -> TileId,
    ) {
        for crossing in &self.crossroads {
            let at = (crossing.point.longitude_deg, crossing.point.latitude_deg);
            if let Some(tile) = tiles.get_mut(&tile_of(at)) {
                tile.crossroads.push(crossing.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::helipads::tests::at;
    use super::*;
    use crate::built::tests::Cutting;
    use crate::sources::sentinel2::Mosaic;
    use ow_geo::GeoRect;

    #[test]
    fn streets_with_two_names_cross_once_and_one_that_changes_its_name_does_not() {
        let bounds = GeoRect::from_degrees(-118.52, 34.04, -118.48, 34.06);
        let scene = Mosaic::new(Vec::new());
        let mut city = City::new(bounds, &Cutting, &scene);
        let along = |north_m: f64| [-200.0, 0.0, 200.0].map(|east_m| at(east_m, north_m));
        // A street in two lines 20 m apart, crossed by another that goes on under a third name.
        city.note_corners(&along(0.0), 4, "Wide Avenue");
        city.note_corners(&along(20.0), 4, "Wide Avenue");
        let up = [-100.0, 0.0, 20.0, 100.0].map(|north_m| at(0.0, north_m));
        city.note_corners(&up, 5, "Elm Street");
        city.note_corners(&[at(0.0, 100.0), at(0.0, 200.0)], 5, "Oak Street");
        city.find_crossroads();
        assert_eq!(city.crossroads.len(), 1, "{:?}", city.crossroads);
        let [wide, elm] = &city.crossroads[0].names;
        assert_eq!(
            (wide.0.as_str(), elm.0.as_str()),
            ("Wide Avenue", "Elm Street")
        );
        assert!(turn_rad(wide.1, std::f64::consts::FRAC_PI_2) < 0.01);
        assert!(turn_rad(elm.1, 0.0) < 0.01);
    }
}
