//! Draws things without asking the graphics device what it can do each time.
//!
//! For every single thing it draws, Bevy asks the device for all its limits,
//! only to learn whether shaders can read storage buffers. On a desktop that
//! copies a few numbers. In a browser each of the limits, over thirty of them, is
//! a call out of the game into the page. With fifteen hundred draws a frame
//! that came to several milliseconds on a busy street.
//!
//! The answer never changes, so it is asked for once. Where shaders can read
//! storage buffers, what is here takes the place of Bevy's own step that hands
//! over where a thing stands. Everywhere else Bevy's own stays. What is drawn is the same.

use std::any::TypeId;

use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Transparent3d};
use bevy::core_pipeline::prepass::{AlphaMask3dPrepass, MotionVectorPrepass, Opaque3dPrepass};
use bevy::ecs::query::{Has, ROQueryItem};
use bevy::ecs::system::lifetimeless::SRes;
use bevy::ecs::system::{ReadOnlySystemParam, SystemParamItem};
use bevy::pbr::{
    DrawDepthOnlyPrepass, DrawMaterial, DrawMesh, DrawPrepass, MATERIAL_BIND_GROUP_INDEX,
    MeshBindGroups, MeshMorphBindGroupKey, RenderMeshInstances, SetMaterialBindGroup,
    SetMeshViewBindGroup, SetMeshViewBindingArrayBindGroup, SetPrepassEmptyMaterialBindGroup,
    SetPrepassViewBindGroup, SetPrepassViewEmptyBindGroup, Shadow, SkinUniforms,
};
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::mesh::MeshMetadataFallbackBuffer;
use bevy::render::mesh::allocator::MeshAllocator;
use bevy::render::render_phase::{
    DrawFunctions, PhaseItem, PhaseItemExtraIndex, RenderCommand, RenderCommandResult,
    RenderCommandState, SetItemPipeline, TrackedRenderPass,
};
use bevy::render::renderer::RenderDevice;
use bevy::render::storage_buffers_are_unsupported;

/// Draws with [`SetPlace`] instead of Bevy's own step where that is possible.
pub(crate) struct DrawsPlugin;

impl Plugin for DrawsPlugin {
    fn build(&self, _app: &mut App) {}

    // Bevy has its own ways of drawing ready by now, and the device is known.
    fn finish(&self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        let world = render_app.world_mut();
        let Some(device) = world.get_resource::<RenderDevice>() else {
            return;
        };
        if storage_buffers_are_unsupported(&device.limits()) {
            return;
        }
        draw_by::<Opaque3d, DrawMaterial, Seen>(world);
        draw_by::<AlphaMask3d, DrawMaterial, Seen>(world);
        draw_by::<Transparent3d, DrawMaterial, Seen>(world);
        draw_by::<Shadow, DrawPrepass, Before>(world);
        draw_by::<Shadow, DrawDepthOnlyPrepass, DepthOnly>(world);
        draw_by::<Opaque3dPrepass, DrawPrepass, Before>(world);
        draw_by::<Opaque3dPrepass, DrawDepthOnlyPrepass, DepthOnly>(world);
        draw_by::<AlphaMask3dPrepass, DrawPrepass, Before>(world);
    }
}

/// Has things in the phase `P` that Bevy would draw by `Old` drawn by `New`.
fn draw_by<P, Old, New>(world: &mut World)
where
    P: PhaseItem,
    Old: 'static,
    New: RenderCommand<P> + Send + Sync + 'static,
    New::Param: ReadOnlySystemParam,
{
    let new = RenderCommandState::<P, New>::new(world);
    if let Some(ways) = world.get_resource::<DrawFunctions<P>>() {
        // Bevy looks its ways of drawing up by their type, and finds the newest.
        ways.write().add_with::<Old, _>(new);
    }
}

/// [`DrawMaterial`] with [`SetPlace`].
type Seen = (
    SetItemPipeline,
    SetMeshViewBindGroup<0>,
    SetMeshViewBindingArrayBindGroup<1>,
    SetPlace<2>,
    SetMaterialBindGroup<MATERIAL_BIND_GROUP_INDEX>,
    DrawMesh,
);

/// [`DrawPrepass`] with [`SetPlace`].
type Before = (
    SetItemPipeline,
    SetPrepassViewBindGroup<0>,
    SetPrepassViewEmptyBindGroup<1>,
    SetPlace<2>,
    SetMaterialBindGroup<3>,
    DrawMesh,
);

/// [`DrawDepthOnlyPrepass`] with [`SetPlace`].
type DepthOnly = (
    SetItemPipeline,
    SetPrepassViewBindGroup<0>,
    SetPrepassViewEmptyBindGroup<1>,
    SetPlace<2>,
    SetPrepassEmptyMaterialBindGroup<3>,
    DrawMesh,
);

/// Hands over where a thing stands and how its bones lie, as bind group `I`.
///
/// It is Bevy's `SetMeshBindGroup` for a device whose shaders can read storage
/// buffers, where only the phase itself may have an offset to give.
struct SetPlace<const I: usize>;

impl<P: PhaseItem, const I: usize> RenderCommand<P> for SetPlace<I> {
    type Param = (
        SRes<MeshBindGroups>,
        SRes<RenderMeshInstances>,
        SRes<SkinUniforms>,
        SRes<MeshAllocator>,
        SRes<MeshMetadataFallbackBuffer>,
    );
    type ViewQuery = Has<MotionVectorPrepass>;
    type ItemQuery = ();

    fn render<'w>(
        item: &P,
        has_motion: ROQueryItem<'w, '_, Self::ViewQuery>,
        _of_item: Option<()>,
        (groups, things, skins, meshes, fallback): SystemParamItem<'w, '_, Self::Param>,
        pass: &mut TrackedRenderPass<'w>,
    ) -> RenderCommandResult {
        let entity = item.main_entity();
        let Some(thing) = things.render_mesh_queue_data(entity) else {
            return RenderCommandResult::Success;
        };
        let slabs = meshes.mesh_slabs(&thing.mesh_asset_id());
        let metadata = slabs
            .and_then(|slabs| slabs.metadata_slab_id)
            .unwrap_or(fallback.slab_id);
        let morph = slabs
            .and_then(|slabs| slabs.morph_target_slab_id)
            .map_or(MeshMorphBindGroupKey::NoMorphTargets, |morph| {
                MeshMorphBindGroupKey::Storage((metadata, morph))
            });
        let of_phase = match groups.into_inner() {
            MeshBindGroups::CpuPreprocessing(groups) => Some(groups),
            MeshBindGroups::GpuPreprocessing(groups) => groups.get(&TypeId::of::<P>()),
        };
        // There is none where nothing casts a shadow, for one.
        let Some(of_phase) = of_phase else {
            return RenderCommandResult::Success;
        };
        let is_skinned = skins.skin_byte_offset(entity).is_some();
        let lightmap = thing.lightmap_slab_index();
        let Some(group) = of_phase.get(metadata, lightmap, is_skinned, morph, has_motion) else {
            return RenderCommandResult::Failure("nothing was made ready that says where it is");
        };
        match item.extra_index() {
            PhaseItemExtraIndex::DynamicOffset(offset) => pass.set_bind_group(I, group, &[offset]),
            _ => pass.set_bind_group(I, group, &[]),
        }
        RenderCommandResult::Success
    }
}
