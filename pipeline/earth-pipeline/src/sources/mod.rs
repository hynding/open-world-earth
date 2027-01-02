//! The data sources the pipeline can read.

pub mod coned;
pub mod copernicus;
pub mod geology;
pub mod land_cover;
pub mod lidar;
pub mod natural_earth;
pub mod overture;
pub mod sentinel2;
pub mod terrarium;
pub mod usgs;

use crate::fetch::Download;
use std::path::Path;

/// A source as it is recorded in the build's manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRecord {
    /// What the data is used for.
    pub layer: String,
    /// The name of the dataset.
    pub name: String,
    /// Which part or version of it was used.
    pub version: String,
    /// The date of the data, when the source gives one, as YYYY-MM-DD.
    pub date: Option<String>,
    /// The licence the data is under.
    pub licence: String,
    /// The credit that must be shown.
    pub attribution: String,
    /// Where the data came from.
    pub urls: Vec<String>,
}

/// The download for a tile of ground heights, of whichever source its name is from.
pub fn heights_download(tile: &str, cache: &Path) -> Download {
    if copernicus::is_tile(tile) {
        copernicus::download(tile, cache)
    } else {
        usgs::download(tile, cache)
    }
}
