//! Bevy's lit material with waves on it: ripples that tilt it and swell
//! that moves it.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use ow_port_render::{MAX_RIPPLES, MAX_SWELL, MaterialDesc, SeaDesc};
use std::f32::consts::TAU;

/// Where the shader is among the files built into the program.
const SHADER: &str = "embedded://earth_render_bevy/water.wesl";

/// The material of a surface with waves.
pub(crate) type WaterMaterial = ExtendedMaterial<StandardMaterial, Waves>;

/// The waves at one moment, as the shader reads them.
#[derive(Debug, Clone, Copy, ShaderType, Reflect, PartialEq)]
struct WavesUniform {
    /// Each train of ripples: turns per unit of u and of v, the steepest
    /// slope, and where it is now, in turns.
    ripples: [Vec4; MAX_RIPPLES],
    /// Each train of swell: turns per unit of u and of v, the height of a
    /// crest in metres, and where it is now, in turns.
    swell: [Vec4; MAX_SWELL],
    /// The most the swell may lift the surface where a vertex says 1, in
    /// metres; the height of all its crests together, in metres; and how
    /// far from the camera it starts to fade and is gone, in metres.
    room: Vec4,
}

/// How one train goes, for working out where it is at any moment.
#[derive(Debug, Clone, Copy, Reflect)]
struct Train {
    turns: [f32; 2],
    /// The steepest slope of a ripple, or the share of the sea's height a
    /// crest of swell has.
    size: f32,
    period_s: f32,
    phase_rad: f32,
}

impl Train {
    /// The train as the shader reads it, `scale` times its size.
    fn at(&self, seconds: f64, scale: f32) -> Vec4 {
        // The time is far too large for 32 bits; what is left of a turn
        // is not.
        let passed = (seconds / f64::from(self.period_s)).rem_euclid(1.0) as f32;
        let now = (self.phase_rad / TAU - passed).rem_euclid(1.0);
        Vec4::new(self.turns[0], self.turns[1], self.size * scale, now)
    }
}

/// What is added to Bevy's lit material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Waves {
    #[uniform(100)]
    now: WavesUniform,
    ripples: Vec<Train>,
    swell: Vec<Train>,
}

/// Whether a material has waves of either kind.
pub(crate) fn has_waves(desc: &MaterialDesc) -> bool {
    !desc.ripples.is_empty() || !desc.swell.is_empty()
}

impl Waves {
    /// The waves of a material on the sea as it is.
    pub(crate) fn new(desc: &MaterialDesc, sea: &SeaDesc) -> Self {
        let [from, to] = desc.swell_fades_m;
        let mut waves = Self {
            now: WavesUniform {
                ripples: [Vec4::ZERO; MAX_RIPPLES],
                swell: [Vec4::ZERO; MAX_SWELL],
                room: Vec4::new(desc.swell_room_m, 0.0, from, to),
            },
            ripples: desc
                .ripples
                .iter()
                .map(|ripple| Train {
                    turns: ripple.turns,
                    size: ripple.steepness,
                    period_s: ripple.period_s,
                    phase_rad: ripple.phase_rad,
                })
                .collect(),
            swell: desc
                .swell
                .iter()
                .map(|swell| Train {
                    turns: swell.turns,
                    size: swell.share,
                    period_s: swell.period_s,
                    phase_rad: swell.phase_rad,
                })
                .collect(),
        };
        waves.set(sea);
        waves
    }

    /// Moves the waves to the sea as it is now.
    pub(crate) fn set(&mut self, sea: &SeaDesc) {
        let scale = sea.ripple_scale.max(0.0);
        for (now, train) in self.now.ripples.iter_mut().zip(&self.ripples) {
            *now = train.at(sea.seconds, scale);
        }
        let height_m = sea.swell_m.max(0.0);
        for (now, train) in self.now.swell.iter_mut().zip(&self.swell) {
            *now = train.at(sea.seconds, height_m);
        }
        self.now.room.y = self.swell.iter().map(|train| train.size * height_m).sum();
    }
}

impl MaterialExtension for Waves {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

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
    fn waves_reach_the_shader_where_they_are_now() {
        let desc = MaterialDesc {
            ripples: vec![
                ow_port_render::Ripple {
                    turns: [3.0, -2.0],
                    steepness: 0.1,
                    period_s: 2.0,
                    phase_rad: std::f32::consts::PI,
                };
                5
            ],
            swell: vec![ow_port_render::Swell {
                turns: [4.0, 1.0],
                share: 0.25,
                period_s: 8.0,
                phase_rad: 0.0,
            }],
            swell_room_m: 6.0,
            ..MaterialDesc::default()
        };
        assert!(has_waves(&desc) && !has_waves(&MaterialDesc::default()));
        let sea = SeaDesc {
            // A whole number of ripples and three quarters of a swell, a
            // year in.
            seconds: 8.0 * 4_000_000.0 + 6.0,
            swell_m: 2.0,
            ripple_scale: 1.5,
            ..SeaDesc::default()
        };
        let now = Waves::new(&desc, &sea).now;
        assert!(now.ripples[4].distance(Vec4::new(3.0, -2.0, 0.15, 0.5)) < 1e-5);
        assert_eq!(now.ripples[5], Vec4::ZERO);
        assert_eq!(now.swell[0], Vec4::new(4.0, 1.0, 0.5, 0.25));
        assert_eq!(now.room, Vec4::new(6.0, 0.5, 1_000.0, 2_000.0));
    }
}
