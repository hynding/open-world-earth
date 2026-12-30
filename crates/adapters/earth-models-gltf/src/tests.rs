use super::*;
use ow_conformance::glb;
use ow_null::NullCodec;
use ow_port_codec::{DataFormat, Value};
use ow_port_render::TextureData;

/// Gives two dots by two for whatever it is given, and refuses nothing.
struct TwoByTwo;

impl CodecPort for TwoByTwo {
    fn data_formats(&self) -> Vec<DataFormat> {
        Vec::new()
    }
    fn decode_data(&self, format: DataFormat, bytes: &[u8]) -> Result<Value, CodecError> {
        NullCodec.decode_data(format, bytes)
    }
    fn encode_data(&self, format: DataFormat, value: &Value) -> Result<Vec<u8>, CodecError> {
        NullCodec.encode_data(format, value)
    }
    fn decode_image(&self, bytes: &[u8], _max_size: u32) -> Result<TextureData, CodecError> {
        Ok(TextureData {
            width: 2,
            height: 2,
            format: TextureFormat::Rgba8Srgb,
            pixels: vec![bytes.first().copied().unwrap_or(0); 16],
            repeat: false,
        })
    }
}

fn adapter() -> GltfModels {
    GltfModels::new(Arc::new(TwoByTwo))
}

#[test]
fn the_model_port_conforms() {
    ow_conformance::check_models(&adapter())
        .into_result()
        .unwrap();
}

/// Corners with everything beside each other, colours as bytes, a material
/// with three pictures and one that has gaps.
fn everything() -> Vec<u8> {
    let mut buffer = Vec::new();
    for corner in 0..3_u8 {
        let at = [f32::from(corner), 0.0, f32::from(corner * corner)];
        for number in at.into_iter().chain([0.0, 5.0, 0.0]).chain([0.25, 0.75]) {
            buffer.extend(number.to_le_bytes());
        }
        buffer.extend([255, 0, 51, 0]);
    }
    buffer.extend([0, 1, 2, 9]);
    buffer.extend([7, 7, 7, 7]);
    let json = r#"{"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],
"extensionsUsed":["KHR_materials_emissive_strength"],
"nodes":[{"mesh":0,"matrix":[0,0,-3,0, 0,3,0,0, 3,0,0,0, 1,2,3,1]}],
"meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2,"COLOR_0":3},
"indices":4,"material":0},{"attributes":{"POSITION":0},"material":1},
{"attributes":{"POSITION":0}}]}],
"materials":[{"pbrMetallicRoughness":{"baseColorTexture":{"index":0},
"metallicRoughnessTexture":{"index":0}},"emissiveTexture":{"index":1},"emissiveFactor":[1,0.5,0],
"extensions":{"KHR_materials_emissive_strength":{"emissiveStrength":4}}},
{"alphaMode":"MASK","doubleSided":true}],
"textures":[{"source":0},{"source":0,"sampler":0}],"samplers":[{"wrapS":33071}],
"images":[{"bufferView":2,"mimeType":"image/png"}],
"accessors":[
{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[2,0,4]},
{"bufferView":0,"byteOffset":12,"componentType":5126,"count":3,"type":"VEC3"},
{"bufferView":0,"byteOffset":24,"componentType":5126,"count":3,"type":"VEC2"},
{"bufferView":0,"byteOffset":32,"componentType":5121,"normalized":true,"count":3,"type":"VEC3"},
{"bufferView":1,"componentType":5121,"count":3,"type":"SCALAR"}],
"bufferViews":[{"buffer":0,"byteLength":108,"byteStride":36},
{"buffer":0,"byteOffset":108,"byteLength":3},{"buffer":0,"byteOffset":112,"byteLength":4}],
"buffers":[{"byteLength":116}]}"#;
    glb(json, &buffer)
}

#[test]
fn what_is_in_a_file_comes_out() {
    let model = adapter()
        .decode(&everything(), ModelLimits::default())
        .unwrap();
    let node = &model.nodes[0];
    assert_eq!(node.local_transform.translation, DVec3::new(1.0, 2.0, 3.0));
    let ahead = node.local_transform.rotation.rotate(Vec3::X);
    assert!((ahead + Vec3::Z).length() < 1e-5, "{ahead:?}");
    assert!((node.local_transform.scale - Vec3::splat(3.0)).length() < 1e-5);
    let mesh = &node.primitives[0].mesh;
    assert_eq!(mesh.positions[2], [2.0, 0.0, 4.0]);
    assert_eq!(mesh.normals[1], [0.0, 1.0, 0.0]);
    assert_eq!(mesh.uvs[0], [0.25, 0.75]);
    assert_eq!(mesh.colors[0], [1.0, 0.0, 0.2, 1.0]);
    assert_eq!(mesh.indices, [0, 1, 2]);
    // Without an order the corners come as they are.
    assert_eq!(node.primitives[1].mesh.indices, [0, 1, 2]);
    assert_eq!(node.primitives[2].material, None);

    let [painted, gaps] = model.materials.as_slice() else {
        panic!("{:?}", model.materials);
    };
    assert_eq!(painted.desc.emissive, [4.0, 2.0, 0.0]);
    assert_eq!(
        (gaps.desc.alpha_cutoff, gaps.desc.double_sided),
        (0.5, true)
    );
    // One picture, used as colour, as numbers and without repeating.
    let used = [
        painted.base_color_texture,
        painted.roughness_texture,
        painted.emissive_texture,
    ];
    assert_eq!(used, [Some(0), Some(1), Some(2)]);
    let how: Vec<(TextureFormat, bool)> = (model.textures.iter())
        .map(|it| (it.format, it.repeat))
        .collect();
    assert_eq!(
        how,
        [
            (TextureFormat::Rgba8Srgb, true),
            (TextureFormat::Rgba8Linear, true),
            (TextureFormat::Rgba8Srgb, false),
        ]
    );
}

#[test]
fn pictures_and_materials_are_counted() {
    let file = everything();
    for tight in [
        ModelLimits {
            max_textures: 2,
            ..ModelLimits::default()
        },
        ModelLimits {
            max_materials: 1,
            ..ModelLimits::default()
        },
    ] {
        assert!(matches!(
            adapter().decode(&file, tight),
            Err(ModelError::TooLarge(_))
        ));
    }
}

/// Every byte of the text of a file put wrong in some ways, one at a time.
#[test]
fn no_spoiled_byte_brings_it_down() {
    let good = everything();
    let limits = ModelLimits {
        max_vertices: 1_000,
        ..ModelLimits::default()
    };
    for at in 0..good.len() {
        for value in *b"0 9-e{]\"\xff" {
            let mut bad = good.clone();
            bad[at] = value;
            if let Ok(model) = adapter().decode(&bad, limits) {
                for primitive in model.nodes.iter().flat_map(|node| &node.primitives) {
                    primitive.mesh.validate().unwrap();
                }
            }
        }
    }
}
