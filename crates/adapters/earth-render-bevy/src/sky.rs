//! What is drawn beyond the fog, in just the colours it was given.
//!
//! Bevy fits every lit and unlit surface to the screen with a curve that takes
//! strength out of bright colours. The colours of the sky are meant for the
//! screen as they are, like the clear colour behind them.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use ow_port_render::MaterialDesc;

/// Where the shader is among the files built into the program.
const SHADER: &str = "embedded://earth_render_bevy/sky.wesl";

/// The material of the sky and what stands in it.
pub(crate) type SkyMaterial = ExtendedMaterial<StandardMaterial, AsGiven>;

/// What is changed in Bevy's lit material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct AsGiven {
    #[uniform(101)]
    pub(crate) nearer: Vec4,
}

/// Whether a material is drawn in just the colours it was given: one with
/// neither light, fog nor a picture on it.
pub(crate) fn is_as_given(desc: &MaterialDesc) -> bool {
    desc.unlit && desc.beyond_fog && desc.base_color_texture.is_none()
}

impl MaterialExtension for AsGiven {
    fn vertex_shader() -> ShaderRef {
        crate::nearer::SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn enable_prepass() -> bool {
        false
    }

    crate::nearer::moved_by_shader_alone!();
}

/// Adds the material and its shader to the application.
pub(crate) struct SkyPlugin;

impl Plugin for SkyPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "sky.wesl");
        app.add_plugins(MaterialPlugin::<SkyMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_has_neither_light_nor_fog_is_drawn_as_given() {
        let sky = MaterialDesc {
            unlit: true,
            beyond_fog: true,
            ..MaterialDesc::default()
        };
        assert!(is_as_given(&sky));
        assert!(!is_as_given(&MaterialDesc {
            beyond_fog: false,
            ..sky.clone()
        }));
        assert!(!is_as_given(&MaterialDesc {
            unlit: false,
            ..sky
        }));
    }
}
