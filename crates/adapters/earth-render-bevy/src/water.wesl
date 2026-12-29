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
// Waves at sea come in groups with short crests, and never in even rows. So each train but
// the longest follows the one this many before it: it is bent by so many turns, and higher
// by so much of itself where that one is high. The last keeps the slope of the sea.
const FOLLOWS: u32 = 2u;
const BENT_TURNS: f32 = 0.22;
const GROUPED: f32 = 0.6;
const EVENED: f32 = 0.92;
// How many trains have a finer one that goes with them, how many times as short that is, and
// the share of their steepness it has.
const FINEST: u32 = 3u;
const FINER: f32 = 5.0;
const FINEST_SHARE: f32 = 0.6;
// How steeply what the surface mirrors climbs at the least, as a share of its way.
const LEAST_CLIMB: f32 = 0.15;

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

// How a wave's turns grow: over the surface with u and with v, in metres, and over the
// screen, for a pixel to the right and one down.
struct Grows {
    u: vec3<f32>,
    v: vec3<f32>,
    uv_across: vec2<f32>,
    uv_down: vec2<f32>,
};

// What there is with one more wave: `way` turns per unit of u and v, `turns` along it.
fn with_wave(before: Rippled, way: vec2<f32>, turns: f32, steepness: f32, grows: Grows) -> Rippled {
    if steepness <= 0.0 {
        return before;
    }
    let covered = max(abs(dot(way, grows.uv_across)), abs(dot(way, grows.uv_down)));
    let seen = 1.0 - smoothstep(LOST_FROM, LOST_BY, covered);
    let climbs = normalize(way.x * grows.u + way.y * grows.v);
    var out = before;
    out.slope += climbs * steepness * seen * cos(turns * TURN);
    out.lost += 0.5 * steepness * steepness * (1.0 - seen * seen);
    return out;
}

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
    let grows = Grows(u_grows, v_grows, uv_across, uv_down);
    // Where each train is, in turns, for those after it to follow.
    var at: array<f32, 8>;
    for (var index = 0u; index < TRAINS; index++) {
        let train = waves.ripples[index];
        at[index] = fract(dot(train.xy, uv) + train.w);
        var turns = at[index];
        var steepness = train.z;
        if index >= FOLLOWS {
            let longer = at[index - FOLLOWS] * TURN;
            turns += BENT_TURNS * sin(longer);
            steepness *= (1.0 + GROUPED * cos(longer)) * EVENED;
        }
        out = with_wave(out, train.xy, turns, steepness, grows);
    }
    // The finest of all, which only show close by. They are whole numbers of the shortest
    // trains, so they join over the edges of tiles as those do.
    for (var index = TRAINS - FINEST; index < TRAINS; index++) {
        let train = waves.ripples[index];
        let across = waves.ripples[index - 1u];
        let turns = FINER * at[index] - at[index - 1u];
        let bent = turns + 2.0 * BENT_TURNS * sin(at[index - FOLLOWS] * TURN);
        out = with_wave(out, FINER * train.xy - across.xy, bent, train.z * FINEST_SHARE, grows);
    }
    return out;
}

// The normal `tilted`, turned back as far as it takes for what the surface mirrors to be at
// or over the horizon. A wave that leans away mirrors the next one, which has the sky's
// colour as well, and not the ground, which is all the surroundings hold below.
fn mirrors_the_sky(tilted: vec3<f32>, up: vec3<f32>, to_eye: vec3<f32>) -> vec3<f32> {
    let mirrored = reflect(-to_eye, tilted);
    let climbs = dot(mirrored, up);
    if climbs >= LEAST_CLIMB || dot(to_eye, up) <= 0.0 {
        return tilted;
    }
    let level = mirrored - up * climbs;
    return normalize(to_eye + normalize(level + up * LEAST_CLIMB));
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
    let up = pbr_input.N;
    pbr_input.N = mirrors_the_sky(normalize(up - rippled.slope), up, pbr_input.V);
    // Roughness squared is the surface's own spread of slopes, and squared
    // again is their mean square, to which the lost waves are added.
    let own = pow(pbr_input.material.perceptual_roughness, 4.0);
    pbr_input.material.perceptual_roughness = min(pow(own + rippled.lost, 0.25), 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
