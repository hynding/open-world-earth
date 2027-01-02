//! Import adapters for maps and cities.
//!
//! - [`CityModels`]: CityGML 1, 2 and 3, and CityJSON, the formats of city
//!   registers, whose buildings have roofs and walls of their own.
//! - [`TileSets`]: 3D Tiles, the format of cities and landscapes that are
//!   streamed over the web.
//! - [`MapTiles`]: PMTiles, a web map in one file, whose buildings are
//!   footprints with a height.
//! - [`GltfFiles`]: models that are glTF or VRM already.
//! - [`file_in_zip`]: one file out of a zip archive, for the pipeline's maps.
//!
//! None of them is part of the game: the tools use them to make a mod of such
//! a file. No type of a library appears in this crate's interface.

mod archive;
mod city;
mod citygml;
mod cityjson;
mod faces;
mod gltf_files;
mod map_tiles;
mod mvt;
mod pmtiles;
mod tile_sets;

pub use archive::file_in_zip;
pub use city::CityModels;
pub use gltf_files::GltfFiles;
pub use map_tiles::MapTiles;
pub use tile_sets::TileSets;

use ow_port_models::ModelError;

fn malformed(why: impl Into<String>) -> ModelError {
    ModelError::Malformed(why.into())
}

fn too_large(what: impl Into<String>) -> ModelError {
    ModelError::TooLarge(what.into())
}

/// The ending of a file, in lower case.
fn ending(name: &str) -> String {
    let ending = name.rsplit_once('.').map(|(_, ending)| ending);
    ending.unwrap_or_default().to_lowercase()
}

#[cfg(test)]
mod tests;
