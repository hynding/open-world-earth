//! Bookkeeping that lets queued render calls be checked at once.

use ow_port_render::{LightDesc, RenderError, RenderStats};
use std::collections::{BTreeMap, BTreeSet};

/// Which handles are live, and the sizes needed for statistics. The render
/// port consults this before queueing a call, so an unknown handle is reported
/// to the caller straight away even though Bevy applies the call later.
#[derive(Debug, Default)]
pub(crate) struct Ledger {
    next_handle: u64,
    pub(crate) meshes: BTreeMap<u64, u64>,
    pub(crate) textures: BTreeMap<u64, u64>,
    pub(crate) materials: BTreeSet<u64>,
    /// The instances, with how many bones each bends with, if its mesh has any.
    pub(crate) instances: BTreeMap<u64, Option<usize>>,
    /// How many bones the meshes have that bend.
    pub(crate) boned: BTreeMap<u64, usize>,
    pub(crate) lights: BTreeSet<u64>,
}

impl Ledger {
    pub(crate) fn allocate(&mut self) -> u64 {
        self.next_handle += 1;
        self.next_handle
    }

    pub(crate) fn stats(&self) -> RenderStats {
        RenderStats {
            meshes: self.meshes.len(),
            textures: self.textures.len(),
            materials: self.materials.len(),
            instances: self.instances.len(),
            lights: self.lights.len(),
            mesh_triangles: self.meshes.values().sum(),
            texture_bytes: self.textures.values().sum(),
        }
    }
}

/// Fails unless the picture a light shines through, if any, is a live one.
pub(crate) fn require_mask(ledger: &Ledger, light: &LightDesc) -> Result<(), RenderError> {
    let Some(mask) = light.mask else {
        return Ok(());
    };
    mask.validate()?;
    require(
        ledger.textures.contains_key(&mask.picture.0),
        mask.picture.0,
    )
}

/// Fails with [`RenderError::UnknownHandle`] unless `known` is true.
pub(crate) fn require(known: bool, handle: u64) -> Result<(), RenderError> {
    if known {
        Ok(())
    } else {
        Err(RenderError::UnknownHandle(handle))
    }
}
