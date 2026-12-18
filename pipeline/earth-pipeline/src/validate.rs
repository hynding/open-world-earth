//! Checking a built tileset.

use crate::build::tile_path;
use crate::plan::tiles_of;
use ow_geo::TileId;
use ow_terrain::TerrainTile;
use ow_world::TilesetIndex;
use std::path::Path;

/// The largest a tile file may be, in bytes.
pub const MAX_TILE_BYTES: u64 = 192 * 1024;

/// What validation found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// How many tiles were checked.
    pub tiles: usize,
    /// How many shared edges were compared.
    pub edges: usize,
    /// The total size of the tiles, in bytes.
    pub bytes: u64,
    /// Everything that is wrong, one line each. Only the first few of each
    /// kind are kept.
    pub problems: Vec<String>,
}

/// The most problems kept, so that one systematic fault does not bury the rest.
const MAX_PROBLEMS: usize = 40;

fn load(out: &Path, index: &TilesetIndex, id: TileId) -> Result<(TerrainTile, u64), String> {
    let path = tile_path(out, &index.layer, &index.state, id);
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let tile =
        TerrainTile::decode(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    if tile.id() != id {
        return Err(format!("{}: holds {:?}", path.display(), tile.id()));
    }
    if tile.samples() != index.samples {
        return Err(format!(
            "{}: has {} samples a side, the index says {}",
            path.display(),
            tile.samples(),
            index.samples
        ));
    }
    Ok((tile, bytes.len() as u64))
}

/// Compares the edge a tile shares with its eastern or northern neighbour:
/// the heights on the edge must be identical, and each tile's ring must
/// match the other's first row inside the edge.
fn seam(tile: &TerrainTile, neighbour: &TerrainTile, east: bool) -> Option<String> {
    let last = i32::from(tile.samples()) - 1;
    for along in 0..=last {
        let pairs = if east {
            [
                (tile.height_m(last, along), neighbour.height_m(0, along)),
                (tile.height_m(last + 1, along), neighbour.height_m(1, along)),
                (
                    tile.height_m(last - 1, along),
                    neighbour.height_m(-1, along),
                ),
            ]
        } else {
            [
                (tile.height_m(along, last), neighbour.height_m(along, 0)),
                (tile.height_m(along, last + 1), neighbour.height_m(along, 1)),
                (
                    tile.height_m(along, last - 1),
                    neighbour.height_m(along, -1),
                ),
            ]
        };
        if let Some((a, b)) = pairs.iter().find(|(a, b)| a != b) {
            let side = if east { "east" } else { "north" };
            return Some(format!(
                "{:?} and its {side} neighbour differ at sample {along}: {a} m against {b} m",
                tile.id()
            ));
        }
    }
    None
}

/// Checks every tile an index lists: that it exists, reads, is within its
/// size budget and meets its neighbours exactly, and that the index is a
/// proper pyramid.
pub fn validate(out: &Path, index: &TilesetIndex) -> Report {
    let mut report = Report::default();
    let note = |report: &mut Report, problem: String| {
        if report.problems.len() < MAX_PROBLEMS {
            report.problems.push(problem);
        }
    };
    for id in tiles_of(index) {
        if id.parent().is_some_and(|parent| !index.contains(parent)) {
            note(
                &mut report,
                format!("{id:?} is listed but its parent is not"),
            );
        }
        if let Some(children) = id.children() {
            let present = children
                .iter()
                .filter(|child| index.contains(**child))
                .count();
            if present != 0 && present != 4 {
                note(
                    &mut report,
                    format!("{id:?} has {present} of its four children"),
                );
            }
        }
        let (tile, bytes) = match load(out, index, id) {
            Ok(loaded) => loaded,
            Err(problem) => {
                note(&mut report, problem);
                continue;
            }
        };
        report.tiles += 1;
        report.bytes += bytes;
        if bytes > MAX_TILE_BYTES {
            note(
                &mut report,
                format!("{id:?} is {bytes} bytes, over the budget of {MAX_TILE_BYTES}"),
            );
        }
        if tile.imagery().is_empty() {
            note(&mut report, format!("{id:?} has no picture"));
        }
        let east = TileId::new(id.level, (id.x + 1) % TileId::columns(id.level), id.y);
        let north = TileId::new(id.level, id.x, id.y + 1);
        for (neighbour, is_east) in [(east, true), (north, false)] {
            let Some(neighbour) = neighbour.filter(|neighbour| index.contains(*neighbour)) else {
                continue;
            };
            // A neighbour that cannot be read is reported on its own turn.
            if let Ok((other, _)) = load(out, index, neighbour) {
                report.edges += 1;
                if let Some(problem) = seam(&tile, &other, is_east) {
                    note(&mut report, problem);
                }
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::SAMPLES;

    /// A tile whose heights depend only on position, as built tiles' do.
    fn tile(id: TileId, bump: f32) -> TerrainTile {
        let side = usize::from(SAMPLES) + 2;
        let bounds = id.bounds();
        let step = 1.0 / f64::from(SAMPLES - 1);
        let heights = (0..side * side)
            .map(|index| {
                let latitude =
                    bounds.south_rad + bounds.height_rad() * ((index / side) as f64 - 1.0) * step;
                let longitude =
                    bounds.west_rad + bounds.width_rad() * ((index % side) as f64 - 1.0) * step;
                ((latitude * 900.0).sin() * (longitude * 700.0).cos() * 200.0).round() as f32
                    + 250.0
                    + bump
            })
            .collect();
        TerrainTile::new(id, SAMPLES, heights, vec![1]).unwrap()
    }

    fn write(out: &Path, index: &TilesetIndex, tile: &TerrainTile) {
        let path = tile_path(out, &index.layer, &index.state, tile.id());
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, tile.encode()).unwrap();
    }

    fn folder(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("earth-pipeline-{name}-{}", std::process::id()))
    }

    #[test]
    fn a_consistent_tileset_passes() {
        let out = folder("good");
        let mut index = TilesetIndex::new("terrain", "base", SAMPLES, "test");
        index.add_range(0, 0, 0, 1, 0);
        index.add_range(1, 0, 0, 3, 1);
        for id in tiles_of(&index) {
            write(&out, &index, &tile(id, 0.0));
        }
        let report = validate(&out, &index);
        assert_eq!(report.problems, Vec::<String>::new());
        assert_eq!(report.tiles, 10);
        // Level 0 wraps both ways; level 1 has 8 east and 4 north edges.
        assert_eq!(report.edges, 2 + 8 + 4);
        std::fs::remove_dir_all(&out).unwrap();
    }

    #[test]
    fn a_seam_a_missing_tile_and_a_broken_pyramid_are_reported() {
        let out = folder("bad");
        let mut index = TilesetIndex::new("terrain", "base", SAMPLES, "test");
        index.add_range(0, 0, 0, 1, 0);
        index.add_range(1, 0, 0, 2, 1);
        index.add_range(2, 0, 0, 0, 0);
        write(&out, &index, &tile(TileId::ROOTS[0], 0.0));
        write(&out, &index, &tile(TileId::ROOTS[1], 3.0));
        let report = validate(&out, &index);
        let all = report.problems.join("\n");
        assert!(all.contains("differ at sample"), "{all}");
        assert!(all.contains("of its four children"), "{all}");
        assert!(
            all.contains("No such file") || all.contains("cannot find"),
            "{all}"
        );
        std::fs::remove_dir_all(&out).unwrap();
    }
}
