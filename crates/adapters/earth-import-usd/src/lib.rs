//! OpenUSD scenes as models: `usda`, `usdc` and `usdz` files, behind the
//! `openusd` library.
//!
//! The library puts a scene together out of its layers, references, payloads
//! and variants, and [`UsdScenes`] takes the meshes and simple solids in it with
//! their preview surfaces. Not taken are what moves, curves, points, volumes,
//! instancers, lights, and materials of any one renderer.
//!
//! Only the tools use it. The library gets every file through the port, so it
//! reads nothing outside the folder. Should it panic over a spoiled file, that
//! is an error here like any other. No type of it appears in this crate's
//! interface.

mod files;
mod looks;
mod scene;
mod shapes;
mod values;

use files::Folder;
use openusd::usd::Stage;
use ow_port_codec::CodecPort;
use ow_port_import::{ImportAsk, ImportFormat, ImportPort, Imported, SourceFiles};
use ow_port_models::ModelError;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

/// How many times a scene is opened at most: each time shows which files the
/// ones that were read ask for.
const MOST_ROUNDS: usize = 24;

/// The import adapter for OpenUSD.
pub struct UsdScenes {
    pictures: Arc<dyn CodecPort>,
}

impl UsdScenes {
    /// An adapter that has the pictures in scenes decoded by `pictures`.
    pub fn new(pictures: Arc<dyn CodecPort>) -> Self {
        Self { pictures }
    }

    fn read(
        &self,
        files: &dyn SourceFiles,
        name: &str,
        ask: &ImportAsk,
    ) -> Result<Imported, ModelError> {
        let folder = Folder::default();
        folder.fetch(files, name)?;
        for _ in 0..MOST_ROUNDS {
            let stage = Stage::builder()
                .resolver(folder.clone())
                .open(name)
                .map_err(refused)?;
            let read = scene::read(&stage, &folder, self.pictures.as_ref(), ask);
            // Files that were asked for and are there are brought, and then the
            // scene is opened anew with them.
            if !folder.fetch_asked(files)? {
                let mut imported = read?;
                for lost in folder.lost() {
                    imported
                        .notes
                        .push(format!("it asks for {lost}, which is not there"));
                }
                return Ok(imported);
            }
        }
        Err(ModelError::TooLarge(
            "its files ask for ever more files".to_owned(),
        ))
    }
}

fn refused(error: openusd::Error) -> ModelError {
    ModelError::Malformed(format!("it is no scene that reads: {error}"))
}

impl ImportPort for UsdScenes {
    fn formats(&self) -> Vec<ImportFormat> {
        vec![ImportFormat {
            name: "OpenUSD".to_owned(),
            extensions: ["usd", "usda", "usdc", "usdz"].map(str::to_owned).to_vec(),
        }]
    }

    fn import(
        &self,
        files: &dyn SourceFiles,
        name: &str,
        ask: &ImportAsk,
    ) -> Result<Imported, ModelError> {
        catch_unwind(AssertUnwindSafe(|| self.read(files, name, ask))).unwrap_or_else(|_| {
            Err(ModelError::Malformed(
                "the library gave up over it".to_owned(),
            ))
        })
    }
}

#[cfg(test)]
mod tests;
