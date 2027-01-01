//! Ground heights from the Copernicus digital elevation model, at one
//! arc-second (about 30 m), for the places that the finer heights of the USGS
//! do not reach. They are of the surface: woods and large buildings stand in
//! them as low hills.

use super::SourceRecord;
use crate::fetch::Download;
use std::path::Path;

/// What the elevation line of a region file calls it.
pub const KIND: &str = "copernicus-30m";
/// Where the one-degree tiles are published.
const BASE_URL: &str = "https://copernicus-dem-30m.s3.amazonaws.com";

/// Whether a tile is one of these, by its name: `N52_E013`.
pub fn is_tile(tile: &str) -> bool {
    tile.starts_with(['N', 'S'])
}

/// The name of the tile with this corner in the south-west, in whole degrees.
pub fn tile_at(south_deg: i32, west_deg: i32) -> String {
    let (ns, ew) = (
        if south_deg < 0 { 'S' } else { 'N' },
        if west_deg < 0 { 'W' } else { 'E' },
    );
    format!("{ns}{:02}_{ew}{:03}", south_deg.abs(), west_deg.abs())
}

/// The download for one tile.
pub fn download(tile: &str, cache: &Path) -> Download {
    let (north, east) = tile.split_once('_').unwrap_or((tile, ""));
    let name = format!("Copernicus_DSM_COG_10_{north}_00_{east}_00_DEM");
    Download {
        url: format!("{BASE_URL}/{name}/{name}.tif"),
        path: cache.join("copernicus").join(format!("{name}.tif")),
    }
}

/// How the source is recorded in the manifest.
pub fn record(tiles: &[String], cache: &Path) -> SourceRecord {
    SourceRecord {
        layer: "elevation".to_owned(),
        name: "Copernicus DEM GLO-30".to_owned(),
        version: tiles.join(" "),
        date: None,
        licence: "Copernicus DEM licence, free and open with attribution".to_owned(),
        attribution: "Elevation: produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and \
                      © Airbus Defence and Space GmbH 2014-2018, provided under COPERNICUS by \
                      the European Union and ESA; all rights reserved"
            .to_owned(),
        urls: tiles.iter().map(|tile| download(tile, cache).url).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_is_named_by_its_south_west_corner() {
        assert_eq!(tile_at(52, 13), "N52_E013");
        assert_eq!(tile_at(-34, -59), "S34_W059");
        assert!(is_tile("S34_W059") && !is_tile("n35w119"));
        let url = download("N52_E013", Path::new("cache")).url;
        assert!(
            url.ends_with(
                "/Copernicus_DSM_COG_10_N52_00_E013_00_DEM/Copernicus_DSM_COG_10_N52_00_E013_00_DEM.tif"
            ),
            "{url}"
        );
    }
}
