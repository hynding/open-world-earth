// The sky and what stands in it: the colour of the material and of the vertex,
// as they are.

import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
};

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var out: FragmentOutput;
    out.color = pbr_input_from_standard_material(in, is_front).material.base_color;
    return out;
}
