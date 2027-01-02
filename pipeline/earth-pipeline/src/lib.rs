//! The data pipeline: open map data in, streamable terrain tiles out.
//!
//! A region file names the area and the sources. The pipeline downloads the
//! sources into a cache, builds every tile of a pyramid that covers the
//! whole globe coarsely and the region finely, writes them with an index
//! and a manifest of what they were made from, and checks the result.

pub mod build;
pub mod built;
pub mod compare;
pub mod fetch;
pub mod forgotten;
pub mod import;
pub mod limits;
pub mod manifest;
pub mod new_region;
pub mod plan;
pub mod ranges;
pub mod region;
pub mod relief;
pub mod roofs;
pub mod seafloor;
pub mod sources;
pub mod survey;
pub mod treetops;
pub mod validate;
pub mod wkb;
pub mod world;
