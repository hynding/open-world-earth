// What a surface is of, seen from close by: cloth in creases, skin, hair, paint under a clear
// coat, and clear glass. All of it is worked out from the place on the mesh, so that it stays on
// whoever wears it, and needs no picture. Bevy's own shader for a lit surface does the rest.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_functions,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

// Which finish it is, and the way up: see finish.rs.
@group(3) @binding(100) var<uniform> finish: vec4<f32>;

const SKIN: f32 = 1.0;
const CLOTH: f32 = 2.0;
const DENIM: f32 = 3.0;
const HAIR: f32 = 4.0;
const LACQUER: f32 = 5.0;
const GLASS: f32 = 6.0;

// A pattern is whole where a pixel on the surface is narrower than the first of these shares of
// its size, and gone from the second on.
const LOST: vec2<f32> = vec2<f32>(0.25, 0.7);

// Folds of cloth: how far it is from one to the next each way, in metres, for what hangs and for
// what goes round legs, and for the small ones between them, how deep they are, in metres, how much
// darker their bottoms are, and the most they tilt the cloth.
const HANGS: vec3<f32> = vec3<f32>(0.075, 0.19, 0.075);
const GOES_ROUND: vec3<f32> = vec3<f32>(0.14, 0.088, 0.14);
const WRINKLES: vec3<f32> = vec3<f32>(0.034, 0.05, 0.034);
const CREASED_M: vec2<f32> = vec2<f32>(0.015, 0.0028);
const CREASED_DARK: f32 = 0.3;
const CREASED_TILTS: f32 = 0.6;
// Threads: how wide one is, in metres, and how much darker the gaps are.
const THREAD_M: f32 = 0.0015;
const TWILL_M: f32 = 0.0026;
const WOVEN_DARK: f32 = 0.13;
// How much paler cloth is that is seen along its surface, where its fluff catches the light.
const FLUFF: f32 = 0.45;
// How much paler denim is where it is worn.
const WORN: f32 = 0.55;

// Skin: how large the patches are in which more or less blood shows, in metres, the colours they
// turn it to, how large a pore is, in metres, and how deep.
const BLOOD_M: vec2<f32> = vec2<f32>(0.026, 0.007);
const RUDDY: vec3<f32> = vec3<f32>(1.1, 0.91, 0.87);
const SALLOW: vec3<f32> = vec3<f32>(0.93, 1.04, 1.03);
const PORE_M: f32 = 0.0016;
const PORE_DEEP_M: f32 = 0.00016;

// Hair: how many locks and strands there are round a head, how long it is until one is another, in
// metres, how far they tilt the surface across and along, and how dark the gaps are.
const LOCKS: f32 = 46.0;
const STRANDS: f32 = 300.0;
const STRAND_LONG_M: vec2<f32> = vec2<f32>(0.11, 0.05);
const HAIR_TILTS: vec2<f32> = vec2<f32>(0.55, 0.3);
const HAIR_DARK: f32 = 0.5;

// How rough what is not painted is on something that is, such as tyres.
const RUBBER_ROUGHNESS: f32 = 0.85;
// How much glass mirrors at a shallow angle, as a power.
const SHALLOW: f32 = 5.0;
// What is mirrored in paint and glass near the skyline: into how many parts all round it is cut,
// how high they stand, as the sine of how far up they are seen, how soft their edge is, and how
// much of the light from all around comes from them.
const SKYLINE_PARTS: f32 = 26.0;
const SKYLINE_UP: vec2<f32> = vec2<f32>(0.04, 0.42);
const SKYLINE_SOFT: f32 = 0.05;
const SKYLINE_LIGHT: f32 = 0.22;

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

// Noise from 0 to 1 on a surface that comes round to where it began after `around` units of x.
fn round_about(at: vec2<f32>, around: f32, salt: f32) -> f32 {
    let cell = floor(at);
    let within = at - cell;
    let share = within * within * (3.0 - 2.0 * within);
    let left = cell.x - around * floor(cell.x / around);
    let right = select(left + 1.0, 0.0, left + 1.0 >= around);
    let low = mix(chance(vec3<f32>(left, cell.y, salt)), chance(vec3<f32>(right, cell.y, salt)), share.x);
    let high = mix(
        chance(vec3<f32>(left, cell.y + 1.0, salt)),
        chance(vec3<f32>(right, cell.y + 1.0, salt)),
        share.x,
    );
    return mix(low, high, share.y);
}

// How much of a pattern `size` metres large is seen where a pixel is `wide` metres.
fn seen(size: f32, wide: f32) -> f32 {
    return 1.0 - smoothstep(LOST.x, LOST.y, wide / size);
}

// The same noise, and behind it how it changes along each axis.
fn lumps_and_slopes(at: vec3<f32>) -> vec4<f32> {
    let cell = floor(at);
    let within = at - cell;
    let share = within * within * (3.0 - 2.0 * within);
    let steep = 6.0 * within * (1.0 - within);
    var rows: array<vec2<f32>, 4>;
    for (var row = 0; row < 4; row += 1) {
        let from_there = cell + vec3<f32>(0.0, f32(row & 1), f32(row >> 1));
        let one = chance(from_there);
        let other = chance(from_there + vec3<f32>(1.0, 0.0, 0.0));
        rows[row] = vec2<f32>(mix(one, other, share.x), other - one);
    }
    let low = mix(rows[0], rows[1], share.y);
    let high = mix(rows[2], rows[3], share.y);
    let both = mix(low, high, share.z);
    let upward = mix(rows[1].x - rows[0].x, rows[3].x - rows[2].x, share.z);
    return vec4<f32>(both.x, steep * vec3<f32>(both.y, upward, high.x - low.x));
}

// A fold with a round back where the noise is half way, and behind it how it rises along each axis.
fn fold(noise: vec4<f32>) -> vec4<f32> {
    let off = 2.0 * noise.x - 1.0;
    return vec4<f32>(1.0 - off * off, -4.0 * off * noise.yzw);
}

// How high cloth stands at a place, in metres, and behind it how steeply it rises along each axis:
// folds that run into one another.
fn creases(at: vec3<f32>, apart: vec3<f32>, wide: f32) -> vec4<f32> {
    let bend = 0.9 * (lumps(at / 0.16 + 7.0) - 0.5);
    let large = fold(lumps_and_slopes(at / apart + bend));
    var high = CREASED_M.x * vec4<f32>(large.x, large.yzw / apart);
    let small = seen(WRINKLES.x, wide);
    if small > 0.0 {
        let fine = fold(lumps_and_slopes(at / WRINKLES + 2.0 * bend + 19.0));
        high += CREASED_M.y * small * vec4<f32>(fine.x, fine.yzw / WRINKLES);
    }
    return high;
}

// How much of the sky is mirrored the way that `way` goes: the picture of it that there is has no
// houses and no trees, so they are made up, the same all round for everything.
fn sky_there(way: vec3<f32>) -> f32 {
    let up = finish.yzw;
    let east = normalize(cross(vec3<f32>(0.0, 0.0, 1.0), up) + vec3<f32>(1e-5, 0.0, 0.0));
    let round = (atan2(dot(way, east), dot(way, cross(up, east))) / 6.2831853 + 0.5) * SKYLINE_PARTS;
    let part = floor(round);
    let edge = smoothstep(0.9, 1.0, round - part);
    let next = select(part + 1.0, 0.0, part + 1.0 >= SKYLINE_PARTS);
    let high = mix(chance(vec3<f32>(part, 5.0, 1.0)), chance(vec3<f32>(next, 5.0, 1.0)), edge);
    let stands = mix(SKYLINE_UP.x, SKYLINE_UP.y, high * high);
    let seen = smoothstep(stands - SKYLINE_SOFT, stands + SKYLINE_SOFT, dot(way, up));
    return mix(SKYLINE_LIGHT, 1.0, seen);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    let kind = finish.x;
    let across = dpdx(in.world_position.xyz);
    let down = dpdy(in.world_position.xyz);
    let wide = max(length(across), length(down));
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let normal = pbr_input.N;

    // The place and the way out on the mesh as it was made.
    var at = in.world_position.xyz;
    var out_way = normal;
    @if(VERTEX_OUTPUT_INSTANCE_INDEX) {
        let placed = mesh_functions::get_world_from_local(in.instance_index);
        let sides = mat3x3<f32>(placed[0].xyz, placed[1].xyz, placed[2].xyz);
        let long = vec3<f32>(
            dot(sides[0], sides[0]),
            dot(sides[1], sides[1]),
            dot(sides[2], sides[2]),
        );
        at = ((in.world_position.xyz - placed[3].xyz) * sides) / long;
        out_way = normalize(normal * sides);
    }

    var color = pbr_input.material.base_color.rgb;
    var rough = pbr_input.material.perceptual_roughness;
    // How steeply the surface rises along each axis of the mesh, and the most that tilts it.
    var rises = vec3<f32>(0.0);
    var tilts = 0.0;
    var tilted = vec3<f32>(0.0);
    let facing = clamp(dot(normal, pbr_input.V), 0.0, 1.0);

    if kind == CLOTH || kind == DENIM {
        let apart = select(HANGS, GOES_ROUND, kind == DENIM);
        let creased = seen(min(apart.x, apart.y), wide);
        if creased > 0.0 {
            let high = creases(at, apart, wide) * creased;
            rises = high.yzw;
            tilts = CREASED_TILTS;
            let low = 1.0 - clamp(high.x / CREASED_M.x, 0.0, 1.0);
            color *= 1.0 + CREASED_DARK * creased * (0.35 - low);
            if kind == DENIM {
                // Paler on the backs of creases and where legs rub.
                let worn = lumps(at / vec3<f32>(0.1, 0.24, 0.1) + 3.0) * (0.6 - 0.4 * out_way.z);
                let pale = WORN * creased * smoothstep(0.15, 0.75, worn) * (1.0 - 0.5 * low);
                color = mix(color, color * 1.5 + vec3<f32>(0.035, 0.05, 0.07), pale);
            }
        }
        let size = select(THREAD_M, TWILL_M, kind == DENIM);
        let woven = seen(size, wide);
        if woven > 0.0 {
            // Round the limb or the trunk, and along it.
            let round = vec2<f32>(atan2(at.x, at.z) * 0.1, at.y) / size;
            var gap = abs(sin(3.14159 * round.x)) * abs(sin(3.14159 * round.y));
            if kind == DENIM {
                gap = abs(sin(3.14159 * (round.x + round.y)));
            }
            color *= 1.0 + WOVEN_DARK * woven * (gap - 0.6);
        }
        let along = 1.0 - facing;
        color *= 1.0 + FLUFF * along * along * along;
    } else if kind == SKIN {
        let blood = 0.65 * lumps(at / BLOOD_M.x + 5.0) + 0.35 * lumps(at / BLOOD_M.y);
        let shows = seen(BLOOD_M.x, wide);
        color *= mix(vec3<f32>(1.0), mix(SALLOW, RUDDY, smoothstep(0.25, 0.75, blood)), shows);
        rough += 0.12 * (blood - 0.5) * shows;
        let pores = seen(PORE_M, wide);
        if pores > 0.0 {
            let pore = lumps_and_slopes(at / PORE_M);
            rises = pore.yzw * PORE_DEEP_M / PORE_M * pores;
            tilts = 0.3;
            color *= 1.0 + 0.1 * pores * (pore.x - 0.5);
        }
    } else if kind == HAIR {
        // Each strand comes from the crown, so they are counted round it.
        let round = atan2(at.x, at.z) / 6.2831853 + 0.5;
        let off = length(at.xz);
        let lock_wide = 6.2831853 * off / LOCKS;
        let strand_wide = 6.2831853 * off / STRANDS;
        let locks = seen(lock_wide, wide);
        let strands = seen(strand_wide, wide);
        // They hang a little aslant.
        let slant = 0.02 * sin(at.y * 23.0) + 0.012 * sin(at.y * 61.0 + 2.0);
        let lock = round_about(
            vec2<f32>((round + slant) * LOCKS, at.y / STRAND_LONG_M.x), LOCKS, 3.0);
        let strand = round_about(
            vec2<f32>((round + slant) * STRANDS, at.y / STRAND_LONG_M.y), STRANDS, 11.0);
        let dark = HAIR_DARK * (locks * (lock - 0.5) + 0.8 * strands * (strand - 0.5));
        color *= 1.0 + 1.3 * dark;
        let fall = vec3<f32>(0.0, -1.0, 0.0) + out_way * out_way.y;
        let strand_way = fall / max(length(fall), 0.05);
        let aside = cross(out_way, strand_way);
        let bent = aside * HAIR_TILTS.x * (locks * (lock - 0.5) + strands * (strand - 0.5))
            + strand_way * HAIR_TILTS.y * (locks * (0.5 - lock) + strands * (0.5 - strand));
        @if(VERTEX_OUTPUT_INSTANCE_INDEX) {
            let placed = mesh_functions::get_world_from_local(in.instance_index);
            let length_m = max(length(placed[0].xyz), 1e-6);
            tilted = (placed * vec4<f32>(bent, 0.0)).xyz / length_m;
        }
    } else if kind == LACQUER {
        // What is not painted says so by its alpha.
        @if(VERTEX_COLORS) {
            let coat = in.color.a;
            rough = mix(RUBBER_ROUGHNESS, rough, coat);
            @if(STANDARD_MATERIAL_CLEARCOAT)
            pbr_input.material.clearcoat *= coat * sky_there(reflect(-pbr_input.V, normal));
        }
        pbr_input.material.base_color.a = 1.0;
    } else if kind == GLASS {
        pbr_input.material.reflectance *= sky_there(reflect(-pbr_input.V, normal));
        let shallow = pow(1.0 - facing, SHALLOW);
        pbr_input.material.base_color.a = mix(pbr_input.material.base_color.a, 1.0, shallow);
        color *= pbr_input.material.base_color.a;
    }

    if tilts > 0.0 {
        // Only what goes along the surface tilts it.
        var tilt = rises - out_way * dot(rises, out_way);
        tilt *= min(1.0, tilts / max(length(tilt), 0.001));
        tilted = -tilt;
        @if(VERTEX_OUTPUT_INSTANCE_INDEX) {
            let placed = mesh_functions::get_world_from_local(in.instance_index);
            let length_m = max(length(placed[0].xyz), 1e-6);
            tilted = -(placed * vec4<f32>(tilt, 0.0)).xyz / length_m;
        }
    }
    pbr_input.N = normalize(normal + tilted);
    pbr_input.material.base_color = vec4<f32>(color, pbr_input.material.base_color.a);
    pbr_input.material.perceptual_roughness = clamp(rough, 0.05, 1.0);
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
