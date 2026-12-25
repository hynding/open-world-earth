// A lit surface that waves cross. Bevy's own shader for a lit surface, with
// the surface lifted by the swell, and the normal tilted and the roughness
// raised by swell and ripples before lighting.

import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    view_transformations::position_world_to_clip,
};

const TRAINS: u32 = 8u;
const SWELLS: u32 = 4u;
const TURN: f32 = 6.2831853;
// The share of a wave one pixel may cover before the wave starts to be
// lost, and by which it is gone.
const LOST_FROM: f32 = 0.15;
const LOST_BY: f32 = 0.5;

struct Waves {
    // Turns per unit of u and of v, the steepest slope, and where the
    // train is now, in turns.
    ripples: array<vec4<f32>, 8>,
    // Turns per unit of u and of v, the height of a crest in metres, and
    // where the train is now, in turns.
    swell: array<vec4<f32>, 4>,
    // The room for swell where a vertex says 1 and the height of all the
    // crests, in metres, and where the swell starts to fade and is gone.
    room: vec4<f32>,
};

@group(3) @binding(100) var<uniform> waves: Waves;

struct Rippled {
    // The way the surface climbs, times how steeply.
    slope: vec3<f32>,
    // The mean square slope of the waves too small to see.
    lost: f32,
};

// `kept` is the share of its height the swell has here.
fn ripple(position: vec3<f32>, uv: vec2<f32>, normal: vec3<f32>, kept: f32) -> Rippled {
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
    if kept > 0.0 {
        for (var index = 0u; index < SWELLS; index++) {
            let train = waves.swell[index];
            let way = train.x * u_grows + train.y * v_grows;
            let turns = fract(dot(train.xy, uv) + train.w);
            out.slope += way * TURN * train.z * kept * cos(turns * TURN);
        }
    }
    for (var index = 0u; index < TRAINS; index++) {
        let train = waves.ripples[index];
        let steepness = train.z;
        if steepness <= 0.0 {
            continue;
        }
        let way = train.x * u_grows + train.y * v_grows;
        let covered = max(abs(dot(train.xy, uv_across)), abs(dot(train.xy, uv_down)));
        let seen = 1.0 - smoothstep(LOST_FROM, LOST_BY, covered);
        let turns = fract(dot(train.xy, uv) + train.w);
        out.slope += normalize(way) * steepness * seen * cos(turns * TURN);
        out.lost += 0.5 * steepness * steepness * (1.0 - seen * seen);
    }
    return out;
}

// The share of its height the swell keeps at a vertex: less near the
// shore, where there is `room` for it, and far off.
fn swell_kept(position: vec3<f32>, room: f32) -> f32 {
    let crests = waves.room.y;
    if crests <= 0.0 {
        return 0.0;
    }
    let shallow = min(waves.room.x * room / crests, 1.0);
    let away = distance(position, view.world_position);
    return shallow * (1.0 - smoothstep(waves.room.z, waves.room.w, away));
}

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
    out.uv = vertex.uv;
    @if(VERTEX_COLORS)
    let room = vertex.color.a;
    @else
    let room = 1.0;
    let kept = swell_kept(out.world_position.xyz, room);
    var lift = 0.0;
    for (var index = 0u; index < SWELLS; index++) {
        let train = waves.swell[index];
        lift += train.z * sin(fract(dot(train.xy, vertex.uv) + train.w) * TURN);
    }
    out.world_position += vec4<f32>(out.world_normal * lift * kept, 0.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    // The colour carries how much of the swell is kept to the pixels.
    @if(VERTEX_COLORS)
    out.color = vec4<f32>(1.0, 1.0, 1.0, kept);
    @if(VERTEX_OUTPUT_INSTANCE_INDEX)
    out.instance_index = vertex_in.instance_index;
    @if(VISIBILITY_RANGE_DITHER)
    out.visibility_range_dither = mesh_functions::get_visibility_range_dither_level(
        vertex_in.instance_index, world_from_local[3]);
    return out;
}

@fragment
fn fragment(vertex_out: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var in = vertex_out;
    var kept = 0.0;
    @if(VERTEX_COLORS)
    kept = in.color.a;
    @if(VERTEX_COLORS)
    in.color = vec4<f32>(1.0);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    let rippled = ripple(in.world_position.xyz, in.uv, pbr_input.world_normal, kept);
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
