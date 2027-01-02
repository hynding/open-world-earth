//! Keeping the box that a packed mesh is measured in.
//!
//! Packed positions are shares of the box round their mesh. Bevy 0.20.1 works that box out
//! again as it hands a mesh to the graphics side, cannot do so from packed positions, and
//! forgets it: every such mesh is then drawn as a single point. So the box is kept here and
//! given back to both sides right after. A test tells when Bevy no longer needs this.

use crate::apply::Mirror;
use bevy::prelude::*;
use bevy::render::mesh::RenderMesh;
use bevy::render::render_asset::{AssetExtractionSystems, ExtractedAssets};
use bevy::render::{ExtractSchedule, MainWorld, RenderApp};
use bevy::shape::Aabb3d;
use std::collections::HashMap;

/// The boxes of the packed meshes that are not yet on the graphics side.
pub(crate) type Boxes = HashMap<AssetId<Mesh>, Aabb3d>;

/// Gives packed meshes their boxes back.
pub(crate) struct BoxesPlugin;

impl Plugin for BoxesPlugin {
    fn build(&self, app: &mut App) {
        if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
            render_app.add_systems(ExtractSchedule, give_back.after(AssetExtractionSystems));
        }
    }
}

fn give_back(mut world: ResMut<MainWorld>, extracted: Option<ResMut<ExtractedAssets<RenderMesh>>>) {
    let Some(mut extracted) = extracted else {
        return;
    };
    if extracted.extracted.is_empty() {
        return;
    }
    let boxes = match world.get_resource_mut::<Mirror>() {
        Some(mut mirror) if !mirror.boxes.is_empty() => std::mem::take(&mut mirror.boxes),
        _ => return,
    };
    let mut boxes = boxes;
    let mut meshes = world.get_resource_mut::<Assets<Mesh>>();
    for (id, mesh) in &mut extracted.extracted {
        let Some(kept) = boxes.remove(id) else {
            continue;
        };
        mesh.final_aabb = Some(kept);
        // What is out of sight is left out by the box on this side.
        let here = meshes
            .as_mut()
            .and_then(|meshes| meshes.get_mut_untracked(*id));
        if let Some(here) = here {
            here.final_aabb = Some(kept);
        }
    }
    if let Some(mut mirror) = world.get_resource_mut::<Mirror>() {
        mirror.boxes = boxes;
    }
}

#[cfg(test)]
mod tests {
    use bevy::asset::RenderAssetUsages;
    use bevy::mesh::{Mesh, PrimitiveTopology};

    #[test]
    fn bevy_still_forgets_the_box_of_a_packed_mesh() {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        );
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        );
        assert!(mesh.compress_positions().is_ok() && mesh.final_aabb.is_some());
        let sent = mesh.take_gpu_data();
        // Once this fails, this whole module can go.
        assert!(sent.is_ok_and(|sent| sent.final_aabb.is_none()));
    }
}
