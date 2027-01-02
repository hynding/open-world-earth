//! Bevy's lit material on a surface with depth: windows that lie in a wall, and bricks,
//! boards and tiles that stand out of it.

use bevy::asset::embedded_asset;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use ow_port_render::Relief;

/// Where the shader is among the files built into the program.
const SHADER: &str = "embedded://earth_render_bevy/relief.wesl";

/// The material of walls and roofs.
pub(crate) type WallMaterial = ExtendedMaterial<StandardMaterial, WallRelief>;

/// The depth as the shader reads it.
#[derive(Debug, Clone, Copy, ShaderType, Reflect, PartialEq)]
struct ReliefUniform {
    /// How far a place at 1 stands before one at 0, in metres, and what places on the surface
    /// itself have.
    depth: Vec4,
    /// How far from the camera places start to be drawn without being moved aside, and from
    /// where on none is; and the same for light as if the surface were flat, in metres.
    fades: Vec4,
    /// How many cells the picture is wide and high, how deep the room behind each is, in
    /// metres, or 0 where there are none, and the share of windows whose light differs from
    /// building to building.
    rooms: Vec4,
    /// How far from the camera rooms start to be drawn flat, and from where on all are, in
    /// metres.
    room_fades: Vec4,
}

/// What is added to Bevy's lit material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct WallRelief {
    #[uniform(100)]
    relief: ReliefUniform,
    #[uniform(101)]
    nearer: Vec4,
}

impl WallRelief {
    pub(crate) fn new(relief: &Relief, nearer: Vec4) -> Self {
        let ([moves, still], [from, to]) = (relief.moves_m, relief.fades_m);
        let rooms = relief.rooms;
        Self {
            relief: ReliefUniform {
                depth: Vec4::new(relief.deep_m, relief.level, 0.0, 0.0),
                fades: Vec4::new(moves, still, from, to),
                rooms: rooms.map_or(Vec4::ZERO, |rooms| {
                    let [across, down] = rooms.cells;
                    Vec4::new(across, down, rooms.deep_m, rooms.varies)
                }),
                room_fades: rooms.map_or(Vec4::new(0.0, 1.0, 0.0, 0.0), |rooms| {
                    let [from, to] = rooms.fades_m;
                    Vec4::new(from, to, 0.0, 0.0)
                }),
            },
            nearer,
        }
    }
}

/// What Bevy calls the pass that draws shadows.
const SHADOW_PASS: &str = "prepass_pipeline";

impl MaterialExtension for WallRelief {
    fn vertex_shader() -> ShaderRef {
        crate::nearer::SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    // The surface itself is flat, and so are its shadows and its depth.
    fn enable_prepass() -> bool {
        false
    }

    /// The sun finds its way through the hair-thin gaps between two pieces of a wall, and would
    /// draw a row of dashes in a room. The insides of walls and the ceiling, which look away from
    /// it, stop it if they throw shadows too.
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        crate::nearer::by_shader_alone(descriptor);
        if descriptor.label.as_deref() == Some(SHADOW_PASS) {
            descriptor.primitive.cull_mode = None;
        }
        Ok(())
    }
}

/// Adds the material and its shader to the application.
pub(crate) struct ReliefPlugin;

impl Plugin for ReliefPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "relief.wesl");
        app.add_plugins(MaterialPlugin::<WallMaterial>::default());
    }
}
