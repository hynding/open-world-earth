//! Bevy's lit material on something that sways in the wind.

use crate::nearer::share;
use crate::sea_clock::SeaClock;
use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use ow_port_render::MaterialDesc;

/// Where the shader is among the files built into the program.
const SHADER: &str = "embedded://earth_render_bevy/wind.wesl";
/// The wind that bends things all the way, in metres per second.
const STRONG_M_S: f32 = 14.0;
/// How long a leaf takes to swing back and forth in the gusts, and in the
/// flutter on top of them, in seconds: the shader has them too.
const SWINGS_S: [f64; 2] = [3.1, 1.3];

/// How much nearer or farther whom the camera follows has to be before leaves are told, in
/// metres.
const SIGHT_STEP_M: f32 = 0.3;

/// The material of a surface that sways.
pub(crate) type LeafMaterial = ExtendedMaterial<StandardMaterial, Sway>;

/// The wind at one moment, as the shader reads it.
#[derive(Debug, Clone, Copy, ShaderType, Reflect, PartialEq)]
struct SwayUniform {
    /// How far the wind pushes a vertex that says 1, in metres along the
    /// world's axes; and what the clock showed when the swings were where they are said to
    /// be, in seconds.
    push: Vec4,
    /// Where each swing was then, in turns; how near the camera nothing is drawn, in
    /// metres; and by what share of its distance the surface counts as nearer than it is.
    swings: Vec4,
    /// In x, how far off whom the camera follows is, in metres, or 0.
    sight: Vec4,
    /// The way up, which bark goes by.
    up: Vec4,
}

/// What is added to Bevy's lit material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Sway {
    #[uniform(100)]
    now: SwayUniform,
    sway_m: f32,
    clear_m: f32,
    /// By what share of its distance it counts as nearer than it is.
    nearer: f32,
}

/// Whether the wind moves a material or it is left out right before the
/// camera.
pub(crate) fn has_sway(desc: &MaterialDesc) -> bool {
    desc.sway_m > 0.0 || desc.clear_within_m > 0.0
}

/// How far off whom a camera follows is taken to be when it says `follows_m`, in metres, or 0
/// for nobody. It was `before` until now: a material that changes is made anew for the graphics
/// card, so it only does when it is some way out.
pub(crate) fn sight_m(follows_m: Option<f32>, before: f32) -> f32 {
    let now = follows_m.filter(|m| *m > 0.0 && m.is_finite());
    match now {
        Some(now) if before > 0.0 && (now - before).abs() < SIGHT_STEP_M => before,
        Some(now) => now,
        None => 0.0,
    }
}

impl Sway {
    /// The sway of a material in the wind as it is, while whom the camera follows is so far off
    /// as [`sight_m`] gives it.
    pub(crate) fn new(desc: &MaterialDesc, sea: &SeaClock, sight_m: f32) -> Self {
        let mut sway = Self {
            now: SwayUniform {
                push: Vec4::ZERO,
                swings: Vec4::ZERO,
                sight: Vec4::new(sight_m, 0.0, 0.0, 0.0),
                up: Vec4::Y,
            },
            sway_m: desc.sway_m,
            clear_m: desc.clear_within_m,
            nearer: share(desc),
        };
        sway.set(sea);
        sway
    }

    /// Sets how far off whom the camera follows is, as [`sight_m`] gives it.
    pub(crate) fn follow(&mut self, sight_m: f32) {
        self.now.sight.x = sight_m;
    }

    /// Sets which way is up, as a way of length 1.
    pub(crate) fn stand(&mut self, up: Vec3) {
        self.now.up = up.extend(0.0);
    }

    /// Sets it to the wind as it is. From there the shader goes on by its own clock.
    pub(crate) fn set(&mut self, clock: &SeaClock) {
        let sea = clock.sea();
        let wind = Vec3::new(sea.wind.x, sea.wind.y, sea.wind.z) / STRONG_M_S;
        self.now.push = (wind.clamp_length_max(1.0) * self.sway_m).extend(clock.showed_s());
        // The time is far too large for 32 bits; what is left of a turn is
        // not.
        let [gust, flutter] =
            SWINGS_S.map(|swing_s| (sea.seconds / swing_s).rem_euclid(1.0) as f32);
        self.now.swings = Vec4::new(gust, flutter, self.clear_m, self.nearer);
    }
}

impl MaterialExtension for Sway {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    // Shadows are cast from where the plant stands in still air: the
    // difference is a leaf's width.
    fn enable_prepass() -> bool {
        false
    }

    crate::nearer::moved_by_shader_alone!();
}

/// Adds the material and its shader to the application.
pub(crate) struct WindPlugin;

impl Plugin for WindPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "wind.wesl");
        app.add_plugins(MaterialPlugin::<LeafMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strong_wind_bends_leaves_all_the_way_and_no_farther() {
        let desc = MaterialDesc {
            sway_m: 0.4,
            clear_within_m: 1.2,
            ..MaterialDesc::default()
        };
        assert!(has_sway(&desc) && !has_sway(&MaterialDesc::default()));
        let at = |east_m_s: f32| {
            let sea = ow_port_render::SeaDesc {
                seconds: 1.0e9,
                wind: ow_math::Vec3::new(east_m_s, 0.0, 0.0),
                ..ow_port_render::SeaDesc::default()
            };
            Sway::new(&desc, &SeaClock::set(sea, 0.0, 0.0), 0.0).now
        };
        assert_eq!(at(0.0).push, Vec4::ZERO);
        assert!((at(STRONG_M_S / 2.0).push.x - 0.2).abs() < 1e-6);
        assert!((at(60.0).push.x - 0.4).abs() < 1e-6);
        assert!((0.0..1.0).contains(&at(5.0).swings.x));
        assert_eq!(at(5.0).swings.z, 1.2);
    }

    #[test]
    fn leaves_are_told_of_whom_the_camera_follows_only_when_that_changes() {
        assert_eq!(sight_m(Some(4.0), 0.0), 4.0);
        assert_eq!(sight_m(Some(4.2), 4.0), 4.0);
        assert_eq!(sight_m(Some(4.4), 4.0), 4.4);
        for nobody in [None, Some(0.0), Some(f32::NAN), Some(f32::INFINITY)] {
            assert_eq!(sight_m(nobody, 4.0), 0.0);
        }
    }
}
