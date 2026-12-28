//! Bevy's lit material with the fine pattern of ground on it.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use ow_port_render::Grain;

/// Where the shader is among the files built into the program.
const SHADER: &str = "embedded://earth_render_bevy/grain.wesl";

/// The material of ground seen from near.
pub(crate) type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundGrain>;

/// The pattern as the shader reads it.
#[derive(Debug, Clone, Copy, ShaderType, Reflect, PartialEq)]
struct GrainUniform {
    /// How many metres one unit of u and one of v are, and how far from the
    /// camera the pattern starts to fade and is gone, in metres.
    metres: Vec4,
    /// The most it darkens or lightens, as a share; how long a slab is, in
    /// metres, or 0 for none; the u that slabs start from, and boards from twice it; and how
    /// wide a board is, in metres.
    depth: Vec4,
}

/// What is added to Bevy's lit material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct GroundGrain {
    #[uniform(100)]
    grain: GrainUniform,
}

impl GroundGrain {
    pub(crate) fn new(grain: &Grain) -> Self {
        let [east, north] = grain.metres_per_uv;
        let [from, to] = grain.fades_m;
        let (long_m, from_u, boards_m) = grain.slabs.map_or((0.0, 0.0, 0.0), |slabs| {
            (slabs.long_m, slabs.from_u, slabs.boards_m)
        });
        Self {
            grain: GrainUniform {
                metres: Vec4::new(east, north, from, to),
                depth: Vec4::new(grain.depth, long_m, from_u, boards_m),
            },
        }
    }
}

impl MaterialExtension for GroundGrain {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

/// Adds the material and its shader to the application.
pub(crate) struct GrainPlugin;

impl Plugin for GrainPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "grain.wesl");
        app.add_plugins(MaterialPlugin::<GroundMaterial>::default());
    }
}
