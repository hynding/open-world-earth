// A lit surface that waves cross. Bevy's own shader for a lit surface, with
// the surface lifted by the swell, and the normal tilted and the roughness
// raised by swell and ripples before lighting.

import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, FragmentOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::{globals, view},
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
// Foam: its colour, how rough it is, how many trains a crest is made of, how much a short
// one counts against the one before, and over how much of its height a crest turns white.
const FOAM: vec3<f32> = vec3<f32>(0.82, 0.87, 0.88);
const FOAM_ROUGHNESS: f32 = 0.9;
const CRESTS: u32 = 7u;
const SHORTER: f32 = 0.86;
const ALL_WHITE: f32 = 0.45;
// How much of what is under it a crest hides that breaks.
const CREST_HIDES: f32 = 0.85;
// How deep the sea is where it has most drifting foam and where it has none, in metres, how
// wide its lines are there, and the most it hides.
const SHALLOW: vec2<f32> = vec2<f32>(0.5, 2.8);
const LACE: f32 = 0.19;
const LACE_HIDES: f32 = 0.5;
// How many of the finest bubbles go along one of the small ones, a whole number so that they
// repeat with them, and how much of the foam is open between them.
const FROTH: f32 = 6.0;
const FROTH_OPEN: f32 = 0.85;
// The surf as it is seen from afar, where nobody draws each breaker: how deep it is where waves
// break and where they are all foam, in metres, how many of them there are over the first metre
// of depth, the most of a line that is white, and how far off it starts to show and is whole.
const BREAKS_M: vec2<f32> = vec2<f32>(1.9, 0.9);
const BREAKERS: f32 = 2.4;
const SURF_WHITE: f32 = 0.85;
const SURF_FROM_M: vec2<f32> = vec2<f32>(90.0, 220.0);
// How long the stretch of a breaker is that breaks at once, in metres.
const BREAKS_LONG_M: f32 = 38.0;
// The wind does not lie evenly on the sea: how large its patches are in metres, how steep its
// waves are in the calmest and the roughest, and by how many turns a patch holds them back.
const GUSTS_LONG_M: f32 = 140.0;
const GUSTS: vec2<f32> = vec2<f32>(0.15, 1.55);
const HELD_TURNS: f32 = 0.8;
// Straight crests that cross make a lattice, and the sun glints in it as in a grid. So each
// train is bent a little here and there, no two alike: how long the bends are in metres, large
// ones and small ones, and by how many turns from end to end.
const BENDS_LONG_M: vec2<f32> = vec2<f32>(9.0, 2.6);
const BENDS_TURNS: vec2<f32> = vec2<f32>(1.1, 0.7);
// The same of the finest waves, and how much of their steepness comes and goes with it.
const FINE_BENDS_LONG_M: f32 = 0.42;
const FINE_BENDS_TURNS: f32 = 1.5;
const FINE_COMES: f32 = 1.7;
// How large the large bubbles are, as in water.rs, in metres.
const BUBBLE_M: f32 = 1.25;
// The white edge of the water on the sand, in metres of depth.
const EDGE_M: f32 = 0.14;
// Over how many metres of depth the sea hides most of what it ever does, and the least.
const CLEAR_M: f32 = 0.32;
const HIDES_LEAST: f32 = 0.1;
// Rip currents: the colour of the sand their water carries, how much of it there is at most, how
// much of what is under it that hides, how much of the surf they keep from breaking, and between
// which depths they fade in from the sand and out to sea, in metres.
const SANDY: vec3<f32> = vec3<f32>(0.23, 0.2, 0.125);
const SANDY_MOST: f32 = 0.62;
const SANDY_HIDES: f32 = 0.88;
const RIP_HOLDS: f32 = 0.9;
const RIP_FROM_M: vec2<f32> = vec2<f32>(0.1, 0.9);
const RIP_TO_M: vec2<f32> = vec2<f32>(3.0, 6.5);
// How large the clouds of sand are, in metres.
const CLOUDS_LONG_M: f32 = 17.0;
// The most waves stand over the still sea, as a share of how deep it is with the tide: their
// troughs would bare the bed.
const HIGH_BY_DEPTH: f32 = 0.5;

struct Waves {
    // Turns per unit of u and of v, the steepest slope, and where the
    // train was when the clock was read, in turns.
    ripples: array<vec4<f32>, 8>,
    // Turns per unit of u and of v, the height of a crest in metres, and
    // where the train was when the clock was read, in turns.
    swell: array<vec4<f32>, 4>,
    // How many turns each train goes by in a second: the ripples, and then the swell.
    rates: array<vec4<f32>, 3>,
    // The room for swell where a vertex says 1 and the height of all the
    // crests, in metres, and where the swell starts to fade and is gone.
    room: vec4<f32>,
    // How many times its spread the sea is high where a crest breaks, the share of it that
    // is white, how much of the foam lies here, and how much of the shallows is foam.
    foam: vec4<f32>,
    // How many bubbles of the foam in the shallows go into a unit of u and of v, large ones
    // and small ones.
    bubbles: vec4<f32>,
    // How deep it is where a vertex says 0 and where it says 1, in metres, what the clock showed
    // when it was read, in seconds, and by what share of its distance the surface counts as nearer.
    depths: vec4<f32>,
    // How strong the rip currents are, 0 to 1.
    rips: vec4<f32>,
};

@group(3) @binding(100) var<uniform> waves: Waves;

// Where a train is now that was at `then` when the clock was read, in turns. The swell comes
// after the ripples.
fn turned(then: f32, train: u32) -> f32 {
    return then - (globals.time - waves.depths.z) * waves.rates[train / 4u][train % 4u];
}

struct Rippled {
    // The way the surface climbs, times how steeply.
    slope: vec3<f32>,
    // The mean square slope of the waves too small to see.
    lost: f32,
    // How much of the surface is foam, 0 to 1.
    foam: f32,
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

// Two numbers from 0 to 1 for each whole place, the same every time.
fn lots(place: vec2<f32>) -> vec2<f32> {
    let bits = vec2<u32>(vec2<i32>(place));
    var n = bits.x * 374761393u + bits.y * 668265263u;
    n = (n ^ (n >> 13u)) * 1274126177u;
    n = n ^ (n >> 16u);
    return vec2<f32>(f32(n & 0xffffu), f32((n * 48271u) >> 16u)) / 65535.0;
}

// How much nearer the middle of the nearest bubble is than that of the next, 0 on the rim
// between them, where `across` bubbles repeat.
fn off_rim(place: vec2<f32>, across: vec2<f32>) -> f32 {
    let cell = floor(place);
    let within = place - cell;
    var nearest = 9.0;
    var next = 9.0;
    for (var near = 0; near < 9; near++) {
        let aside = vec2<f32>(f32(near % 3 - 1), f32(near / 3 - 1));
        let one = cell + aside;
        let away = distance(aside + lots(one - across * floor(one / across)), within);
        next = min(next, max(away, nearest));
        nearest = min(nearest, away);
    }
    return next - nearest;
}

// How much of the surface is foam where the trains are `at`, in turns, and as much of each is
// `seen`, 0 to 1. The sea breaks where many crests come together, and what is left of the
// surf drifts about the shallows in a net of lines, where it is not `deep`, in metres.
fn foam_of(at: array<f32, 8>, seen: array<f32, 8>, uv: vec2<f32>, deep: f32) -> f32 {
    var trains = at;
    var shown = seen;
    let sea = waves.foam;
    var high = 0.0;
    var spread = 0.0;
    var clear = 0.0;
    var weight = 1.0;
    for (var index = 0u; index < CRESTS; index++) {
        high += weight * shown[index] * sin(trains[index] * TURN);
        spread += 0.5 * weight * weight;
        clear += 0.5 * weight * weight * shown[index] * shown[index];
        weight *= SHORTER;
    }
    // What is too far off to see one by one is white by its share.
    let crest = smoothstep(sea.x - ALL_WHITE, sea.x + 0.2 * ALL_WHITE, high / sqrt(spread));
    var foam = mix(sea.y, crest, clear / spread) * CREST_HIDES * step(0.0005, sea.y);
    let near_shore = 1.0 - smoothstep(SHALLOW.x, SHALLOW.y, deep);
    let much = near_shore * sea.w;
    if much > 0.0 {
        // The waves carry it to and fro and bend it.
        let swung = vec2<f32>(
            sin(trains[1] * TURN) + 0.5 * sin(trains[3] * TURN) + 0.25 * sin(trains[5] * TURN),
            cos(trains[2] * TURN) + 0.5 * cos(trains[4] * TURN) + 0.25 * cos(trains[6] * TURN),
        );
        let patchy = 0.5 + 0.3 * sin(trains[1] * TURN) * sin(trains[2] * TURN + 1.0)
            + 0.2 * sin(trains[3] * TURN + 2.0);
        // Water under it goes in eddies, which bend its lines.
        let eddies = uv * waves.bubbles.zw + 0.7 * swung;
        let bent = vec2<f32>(
            patches(eddies * 2.0, waves.bubbles.zw * 2.0),
            patches(eddies * 2.0 + 17.0, waves.bubbles.zw * 2.0),
        ) - 0.5;
        let small = off_rim(eddies + 0.9 * bent, waves.bubbles.zw);
        let torn = bent * 0.5;
        let large = off_rim(uv * waves.bubbles.xy + 0.3 * swung + torn, waves.bubbles.xy);
        let clump = off_rim(uv * waves.bubbles.xy * 0.25 + 0.1 * swung + 0.4 * torn, waves.bubbles.xy * 0.25);
        let thick = max(2.6 * patchy - 0.9, 0.0) * (1.25 - 1.6 * clump);
        let width = LACE * much * max(thick, 0.02);
        let whole = max(
            1.0 - smoothstep(0.0, width * 1.7, large + 0.25 * small),
            0.7 * (1.0 - smoothstep(0.0, width * 1.2, small + 0.7 * large)),
        );
        // From close by it is froth: bubbles on bubbles, with water between them at its edges.
        let fine = off_rim(uv * waves.bubbles.zw * FROTH + 1.6 * swung, waves.bubbles.zw * FROTH);
        let lines = whole * mix(1.0, 1.0 - smoothstep(0.0, 0.55, fine - 0.5 * whole), FROTH_OPEN);
        foam = max(foam, mix(width, lines, shown[5]) * LACE_HIDES * smoothstep(0.0, 0.3, much));
    }
    return foam * sea.z;
}

// How much of the surface is surf where it is `deep` metres, `deepens` by so many from one pixel
// to the next, and is `away` from the eye. Waves slow
// down as it gets shallower, so their crests lie along the shore. Each is white where it
// breaks and leaves foam behind it, one stretch of it sooner than the next.
fn surf_of(deep: f32, deepens: f32, away: f32, uv: vec2<f32>) -> f32 {
    let far = smoothstep(SURF_FROM_M.x, SURF_FROM_M.y, away);
    // How many come after the one that is at the edge.
    let root = sqrt(max(deep, 0.0));
    let along = BREAKERS * root - turned(waves.swell[0].w, TRAINS);
    let covered = BREAKERS * 0.5 * deepens / max(root, 0.1);
    // Stretches of a crest, and shorter ones on them, as many as join over the edges of tiles.
    let wide = max(round(waves.bubbles.xy * BUBBLE_M / BREAKS_LONG_M), vec2<f32>(1.0));
    let uneven = 0.6 * patches(uv * wide, wide) + 0.4 * patches(uv * wide * 3.0, wide * 3.0);
    let breaks_m = mix(BREAKS_M.y, BREAKS_M.x, uneven) * (0.5 + 0.7 * waves.foam.w);
    let breaking = 1.0 - smoothstep(0.75 * breaks_m, breaks_m, deep);
    let behind = fract(along);
    let line = pow(1.0 - behind, 2.5) * smoothstep(0.0, 0.06, behind);
    let trail = 0.22 * (1.0 - behind) * uneven;
    let white = mix(max(line, trail), 0.3, smoothstep(0.35, 0.9, covered));
    let edge = 0.6 * (1.0 - smoothstep(0.3 * EDGE_M, EDGE_M, deep)) * smoothstep(-0.05, 0.0, deep);
    return far * max(white * breaking * SURF_WHITE, edge) * step(0.001, waves.foam.w);
}

// How much of a rip current there is where the sea is `deep` metres and a vertex says it is
// `within` one, 0 to 1. Its edges are torn, and the sand in it goes in clouds.
fn rip_of(within: f32, deep: f32, uv: vec2<f32>) -> f32 {
    let wide = max(round(waves.bubbles.xy * BUBBLE_M / CLOUDS_LONG_M), vec2<f32>(1.0));
    let cloud = 0.65 * patches(uv * wide, wide) + 0.35 * patches(uv * wide * 3.0, wide * 3.0);
    let torn = smoothstep(0.1, 0.75, within + 0.5 * (cloud - 0.5));
    let depth = smoothstep(RIP_FROM_M.x, RIP_FROM_M.y, deep)
        * (1.0 - smoothstep(RIP_TO_M.x, RIP_TO_M.y, deep));
    return torn * depth * (0.55 + 0.6 * cloud) * waves.rips.x;
}

// A number from 0 to 1 for each place that changes smoothly over about one unit, where `across`
// of them repeat.
fn patches(place: vec2<f32>, across: vec2<f32>) -> f32 {
    let cell = floor(place);
    let part = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), place - cell);
    let low = mix(lot(cell, across), lot(cell + vec2<f32>(1.0, 0.0), across), part.x);
    let high = mix(
        lot(cell + vec2<f32>(0.0, 1.0), across),
        lot(cell + vec2<f32>(1.0, 1.0), across),
        part.x,
    );
    return mix(low, high, part.y);
}

fn lot(cell: vec2<f32>, across: vec2<f32>) -> f32 {
    return lots(cell - across * floor(cell / across)).x;
}

// `kept` is the share of its height the swell has here, where it is `deep` metres.
fn ripple(
    position: vec3<f32>,
    uv: vec2<f32>,
    normal: vec3<f32>,
    kept: f32,
    deep: f32,
    rip: f32,
) -> Rippled {
    // How u and v grow over the surface, from how they grow over the screen.
    let across = dpdx(position);
    let down = dpdy(position);
    let uv_across = dpdx(uv);
    let uv_down = dpdy(uv);
    let deepens = fwidth(deep);
    let one = cross(down, normal);
    let two = cross(normal, across);
    let area = dot(across, one);
    var out = Rippled(vec3<f32>(0.0), 0.0, 0.0);
    if abs(area) < 1.0e-20 {
        return out;
    }
    let u_grows = (one * uv_across.x + two * uv_down.x) / area;
    let v_grows = (one * uv_across.y + two * uv_down.y) / area;
    if kept > 0.0 {
        for (var index = 0u; index < SWELLS; index++) {
            let train = waves.swell[index];
            let way = train.x * u_grows + train.y * v_grows;
            let turns = fract(dot(train.xy, uv) + turned(train.w, TRAINS + index));
            out.slope += way * TURN * train.z * kept * cos(turns * TURN);
        }
    }
    let grows = Grows(u_grows, v_grows, uv_across, uv_down);
    // How hard the wind blows on this place of the sea, and how far it holds back the waves:
    // without it their crests run on for kilometres, as straight as a comb.
    var gust = 1.0;
    var held = 0.0;
    var bends = vec2<f32>(0.0);
    if waves.foam.z > 0.0 {
        let wide = max(round(waves.bubbles.xy * BUBBLE_M / GUSTS_LONG_M), vec2<f32>(1.0));
        let patch_large = patches(uv * wide, wide);
        let patch_small = patches(uv * wide * 3.0 + 0.5, wide * 3.0);
        gust = mix(GUSTS.x, GUSTS.y, 0.5 * (patch_large + patch_small));
        held = HELD_TURNS * (patch_large + 0.4 * patch_small);
        let bent = max(round(waves.bubbles.xyxy * BUBBLE_M / BENDS_LONG_M.xxyy), vec4<f32>(1.0));
        bends = BENDS_TURNS
            * (vec2<f32>(patches(uv * bent.xy, bent.xy), patches(uv * bent.zw, bent.zw)) - 0.5);
    }
    // Where each train is, in turns, for those after it to follow.
    var at: array<f32, 8>;
    var seen: array<f32, 8>;
    for (var index = 0u; index < TRAINS; index++) {
        let train = waves.ripples[index];
        // The long ones by the large bends, the short ones by the small ones too.
        let way = vec2<f32>(
            1.0 - 2.0 * f32(index % 2u),
            (f32((index * 2u) % 3u) - 1.0) * f32(index) / f32(TRAINS - 1u),
        );
        at[index] = fract(dot(train.xy, uv) + turned(train.w, index) + held + dot(bends, way));
        let covered = max(abs(dot(train.xy, uv_across)), abs(dot(train.xy, uv_down)));
        seen[index] = 1.0 - smoothstep(LOST_FROM, LOST_BY, covered);
        var turns = at[index];
        var steepness = train.z * gust;
        if index >= FOLLOWS {
            let longer = at[index - FOLLOWS] * TURN;
            turns += BENT_TURNS * sin(longer);
            steepness *= (1.0 + GROUPED * cos(longer)) * EVENED;
        }
        out = with_wave(out, train.xy, turns, steepness, grows);
    }
    // The finest of all, which only show close by. They are whole numbers of the shortest
    // trains, so they join over the edges of tiles as those do.
    // What bends them, where the sea is near enough for them to be seen.
    var fine = vec2<f32>(0.5);
    if waves.foam.z > 0.0 && seen[TRAINS - 1u] > 0.5 {
        let wide = max(round(waves.bubbles.xy * BUBBLE_M / FINE_BENDS_LONG_M), vec2<f32>(1.0));
        fine = vec2<f32>(patches(uv * wide, wide), patches(uv * wide + 7.5, wide));
    }
    for (var index = TRAINS - FINEST; index < TRAINS; index++) {
        let train = waves.ripples[index];
        let across = waves.ripples[index - 1u];
        let own = mix(fine.x, fine.y, 0.5 * f32(index + FINEST - TRAINS));
        let turns = FINER * at[index] - at[index - 1u] + FINE_BENDS_TURNS * (own - 0.5);
        let bent = turns + 2.0 * BENT_TURNS * sin(at[index - FOLLOWS] * TURN);
        let steepness = train.z * FINEST_SHARE * (1.0 + FINE_COMES * (0.5 - own));
        out = with_wave(out, FINER * train.xy - across.xy, bent, steepness, grows);
    }
    if waves.foam.z > 0.0 {
        out.foam = foam_of(at, seen, uv, deep);
        if deep < BREAKS_M.x * 1.3 {
            let away = distance(position, view.world_position);
            let breaks = 1.0 - RIP_HOLDS * min(rip * 1.4, 1.0);
            out.foam = max(out.foam, surf_of(deep, deepens, away, uv) * waves.foam.z * breaks);
        }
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
// shore, where there is `room_m` for it, and far off.
fn swell_kept(position: vec3<f32>, room_m: f32) -> f32 {
    let crests = waves.room.y;
    if crests <= 0.0 {
        return 0.0;
    }
    let shallow = min(room_m / crests, 1.0);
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
    var room_m = waves.room.x;
    @if(VERTEX_COLORS)
    room_m *= vertex.color.a;
    @if(VERTEX_COLORS)
    if waves.foam.z > 0.0 {
        let deep = mix(waves.depths.x, waves.depths.y, vertex.color.r);
        room_m = min(room_m, max(deep, 0.0) * HIGH_BY_DEPTH);
    }
    let kept = swell_kept(out.world_position.xyz, room_m);
    var lift = 0.0;
    for (var index = 0u; index < SWELLS; index++) {
        let train = waves.swell[index];
        lift += train.z * sin(fract(dot(train.xy, vertex.uv) + turned(train.w, TRAINS + index)) * TURN);
    }
    out.world_position += vec4<f32>(out.world_normal * lift * kept, 0.0);
    out.position = position_world_to_clip(out.world_position.xyz);
    // As in nearer.wesl.
    out.position.z *= 1.0 + waves.depths.w;
    // The colour carries how much of the swell is kept, how deep it is and what is not in a rip
    // current to the pixels.
    @if(VERTEX_COLORS)
    out.color = vec4<f32>(vertex.color.r, vertex.color.g, 1.0, kept);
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
    var deep = 1000.0;
    var rip = 0.0;
    @if(VERTEX_COLORS)
    kept = in.color.a;
    @if(VERTEX_COLORS)
    deep = mix(waves.depths.x, waves.depths.y, in.color.r);
    @if(VERTEX_COLORS)
    if waves.rips.x * waves.foam.z > 0.0 && in.color.g < 0.995 {
        rip = rip_of(1.0 - in.color.g, deep, in.uv);
    }
    @if(VERTEX_COLORS)
    in.color = vec4<f32>(1.0);
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );
    let rippled = ripple(in.world_position.xyz, in.uv, pbr_input.world_normal, kept, deep, rip);
    let up = pbr_input.N;
    pbr_input.N = mirrors_the_sky(normalize(up - rippled.slope), up, pbr_input.V);
    // Roughness squared is the surface's own spread of slopes, and squared
    // again is their mean square, to which the lost waves are added.
    let own = pow(pbr_input.material.perceptual_roughness, 4.0);
    pbr_input.material.perceptual_roughness = min(pow(own + rippled.lost, 0.25), 1.0);
    if waves.foam.z > 0.0 {
        let hides = 1.0 - (1.0 - HIDES_LEAST) * exp(-max(deep, 0.0) / CLEAR_M);
        pbr_input.material.base_color.a *= hides;
        let sandy = SANDY_MOST * rip;
        let clear = pbr_input.material.base_color;
        pbr_input.material.base_color =
            vec4<f32>(mix(clear.rgb, SANDY, sandy), mix(clear.a, max(clear.a, SANDY_HIDES), sandy));
    }
    if rippled.foam > 0.0 {
        let under = pbr_input.material.base_color;
        pbr_input.material.base_color =
            vec4<f32>(mix(under.rgb, FOAM, rippled.foam), mix(under.a, 1.0, rippled.foam));
        pbr_input.material.perceptual_roughness =
            mix(pbr_input.material.perceptual_roughness, FOAM_ROUGHNESS, rippled.foam);
    }
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
