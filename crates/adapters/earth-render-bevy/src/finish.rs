//! Bevy's lit material on what shows what it is of from close by: cloth, skin, hair, paint and
//! glass.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use ow_port_render::Finish;

/// Where the shader is among the files built into the program.
const SHADER: &str = "embedded://earth_render_bevy/finish.wesl";
/// How much of a clear coat lies on paint, and how rough it and the paint under it are, 0 to 1.
const COAT: f32 = 0.9;
const COAT_ROUGHNESS: f32 = 0.06;
const PAINT_ROUGHNESS: f32 = 0.42;
/// How much the paint itself mirrors under its coat, as Bevy counts it: 0.5 is bare plastic.
const PAINT_MIRRORS: f32 = 0.25;
/// How rough clear glass is.
const GLASS_ROUGHNESS: f32 = 0.06;

/// The material of a surface with a finish.
pub(crate) type FinishedMaterial = ExtendedMaterial<StandardMaterial, Finished>;

/// What is added to Bevy's lit material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Finished {
    /// In x which finish it is, as the shader numbers them, and behind it the way up.
    #[uniform(100)]
    finish: Vec4,
    #[uniform(101)]
    nearer: Vec4,
}

impl Finished {
    pub(crate) fn new(finish: Finish, nearer: Vec4, up: Vec3) -> Self {
        let number = match finish {
            Finish::Skin => 1.0,
            Finish::Cloth => 2.0,
            Finish::Denim => 3.0,
            Finish::Hair => 4.0,
            Finish::Lacquer => 5.0,
            Finish::Glass => 6.0,
        };
        Self {
            finish: Vec4::new(number, up.x, up.y, up.z),
            nearer,
        }
    }

    /// Says which way is up, when that is another.
    pub(crate) fn stand(&mut self, up: Vec3) {
        self.finish = Vec4::new(self.finish.x, up.x, up.y, up.z);
    }
}

/// Bevy's part of the material of a surface with a finish.
pub(crate) fn under(finish: Finish, plain: StandardMaterial) -> StandardMaterial {
    match finish {
        Finish::Skin | Finish::Cloth | Finish::Denim | Finish::Hair => plain,
        Finish::Lacquer => StandardMaterial {
            clearcoat: COAT,
            clearcoat_perceptual_roughness: COAT_ROUGHNESS,
            perceptual_roughness: PAINT_ROUGHNESS,
            reflectance: PAINT_MIRRORS,
            ..plain
        },
        // What glass mirrors does not get weaker with how clear it is.
        Finish::Glass => StandardMaterial {
            alpha_mode: AlphaMode::Premultiplied,
            perceptual_roughness: GLASS_ROUGHNESS,
            ..plain
        },
    }
}

impl MaterialExtension for Finished {
    fn vertex_shader() -> ShaderRef {
        crate::nearer::SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    // The surface itself is where the mesh has it, and so are its shadows and its depth.
    fn enable_prepass() -> bool {
        false
    }

    crate::nearer::moved_by_shader_alone!();
}

/// Adds the material and its shader to the application.
pub(crate) struct FinishPlugin;

impl Plugin for FinishPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "finish.wesl");
        app.add_plugins(MaterialPlugin::<FinishedMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_mirrors_as_much_however_clear_it_is_and_paint_has_a_coat() {
        let glass = under(Finish::Glass, StandardMaterial::default());
        assert_eq!(glass.alpha_mode, AlphaMode::Premultiplied);
        let paint = under(Finish::Lacquer, StandardMaterial::default());
        assert!(paint.clearcoat > 0.0);
        assert!(paint.clearcoat_perceptual_roughness < paint.perceptual_roughness);
        let skin = under(Finish::Skin, StandardMaterial::default());
        assert_eq!(skin.clearcoat, 0.0);
    }
}
