// A lit wall or roof whose picture says how far out each place stands. Near the camera what
// lies deeper is moved aside as it would be seen, and light falls on every slope. Bevy's own
// shader for a lit surface does the rest.

import bevy_pbr::render::pbr_bindings;
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::view,
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{apply_pbr_lighting, main_pass_post_lighting_processing},
};

struct Relief {
    // How far a place at 1 stands before one at 0, in metres, and what places on the surface
    // itself have.
    depth: vec4<f32>,
    // From how far, in metres, places start to be drawn where they are on the flat surface, and
    // from where on all are; and the same for light.
    fades: vec4<f32>,
};

@group(3) @binding(100) var<uniform> relief: Relief;

// Into how many layers the depth is cut to find what a ray meets, seen from the side and from
// straight before it.
const MOST_LAYERS: f32 = 14.0;
const LEAST_LAYERS: f32 = 5.0;
// How far along the surface a ray may go for each metre in, so that nothing is stretched
// without end at a shallow angle.
const MOST_ASIDE: f32 = 3.0;
// The steepest slope light falls on, in metres for each metre.
const STEEPEST: f32 = 1.6;
// How far off, in metres, something that stands out keeps light from all around off a place, how
// much of it for each metre it is out for each metre it is off, and the least that is left.
const SHADES_WITHIN: f32 = 0.09;
const SHADES_BY: f32 = 0.3;
const LEAST_OPEN: f32 = 0.5;

// How the picture lies on the surface where a pixel is.
struct Laid {
    // How much of the picture one metre along the surface is, along each side of the picture.
    along_u: vec3<f32>,
    along_v: vec3<f32>,
    // Whether there is a picture there at all: bare places are one point of it.
    is_laid: bool,
};

// How it lies, by how the place and the picture change from one pixel to the next.
fn laid(place_x: vec3<f32>, place_y: vec3<f32>, uv_x: vec2<f32>, uv_y: vec2<f32>) -> Laid {
    let turned = uv_x.x * uv_y.y - uv_x.y * uv_y.x;
    if abs(turned) < 1e-16 {
        return Laid(vec3<f32>(0.0), vec3<f32>(0.0), false);
    }
    // One whole picture along each of its sides, in metres.
    let u = (place_x * uv_y.y - place_y * uv_x.y) / turned;
    let v = (place_y * uv_x.x - place_x * uv_y.x) / turned;
    return Laid(u / dot(u, u), v / dot(v, v), true);
}

// How far out a place stands, from 0 for the deepest to 1.
fn stands(uv: vec2<f32>, uv_x: vec2<f32>, uv_y: vec2<f32>) -> f32 {
    return textureSampleGrad(
        pbr_bindings::metallic_roughness_texture,
        pbr_bindings::metallic_roughness_sampler,
        uv,
        uv_x,
        uv_y,
    ).r;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var seen = in;
    var tilt = vec3<f32>(0.0);
    var open = 1.0;
    @if(VERTEX_UVS_A) {
        let uv_x = dpdx(in.uv);
        let uv_y = dpdy(in.uv);
        let place_x = dpdx(in.world_position.xyz);
        let place_y = dpdy(in.world_position.xyz);
        let to_eye = view.world_position - in.world_position.xyz;
        let away = length(to_eye);
        let deep = relief.depth.x;
        let level = relief.depth.y;
        let lit = 1.0 - smoothstep(relief.fades.z, relief.fades.w, away);
        if lit > 0.0 {
            let lies = laid(place_x, place_y, uv_x, uv_y);
            if lies.is_laid {
                let normal = normalize(in.world_normal);
                let ray = to_eye / away;
                let facing = max(dot(ray, normal), 0.001);
                let moves = 1.0 - smoothstep(relief.fades.x, relief.fades.y, away);
                if moves > 0.0 {
                    // How far the ray goes aside for each metre in, on the picture.
                    var aside = (normal * facing - ray) / facing;
                    let far = length(aside);
                    aside *= min(1.0, MOST_ASIDE / max(far, 0.001)) * deep * moves;
                    let step = vec2<f32>(dot(aside, lies.along_u), dot(aside, lies.along_v));
                    let layers = ceil(mix(MOST_LAYERS, LEAST_LAYERS, facing));
                    let start = in.uv - step * (1.0 - level);
                    var at = 1.0;
                    var there = stands(start, uv_x, uv_y);
                    var at_before = 1.0;
                    var there_before = there;
                    for (var layer = 1.0; layer <= layers && there < at; layer += 1.0) {
                        at_before = at;
                        there_before = there;
                        at = 1.0 - layer / layers;
                        there = stands(start + step * (1.0 - at), uv_x, uv_y);
                    }
                    // Between the last two layers the ray and the surface meet.
                    let short = max(at_before - there_before, 0.0);
                    let under = max(there - at, 0.0);
                    let met = mix(at_before, at, short / max(short + under, 0.0001));
                    seen.uv = start + step * (1.0 - met);
                    // Less of the sky is seen from a place with something before it on any side.
                    let here = stands(seen.uv, uv_x, uv_y);
                    let to_u = lies.along_u * SHADES_WITHIN;
                    let to_v = lies.along_v * SHADES_WITHIN;
                    let by = vec2<f32>(length(to_u), length(to_v));
                    let over = max(stands(seen.uv - vec2<f32>(0.0, by.y), uv_x, uv_y) - here, 0.0);
                    let left = max(stands(seen.uv - vec2<f32>(by.x, 0.0), uv_x, uv_y) - here, 0.0);
                    let right = max(stands(seen.uv + vec2<f32>(by.x, 0.0), uv_x, uv_y) - here, 0.0);
                    let shut = (2.0 * over + left + right) * deep / SHADES_WITHIN;
                    open = 1.0 - moves * min(shut * SHADES_BY, 1.0 - LEAST_OPEN);
                }
                // The slope, from one dot of the picture, or one pixel where that is wider, to
                // the next.
                let dots = vec2<f32>(textureDimensions(pbr_bindings::metallic_roughness_texture));
                let reach = max(0.75 / dots, 0.5 * max(abs(uv_x), abs(uv_y)));
                let right = stands(seen.uv + vec2<f32>(reach.x, 0.0), uv_x, uv_y);
                let left = stands(seen.uv - vec2<f32>(reach.x, 0.0), uv_x, uv_y);
                let down = stands(seen.uv + vec2<f32>(0.0, reach.y), uv_x, uv_y);
                let up = stands(seen.uv - vec2<f32>(0.0, reach.y), uv_x, uv_y);
                let slope = vec2<f32>(right - left, down - up) * deep / (2.0 * reach);
                tilt = (lies.along_u * slope.x + lies.along_v * slope.y) * lit;
                let steep = length(tilt);
                tilt *= min(1.0, STEEPEST / max(steep, 0.001));
            }
        }
    }
    var pbr_input = pbr_input_from_standard_material(seen, is_front);
    pbr_input.material.base_color.a = 1.0;
    pbr_input.N = normalize(pbr_input.N - tilt);
    pbr_input.diffuse_occlusion *= open;
    var out: FragmentOutput;
    out.color = apply_pbr_lighting(pbr_input);
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
