// Hot air over the ground, laid over the finished picture. The other renderer's shimmer.wesl has
// the same numbers.
//
// Every texture is read at a level that is named, for whether a dot is read at all differs from
// one to the next.

struct Dot {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

struct Air {
    // The way up as the camera sees it, and how much things waver.
    up: vec4<f32>,
    // The way north as the camera sees it, and how much of the sky distant ground shows.
    north: vec4<f32>,
    // Half of the view to the side and up, one metre before the camera, in metres; the nearest
    // distance drawn, in metres; and the time, in seconds.
    lens: vec4<f32>,
    // The farthest distance drawn, in metres; the others are not read.
    reach: vec4<f32>,
};

@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var depths: texture_depth_multisampled_2d;
@group(0) @binding(3) var<uniform> air: Air;

// How far over and under the horizon the air wavers, and the most it moves things, in radians.
const BAND: f32 = 0.045;
const MOVES: f32 = 0.0026;
// How far down distant ground shows the sky, in radians.
const MIRRORS: f32 = 0.013;
// The distance of what has nothing before it, in metres.
const ENDLESS: f32 = 1.0e6;

fn dealt(at: vec2<f32>) -> f32 {
    let turned = fract(at * vec2<f32>(0.1031, 0.1030));
    let mixed = turned + dot(turned, turned.yx + 33.33);
    return fract((mixed.x + mixed.y) * mixed.x);
}

fn noise(at: vec2<f32>) -> f32 {
    let cell = floor(at);
    let part = fract(at);
    let eased = part * part * (3.0 - 2.0 * part);
    let near = mix(dealt(cell), dealt(cell + vec2<f32>(1.0, 0.0)), eased.x);
    let next = mix(dealt(cell + vec2<f32>(0.0, 1.0)), dealt(cell + vec2<f32>(1.0, 1.0)), eased.x);
    return mix(near, next, eased.y);
}

fn away_m(dot_at: vec2<i32>) -> f32 {
    let within = clamp(dot_at, vec2<i32>(0), vec2<i32>(textureDimensions(depths)) - 1);
    let depth = textureLoad(depths, within, 0);
    let near = air.lens.z;
    let far = air.reach.x;
    let off = near * far / (near + depth * (far - near));
    return select(ENDLESS, off, depth > 0.0);
}

// One triangle that covers the picture.
@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Dot {
    let uv = vec2<f32>(f32(index & 1u) * 2.0, f32(index >> 1u) * 2.0);
    return Dot(vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0), uv);
}

@fragment
fn fragment(in: Dot) -> @location(0) vec4<f32> {
    let dot_at = vec2<i32>(in.position.xy);
    let here = textureLoad(scene, dot_at, 0);
    let side = (in.uv * 2.0 - 1.0) * vec2<f32>(air.lens.x, -air.lens.y);
    let toward = normalize(vec3<f32>(side, -1.0));
    let over = dot(toward, air.up.xyz);
    if abs(over) > 2.2 * BAND {
        return here;
    }
    let off = away_m(dot_at);
    let much = air.up.w * smoothstep(30.0, 220.0, off) * exp(-over * over / (BAND * BAND));
    if much < 0.004 {
        return here;
    }
    let time = air.lens.w;
    let east = cross(air.north.xyz, air.up.xyz);
    let bearing = atan2(dot(toward, east), dot(toward, air.north.xyz)) + 4.0;
    let slow = noise(vec2<f32>(bearing * 95.0, over * 270.0 - time * 1.7 + 6000.0));
    let quick = noise(vec2<f32>(bearing * 230.0 + 40.0, over * 640.0 - time * 4.1 + 15000.0));
    let aside = noise(vec2<f32>(bearing * 130.0 + 90.0, over * 330.0 - time * 2.3 + 9000.0));
    let up_by = (slow * 0.7 + quick * 0.3 - 0.5) * 2.0 * MOVES * much;
    let side_by = (aside - 0.5) * MOVES * much;
    // Which way is up on the picture.
    let high = normalize(air.up.xy + vec2<f32>(0.0, 1.0e-6));
    let across = vec2<f32>(high.y, -high.x);
    let to_uv = vec2<f32>(0.5, -0.5) / air.lens.xy;
    let size = vec2<f32>(textureDimensions(scene));
    let moved = in.uv + (high * up_by + across * side_by) * to_uv;
    var color = here;
    if away_m(vec2<i32>(moved * size)) > 30.0 {
        color = textureSampleLevel(scene, smooth_sampler, moved, 0.0);
    }
    // Light from the sky that comes in this flat is bent back up before it meets the ground.
    let reaches = MIRRORS * (0.7 + 0.6 * noise(vec2<f32>(bearing * 60.0, time * 0.35)));
    let under = -over / reaches;
    let mirrors = air.north.w * smoothstep(0.0, 0.15, under) * (1.0 - smoothstep(0.7, 1.0, under))
        * smoothstep(70.0, 130.0, off) * select(1.0, 0.0, off >= ENDLESS);
    if mirrors > 0.01 {
        let flipped = in.uv + high * (-2.0 * over + up_by * 2.5) * to_uv;
        let sky = textureSampleLevel(scene, smooth_sampler, flipped, 0.0);
        color = mix(color, sky, mirrors * 0.8);
    }
    return vec4<f32>(color.rgb, here.a);
}
