//! Models that are glTF or VRM already, for which the tool has only to work out
//! what is solid and to bring them to a place.

use crate::ending;
use ow_port_import::{ImportAsk, ImportFormat, ImportPort, Imported, SourceFiles};
use ow_port_models::{ModelError, ModelNode, ModelPort};
use std::sync::Arc;

/// The longest file that is read, in bytes.
const MOST_BYTES: usize = 512 * 1024 * 1024;

/// The import adapter for binary glTF, which a model port reads.
pub struct GltfFiles {
    models: Arc<dyn ModelPort>,
}

impl GltfFiles {
    /// An adapter that has its files read by `models`.
    pub fn new(models: Arc<dyn ModelPort>) -> Self {
        Self { models }
    }
}

impl ImportPort for GltfFiles {
    fn formats(&self) -> Vec<ImportFormat> {
        vec![ImportFormat {
            name: "glTF".to_owned(),
            extensions: self.models.supported_extensions(),
        }]
    }

    fn import(
        &self,
        files: &dyn SourceFiles,
        name: &str,
        ask: &ImportAsk,
    ) -> Result<Imported, ModelError> {
        if !self.models.supported_extensions().contains(&ending(name)) {
            return Err(ModelError::Unsupported(format!("files like {name}")));
        }
        let bytes = files.whole(name, MOST_BYTES)?;
        let mut model = self.models.decode(&bytes, ask.limits)?;
        // It is one thing, however many nodes are on no other.
        if model.nodes.len() < ask.limits.max_nodes {
            let moved = |place: usize| place + 1;
            for node in &mut model.nodes {
                node.parent = Some(node.parent.map_or(0, moved));
            }
            for bone in model.skins.iter_mut().flat_map(|skin| &mut skin.bones) {
                bone.node = moved(bone.node);
            }
            for (_, node) in model.character.iter_mut().flat_map(|it| &mut it.bones) {
                *node = moved(*node);
            }
            let stem = name.rsplit('/').next().unwrap_or(name);
            let stem = stem.rsplit_once('.').map_or(stem, |(stem, _)| stem);
            let whole = ModelNode {
                name: stem.to_owned(),
                ..ModelNode::default()
            };
            model.nodes.insert(0, whole);
        }
        Ok(Imported {
            model,
            ..Imported::default()
        })
    }
}
