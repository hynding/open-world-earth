// The one shader of the thin renderer. Positions arrive already measured
// from the camera, so 32 bits are enough.

struct Light {
    // The direction towards the light in view space; w is 1 for a light
    // that is on.
    toward: vec4<f32>,
    // The light's colour times its strength and the camera's exposure.
    color: vec4<f32>,
};

struct Frame {
    proj: mat4x4<f32>,
    lights: array<Light, 4>,
    // Ambient colour times its strength and the exposure, and in w how far off whom the camera
    // follows is, in metres, or 0.
    ambient: vec4<f32>,
    // Fog colour, and in w the fog's density per metre.
    fog: vec4<f32>,
};

struct Instance {
    model_view: mat4x4<f32>,
    base_color: vec4<f32>,
    // Emitted light, and in w the fraction by which to draw nearer.
    emissive_bias: vec4<f32>,
    // One over the scale squared, and in w 1 for an unlit surface
    // and -1 for one whose vertex colours are not to be drawn.
    normal_scale_unlit: vec4<f32>,
    // Below what alpha nothing is drawn, and 1 for a surface whose vertex
    // colours' alpha is not to be drawn. In z how near the camera it is left
    // out, in metres.
    cutoff: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(1) @binding(0) var<uniform> instance: Instance;
@group(2) @binding(0) var color_texture: texture_2d<f32>;
@group(2) @binding(1) var color_sampler: sampler;
@group(3) @binding(0) var light_texture: texture_2d<f32>;
@group(3) @binding(1) var light_sampler: sampler;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) view_position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) color: vec4<f32>,
};

@vertex
fn vertex(in: VertexIn) -> VertexOut {
    var out: VertexOut;
    let view_position = instance.model_view * vec4<f32>(in.position, 1.0);
    // Drawing a point nearer along its own line of sight leaves it at the
    // same place on the screen.
    let nearer = view_position.xyz * (1.0 - instance.emissive_bias.w);
    out.clip = frame.proj * vec4<f32>(nearer, 1.0);
    out.view_position = view_position.xyz;
    let scaled = in.normal * instance.normal_scale_unlit.xyz;
    out.normal = (instance.model_view * vec4<f32>(scaled, 0.0)).xyz;
    out.uv = in.uv;
    out.color = select(in.color, vec4<f32>(1.0), instance.normal_scale_unlit.w < -0.5);
    if instance.cutoff.y > 0.5 {
        out.color.a = 1.0;
    }
    return out;
}

// Bright values are folded into what a screen can show, and out of that again.
fn folded(light: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(1.0) - exp(-light);
}

fn unfolded(shown: vec3<f32>) -> vec3<f32> {
    return -log(max(vec3<f32>(1.0) - shown, vec3<f32>(0.004)));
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

@fragment
fn fragment(in: VertexOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let surface = instance.base_color * in.color
        * textureSample(color_texture, color_sampler, in.uv);
    // Asked for here, for a picture is only read where every place is drawn.
    let shines = textureSample(light_texture, light_sampler, in.uv).rgb;
    if surface.a < instance.cutoff.x {
        discard;
    }
    let clear = instance.cutoff.z;
    if clear > 0.0 {
        // Thinned out pixel by pixel from twice as far.
        let spread = fract(52.9829189 * fract(dot(in.clip.xy, vec2<f32>(0.06711056, 0.00583715))));
        let left = min(
            smoothstep(clear, 2.0 * clear, length(in.view_position)),
            left_in_sight(in.view_position, frame.ambient.w),
        );
        if spread >= left {
            discard;
        }
    }
    let given = instance.emissive_bias.rgb * shines;
    var shown = surface.rgb;
    if instance.normal_scale_unlit.w < 0.5 {
        var normal = normalize(in.normal);
        if !front {
            normal = -normal;
        }
        var light = frame.ambient.rgb;
        for (var index = 0; index < 4; index++) {
            let one = frame.lights[index];
            light += one.color.rgb * max(dot(normal, one.toward.xyz), 0.0) * one.toward.w;
        }
        // A matt surface sends back its colour over pi of the light on it.
        let lit = surface.rgb * light / 3.14159265 + given;
        shown = folded(lit);
    }
    let how = instance.normal_scale_unlit.w;
    let beyond_fog = how > 1.5 || (how > 0.1 && how < 0.5);
    let passed = select(exp(-frame.fog.w * length(in.view_position)), 1.0, beyond_fog);
    if passed < 1.0 {
        // Haze is light among the light, so it is mixed in before that is folded.
        shown = folded(mix(unfolded(frame.fog.rgb), unfolded(shown), passed));
    }
    return vec4<f32>(shown, surface.a);
}
