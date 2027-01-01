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

const PLAIN: &[u8] = include_bytes!("files/plain.glb");
const PACKED: [(&str, &[u8]); 5] = [
    ("quantized", include_bytes!("files/quantized.glb")),
    ("meshopt", include_bytes!("files/meshopt-medium.glb")),
    ("meshopt-high", include_bytes!("files/meshopt-high.glb")),
    ("draco", include_bytes!("files/draco-edgebreaker.glb")),
    (
        "draco-sequential",
        include_bytes!("files/draco-sequential.glb"),
    ),
];

/// The corners of a model where they stand, with what is at each, put in an
/// order that does not depend on how the file lists them.
fn corners(model: &ModelData) -> Vec<[f32; 12]> {
    let [node] = model.nodes.as_slice() else {
        panic!("one node");
    };
    let at = node.local_transform;
    let mesh = &node.primitives[0].mesh;
    let mut all: Vec<[f32; 12]> = (mesh.indices.iter())
        .map(|corner| {
            let corner = *corner as usize;
            let place = Vec3::from_array(mesh.positions[corner]) * at.scale.x;
            let place = place + at.translation.as_vec3();
            let ([a, b, c], [d, e, f], [g, h]) =
                (place.to_array(), mesh.normals[corner], mesh.uvs[corner]);
            let [i, j, k, l] = mesh.colors[corner];
            [a, b, c, d, e, f, g, h, i, j, k, l]
        })
        .collect();
    let round = |it: &[f32; 12]| [it[0], it[2]].map(|it| (it * 8.0).round() as i32);
    all.sort_by_key(round);
    all
}

#[test]
fn packed_meshes_come_out_as_they_were() {
    let plain = adapter().decode(PLAIN, ModelLimits::default()).unwrap();
    let plain = corners(&plain);
    for (name, file) in PACKED {
        let model = adapter().decode(file, ModelLimits::default()).unwrap();
        let corners = corners(&model);
        assert_eq!(corners.len(), plain.len(), "{name}");
        for (is, was) in corners.iter().zip(&plain) {
            for (is, was) in is.iter().zip(was) {
                assert!((is - was).abs() < 0.02, "{name}: {is} and {was}");
            }
        }
        assert_eq!(model.materials[0].desc.roughness, 0.9);
    }
}

#[test]
fn a_file_cannot_unpack_to_more_than_is_allowed() {
    for (name, file) in PACKED {
        let tight = ModelLimits {
            max_vertices: 20,
            ..ModelLimits::default()
        };
        let refused = adapter().decode(file, tight);
        assert!(refused.is_err(), "{name}");
    }
}

/// Packed files with single bytes put wrong: a library that stopped the program
/// over one would stop the whole game in a browser.
#[test]
fn spoiled_packed_files_do_not_bring_it_down() {
    let limits = ModelLimits {
        max_vertices: 2_000,
        ..ModelLimits::default()
    };
    let most = std::env::var("SPOILED").ok().and_then(|it| it.parse().ok());
    let most: u32 = most.unwrap_or(400);
    let mut random = 0x2545_F491_u32;
    let mut next = move || {
        random ^= random << 13;
        random ^= random >> 17;
        random ^= random << 5;
        random as usize
    };
    for (_, file) in PACKED {
        for _ in 0..most {
            let mut bad = file.to_vec();
            for _ in 0..1 + next() % 3 {
                let at = next() % bad.len();
                bad[at] = next() as u8;
            }
            if let Ok(model) = adapter().decode(&bad, limits) {
                for primitive in model.nodes.iter().flat_map(|node| &node.primitives) {
                    primitive.mesh.validate().unwrap();
                }
            }
        }
    }
}

#[test]
fn a_ktx2_picture_goes_to_the_codec() {
    let file = include_bytes!("files/basisu.glb");
    let model = adapter().decode(file, ModelLimits::default()).unwrap();
    assert_eq!(model.materials[0].base_color_texture, Some(0));
    // The first byte of every KTX2 file.
    assert_eq!(model.textures[0].pixels[0], 0xab);
}

#[test]
fn an_extension_it_cannot_do_without_is_named() {
    let file = ow_conformance::glb(
        r#"{"asset":{"version":"2.0"},"extensionsUsed":["EXT_new"],"extensionsRequired":["EXT_new"]}"#,
        &[],
    );
    let refused = adapter().decode(&file, ModelLimits::default());
    assert_eq!(
        refused,
        Err(ModelError::Unsupported("extension EXT_new".to_owned()))
    );
}

/// Somebody of boxes, one for each bone, in one mesh that is tied to them.
fn somebody(looks_along_minus_z: bool) -> ModelData {
    use ow_port_models::{CharacterNotes, HumanBone, ModelCharacter};
    let mut model = ModelData::default();
    let mut piece = ModelPrimitive::default();
    let mut tied = VertexBones::default();
    let mut skin = ModelSkin::default();
    let mut bones = Vec::new();
    for (number, bone) in HumanBone::ALL.iter().enumerate() {
        let at = [number as f32 * 0.1, 1.0, 0.0];
        model.nodes.push(ModelNode {
            name: format!("\"{}\"", bone.word()),
            local_transform: Transform {
                translation: DVec3::new(at[0].into(), at[1].into(), at[2].into()),
                ..Transform::IDENTITY
            },
            ..ModelNode::default()
        });
        let mut from_mesh = STAYS;
        from_mesh[3] = [-at[0], -at[1], -at[2], 1.0];
        skin.bones.push(SkinBone {
            node: number,
            from_mesh,
        });
        let first = piece.mesh.positions.len() as u32;
        for [x, y] in [[0.0, 0.0], [0.05, 0.0], [0.0, 0.05]] {
            piece.mesh.positions.push([at[0] + x, at[1] + y, 0.0]);
            piece.mesh.uvs.push([x, y]);
            tied.bones.push([number as u16, 0, 0, 0]);
            tied.shares.push([0.75, 0.25, 0.0, 0.0]);
        }
        piece.mesh.indices.extend([first, first + 1, first + 2]);
        bones.push((*bone, number));
    }
    piece.bones = Some(tied);
    piece.material = Some(0);
    model.materials.push(ModelMaterial {
        desc: MaterialDesc {
            emissive: [4.0, 1.0, 0.0],
            unlit: true,
            alpha_cutoff: 0.25,
            ..MaterialDesc::default()
        },
        base_color_texture: Some(0),
        ..ModelMaterial::default()
    });
    model.textures.push(TextureData {
        width: 2,
        height: 2,
        format: TextureFormat::Rgba8Srgb,
        pixels: vec![7; 16],
        repeat: true,
    });
    model.nodes.push(ModelNode {
        name: "body".to_owned(),
        primitives: vec![piece],
        skin: Some(0),
        ..ModelNode::default()
    });
    model.skins.push(skin);
    model.character = Some(ModelCharacter {
        bones,
        looks_along_minus_z,
        notes: CharacterNotes {
            title: "Ana \"the\" Tester".to_owned(),
            authors: vec!["Somebody".to_owned()],
            licence: "CC0".to_owned(),
            for_everybody: true,
            may_be_passed_on: true,
        },
    });
    model
}

fn write(model: &ModelData) -> Vec<u8> {
    write_model(model, &|texture| {
        Ok(Picture {
            bytes: texture.pixels.clone(),
            kind: "image/png",
        })
    })
    .unwrap()
}

#[test]
fn what_is_written_reads_back() {
    for is_first_kind in [false, true] {
        let model = somebody(is_first_kind);
        let file = write(&model);
        let back = adapter().decode(&file, ModelLimits::default()).unwrap();
        // The order of corners and bones is kept, and the rest but for rounding.
        assert_eq!(back.character, model.character);
        assert_eq!(back.skins, model.skins);
        assert_eq!(back.textures, model.textures);
        assert_eq!(back.materials, model.materials);
        assert_eq!(back.nodes.len(), model.nodes.len());
        for (is, was) in back.nodes.iter().zip(&model.nodes) {
            assert_eq!(is.name, was.name);
            assert_eq!(is.local_transform, was.local_transform);
        }
        let (Some(is), Some(was)) = (back.nodes.last(), model.nodes.last()) else {
            panic!("no nodes");
        };
        assert_eq!(is.skin, Some(0));
        let (is, was) = (&is.primitives[0], &was.primitives[0]);
        assert_eq!(is.mesh.positions, was.mesh.positions);
        assert_eq!(is.mesh.indices, was.mesh.indices);
        let (Some(is), Some(was)) = (&is.bones, &was.bones) else {
            panic!("tied to nothing");
        };
        // A bone with no share is not named.
        assert_eq!(is.bones, was.bones);
        for (is, was) in is.shares.iter().flatten().zip(was.shares.iter().flatten()) {
            assert!((is - was).abs() < 0.01);
        }
    }
}

#[test]
fn somebody_without_a_head_is_refused() {
    let file = write(&somebody(false));
    let with = |from: &str, to: &str| {
        let (text, numbers) = glb::split(&file).unwrap();
        let text = String::from_utf8(text.to_vec()).unwrap();
        assert!(text.contains(from), "{text}");
        let file = glb::join(&text.replace(from, to), numbers).unwrap();
        adapter().decode(&file, ModelLimits::default())
    };
    let spoiled = [
        (r#""head":"#, r#""tail":"#, "no head"),
        (r#""head":{"node":5}"#, r#""head":{"node":500}"#, "nowhere"),
        (r#""joints":[0,"#, r#""joints":[99,"#, ""),
    ];
    for (from, to, says) in spoiled {
        let refused = with(from, to).unwrap_err().to_string();
        assert!(refused.contains(says), "{refused}");
    }
    let guarded = with(r#""everyone""#, r#""onlyAuthor""#).unwrap();
    assert!(!guarded.character.unwrap().notes.for_everybody);
}

/// Pieces that share one list of corners each get their own.
#[test]
fn a_shared_list_of_corners_counts_once() {
    let mut numbers = Vec::new();
    for corner in 0..300_u16 {
        for it in [f32::from(corner), 0.0, f32::from(corner % 7)] {
            numbers.extend(it.to_le_bytes());
        }
    }
    let order = numbers.len();
    for corner in 0..300_u16 {
        numbers.extend(corner.to_le_bytes());
    }
    let pieces: Vec<String> = (0..100)
        .map(|it| format!(r#"{{"attributes":{{"POSITION":0}},"indices":{}}}"#, it + 1))
        .collect();
    let lists: Vec<String> = (0..100)
        .map(|it| {
            format!(
                r#"{{"bufferView":1,"byteOffset":{},"componentType":5123,"count":3,"type":"SCALAR"}}"#,
                it * 6
            )
        })
        .collect();
    let text = format!(
        r#"{{"asset":{{"version":"2.0"}},"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],
"meshes":[{{"primitives":[{}]}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":300,
"type":"VEC3","min":[0,0,0],"max":[299,0,6]}},{}],"bufferViews":[{{"buffer":0,"byteLength":{order}}},
{{"buffer":0,"byteOffset":{order},"byteLength":600}}],"buffers":[{{"byteLength":{}}}]}}"#,
        pieces.join(","),
        lists.join(","),
        numbers.len()
    );
    let tight = ModelLimits {
        max_vertices: 300,
        ..ModelLimits::default()
    };
    let model = adapter().decode(&glb(&text, &numbers), tight).unwrap();
    let last = &model.nodes[0].primitives[99].mesh;
    assert_eq!(last.positions[2], [299.0, 0.0, 5.0]);
    assert_eq!(last.indices, [0, 1, 2]);
}
