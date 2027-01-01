//! Bevy's lit material with waves on it: ripples that tilt it and swell
//! that moves it.

use crate::nearer::share;
use crate::sea_clock::SeaClock;
use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use ow_port_render::{Foam, MAX_RIPPLES, MAX_SWELL, MaterialDesc};
use std::f32::consts::TAU;

/// Where the shader is among the files built into the program.
const SHADER: &str = "embedded://earth_render_bevy/water.wesl";

/// The material of a surface with waves.
pub(crate) type WaterMaterial = ExtendedMaterial<StandardMaterial, Waves>;

/// The waves at one moment, as the shader reads them.
#[derive(Debug, Clone, Copy, ShaderType, Reflect, PartialEq)]
struct WavesUniform {
    /// Each train of ripples: turns per unit of u and of v, the steepest
    /// slope, and where it was when the clock was read, in turns.
    ripples: [Vec4; MAX_RIPPLES],
    /// Each train of swell: turns per unit of u and of v, the height of a
    /// crest in metres, and where it was when the clock was read, in turns.
    swell: [Vec4; MAX_SWELL],
    /// How many turns each train goes by in a second: those of the ripples, four to a row, and
    /// then those of the swell.
    rates: [Vec4; RATE_ROWS],
    /// The most the swell may lift the surface where a vertex says 1, in
    /// metres; the height of all its crests together, in metres; and how
    /// far from the camera it starts to fade and is gone, in metres.
    room: Vec4,
    /// How many times its usual spread the sea must be high for a crest to break; the share
    /// of it that is white; how much of the foam of the sea lies on the surface; and how
    /// much of the shallows is foam, 0 to 1.
    foam: Vec4,
    /// How many bubbles of the foam in the shallows go into one unit of u and of v, large
    /// ones and then small ones: whole fours, so that they and what is four times as large
    /// join over the edges of tiles.
    bubbles: Vec4,
    /// How deep the sea is where a vertex says 0 and where it says 1, with the tide, in
    /// metres; what the clock showed when the trains were where they are said to be, in
    /// seconds; and by what share of its distance the surface counts as nearer than it is.
    depths: Vec4,
    /// How strong the rip currents are, 0 to 1; the rest is not used.
    rips: Vec4,
}

/// How many rows of four the rates of all trains take.
const RATE_ROWS: usize = (MAX_RIPPLES + MAX_SWELL) / 4;

/// How far apart such bubbles are, large and small, in metres.
const BUBBLES_M: [f32; 2] = [1.25, 0.42];

/// How high the swell is, in metres, when the shallows have all the foam they can have.
const FULL_SURF_M: f32 = 1.4;
/// The least of the shallows that is foam where there is any swell, as a share of that.
const LEAST_SURF: f32 = 0.35;

/// How many times its spread a number is that is spread as such things mostly are, and that
/// only this share of them is over: from 26.2.23 of Abramowitz and Stegun.
fn over_which(share: f32) -> f32 {
    let far = (-2.0 * share.clamp(1e-6, 0.5).ln()).sqrt();
    let up = 2.515_517 + far * (0.802_853 + far * 0.010_328);
    let down = 1.0 + far * (1.432_788 + far * (0.189_269 + far * 0.001_308));
    far - up / down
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
    /// How much of the foam of the sea lies on it, 0 to 1.
    foam: f32,
    /// By what share of its distance it counts as nearer than it is.
    nearer: f32,
}

/// Whether a material has waves of either kind.
pub(crate) fn has_waves(desc: &MaterialDesc) -> bool {
    !desc.ripples.is_empty() || !desc.swell.is_empty()
}

impl Waves {
    /// The waves of a material on the sea as it is.
    pub(crate) fn new(desc: &MaterialDesc, sea: &SeaClock) -> Self {
        let [from, to] = desc.swell_fades_m;
        let mut waves = Self {
            now: WavesUniform {
                ripples: [Vec4::ZERO; MAX_RIPPLES],
                swell: [Vec4::ZERO; MAX_SWELL],
                rates: [Vec4::ZERO; RATE_ROWS],
                room: Vec4::new(desc.swell_room_m, 0.0, from, to),
                foam: Vec4::ZERO,
                depths: Vec4::ZERO,
                rips: Vec4::ZERO,
                bubbles: desc.foam.map_or(Vec4::ONE, |foam| {
                    let [large, small] = BUBBLES_M.map(|size_m| {
                        foam.metres_per_uv
                            .map(|m| ((m / size_m / 4.0).round() * 4.0).max(4.0))
                    });
                    Vec4::new(large[0], large[1], small[0], small[1])
                }),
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
            foam: desc.foam.map_or(0.0, |foam| foam.share),
            nearer: share(desc),
        };
        let swell = waves.swell.iter().zip(MAX_RIPPLES..);
        for (train, place) in waves.ripples.iter().zip(0..MAX_RIPPLES).chain(swell) {
            if let Some(row) = waves.now.rates.get_mut(place / 4) {
                row[place % 4] = 1.0 / train.period_s;
            }
        }
        waves.set(sea);
        waves
    }

    /// Sets the waves to the sea as it is. From there the shader goes on by its own clock.
    pub(crate) fn set(&mut self, clock: &SeaClock) {
        let sea = clock.sea();
        let scale = sea.ripple_scale.max(0.0);
        for (now, train) in self.now.ripples.iter_mut().zip(&self.ripples) {
            *now = train.at(sea.seconds, scale);
        }
        let height_m = sea.swell_m.max(0.0);
        for (now, train) in self.now.swell.iter_mut().zip(&self.swell) {
            *now = train.at(sea.seconds, height_m);
        }
        self.now.room.y = self.swell.iter().map(|train| train.size * height_m).sum();
        let [least, most] = Foam::DEPTHS_M.map(|depth_m| depth_m + sea.tide_m);
        self.now.depths = Vec4::new(least, most, clock.showed_s(), self.nearer);
        self.now.rips.x = sea.rips.clamp(0.0, 1.0);
        let white = sea.white.clamp(0.0, 1.0);
        let surf = if height_m > 0.0 {
            (height_m / FULL_SURF_M).clamp(LEAST_SURF, 1.0)
        } else {
            0.0
        };
        self.now.foam = Vec4::new(over_which(white), white, self.foam, surf);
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

    crate::nearer::moved_by_shader_alone!();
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
            foam: Some(Foam {
                share: 0.5,
                metres_per_uv: [230.0, 460.0],
            }),
            ..MaterialDesc::default()
        };
        assert!(has_waves(&desc) && !has_waves(&MaterialDesc::default()));
        let sea = ow_port_render::SeaDesc {
            // A whole number of ripples and three quarters of a swell, a
            // year in.
            seconds: 8.0 * 4_000_000.0 + 6.0,
            swell_m: 2.0,
            ripple_scale: 1.5,
            white: 0.05,
            tide_m: 0.5,
            rips: 0.7,
            ..ow_port_render::SeaDesc::default()
        };
        let now = Waves::new(&desc, &SeaClock::set(sea, 7.0, 7.0)).now;
        assert!(now.ripples[4].distance(Vec4::new(3.0, -2.0, 0.15, 0.5)) < 1e-5);
        assert_eq!(now.ripples[5], Vec4::ZERO);
        assert_eq!(now.swell[0], Vec4::new(4.0, 1.0, 0.5, 0.25));
        assert_eq!(now.room, Vec4::new(6.0, 0.5, 1_000.0, 2_000.0));
        // One in twenty is more than 1.645 times the spread over the middle.
        assert!(now.foam.distance(Vec4::new(1.645, 0.05, 0.5, 1.0)) < 1e-3);
        assert_eq!(now.rips.x, 0.7);
        assert_eq!(now.bubbles, Vec4::new(184.0, 368.0, 548.0, 1_096.0));
        assert_eq!(now.depths, Vec4::new(-5.5, 12.5, 7.0, 0.0));
        assert_eq!(now.rates[1], Vec4::new(0.5, 0.0, 0.0, 0.0));
        assert_eq!(now.rates[2], Vec4::new(0.125, 0.0, 0.0, 0.0));
    }
}
