//! Georeferenced TIFF rasters, for the data pipeline.
//!
//! Elevation models and satellite scenes arrive as large tiled TIFF files
//! with tags that say where on the Earth each pixel is. This crate opens one,
//! reports its size and placement, and reads any rectangle of it into a plain
//! grid of numbers. No type from the TIFF library appears in its interface.

mod georeference;
mod raster;

pub use georeference::Georeference;
pub use raster::{GeoRaster, Grid, RasterError, Source};
