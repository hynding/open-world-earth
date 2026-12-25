//! Bevy's lit material with ripples on it.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use ow_port_render::{MAX_RIPPLES, Ripple};

/// Where the shader is among the files built into the program.
const SHADER: &str = "embedded://earth_render_bevy/water.wesl";

/// The material of a surface with ripples.
pub(crate) type WaterMaterial = ExtendedMaterial<StandardMaterial, Ripples>;

/// The ripples as the shader reads them.
#[derive(Debug, Clone, Copy, ShaderType, Reflect)]
struct RippleUniform {
    /// Turns per unit of u and of v, the steepest slope, and turns a second.
    trains: [Vec4; MAX_RIPPLES],
    /// Where each train starts, in turns, four to a row.
    starts: [Vec4; MAX_RIPPLES.div_ceil(4)],
}

/// What is added to Bevy's lit material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Ripples {
    #[uniform(100)]
    ripples: RippleUniform,
}

impl Ripples {
    /// The shader's form of the port's ripples.
    pub(crate) fn new(ripples: &[Ripple]) -> Self {
        let mut uniform = RippleUniform {
            trains: [Vec4::ZERO; MAX_RIPPLES],
            starts: [Vec4::ZERO; MAX_RIPPLES.div_ceil(4)],
        };
        for (train, ripple) in uniform.trains.iter_mut().zip(ripples) {
            let [u, v] = ripple.turns;
            *train = Vec4::new(u, v, ripple.steepness, 1.0 / ripple.period_s);
        }
        for (row, four) in uniform.starts.iter_mut().zip(ripples.chunks(4)) {
            let mut starts = [0.0; 4];
            for (start, ripple) in starts.iter_mut().zip(four) {
                *start = ripple.phase_rad / std::f32::consts::TAU;
            }
            *row = Vec4::from_array(starts);
        }
        Self { ripples: uniform }
    }
}

impl MaterialExtension for Ripples {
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
pub(crate) struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "water.wesl");
        app.add_plugins(MaterialPlugin::<WaterMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ripples_reach_the_shader_in_its_own_units() {
        let ripple = Ripple {
            turns: [3.0, -2.0],
            steepness: 0.1,
            period_s: 2.0,
            phase_rad: std::f32::consts::PI,
        };
        let packed = Ripples::new(&[ripple; 5]).ripples;
        assert_eq!(packed.trains[4], Vec4::new(3.0, -2.0, 0.1, 0.5));
        assert_eq!(packed.trains[5], Vec4::ZERO);
        assert_eq!(
            packed.starts,
            [Vec4::splat(0.5), Vec4::new(0.5, 0.0, 0.0, 0.0)]
        );
    }
}
