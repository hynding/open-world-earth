//! Building the tiles.

use crate::built::creeks::Creek;
use crate::built::grading::Grading;
use crate::built::rocks::Rocks;
use crate::built::tunnels::Tunnel;
use crate::built::waters::Water;
use crate::built::yards::{Lie, Yards};
use crate::plan::{FIRST_DETAILED_LEVEL, SAMPLES};
use crate::relief::{ground_color, shade};
use crate::seafloor::SeaFloor;
use crate::sources::geology::GeologicMap;
use crate::sources::land_cover::LandCover;
use crate::sources::sentinel2::Mosaic;
use crate::sources::terrarium::{self, Terrarium};
use crate::sources::usgs::{Elevation, Heights};
use earth_codec_image::{RgbImage, encode_jpeg};
use ow_geo::{MEAN_RADIUS_M, TileId};
use ow_terrain::TerrainTile;
use std::path::{Path, PathBuf};

/// The side of each tile's picture, in pixels.
pub const IMAGERY_SIZE: u32 = 256;
/// The JPEG quality of each tile's picture, from 1 to 100.
const IMAGERY_QUALITY: u8 = 85;
/// Imagery is used from this level down; coarser tiles are larger than the
/// scene and are drawn from heights alone.
const FIRST_IMAGERY_LEVEL: u8 = 8;
/// What the coarsest heights show as land far from any land on the map is a shoal under water,
/// and coloured as if so deep, in metres.
const SHOAL_M: f32 = 15.0;
/// From afar the ground slopes from the last height on land to the first at sea and stands out of
/// the water there. Within so many pixels of land, which is over one such step, the sea is
/// painted as shallow water is by the land and as the open sea farther out, both as red, green
/// and blue from 0 to 255.
const SHORE_PX: i32 = 5;
const COAST: [f32; 3] = [38.0, 112.0, 134.0];
const OPEN_SEA: [f32; 3] = [13.0, 37.0, 75.0];
/// Detailed heights are read from the global source at this zoom where the
/// detailed source has a gap.
const DETAILED_FALLBACK_ZOOM: u8 = 12;

/// Everything a tile is made from.
#[derive(Debug)]
pub struct Sources {
    /// Detailed heights for the region.
    pub elevation: Elevation,
    /// Heights for everywhere else.
    pub terrarium: Terrarium,
    /// Ground colour for the region.
    pub scene: Mosaic,
    /// The colour of the land everywhere else, where the region file names a source for it.
    pub land_cover: Option<LandCover>,
    /// The sea floor for the region, measured or modelled.
    pub sea_floor: SeaFloor,
    /// The heights the region's roads have changed.
    pub grading: Grading,
    /// The pools and ponds of the region.
    pub waters: Vec<Water>,
    /// The tunnels of roads.
    pub tunnels: Vec<Tunnel>,
    /// The caves and crags of its hills and its shore.
    pub rocks: Rocks,
    /// The creeks that run along it.
    pub creeks: Vec<Creek>,
    /// The ground round its buildings.
    pub yards: Yards,
    /// What lies below the surface, where the region file names a map of it.
    pub geology: Option<GeologicMap>,
}

/// The colour of the paving round a pool, as red, green and blue from 0 to 255.
const PAVING: [f32; 3] = [152.0, 146.0, 134.0];
/// How much bluer than red the ground has to be to be taken wholly for a pool's stain, as
/// a share.
const STAINED_BY: f32 = 0.22;

/// A colour of the ground with the blue of a pool taken for paving.
fn without_blue(photo: [f32; 3]) -> [f32; 3] {
    let [red, _, blue] = photo;
    let stained = ((blue - red) / blue.max(1.0) / STAINED_BY).clamp(0.0, 1.0);
    std::array::from_fn(|i| photo[i] + (PAVING[i] - photo[i]) * stained)
}

/// How far each place of a grid of heights is from the nearest land, in places, or nothing
/// where there is none closer than `within` to each side.
fn from_land(heights: &[f32], side: usize, within: usize) -> Vec<Option<f32>> {
    // First how far the land is along the row, then the nearest of those up and down.
    let along: Vec<Option<usize>> = (0..heights.len())
        .map(|index| {
            let column = index % side;
            (0..=within).find(|off| {
                let is_land = |other: usize| heights.get(other).is_some_and(|m| *m > 0.0);
                (*off <= column && is_land(index - off))
                    || (column + off < side && is_land(index + off))
            })
        })
        .collect();
    (0..heights.len())
        .map(|index| {
            let row = index / side;
            (row.saturating_sub(within)..=row + within)
                .filter_map(|other| {
                    let off = along.get(other * side + index % side).copied().flatten()?;
                    Some((off as f32).hypot(other.abs_diff(row) as f32))
                })
                .min_by(f32::total_cmp)
                .filter(|distance| *distance < within as f32)
        })
        .collect()
}

/// The zoom at which the global heights are read for a tile level: one
/// source pixel for about half a height sample, so nothing is missed.
pub fn terrarium_zoom(level: u8) -> u8 {
    level.min(terrarium::MAX_ZOOM)
}

impl Sources {
    /// The height in metres at a position in degrees, as seen by tiles of a
    /// level. Sea floor is negative. The answer depends only on the position
    /// and the level, so neighbouring tiles agree exactly along their edges.
    pub fn height_m(&self, level: u8, latitude_deg: f64, longitude_deg: f64) -> f32 {
        let latitude_deg = latitude_deg.clamp(-90.0, 90.0);
        if level >= FIRST_DETAILED_LEVEL {
            return self
                .elevation
                .sample(latitude_deg, longitude_deg)
                .unwrap_or_else(|| {
                    self.terrarium
                        .sample(latitude_deg, longitude_deg, DETAILED_FALLBACK_ZOOM)
                });
        }
        self.terrarium
            .sample(latitude_deg, longitude_deg, terrarium_zoom(level))
    }

    /// The height of the solid ground in metres at a position in degrees,
    /// as stored in tiles of a level. In the detailed levels the sea has
    /// its floor under it; in the coarse ones, which are only seen
    /// from far away, everything below sea level is the sea's surface.
    pub fn ground_m(&self, level: u8, latitude_deg: f64, longitude_deg: f64) -> f32 {
        let height = self.height_m(level, latitude_deg, longitude_deg);
        if level >= FIRST_DETAILED_LEVEL
            && self.sea_floor.is_sea(height, latitude_deg, longitude_deg)
            && let Some(floor_m) = self.sea_floor.floor_m(latitude_deg, longitude_deg)
        {
            return floor_m;
        }
        let is_shoal = level < FIRST_IMAGERY_LEVEL
            && height > 0.0
            && self.land_cover.as_ref().is_some_and(|land| {
                land.is_out_at_sea(latitude_deg.to_radians(), longitude_deg.to_radians())
            });
        if is_shoal { 0.0 } else { height.max(0.0) }
    }

    /// The heights of a tile: its own grid and the ring around it, in rows
    /// from south to north.
    fn heights(&self, id: TileId) -> Vec<f32> {
        // Positions come from whole-number steps of one grid shared by every
        // tile of the level, so two tiles that share an edge compute exactly
        // the same place for it and so exactly the same height.
        let samples = i64::from(SAMPLES);
        let cells = samples - 1;
        let rows = 1_i64 << id.level;
        let degrees_per_step = 180.0 / (rows * cells) as f64;
        let (first_row, first_column) = (i64::from(id.y) * cells, i64::from(id.x) * cells);
        let mut heights = Vec::with_capacity((SAMPLES as usize + 2).pow(2));
        for row in -1..=samples {
            let latitude = -90.0 + (first_row + row) as f64 * degrees_per_step;
            for column in -1..=samples {
                let longitude = -180.0 + (first_column + column) as f64 * degrees_per_step;
                let graded = self
                    .grading
                    .at_m(id.level, first_column + column, first_row + row);
                heights
                    .push(graded.unwrap_or_else(|| self.ground_m(id.level, latitude, longitude)));
            }
        }
        heights
    }

    /// The picture of a tile's ground, north at the top.
    fn picture(&self, id: TileId) -> RgbImage {
        let bounds = id.bounds();
        let size = IMAGERY_SIZE as i32;
        let step = 1.0 / f64::from(size);
        let pixel_north_m = (bounds.height_rad() * step * MEAN_RADIUS_M) as f32;
        // Heights at every pixel centre and a little beyond, for slopes and for the land there.
        let beyond = if id.level < FIRST_IMAGERY_LEVEL {
            SHORE_PX
        } else {
            1
        };
        let side = (size + 2 * beyond) as usize;
        let mut heights = Vec::with_capacity(side * side);
        for row in -beyond..size + beyond {
            let latitude = (bounds.north_rad - bounds.height_rad() * (f64::from(row) + 0.5) * step)
                .to_degrees();
            for column in -beyond..size + beyond {
                let longitude = (bounds.west_rad
                    + bounds.width_rad() * (f64::from(column) + 0.5) * step)
                    .to_degrees();
                heights.push(self.height_m(id.level, latitude, longitude));
            }
        }
        // Pools seen from space leave a blue stain on the ground beside them.
        let pools: Vec<&Water> = self
            .waters
            .iter()
            .filter(|water| water.stains(&bounds))
            .collect();
        let has_yards = self.yards.is_in(id);
        let at = |column: i32, row: i32| {
            heights
                .get((row + beyond) as usize * side + (column + beyond) as usize)
                .copied()
                .unwrap_or(0.0)
        };
        let by_land = if id.level < FIRST_IMAGERY_LEVEL {
            from_land(&heights, side, SHORE_PX as usize)
        } else {
            Vec::new()
        };
        let mut pixels = Vec::with_capacity((size * size * 3) as usize);
        for row in 0..size {
            let latitude = bounds.north_rad - bounds.height_rad() * (f64::from(row) + 0.5) * step;
            // Pixels narrow towards the poles; keep them from vanishing.
            let pixel_east_m = (pixel_north_m * latitude.cos() as f32).max(pixel_north_m * 0.02);
            for column in 0..size {
                let longitude =
                    bounds.west_rad + bounds.width_rad() * (f64::from(column) + 0.5) * step;
                let height = at(column, row);
                let off_shore_px = by_land
                    .get((row + beyond) as usize * side + (column + beyond) as usize)
                    .copied()
                    .flatten();
                let east_rise = (at(column + 1, row) - at(column - 1, row)) / 2.0
                    * (pixel_north_m / pixel_east_m);
                let north_rise = (at(column, row - 1) - at(column, row + 1)) / 2.0;
                let ground = match &self.land_cover {
                    // The coarsest heights of the world have land where there is none.
                    Some(land)
                        if height > 0.0
                            && id.level < FIRST_IMAGERY_LEVEL
                            && land.is_out_at_sea(latitude, longitude) =>
                    {
                        ground_color(-SHOAL_M, latitude.to_degrees() as f32)
                    }
                    Some(land) if height > 0.0 => {
                        land.sample(latitude, longitude, bounds.height_rad() * step)
                    }
                    _ if let (true, Some(distance_px)) = (height <= 0.0, off_shore_px) => {
                        let out = distance_px / SHORE_PX as f32;
                        std::array::from_fn(|i| COAST[i] + (OPEN_SEA[i] - COAST[i]) * out)
                    }
                    _ => ground_color(height, latitude.to_degrees() as f32),
                };
                let drawn = ground
                    .map(|channel| channel * shade(height, east_rise, north_rise, pixel_north_m));
                let seen = (id.level >= FIRST_IMAGERY_LEVEL)
                    .then(|| {
                        self.scene
                            .sample(latitude, longitude, f64::from(pixel_north_m))
                    })
                    .flatten();
                let color = match seen {
                    Some((photo, trust)) => {
                        let photo = if pools.iter().any(|pool| pool.is_by(latitude, longitude)) {
                            without_blue(photo)
                        } else {
                            photo
                        };
                        let photo = if has_yards {
                            let from_south = i64::from(size - 1 - row);
                            let lie = Lie {
                                height_m: height,
                                rises: east_rise.hypot(north_rise) / pixel_north_m,
                            };
                            self.yards
                                .over(id, (i64::from(column), from_south), photo, lie)
                        } else {
                            photo
                        };
                        std::array::from_fn(|i| drawn[i] + (photo[i] - drawn[i]) * trust)
                    }
                    None => drawn,
                };
                pixels.extend(color.map(|channel: f32| channel.round().clamp(0.0, 255.0) as u8));
            }
        }
        RgbImage {
            width: IMAGERY_SIZE,
            height: IMAGERY_SIZE,
            pixels,
        }
    }

    /// Builds one tile.
    pub fn build(&self, id: TileId) -> Result<TerrainTile, String> {
        let imagery = encode_jpeg(&self.picture(id), IMAGERY_QUALITY)
            .map_err(|error| format!("{id:?}: {error}"))?;
        let basins = self.waters.iter().filter_map(|water| water.in_tile(id));
        let bores = self.tunnels.iter().filter_map(|tunnel| tunnel.in_tile(id));
        let (caves, crags) = self.rocks.in_tile(id);
        let streams = self.creeks.iter().flat_map(|creek| creek.in_tile(id));
        // Nobody digs in the tiles that are only seen from afar.
        let formations = (self.geology.as_ref())
            .filter(|_| id.level >= FIRST_DETAILED_LEVEL)
            .map_or_else(Vec::new, |map| map.in_tile(&id.bounds()));
        TerrainTile::new(id, SAMPLES, self.heights(id), imagery)
            .and_then(|tile| {
                tile.with_basins(basins.collect())
                    .with_streams(streams.collect())
                    .with_bores(bores.collect())
                    .with_rocks(caves, crags)
                    .with_formations(formations)
            })
            .map_err(|error| format!("{id:?}: {error}"))
    }
}

/// Where a tile's file goes below the output folder.
pub fn tile_path(out: &Path, layer: &str, state: &str, id: TileId) -> PathBuf {
    out.join(layer)
        .join(state)
        .join(id.level.to_string())
        .join(id.x.to_string())
        .join(format!("{}.owt", id.y))
}

/// The global source tiles needed to build a set of tiles.
pub fn terrarium_tiles_for(tiles: &[TileId]) -> Vec<terrarium::TileKey> {
    let mut needed = Vec::new();
    for id in tiles {
        let zoom = if id.level >= FIRST_DETAILED_LEVEL {
            continue;
        } else {
            terrarium_zoom(id.level)
        };
        // The ring and the picture's slopes reach a little beyond the tile.
        let area = id
            .bounds()
            .expanded(TileId::size_rad(id.level) * 2.0 / f64::from(SAMPLES));
        needed.extend(terrarium::tiles_covering(&area, zoom));
    }
    needed.sort_unstable();
    needed.dedup();
    needed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tile_files_are_laid_out_by_level_column_and_row() {
        let id = TileId::new(12, 1399, 2822).unwrap();
        assert_eq!(
            tile_path(Path::new("out"), "terrain", "base", id),
            Path::new("out/terrain/base/12/1399/2822.owt")
        );
    }

    #[test]
    fn the_way_to_the_nearest_land_is_measured_every_way() {
        let mut heights = vec![-5.0; 81];
        heights[4 * 9 + 1] = 3.0;
        let from = from_land(&heights, 9, 3);
        assert_eq!(from[4 * 9 + 1], Some(0.0));
        assert_eq!((from[4 * 9 + 3], from[2 * 9 + 1]), (Some(2.0), Some(2.0)));
        assert_eq!(from[5 * 9 + 2], Some(2.0_f32.sqrt()));
        // Neither round the end of a row nor as far as three.
        assert_eq!((from[3 * 9 + 8], from[4 * 9 + 4]), (None, None));
    }

    #[test]
    fn global_source_tiles_are_gathered_without_repeats() {
        let needed = terrarium_tiles_for(&TileId::ROOTS);
        assert_eq!(needed, vec![(0, 0, 0)]);
        let level_three: Vec<TileId> = (0..16).filter_map(|x| TileId::new(3, x, 4)).collect();
        let needed = terrarium_tiles_for(&level_three);
        assert!(needed.iter().all(|(zoom, _, _)| *zoom == 3));
        assert!(needed.len() <= 8 * 3);
        let detailed = TileId::containing(13, 0.59, -2.07);
        assert!(terrarium_tiles_for(&[detailed]).is_empty());
    }
}
