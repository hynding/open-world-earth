//! Which tiles a build makes.

use ow_geo::{GeoRect, TileId};
use ow_world::TilesetIndex;

/// Every tile of the globe exists down to this level, so any place can be
/// seen from orbit.
pub const GLOBAL_MAX_LEVEL: u8 = 5;
/// From this level down, tiles use the region's detailed heights.
pub const FIRST_DETAILED_LEVEL: u8 = 11;
/// The finest level built. A tile here has a height every 9.5 m, which
/// matches the 10 m source data.
pub const FINEST_LEVEL: u8 = 15;
/// The number of heights along one side of each tile.
pub const SAMPLES: u16 = 65;
/// How many tiles beyond the region each level between the global levels
/// and the detailed ones reaches, so that the mountains, the city and the
/// islands around the region are there to be seen.
const SURROUNDINGS_MARGIN_TILES: f64 = 4.0;
/// How many tiles beyond the region each detailed level reaches.
const DETAILED_MARGIN_TILES: f64 = 2.0;

/// An inclusive rectangle of tiles at one level: first column, first row,
/// last column, last row.
type Range = (u32, u32, u32, u32);

/// Grows a rectangle to whole families of four, so that every parent can be
/// replaced by all of its children.
fn whole_families(level: u8, (x0, y0, x1, y1): Range) -> Range {
    (
        x0 & !1,
        y0 & !1,
        (x1 | 1).min(TileId::columns(level) - 1),
        (y1 | 1).min(TileId::rows(level) - 1),
    )
}

/// The tiles to build for a region: the whole globe coarsely, then a
/// pyramid that narrows onto the region as it gets finer. Every tile below
/// level 0 has its parent, and every parent has all four children or none.
pub fn plan(bounds: &GeoRect, finest_level: u8, attribution: &str) -> TilesetIndex {
    let finest_level = finest_level.clamp(GLOBAL_MAX_LEVEL, FINEST_LEVEL);
    let mut ranges: Vec<(u8, Range)> = Vec::new();
    // Work from the finest level up, so that each level can be grown to
    // hold the parents of the level below it.
    let mut below: Option<Range> = None;
    for level in (GLOBAL_MAX_LEVEL + 1..=finest_level).rev() {
        let margin = if level >= FIRST_DETAILED_LEVEL {
            DETAILED_MARGIN_TILES
        } else {
            SURROUNDINGS_MARGIN_TILES
        };
        let area = bounds.expanded(margin * TileId::size_rad(level));
        let (mut x0, mut y0, mut x1, mut y1) = TileId::range_covering(level, &area);
        if let Some((cx0, cy0, cx1, cy1)) = below {
            (x0, y0, x1, y1) = (
                x0.min(cx0 / 2),
                y0.min(cy0 / 2),
                x1.max(cx1 / 2),
                y1.max(cy1 / 2),
            );
        }
        let range = whole_families(level, (x0, y0, x1, y1));
        ranges.push((level, range));
        below = Some(range);
    }
    let mut index = TilesetIndex::new("terrain", "base", SAMPLES, attribution);
    for level in 0..=GLOBAL_MAX_LEVEL {
        index.add_range(
            level,
            0,
            0,
            TileId::columns(level) - 1,
            TileId::rows(level) - 1,
        );
    }
    for (level, (x0, y0, x1, y1)) in ranges.into_iter().rev() {
        index.add_range(level, x0, y0, x1, y1);
    }
    index
}

/// Where the detailed heights of a region are needed: wherever a detailed tile
/// reaches, and a little beyond.
pub fn detailed_area(tiles: &[TileId], bounds: &GeoRect) -> GeoRect {
    tiles
        .iter()
        .filter(|tile| tile.level >= FIRST_DETAILED_LEVEL)
        .map(TileId::bounds)
        .reduce(|a, b| GeoRect {
            west_rad: a.west_rad.min(b.west_rad),
            south_rad: a.south_rad.min(b.south_rad),
            east_rad: a.east_rad.max(b.east_rad),
            north_rad: a.north_rad.max(b.north_rad),
        })
        .unwrap_or(*bounds)
        .expanded(TileId::size_rad(FIRST_DETAILED_LEVEL) * 0.05)
}

/// Every tile an index lists, coarsest first.
pub fn tiles_of(index: &TilesetIndex) -> Vec<TileId> {
    let mut tiles = Vec::new();
    let Some(max_level) = index.max_level() else {
        return tiles;
    };
    for level in 0..=max_level {
        // Walk the level's bounding rectangle; the index says which exist.
        // Below the global levels this is one small rectangle.
        let mut level_tiles: Vec<TileId> = Vec::new();
        if level <= GLOBAL_MAX_LEVEL {
            for y in 0..TileId::rows(level) {
                for x in 0..TileId::columns(level) {
                    level_tiles
                        .extend(TileId::new(level, x, y).filter(|tile| index.contains(*tile)));
                }
            }
        } else {
            let parents: Vec<TileId> = tiles
                .iter()
                .copied()
                .filter(|tile: &TileId| tile.level == level - 1)
                .collect();
            for parent in parents {
                if let Some(children) = parent.children() {
                    level_tiles.extend(children.into_iter().filter(|child| index.contains(*child)));
                }
            }
        }
        tiles.extend(level_tiles);
    }
    tiles
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region() -> GeoRect {
        GeoRect::from_degrees(-118.600, 33.980, -118.440, 34.130)
    }

    #[test]
    fn the_plan_is_a_proper_pyramid() {
        let index = plan(&region(), FINEST_LEVEL, "test");
        let tiles = tiles_of(&index);
        assert_eq!(tiles.len() as u64, index.tile_count());
        for tile in &tiles {
            if let Some(parent) = tile.parent() {
                assert!(index.contains(parent), "{tile:?} has no parent");
            }
            if let Some(children) = tile.children() {
                let present = children
                    .iter()
                    .filter(|child| index.contains(**child))
                    .count();
                assert!(
                    present == 0 || present == 4,
                    "{tile:?} has {present} children"
                );
            }
        }
        assert_eq!(index.max_level(), Some(FINEST_LEVEL));
        assert!(
            (3_000..8_000).contains(&tiles.len()),
            "{} tiles",
            tiles.len()
        );
    }

    #[test]
    fn the_region_is_covered_at_the_finest_level() {
        let index = plan(&region(), FINEST_LEVEL, "test");
        let bounds = region();
        for (latitude, longitude) in [
            (bounds.south_rad, bounds.west_rad),
            (bounds.north_rad, bounds.east_rad),
            (34.0086_f64.to_radians(), (-118.4986_f64).to_radians()),
        ] {
            assert!(index.contains(TileId::containing(FINEST_LEVEL, latitude, longitude)));
        }
        // Catalina Island and downtown are there at the surroundings levels.
        assert!(index.contains(TileId::containing(
            10,
            33.38_f64.to_radians(),
            (-118.42_f64).to_radians()
        )));
        assert!(index.contains(TileId::containing(
            10,
            34.05_f64.to_radians(),
            (-118.25_f64).to_radians()
        )));
    }

    #[test]
    fn a_coarser_finest_level_stops_early() {
        let index = plan(&region(), 8, "test");
        assert_eq!(index.max_level(), Some(8));
        assert_eq!(
            plan(&region(), 0, "test").max_level(),
            Some(GLOBAL_MAX_LEVEL)
        );
    }
}
