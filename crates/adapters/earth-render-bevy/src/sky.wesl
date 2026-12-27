// The sky and what stands in it: the colour of the material and of the vertex,
// as they are.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
};

// What comes out of the film the picture is developed on as this colour does
// (film.rs tells how, and has the same numbers).
const FROM_FILM = mat3x3<f32>(
    vec3(1.764741, -0.675778, -0.088963),
    vec3(-0.147028, 1.160252, -0.013224),
    vec3(-0.036337, -0.162436, 1.198773),
);
const TO_FILM = mat3x3<f32>(
    vec3(0.643038, 0.311187, 0.045775),
    vec3(0.059269, 0.931436, 0.009295),
    vec3(0.005962, 0.063929, 0.930118),
);
const BRIGHTEST: f32 = 0.94;

fn undeveloped(color: vec3<f32>) -> vec3<f32> {
    let limit = vec3<f32>(BRIGHTEST);
    let film = clamp(clamp(color, vec3<f32>(0.0), limit) * TO_FILM, vec3<f32>(0.0), limit);
    let square = 1.0 - 0.983729 * film;
    let once = 0.0245786 - 0.4329510 * film;
    let light = (sqrt(once * once + 4.0 * square * (0.000090537 + 0.238081 * film)) - once)
        / (2.0 * square);
    return max(light * FROM_FILM, vec3<f32>(0.0));
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var out: FragmentOutput;
    let given = pbr_input_from_standard_material(in, is_front).material.base_color;
    out.color = vec4<f32>(undeveloped(given.rgb), given.a);
    return out;
}
