// A lit surface that trains of ripples cross. Bevy's own shader for a lit
// surface, with the normal tilted and the roughness raised before lighting.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::globals,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
};

const TRAINS: u32 = 8u;
const TURN: f32 = 6.2831853;
// The share of a wave one pixel may cover before the wave starts to be
// lost, and by which it is gone.
const LOST_FROM: f32 = 0.15;
const LOST_BY: f32 = 0.5;

struct Ripples {
    // Turns per unit of u and of v, the steepest slope, and turns a second.
    trains: array<vec4<f32>, 8>,
    // Where each train starts, in turns, four to a row.
    starts: array<vec4<f32>, 2>,
};

@group(3) @binding(100) var<uniform> ripples: Ripples;

struct Rippled {
    // The way the surface climbs, times how steeply.
    slope: vec3<f32>,
    // The mean square slope of the waves too small to see.
    lost: f32,
};

fn ripple(position: vec3<f32>, uv: vec2<f32>, normal: vec3<f32>) -> Rippled {
    // How u and v grow over the surface, from how they grow over the screen.
    let across = dpdx(position);
    let down = dpdy(position);
    let uv_across = dpdx(uv);
    let uv_down = dpdy(uv);
    let one = cross(down, normal);
    let two = cross(normal, across);
    let area = dot(across, one);
    var out = Rippled(vec3<f32>(0.0), 0.0);
    if abs(area) < 1.0e-20 {
        return out;
    }
    let u_grows = (one * uv_across.x + two * uv_down.x) / area;
    let v_grows = (one * uv_across.y + two * uv_down.y) / area;
    for (var index = 0u; index < TRAINS; index++) {
        let train = ripples.trains[index];
        let steepness = train.z;
        if steepness <= 0.0 {
            continue;
        }
        let way = train.x * u_grows + train.y * v_grows;
        let covered = max(abs(dot(train.xy, uv_across)), abs(dot(train.xy, uv_down)));
        let seen = 1.0 - smoothstep(LOST_FROM, LOST_BY, covered);
        let start = ripples.starts[index / 4u][index % 4u];
        let turns = fract(dot(train.xy, uv) + start - fract(train.w * globals.time));
        out.slope += normalize(way) * steepness * seen * cos(turns * TURN);
        out.lost += 0.5 * steepness * steepness * (1.0 - seen * seen);
    }
    return out;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    let rippled = ripple(in.world_position.xyz, in.uv, pbr_input.world_normal);
    pbr_input.N = normalize(pbr_input.N - rippled.slope);
    // Roughness squared is the surface's own spread of slopes, and squared
    // again is their mean square, to which the lost waves are added.
    let own = pow(pbr_input.material.perceptual_roughness, 4.0);
    pbr_input.material.perceptual_roughness = min(pow(own + rippled.lost, 0.25), 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
