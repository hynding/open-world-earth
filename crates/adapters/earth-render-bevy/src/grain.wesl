// Lit ground with a fine pattern near the camera. Bevy's own shader for a lit
// surface, with the base colour changed before lighting.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Grain {
    // How many metres one unit of u and of v are, and where the pattern starts
    // to fade and is gone, in metres from the camera.
    metres: vec4<f32>,
    // The most it darkens or lightens, as a share, how long a slab is in
    // metres or 0 for none, the u that slabs start from, and boards from twice
    // it, and how wide a board is in metres.
    depth: vec4<f32>,
};

@group(3) @binding(100) var<uniform> grain: Grain;

// How much greener than red the ground is, as a share, where grass starts and
// where all of it is grass.
const GRASS_FROM: f32 = -0.06;
const GRASS_BY: f32 = 0.16;
// Half the width of the joint between two slabs, in metres, how much of the
// colour is left in it, and how much lighter or darker one slab is than another.
const JOINT: f32 = 0.009;
const IN_JOINT: f32 = 0.45;
const SLAB_TONE: f32 = 0.07;
const BOARD_TONE: f32 = 0.24;
// The share of a patch one pixel may cover before the patch starts to be lost,
// and by which it is gone.
const LOST_FROM: f32 = 0.3;
const LOST_BY: f32 = 0.9;

// A number from 0 to 1 for each whole place, the same every time.
fn chance(place: vec2<f32>) -> f32 {
    let bits = vec2<u32>(vec2<i32>(place) + vec2<i32>(65536));
    var n = bits.x * 374761393u + bits.y * 668265263u;
    n = (n ^ (n >> 13u)) * 1274126177u;
    n = n ^ (n >> 16u);
    return f32(n & 0xffffu) / 65535.0;
}

// Smooth noise from -1 to 1 with patches `size` metres across, less where one
// pixel, `pixel` metres wide on the ground, covers much of a patch.
fn patches(at: vec2<f32>, size: vec2<f32>, pixel: f32) -> f32 {
    let seen = 1.0 - smoothstep(LOST_FROM, LOST_BY, pixel / min(size.x, size.y));
    if seen <= 0.0 {
        return 0.0;
    }
    let place = at / size;
    let cell = floor(place);
    let within = place - cell;
    let share = within * within * (3.0 - 2.0 * within);
    let foot = mix(chance(cell), chance(cell + vec2<f32>(1.0, 0.0)), share.x);
    let top = mix(chance(cell + vec2<f32>(0.0, 1.0)), chance(cell + vec2<f32>(1.0, 1.0)), share.x);
    return (mix(foot, top, share.y) * 2.0 - 1.0) * seen;
}

// What is left of the colour of a slab at a place `along` metres along a
// pavement, whose slabs are `long` metres and differ by `tones`, where one pixel
// covers `pixel`.
fn slab(along: f32, long: f32, tones: f32, pixel: f32) -> f32 {
    let number = floor(along / long);
    let within = along - number * long;
    let off = min(within, long - within);
    // The share of the pixel that lies in the joint.
    let half = max(pixel * 0.5, 0.001);
    let share = clamp((JOINT + half - off) / (2.0 * half), 0.0, 1.0) * min(JOINT / half, 1.0);
    let tone = 1.0 + (chance(vec2<f32>(number, 3.0)) - 0.5) * tones;
    return tone * mix(1.0, IN_JOINT, share);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color.a = 1.0;
    // A mesh without texture coordinates is all one place, and stays plain.
    var at = vec2<f32>(0.0);
    @if(VERTEX_UVS_A)
    at = in.uv * grain.metres.xy;
    let wide = max(length(dpdx(at)), length(dpdy(at)));
    let away = distance(in.world_position.xyz, view.world_position);
    let near = 1.0 - smoothstep(grain.metres.z, grain.metres.w, away);
    if near > 0.0 {
        let own = pbr_input.material.base_color.rgb;
        let broad = patches(at, vec2<f32>(5.3, 4.7), wide);
        let some = patches(at + 17.0, vec2<f32>(1.1, 0.9), wide);
        // Grass grows in patches where the picture is not sure of it.
        let greener = (own.g - own.r) / max(max(own.r, own.g), 0.001);
        let grass = smoothstep(GRASS_FROM, GRASS_BY, greener + 0.06 * broad + 0.05 * some);
        // Blades stand close together and are longer than they are wide. Soil
        // has clods and grains.
        let tufts = patches(at, vec2<f32>(0.16, 0.13), wide);
        // They lean two ways across one another, a little bent from tuft to tuft, so that
        // no way over the lawn is combed.
        let bent = at + tufts * 0.016;
        let across = vec2<f32>(0.62 * bent.x - 0.78 * bent.y, 0.78 * bent.x + 0.62 * bent.y);
        let blades = 0.7 * patches(bent, vec2<f32>(0.018, 0.05), wide)
            + 0.7 * patches(across + 7.0, vec2<f32>(0.02, 0.045), wide);
        let clods = patches(at + 5.0, vec2<f32>(0.34, 0.3), wide);
        let grains = patches(at + 9.0, vec2<f32>(0.03, 0.03), wide);
        let lawn = 0.25 * broad + 0.2 * some + 0.5 * tufts + 0.65 * blades;
        let soil = 0.3 * broad + 0.3 * some + 0.25 * clods + 0.35 * grains;
        let change = clamp(mix(soil, lawn, grass), -1.0, 1.0) * grain.depth.x * near;
        // The light side of grass is yellower, the dark side bluer.
        let tint = mix(vec3<f32>(1.0), vec3<f32>(1.15, 1.0, 0.7), grass);
        pbr_input.material.base_color =
            vec4<f32>(max(own * (1.0 + change * tint), vec3<f32>(0.0)), 1.0);
        var along = -1.0;
        @if(VERTEX_UVS_A)
        along = in.uv.x - grain.depth.z;
        if grain.depth.y > 0.0 && along >= 0.0 {
            var laid = slab(along, grain.depth.y, SLAB_TONE, wide);
            if along >= grain.depth.z {
                laid = slab(along - grain.depth.z, grain.depth.w, BOARD_TONE, wide);
            }
            pbr_input.material.base_color =
                vec4<f32>(pbr_input.material.base_color.rgb * mix(1.0, laid, near), 1.0);
        }
    }
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
