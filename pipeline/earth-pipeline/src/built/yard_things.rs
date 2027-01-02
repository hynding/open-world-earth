//! What stands in the yards of houses, at the height of the ground there.

use super::{City, METRES_PER_DEGREE, Position};
use ow_built::{BuiltTile, FittingKind, GeoPoint, Standing, yard_things};

/// How much higher the ground under one corner of a thing may be than under another, in metres:
/// more than that, and it would float or lie in the slope.
const LEVEL_WITHIN_M: f32 = 0.25;

impl City<'_> {
    /// Puts things in the yards of a tile of the finest level that is done but for these. They
    /// go after everything else that stands there, whose numbers do not change by it. What
    /// stands in a park and has got a tree over it since goes.
    pub(super) fn lay_yards(&self, tile: &mut BuiltTile) {
        let north_m = METRES_PER_DEGREE;
        let east_m = north_m * tile.id.bounds().center().latitude_rad.cos();
        let apart_m = |a: GeoPoint, b: GeoPoint| {
            ((a.longitude_deg - b.longitude_deg) * east_m)
                .hypot((a.latitude_deg - b.latitude_deg) * north_m)
        };
        let trees = &tile.trees;
        tile.standing.retain(|thing| {
            let (long, deep, _) = thing.kind.size_m();
            let reach_m = long.max(deep) * 0.5;
            !matches!(thing.kind, FittingKind::Outdoor(_))
                || trees
                    .iter()
                    .all(|tree| apart_m(tree.point, thing.point) > reach_m)
        });
        let position = |at: GeoPoint| -> Position { (at.longitude_deg, at.latitude_deg) };
        let is_level = |corners: &[GeoPoint; 4]| {
            let heights = corners.map(|corner| self.ground_m(position(corner)));
            let low_m = heights.iter().copied().fold(f32::INFINITY, f32::min);
            let high_m = heights.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            high_m - low_m <= LEVEL_WITHIN_M
        };
        for thing in yard_things(tile, &is_level) {
            if is_level(&thing.corners) {
                tile.standing.push(Standing {
                    kind: FittingKind::Outdoor(thing.kind),
                    point: thing.point,
                    base_m: self.ground_m(position(thing.point)),
                    heading_rad: Some(thing.heading_rad),
                });
            }
        }
    }
}
