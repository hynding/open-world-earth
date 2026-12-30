//! Bevy's lit material with the fine pattern of ground on it.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use ow_port_render::{Grain, SeaDesc};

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
    /// The way up, along the world's axes, and how high the mesh's own zero is, in metres.
    up: Vec4,
    /// How steep the surface is where bare rock begins to show and where there is nothing
    /// else, in metres up for each metre along, both 0 where there is none, and where u and
    /// v start, in metres.
    steep: Vec4,
    /// Under the sea: the way up, and how high the mesh's own zero is over the sea as it
    /// stands, in metres.
    sea_up: Vec4,
    /// How many metres one unit of u and one of v are there, and where both start, in metres.
    sea_lies: Vec4,
    /// How strongly the waves gather the light there, 0 to 1, in the first.
    dapples: Vec4,
}

/// What is added to Bevy's lit material.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct GroundGrain {
    #[uniform(100)]
    grain: GrainUniform,
    #[uniform(101)]
    nearer: Vec4,
    /// How high the mesh's own zero is over the sea without the tide, in metres, where some of
    /// it is under the sea.
    sea_foot_m: Option<f32>,
}

impl GroundGrain {
    /// The pattern of a surface, with the sea over some of it as it is.
    pub(crate) fn new(grain: &Grain, sea: &SeaDesc, nearer: Vec4) -> Self {
        let [east, north] = grain.metres_per_uv;
        let [from, to] = grain.fades_m;
        let (long_m, from_u, boards_m) = grain.slabs.map_or((0.0, 0.0, 0.0), |slabs| {
            (slabs.long_m, slabs.from_u, slabs.boards_m)
        });
        let (up, foot_m, steep, start) = grain
            .bluffs
            .map_or(([0.0; 3], 0.0, [0.0; 2], [0.0; 2]), |bluffs| {
                (bluffs.up, bluffs.foot_m, bluffs.steep, bluffs.from_m)
            });
        let (sea_up, sea_lies) = grain.shallows.map_or((Vec4::ZERO, Vec4::ZERO), |under| {
            let ([east, south], [from_east, from_south]) = (under.metres_per_uv, under.from_m);
            (
                Vec3::from_array(under.up).extend(0.0),
                Vec4::new(east, south, from_east, from_south),
            )
        });
        let mut pattern = Self {
            sea_foot_m: grain.shallows.map(|under| under.foot_m),
            grain: GrainUniform {
                metres: Vec4::new(east, north, from, to),
                depth: Vec4::new(grain.depth, long_m, from_u, boards_m),
                up: Vec3::from_array(up).extend(foot_m),
                steep: Vec4::new(steep[0], steep[1], start[0], start[1]),
                sea_up,
                sea_lies,
                dapples: Vec4::ZERO,
            },
            nearer,
        };
        pattern.set(sea);
        pattern
    }

    /// Whether any of the surface is under the sea, and so has to be told how that is.
    pub(crate) fn is_under(&self) -> bool {
        self.sea_foot_m.is_some()
    }

    /// Sets the light on the floor of the sea to the sea as it is.
    pub(crate) fn set(&mut self, sea: &SeaDesc) {
        if let Some(foot_m) = self.sea_foot_m {
            self.grain.sea_up.w = foot_m - sea.tide_m;
            self.grain.dapples.x = sea.dapples.clamp(0.0, 1.0);
        }
    }
}

impl MaterialExtension for GroundGrain {
    fn vertex_shader() -> ShaderRef {
        crate::nearer::SHADER.into()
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
pub(crate) struct GrainPlugin;

impl Plugin for GrainPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "grain.wesl");
        app.add_plugins(MaterialPlugin::<GroundMaterial>::default());
    }
}

#[cfg(test)]
mod tests {
    /// A browser refuses a whole shader for this, and the desktop says nothing.
    #[test]
    fn no_shader_takes_a_slope_after_some_pixels_have_returned() {
        let shaders = [
            ("grain", include_str!("grain.wesl")),
            ("water", include_str!("water.wesl")),
        ];
        for (name, text) in shaders {
            let code: Vec<&str> = text
                .lines()
                .filter_map(|it| it.split("//").next())
                .collect();
            for function in code.join("\n").split("\nfn ").skip(1) {
                let body = function.split("\n}").next().unwrap();
                let Some((_, after)) = body.split_once("return ") else {
                    continue;
                };
                for slope in ["dpdx(", "dpdy(", "fwidth("] {
                    let named = function.lines().next().unwrap();
                    assert!(!after.contains(slope), "{name}: {slope} in {named}");
                }
            }
        }
    }
}
