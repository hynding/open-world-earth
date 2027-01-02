// Lit ground with a fine pattern near the camera. Bevy's own shader for a lit
// surface, with the base colour changed before lighting.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions,
    mesh_view_bindings::{globals, view},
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
    // The way up, and in w how high the mesh's own zero is, in metres.
    up: vec4<f32>,
    // How steep the ground is where bare rock begins to show and where all of it is, in
    // metres up for each metre along; both 0 for a surface without. Then where u and v
    // start, in metres.
    steep: vec4<f32>,
    // Under the sea: the way up, and in w how high the mesh's own zero is over the sea as it
    // stands, in metres.
    sea_up: vec4<f32>,
    // How many metres one unit of u and of v are there, and where u and v start, in metres.
    sea_lies: vec4<f32>,
    // How strongly waves gather the light there: 0 where none of the ground is under the sea.
    dapples: vec4<f32>,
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
// Bluffs: the colours of their layers of sand, silt and gravel, how thick the layers are, in
// metres, thick ones and thin ones, and how far they bend up and down over how many metres.
const SAND_LAYER: vec3<f32> = vec3<f32>(0.36, 0.25, 0.15);
const SILT_LAYER: vec3<f32> = vec3<f32>(0.23, 0.145, 0.085);
const GRAVEL_LAYER: vec3<f32> = vec3<f32>(0.3, 0.24, 0.18);
const LAYERS: vec2<f32> = vec2<f32>(2.7, 0.55);
const BENDS: vec2<f32> = vec2<f32>(0.9, 24.0);
// How much of the picture's own colour is left on them, how far apart the gullies are, in
// metres, and how deep gullies, layers and stones are cut into them, in metres.
const OWN_LEFT: f32 = 0.3;
const GULLIES: vec2<f32> = vec2<f32>(3.4, 1.15);
const CUT: vec4<f32> = vec4<f32>(1.0, 0.3, 0.12, 0.05);
// The most a cut may tilt the surface.
const TILTED: f32 = 1.4;
// The waves that gather sunlight on the floor of the sea: how many of each go into 32 metres to
// the east and to the south, and how steep each is.
const RINGS: u32 = 8u;
const RING: array<vec3<f32>, 8> = array<vec3<f32>, 8>(
    vec3<f32>(9.0, 14.0, 0.05),
    vec3<f32>(-17.0, 11.0, 0.055),
    vec3<f32>(24.0, -13.0, 0.05),
    vec3<f32>(12.0, 31.0, 0.05),
    vec3<f32>(-38.0, 19.0, 0.045),
    vec3<f32>(29.0, 43.0, 0.04),
    vec3<f32>(-47.0, -36.0, 0.035),
    vec3<f32>(66.0, 17.0, 0.03),
);
const RINGS_REPEAT: f32 = 32.0;
// Straight waves that cross make a lattice of light. So each is bent here and there, no two alike:
// how many large and small bends go into the same metres, by how many turns they bend, and how much
// of their steepness comes and goes with them.
const RING_BENDS: vec2<f32> = vec2<f32>(7.0, 16.0);
const RING_BENT: vec2<f32> = vec2<f32>(2.2, 1.3);
const RING_COMES: f32 = 0.75;
const GRAVITY: f32 = 9.81;
// How far water bends light for each unit of slope, and how deep it is, in metres, where the
// light comes together: at the most, and how soon.
const BENDS_LIGHT: f32 = 0.25;
const GATHERS: vec2<f32> = vec2<f32>(3.6, 1.2);
// How sharp the brightest lines are, how bright they may be, and over how many metres of depth
// the net is lost.
const SOFT: f32 = 0.03;
const BRIGHTEST: f32 = 4.0;
const NET_LOST: f32 = 11.0;
// The share of a patch one pixel may cover before the patch starts to be lost,
// and by which it is gone.
const LOST_FROM: f32 = 0.3;
const LOST_BY: f32 = 0.9;
const TURN: f32 = 6.2831853;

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

// Asphalt: how large its stones are, in metres, and how much they differ in tone.
const STONES: vec2<f32> = vec2<f32>(0.011, 0.028);
const STONES_TONE: f32 = 0.34;
// Cracks and the lines of tar over older ones: how far they wind, in metres, half their width, and
// how much of the colour is left in them.
const CRACKS: vec3<f32> = vec3<f32>(0.9, 0.0035, 0.4);
const TARRED: vec3<f32> = vec3<f32>(7.5, 0.022, 0.42);
// Stains of oil: how far apart they may be, in metres, the share that is there, and what is left.
const OIL: vec3<f32> = vec3<f32>(2.9, 0.34, 0.66);
// Spots trodden into slabs: the same.
const SPOTS: vec3<f32> = vec3<f32>(0.42, 0.3, 0.62);
// From how light a colour on is paint on asphalt and not the asphalt, and how much is worn off.
const PAINTED: vec2<f32> = vec2<f32>(0.56, 0.64);
const WORN: f32 = 0.5;

// How much of a pixel, `pixel` metres wide, lies in winding lines: `lines` has how far they wind
// and half their width, in metres.
fn winding(at: vec2<f32>, lines: vec2<f32>, pixel: f32) -> f32 {
    let seen = min(2.0 * lines.y / max(pixel, 0.0001), 1.0);
    if seen < 0.06 {
        return 0.0;
    }
    let size = vec2<f32>(lines.x);
    let step = lines.x * 0.02;
    // The finer bends of it.
    let bent = at + 0.06 * lines.x * vec2<f32>(
        patches(at + 31.0, size * 0.21, 0.0), patches(at + 57.0, size * 0.19, 0.0));
    let here = patches(bent, size, 0.0);
    let slope = vec2<f32>(patches(bent + vec2<f32>(step, 0.0), size, 0.0),
        patches(bent + vec2<f32>(0.0, step), size, 0.0)) - here;
    let off = abs(here) * step / max(length(slope), 0.004);
    let half = max(pixel * 0.5, 0.0008);
    return clamp((lines.y + half - off) / (2.0 * half), 0.0, 1.0) * seen;
}

// How much of a pixel lies in round spots, one at most in each square of `every` metres, a share
// `there` of which have one, with a radius from `small` to `large` metres.
fn spotted(at: vec2<f32>, every: f32, there: f32, small: f32, large: f32, pixel: f32) -> f32 {
    let square = floor(at / every);
    if chance(square + 211.0) > there {
        return 0.0;
    }
    let radius = mix(small, large, chance(square + 97.0));
    let room = every - 2.0 * large;
    let middle = square * every + large
        + room * vec2<f32>(chance(square + 11.0), chance(square + 53.0));
    let ragged = 1.0 + 0.35 * patches(at + 71.0, vec2<f32>(radius * 0.8), pixel);
    let soft = max(radius * 0.3, pixel);
    return 1.0 - smoothstep(radius - soft, radius + soft, distance(at, middle) * ragged);
}

// What is left of the colour of asphalt, or of what is painted on it, and in y how much of it is
// tar, which is smooth.
fn asphalt(at: vec2<f32>, own: vec3<f32>, pixel: f32) -> vec2<f32> {
    let paint = smoothstep(PAINTED.x, PAINTED.y, max(own.r, own.g));
    let fine = patches(at, vec2<f32>(STONES.x), pixel);
    let coarse = patches(at + 3.0, vec2<f32>(STONES.y), pixel);
    let old = patches(at + 300.0, vec2<f32>(23.0, 19.0), pixel);
    var left = 1.0 + STONES_TONE * (0.5 * fine + 0.5 * coarse) * (1.0 - 0.7 * paint)
        + 0.1 * old + 0.09 * patches(at, vec2<f32>(2.3, 2.9), pixel);
    let oil = spotted(at, OIL.x, OIL.y, 0.09, 0.42, pixel) * (1.0 - paint);
    left *= mix(1.0, OIL.z, oil);
    // Older streets have cracks, and tar over the long ones.
    let cracked = smoothstep(0.05, 0.5, old + 0.5 * patches(at + 90.0, vec2<f32>(4.1), pixel));
    left *= mix(1.0, CRACKS.z, cracked * winding(at, CRACKS.xy, pixel));
    let long = smoothstep(-0.35, 0.05, patches(at + 500.0, vec2<f32>(13.0, 17.0), pixel));
    let tar = long * winding(at + 41.0, TARRED.xy, pixel);
    left *= mix(1.0, mix(TARRED.z, 0.2, paint), tar);
    // Paint goes where the stones stand out, and in patches.
    let gone = smoothstep(0.1, 0.55, 0.5 * coarse + 0.35 * fine
        + 0.55 * patches(at + 9.0, vec2<f32>(0.31, 0.27), pixel));
    left *= mix(1.0, 1.0 - WORN, gone * paint);
    return vec2<f32>(left, tar);
}

// What is left of the colour of a slab where it is cracked or has spots.
fn trodden(at: vec2<f32>, number: f32, pixel: f32) -> f32 {
    var left = 1.0 - (1.0 - SPOTS.z) * spotted(at, SPOTS.x, SPOTS.y, 0.006, 0.017, pixel);
    left *= 1.0 + 0.09 * patches(at, vec2<f32>(0.5, 0.7), pixel)
        + 0.12 * patches(at, vec2<f32>(0.006), pixel);
    if chance(vec2<f32>(number, 29.0)) < 0.13 {
        left *= mix(1.0, CRACKS.z, winding(at, vec2<f32>(1.7, 0.003), pixel));
    }
    return left;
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

// A number from -0.5 to 0.5 for each place on the floor of the sea that changes smoothly over one
// of `many` bends, and is the same again where the waves are.
fn bend_at(at: vec2<f32>, many: f32, salt: f32) -> f32 {
    let place = at * many / RINGS_REPEAT;
    let cell = floor(place);
    let within = place - cell;
    let share = within * within * (3.0 - 2.0 * within);
    let here = cell - many * floor(cell / many);
    let next = (here + 1.0) * step(here + 1.5, vec2<f32>(many));
    let off = salt * many;
    let foot = mix(chance(here + off), chance(vec2<f32>(next.x, here.y) + off), share.x);
    let top = mix(chance(vec2<f32>(here.x, next.y) + off), chance(next + off), share.x);
    return mix(foot, top, share.y) - 0.5;
}

// How much brighter than most a place on the floor of the sea is, `at` metres east and south
// under `deep` metres of water, where one pixel covers `pixel` metres. A ray that comes in at a
// wave is bent by its slope, and where the waves bend many to one place it is bright.
fn dappled(at: vec2<f32>, deep: f32, pixel: f32) -> f32 {
    let far = BENDS_LIGHT * GATHERS.x * (1.0 - exp(-deep / GATHERS.y));
    var turns: array<f32, 8>;
    var aside = vec2<f32>(0.0);
    var ring = RING;
    let bends = RING_BENT
        * vec2<f32>(bend_at(at, RING_BENDS.x, 1.0), bend_at(at, RING_BENDS.y, 2.0));
    for (var index = 0u; index < RINGS; index++) {
        let way = ring[index].xy / RINGS_REPEAT;
        let long = length(way);
        // Short waves go more slowly. The clock begins again every hour, so each goes a whole
        // number of times in that.
        let rate = round(sqrt(GRAVITY * long / TURN) * 3600.0) / 3600.0;
        turns[index] = dot(way, at) + 0.37 * f32(index * index) - fract(globals.time * rate);
        let bend = dot(bends, vec2<f32>(
            1.0 - 2.0 * f32(index % 2u),
            f32((index * 2u) % 3u) - 1.0,
        ));
        turns[index] += bend;
        ring[index].z *= 1.0 + RING_COMES * bend;
        ring[index].z *= 1.0 - smoothstep(0.15, 0.5, pixel * long);
        aside += ring[index].z * cos(turns[index] * TURN) * way / long;
    }
    // From where on the surface the light here comes, nearly.
    let from_there = far * aside;
    var gathers = vec3<f32>(0.0);
    for (var index = 0u; index < RINGS; index++) {
        let way = ring[index].xy / RINGS_REPEAT;
        let long = length(way);
        let turn = turns[index] + dot(way, from_there);
        let bend = ring[index].z * TURN / long * sin(turn * TURN);
        gathers += bend * vec3<f32>(way.x * way.x, way.x * way.y, way.y * way.y);
    }
    let across = vec3<f32>(1.0, 0.0, 1.0) + far * gathers;
    let area = across.x * across.z - across.y * across.y;
    return min(1.0 / sqrt(area * area + SOFT), BRIGHTEST);
}

// How much sooner than other patches the stones in a bluff are lost: their relief is as fine
// as a few pixels from some metres away, and glitters.
const STONES_LOST: f32 = 6.0;

struct Bluff {
    color: vec3<f32>,
    // How far the rock stands out, in metres.
    out: f32,
};

// The face of a bluff `along` metres along it and `high` metres up, where one pixel covers
// `pixel` metres.
fn bluff(along: f32, high: f32, pixel: f32) -> Bluff {
    let bent = high + BENDS.x * patches(vec2<f32>(along, 7.0), vec2<f32>(BENDS.y, 9.0), pixel);
    // Each layer has its own colour, thickness and hardness all along the bluff.
    let thick = patches(vec2<f32>(3.0, bent), vec2<f32>(9.0, LAYERS.x), pixel);
    let thin = patches(vec2<f32>(11.0, bent), vec2<f32>(9.0, LAYERS.y), pixel);
    let rough = patches(vec2<f32>(along, high), vec2<f32>(0.5, 0.35), pixel);
    let stones = patches(vec2<f32>(along, high) + 31.0, vec2<f32>(0.12, 0.09),
        pixel * STONES_LOST);
    // Gullies run down, wander a little, and are narrower than the ribs between them.
    let wander = 0.8 * patches(vec2<f32>(along, high) + 5.0, vec2<f32>(4.0, 6.0), pixel);
    let wide = patches(vec2<f32>(along + wander, high), vec2<f32>(GULLIES.x, 17.0), pixel);
    let fine = patches(vec2<f32>(along + wander, high), vec2<f32>(GULLIES.y, 8.0), pixel);
    let rib = 1.0 - abs(wide) + 0.4 * fine;
    var out: Bluff;
    let layer = thick + 0.45 * thin;
    out.color = mix(SILT_LAYER, SAND_LAYER, smoothstep(-0.55, 0.45, layer));
    out.color = mix(out.color, GRAVEL_LAYER, smoothstep(0.35, 0.8, thin - 0.3 * thick));
    out.color *= (0.66 + 0.42 * rib) * (1.0 + 0.22 * rough + 0.2 * stones);
    out.out = CUT.x * rib + CUT.y * layer + CUT.z * rough + CUT.w * stones;
    return out;
}

// The normal of a surface at `position` that stands `out` metres further out than it is.
fn cut(normal: vec3<f32>, position: vec3<f32>, out: f32) -> vec3<f32> {
    let across = dpdx(position);
    let down = dpdy(position);
    let one = cross(down, normal);
    let two = cross(normal, across);
    // Browsers refuse a shader that takes a slope where some pixels have already returned, so
    // this comes before anything is decided.
    let slope = dpdx(out) * one + dpdy(out) * two;
    let area = dot(across, one);
    if abs(area) < 1.0e-12 {
        return normal;
    }
    var tilt = slope / area;
    tilt *= min(1.0, TILTED / max(length(tilt), 0.001));
    return normalize(normal - tilt);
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
    // On a wall the places on the map hardly change from pixel to pixel, and the height does.
    let on_wall = max(wide, max(length(dpdx(in.world_position.xyz)),
        length(dpdy(in.world_position.xyz))));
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
            if along < grain.depth.z {
                laid *= trodden(vec2<f32>(along, at.y), floor(along / grain.depth.y), wide);
            }
            if along >= grain.depth.z {
                laid = slab(along - grain.depth.z, grain.depth.w, BOARD_TONE, wide);
            }
            pbr_input.material.base_color =
                vec4<f32>(pbr_input.material.base_color.rgb * mix(1.0, laid, near), 1.0);
        }
        if grain.depth.y > 0.0 && at.x < 0.0 {
            let laid = asphalt(at, own, wide);
            pbr_input.material.base_color = vec4<f32>(own * mix(1.0, laid.x, near), 1.0);
            pbr_input.material.perceptual_roughness *= mix(1.0, 0.7, laid.y * near);
        }
    }
    @if(VERTEX_UVS_A)
    if grain.steep.y > 0.0 {
        let up = grain.up.xyz;
        let normal = normalize(pbr_input.world_normal);
        let level = clamp(dot(normal, up), 0.05, 1.0);
        let steep = sqrt(1.0 - level * level) / level;
        // What grows on a slope holds on to it a while longer.
        let own = pbr_input.material.base_color.rgb;
        let green = smoothstep(0.0, 0.25, (own.g - own.r) / max(max(own.r, own.g), 0.001));
        let ragged = 0.17 * patches(at + 3.0, vec2<f32>(3.1, 2.7), wide)
            + 0.15 * patches(at + 13.0, vec2<f32>(0.9, 0.8), wide)
            + 0.1 * patches(at + 23.0, vec2<f32>(0.25, 0.22), wide);
        let bare = smoothstep(grain.steep.x, grain.steep.y, steep + ragged - 0.12 * green);
        var foot = vec3<f32>(0.0);
        @if(VERTEX_OUTPUT_INSTANCE_INDEX)
        foot = mesh_functions::get_world_from_local(in.instance_index)[3].xyz;
        let high = dot(in.world_position.xyz - foot, up) + grain.up.w;
        // Seen from the south and north, and from the west and east.
        let out_east = normalize(cross(vec3<f32>(0.0, 0.0, 1.0), up));
        let out_north = cross(up, out_east);
        let faces = abs(vec2<f32>(dot(normal, out_north), dot(normal, out_east)));
        let share = smoothstep(0.35, 0.65, faces.y / max(faces.x + faces.y, 0.001));
        var rock = own;
        var stands = 0.0;
        if bare > 0.0 {
            let one = bluff(at.x + grain.steep.z, high, on_wall);
            let two = bluff(at.y + grain.steep.w + 400.0, high, on_wall);
            rock = mix(one.color, two.color, share);
            stands = mix(one.out, two.out, share);
        }
        let tilted = cut(pbr_input.N, in.world_position.xyz, stands);
        if bare > 0.0 {
            let bright = dot(own, vec3<f32>(0.33)) / 0.2;
            var shown = mix(rock, own, OWN_LEFT) * clamp(0.75 + 0.25 * bright, 0.7, 1.25);
            // How much of the light of day comes to the rock there, as in a cave.
            @if(VERTEX_COLORS)
            shown = shown * in.color.a;
            pbr_input.material.base_color = vec4<f32>(mix(own, shown, bare), 1.0);
            // Not cut deeper where it begins: that would raise a rim round every patch of it.
            // Where rock lies level, as a ceiling does, it faces neither way, and the two do not
            // meet. And little sun comes in where the light of day hardly does, whichever way a
            // stone leans.
            var cuts = bare * smoothstep(0.1, 0.4, faces.x + faces.y);
            @if(VERTEX_COLORS)
            cuts = cuts * in.color.a;
            pbr_input.N = normalize(mix(pbr_input.N, tilted, cuts));
        }
    }
    @if(VERTEX_UVS_A)
    if grain.dapples.x > 0.0 {
        var foot = vec3<f32>(0.0);
        @if(VERTEX_OUTPUT_INSTANCE_INDEX)
        foot = mesh_functions::get_world_from_local(in.instance_index)[3].xyz;
        let deep = -dot(in.world_position.xyz - foot, grain.sea_up.xyz) - grain.sea_up.w;
        if deep > 0.0 {
            let lies = in.uv * grain.sea_lies.xy + grain.sea_lies.zw;
            let much = grain.dapples.x * exp(-deep / NET_LOST);
            let bright = mix(1.0, dappled(lies, deep, wide), much);
            pbr_input.material.base_color =
                vec4<f32>(pbr_input.material.base_color.rgb * bright, 1.0);
        }
    }
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
