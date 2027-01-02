// A lit surface that the wind moves: Bevy's own shader for a lit surface,
// with each vertex pushed as far as its colour's alpha says.

import bevy_pbr::render::{
    forward_io::{FragmentOutput, Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{globals, lights, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
};

const TURN: f32 = 6.2831853;
// How many gusts and flutters there are to a metre, along the mesh's own
// axes: neighbours swing one after another, not together.
const GUSTS: vec3<f32> = vec3<f32>(0.031, 0.017, 0.043);
const FLUTTERS: vec3<f32> = vec3<f32>(0.23, 0.11, -0.19);
// How long a leaf takes to swing back and forth in the gusts and in the flutter, in seconds.
const SWINGS_S: vec2<f32> = vec2<f32>(3.1, 1.3);
// How much of the push is steady, and how much comes and goes.
const LEANS: f32 = 0.45;
const GUSTS_BY: f32 = 0.4;
const FLUTTERS_BY: f32 = 0.15;

struct Sway {
    // How far a vertex that says 1 is pushed, in metres, and what the clock showed when it was
    // read, in seconds.
    push: vec4<f32>,
    // Where the gusts and the flutter were then, in turns, how near the camera
    // nothing is drawn, in metres, and by what share of its distance the surface counts as nearer.
    swings: vec4<f32>,
    // In x how far off whom the camera follows is, in metres, or 0.
    sight: vec4<f32>,
    // The way up.
    up: vec4<f32>,
};

@group(3) @binding(100) var<uniform> sway: Sway;

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let vertex = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);
    out.world_normal = mesh_functions::mesh_normal_local_to_world(
        vertex.normal,
        vertex_in.instance_index,
    );
    out.world_position = mesh_functions::mesh_position_local_to_world(
        world_from_local,
        vec4<f32>(vertex.position, 1.0),
    );
    @if(VERTEX_COLORS)
    let share = vertex.color.a;
    @else
    let share = 1.0;
    let swings = sway.swings.xy + (globals.time - sway.push.w) / SWINGS_S;
    let gust = sin((dot(vertex.position, GUSTS) - swings.x) * TURN);
    let flutter = sin((dot(vertex.position, FLUTTERS) - swings.y) * TURN);
    let bent = LEANS + GUSTS_BY * gust + FLUTTERS_BY * flutter;
    out.world_position += vec4<f32>(sway.push.xyz * share * bent, 0.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    // As in nearer.wesl.
    out.position.z *= 1.0 + sway.swings.w;
    @if(VERTEX_UVS_A)
    out.uv = vertex.uv;
    @if(VERTEX_COLORS)
    out.color = vec4<f32>(vertex.color.rgb, 1.0);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index, world_from_local[3]);
    return out;
}

// A number from 0 to 1 for each pixel, spread evenly among its neighbours.
fn spread(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2<f32>(0.06711056, 0.00583715))));
}

// What stands before whom the camera follows is thinned out to this share, in an ellipse so many
// metres wide and high to each side of its middle, which is so far under their head, and only
// what is so much nearer than they are, in metres.
const LEFT_IN_SIGHT: f32 = 0.1;
const SIGHT_WIDE_M: f32 = 0.8;
const SIGHT_HIGH_M: f32 = 1.35;
const SIGHT_UNDER_M: f32 = 0.75;
const SIGHT_BEFORE_M: f32 = 0.45;

// What share of a surface is drawn at a place in the camera's own frame, when the camera looks at
// the head of somebody `follows` metres ahead, or at nobody if that is 0.
fn left_in_sight(at: vec3<f32>, follows: f32) -> f32 {
    let ahead = -at.z;
    if follows <= 0.0 || ahead <= 0.0 || ahead > follows - SIGHT_BEFORE_M {
        return 1.0;
    }
    // Where it would be beside them.
    let beside = at.xy * follows / ahead + vec2<f32>(0.0, SIGHT_UNDER_M);
    let out = length(beside / vec2<f32>(SIGHT_WIDE_M, SIGHT_HIGH_M));
    return mix(LEFT_IN_SIGHT, 1.0, smoothstep(0.6, 1.1, out));
}

// Bark: how wide and how high its furrows and the cracks between them are, in metres, how deep the
// deepest is, in metres, how much darker it is there, and from how wide a pixel on it, in metres,
// it is lost.
const FURROWS: vec2<f32> = vec2<f32>(0.045, 0.34);
const CRACKS: vec2<f32> = vec2<f32>(0.016, 0.075);
const BARK_M: f32 = 0.012;
const BARK_DARK: f32 = 0.5;
const BARK_LOST: vec2<f32> = vec2<f32>(0.006, 0.03);
// The most it may tilt the surface.
const BARK_TILTS: f32 = 0.9;

// A number from 0 to 1 for each whole place, the same every time.
fn chance(place: vec3<f32>) -> f32 {
    let bits = vec3<u32>(vec3<i32>(place) + vec3<i32>(65536));
    var n = bits.x * 374761393u + bits.y * 668265263u + bits.z * 2147483647u;
    n = (n ^ (n >> 13u)) * 1274126177u;
    n = n ^ (n >> 16u);
    return f32(n & 0xffffu) / 65535.0;
}

// Smooth noise from 0 to 1 whose lumps are one unit across.
fn lumps(at: vec3<f32>) -> f32 {
    let cell = floor(at);
    let within = at - cell;
    let share = within * within * (3.0 - 2.0 * within);
    var rows: array<f32, 4>;
    for (var row = 0; row < 4; row += 1) {
        let from_there = cell + vec3<f32>(0.0, f32(row & 1), f32(row >> 1));
        rows[row] = mix(chance(from_there), chance(from_there + vec3<f32>(1.0, 0.0, 0.0)), share.x);
    }
    return mix(mix(rows[0], rows[1], share.y), mix(rows[2], rows[3], share.y), share.z);
}

// How far out of its furrows bark stands, 0 to 1, at a place so far east, up and north in metres.
fn bark(at: vec3<f32>) -> f32 {
    let wander = vec3<f32>(0.02 * lumps(at * 4.0), 0.0, 0.02 * lumps(at * 4.0 + 9.0));
    let broad = lumps((at + wander) / FURROWS.xyx);
    let fine = lumps((at + wander) / CRACKS.xyx + 31.0);
    // Flat plates with narrow furrows between them.
    return 0.7 * smoothstep(0.0, 0.3, abs(broad - 0.5)) + 0.3 * fine;
}

// Leaves: how large the clumps are that have a green of their own and the twigs within them, in
// metres, how much lighter or darker each makes them, and how much yellower the lighter clumps
// are. Twigs are lost where a pixel on them is as wide as the two last, in metres.
const CLUMP_M: f32 = 0.55;
// How much paler leaves are than the colour they were given, and what of the light on their other
// side comes through them: it is yellower than what they throw back.
const LEAF_PALER: f32 = 0.1;
const THROUGH: vec3<f32> = vec3<f32>(0.95, 0.92, 0.5);
// How much more of the sky's light a leaf shows for having two sides to take it in with.
const SKY_THROUGH: f32 = 0.7;
const TWIG_M: f32 = 0.09;
const CLUMP_BY: f32 = 0.5;
const TWIG_BY: f32 = 0.55;
const CLUMP_YELLOWS: f32 = 0.22;
const TWIG_LOST: vec2<f32> = vec2<f32>(0.03, 0.12);

@fragment
fn fragment(in: VertexOutput) -> FragmentOutput {
    // Wood is all one place of the picture of leaves, and no greener than it is red. What goes from
    // pixel to pixel is asked for before any is left out: browsers refuse it after.
    var is_wood = 0.0;
    @if(VERTEX_UVS_A)
    is_wood = select(0.0, 1.0, all(abs(dpdx(in.uv)) + abs(dpdy(in.uv)) < vec2<f32>(1e-9)));
    @if(VERTEX_COLORS)
    is_wood *= smoothstep(-0.05, 0.0, (in.color.r - in.color.g) / max(in.color.r, 0.001));
    let across = dpdx(in.world_position.xyz);
    let down = dpdy(in.world_position.xyz);
    let wide = max(length(across), length(down));
    is_wood *= 1.0 - smoothstep(BARK_LOST.x, BARK_LOST.y, wide);
    var stands = 1.0;
    if is_wood > 0.0 {
        var foot = vec3<f32>(0.0);
        @if(VERTEX_OUTPUT_INSTANCE_INDEX)
        foot = mesh_functions::get_world_from_local(in.instance_index)[3].xyz;
        let up = sway.up.xyz;
        let east = normalize(cross(vec3<f32>(0.0, 0.0, 1.0), up));
        let off = in.world_position.xyz - foot;
        stands = bark(vec3<f32>(dot(off, east), dot(off, up), dot(off, cross(up, east))));
    }
    let slopes = vec2<f32>(dpdx(stands), dpdy(stands)) * BARK_M;
    let clear = sway.swings.z;
    let away = distance(in.world_position.xyz, view.world_position);
    let seen_at = (view.view_from_world * vec4<f32>(in.world_position.xyz, 1.0)).xyz;
    let left = min(
        smoothstep(clear, 2.0 * clear, away),
        left_in_sight(seen_at, sway.sight.x),
    );
    if clear > 0.0 && spread(in.position.xy) >= left {
        discard;
    }
    // Leaves let light through: both sides of one are as bright as the side that faces it.
    var pbr_input = pbr_input_from_standard_material(in, true);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    var is_leaf = 0.0;
    @if(VERTEX_COLORS)
    is_leaf = smoothstep(0.02, 0.12, (in.color.g - in.color.r) / max(in.color.g, 0.001));
    if is_leaf > 0.0 {
        var foot = vec3<f32>(0.0);
        @if(VERTEX_OUTPUT_INSTANCE_INDEX)
        foot = mesh_functions::get_world_from_local(in.instance_index)[3].xyz;
        let off = in.world_position.xyz - foot;
        let clump = lumps(off / CLUMP_M) - 0.5;
        let fine = 1.0 - smoothstep(TWIG_LOST.x, TWIG_LOST.y, wide);
        var twig = 0.0;
        if fine > 0.0 {
            twig = (lumps(off / TWIG_M) - 0.5) * fine;
        }
        let light = 1.0 + is_leaf * (LEAF_PALER + CLUMP_BY * clump + TWIG_BY * twig);
        let yellow = is_leaf * CLUMP_YELLOWS * (clump + twig);
        var green = vec3<f32>(1.0 + yellow, 1.0, 1.0 - yellow);
        // A leaf with the sun behind it is lit as its other side is, by what comes through. That
        // asks for the shadow once, where Bevy's own way asks twice.
        if lights.n_directional_lights > 0u
            && dot(pbr_input.N, lights.directional_lights[0].direction_to_light) < 0.0 {
            pbr_input.N = -pbr_input.N;
            pbr_input.world_normal = -pbr_input.world_normal;
            green *= mix(vec3<f32>(1.0), THROUGH, is_leaf);
        }
        pbr_input.diffuse_occlusion *= 1.0 + SKY_THROUGH * is_leaf;
        pbr_input.material.base_color = vec4<f32>(
            pbr_input.material.base_color.rgb * light * green,
            pbr_input.material.base_color.a,
        );
    }
    if is_wood > 0.0 {
        let dark = 1.0 - BARK_DARK * (1.0 - stands) * is_wood;
        // Plates are paler than the wood was without them, so that a tree is as light as before.
        let shown = pbr_input.material.base_color.rgb * dark * (1.0 + 0.3 * is_wood);
        pbr_input.material.base_color = vec4<f32>(shown, 1.0);
        let normal = pbr_input.N;
        let one = cross(down, normal);
        let two = cross(normal, across);
        let area = dot(across, one);
        if abs(area) > 1.0e-12 {
            var tilt = (slopes.x * one + slopes.y * two) / area * is_wood;
            tilt *= min(1.0, BARK_TILTS / max(length(tilt), 0.001));
            pbr_input.N = normalize(normal - tilt);
        }
    }
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
