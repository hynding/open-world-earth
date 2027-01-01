//! Surfaces that lie on another one and count as a little nearer the camera than they are, so
//! that what is under them does not come through.
//!
//! A graphics card can do this by itself, in steps of the last place of the depth. But the
//! size of a step is that of the nearest corner of the whole triangle, and a long piece of a
//! street reaches to behind the camera. There the steps grew so large that the street hid
//! the legs of whoever stood on it, on some cards and not on others. So the shaders do it.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor};
use bevy::shader::ShaderRef;
use ow_port_render::MaterialDesc;

/// Where the shader is among the files built into the program.
pub(crate) const SHADER: &str = "embedded://earth_render_bevy/nearer.wesl";
/// The largest share honoured.
const MOST: f32 = 0.1;

/// The material of what lies on something else and has nothing more to it.
pub(crate) type LaidMaterial = ExtendedMaterial<StandardMaterial, Laid>;

/// What is changed in Bevy's lit material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Laid {
    #[uniform(101)]
    nearer: Vec4,
}

impl Laid {
    pub(crate) fn new(desc: &MaterialDesc) -> Self {
        Self {
            nearer: nearer(desc),
        }
    }
}

/// By what share of its distance a surface counts as nearer than it is.
pub(crate) fn share(desc: &MaterialDesc) -> f32 {
    desc.depth_bias_fraction.clamp(0.0, MOST)
}

/// The same as `nearer.wesl` reads it.
pub(crate) fn nearer(desc: &MaterialDesc) -> Vec4 {
    Vec4::new(share(desc), 0.0, 0.0, 0.0)
}

/// Keeps the graphics card from moving the depth as well. Bevy still goes by the bias of a
/// material when it puts what blends in order.
pub(crate) fn by_shader_alone(descriptor: &mut RenderPipelineDescriptor) {
    if let Some(depth) = &mut descriptor.depth_stencil {
        depth.bias.constant = 0;
    }
}

/// The part of a [`MaterialExtension`] that sees to it that only the shader moves the depth,
/// and that the shader is made beside the page where it can be.
macro_rules! moved_by_shader_alone {
    () => {
        fn specialize(
            _: &bevy::pbr::MaterialExtensionPipeline,
            descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
            _: &bevy::mesh::MeshVertexBufferLayoutRef,
            _: bevy::pbr::MaterialExtensionKey<Self>,
        ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
            crate::nearer::by_shader_alone(descriptor);
            crate::composing::make_beside(descriptor);
            Ok(())
        }
    };
}
pub(crate) use moved_by_shader_alone;

impl MaterialExtension for Laid {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    moved_by_shader_alone!();
}

/// Adds the material and its shader to the application.
pub(crate) struct NearerPlugin;

impl Plugin for NearerPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "nearer.wesl");
        app.add_plugins(MaterialPlugin::<LaidMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::render_resource::{DepthBiasState, DepthStencilState, StencilState};

    #[test]
    fn what_lies_on_something_is_moved_by_the_shader_and_not_by_the_card() {
        let desc = |depth_bias_fraction| MaterialDesc {
            depth_bias_fraction,
            ..MaterialDesc::default()
        };
        assert_eq!(nearer(&desc(0.003)).x, 0.003);
        assert_eq!(nearer(&desc(0.0)), Vec4::ZERO);
        assert_eq!(share(&desc(7.0)), MOST);
        let mut descriptor = RenderPipelineDescriptor {
            depth_stencil: Some(DepthStencilState {
                bias: DepthBiasState {
                    constant: 25_165,
                    ..DepthBiasState::default()
                },
                format: bevy::core_pipeline::core_3d::CORE_3D_DEPTH_FORMAT,
                depth_write_enabled: None,
                depth_compare: None,
                stencil: StencilState::default(),
            }),
            ..RenderPipelineDescriptor::default()
        };
        by_shader_alone(&mut descriptor);
        assert_eq!(descriptor.depth_stencil.unwrap().bias.constant, 0);
    }
}
