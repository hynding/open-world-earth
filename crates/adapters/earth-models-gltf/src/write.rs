//! Writing a model as a binary glTF file, or as a VRM file where somebody is in
//! it. Only the tools need this: the game reads such files and writes none.
//!
//! Numbers that do not need four bytes get fewer, as `KHR_mesh_quantization`
//! allows, which makes a file about half as long.

use crate::glb;
use ow_port_models::{
    ModelCharacter, ModelData, ModelError, ModelMaterial, ModelPrimitive, VertexBones,
};
use ow_port_render::TextureData;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// A picture as it is put in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// The bytes of a PNG, JPEG or KTX2 file.
    pub bytes: Vec<u8>,
    /// What kind it is, such as `image/png`.
    pub kind: &'static str,
}

/// Words as they are written in JSON.
fn quoted(words: &str) -> String {
    let mut out = String::from("\"");
    for letter in words.chars() {
        match letter {
            '"' | '\\' => out.extend(['\\', letter]),
            it if it.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(it));
            }
            it => out.push(it),
        }
    }
    out.push('"');
    out
}

/// Numbers as a list in JSON, which has none that are not finite.
fn listed(numbers: impl IntoIterator<Item = f64>) -> String {
    let words: Vec<String> = (numbers.into_iter())
        .map(|it| format!("{}", if it.is_finite() { it } else { 0.0 }))
        .collect();
    format!("[{}]", words.join(","))
}

fn floats(numbers: &[f32]) -> String {
    listed(numbers.iter().map(|it| f64::from(*it)))
}

/// How the values of one list are written.
struct Kind {
    /// The number glTF has for the kind of number.
    number: u32,
    shape: &'static str,
    /// How far it is from one value to the next, in bytes.
    step: usize,
    is_share: bool,
}

const FLOAT: u32 = 5126;
const BYTE: u32 = 5121;
const SIGNED_BYTE: u32 = 5120;
const SHORT: u32 = 5123;
const LONG: u32 = 5125;

const fn kind(number: u32, shape: &'static str, step: usize, is_share: bool) -> Kind {
    Kind {
        number,
        shape,
        step,
        is_share,
    }
}

/// What a file is made of so far.
#[derive(Default)]
struct Writing {
    numbers: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
}

impl Writing {
    fn view(&mut self, bytes: &[u8], more: &str) -> usize {
        self.numbers
            .resize(self.numbers.len().next_multiple_of(4), 0);
        self.views.push(format!(
            r#"{{"buffer":0,"byteOffset":{},"byteLength":{}{more}}}"#,
            self.numbers.len(),
            bytes.len()
        ));
        self.numbers.extend_from_slice(bytes);
        self.views.len() - 1
    }

    /// Writes a list of values, and says where it is. `more` is what else there
    /// is to say of it.
    fn values(&mut self, kind: &Kind, bytes: &[u8], is_of_corners: bool, more: &str) -> usize {
        let step = format!(r#","byteStride":{}"#, kind.step);
        let view = self.view(bytes, if is_of_corners { &step } else { "" });
        let share = if kind.is_share {
            r#","normalized":true"#
        } else {
            ""
        };
        self.accessors.push(format!(
            r#"{{"bufferView":{view},"componentType":{},"count":{},"type":"{}"{share}{more}}}"#,
            kind.number,
            bytes.len() / kind.step,
            kind.shape
        ));
        self.accessors.len() - 1
    }

    fn primitive(&mut self, from: &ModelPrimitive) -> String {
        let mesh = &from.mesh;
        let mut lists = Vec::new();

        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for position in &mesh.positions {
            for ((low, high), it) in low.iter_mut().zip(&mut high).zip(position) {
                (*low, *high) = (low.min(*it), high.max(*it));
            }
        }
        let ends = format!(r#","min":{},"max":{}"#, floats(&low), floats(&high));
        let all = mesh.positions.iter().flatten();
        let bytes: Vec<u8> = all.flat_map(|it| it.to_le_bytes()).collect();
        let place = self.values(&kind(FLOAT, "VEC3", 12, false), &bytes, true, &ends);
        lists.push(format!(r#""POSITION":{place}"#));

        if !mesh.normals.is_empty() {
            let bytes: Vec<u8> = (mesh.normals.iter())
                .flat_map(|normal| {
                    let [x, y, z] = normal.map(|it| (it * 127.0).round() as i8 as u8);
                    [x, y, z, 0]
                })
                .collect();
            let place = self.values(&kind(SIGNED_BYTE, "VEC3", 4, true), &bytes, true, "");
            lists.push(format!(r#""NORMAL":{place}"#));
        }
        if !mesh.uvs.is_empty() {
            let mut all = mesh.uvs.iter().flatten();
            let is_within = all.all(|it| (0.0..=1.0).contains(it));
            let all = mesh.uvs.iter().flatten();
            let place = if is_within {
                let bytes: Vec<u8> = all
                    .flat_map(|it| ((it * 65_535.0).round() as u16).to_le_bytes())
                    .collect();
                self.values(&kind(SHORT, "VEC2", 4, true), &bytes, true, "")
            } else {
                let bytes: Vec<u8> = all.flat_map(|it| it.to_le_bytes()).collect();
                self.values(&kind(FLOAT, "VEC2", 8, false), &bytes, true, "")
            };
            lists.push(format!(r#""TEXCOORD_0":{place}"#));
        }
        if !mesh.colors.is_empty() {
            let all = mesh.colors.iter().flatten();
            let bytes: Vec<u8> = all.map(|it| (it * 255.0).round() as u8).collect();
            let place = self.values(&kind(BYTE, "VEC4", 4, true), &bytes, true, "");
            lists.push(format!(r#""COLOR_0":{place}"#));
        }
        if let Some(bones) = &from.bones {
            self.bones(bones, &mut lists);
        }

        let order = if mesh.positions.len() < usize::from(u16::MAX) {
            let all = mesh
                .indices
                .iter()
                .flat_map(|it| (*it as u16).to_le_bytes());
            let bytes: Vec<u8> = all.collect();
            self.values(&kind(SHORT, "SCALAR", 2, false), &bytes, false, "")
        } else {
            let all = mesh.indices.iter().flat_map(|it| it.to_le_bytes());
            let bytes: Vec<u8> = all.collect();
            self.values(&kind(LONG, "SCALAR", 4, false), &bytes, false, "")
        };
        let material = from.material.map(|it| format!(r#","material":{it}"#));
        format!(
            r#"{{"attributes":{{{}}},"indices":{order}{}}}"#,
            lists.join(","),
            material.unwrap_or_default()
        )
    }

    fn bones(&mut self, from: &VertexBones, lists: &mut Vec<String>) {
        let all = from.bones.iter().flatten();
        let place = if all.clone().all(|it| *it <= u16::from(u8::MAX)) {
            let bytes: Vec<u8> = all.map(|it| *it as u8).collect();
            self.values(&kind(BYTE, "VEC4", 4, false), &bytes, true, "")
        } else {
            let bytes: Vec<u8> = all.flat_map(|it| it.to_le_bytes()).collect();
            self.values(&kind(SHORT, "VEC4", 8, false), &bytes, true, "")
        };
        lists.push(format!(r#""JOINTS_0":{place}"#));
        let bytes: Vec<u8> = (from.shares.iter())
            .flat_map(|shares| {
                let mut out = shares.map(|it| (it * 255.0).round() as u8);
                // Rounded shares may add up to a little less or more than one,
                // which the largest makes up for.
                let sum: i32 = out.iter().map(|it| i32::from(*it)).sum();
                if let Some(largest) = out.iter_mut().max() {
                    *largest = (i32::from(*largest) + 255 - sum).clamp(0, 255) as u8;
                }
                out
            })
            .collect();
        let place = self.values(&kind(BYTE, "VEC4", 4, true), &bytes, true, "");
        lists.push(format!(r#""WEIGHTS_0":{place}"#));
    }
}

fn material(from: &ModelMaterial) -> String {
    let desc = &from.desc;
    let texture = |name: &str, place: Option<usize>| {
        place.map_or_else(String::new, |it| format!(r#","{name}":{{"index":{it}}}"#))
    };
    let strongest = desc.emissive.iter().copied().fold(1.0, f32::max);
    let mut extensions = Vec::new();
    if desc.unlit {
        extensions.push(r#""KHR_materials_unlit":{}"#.to_owned());
    }
    if strongest > 1.0 {
        extensions.push(format!(
            r#""KHR_materials_emissive_strength":{{"emissiveStrength":{strongest}}}"#
        ));
    }
    let alpha = if desc.alpha_blend {
        r#","alphaMode":"BLEND""#.to_owned()
    } else if desc.alpha_cutoff > 0.0 {
        format!(r#","alphaMode":"MASK","alphaCutoff":{}"#, desc.alpha_cutoff)
    } else {
        String::new()
    };
    format!(
        concat!(
            r#"{{"pbrMetallicRoughness":{{"baseColorFactor":{},"metallicFactor":{},"#,
            r#""roughnessFactor":{}{}{}}},"emissiveFactor":{}{}{alpha},"doubleSided":{},"#,
            r#""extensions":{{{}}}}}"#
        ),
        floats(&desc.base_color),
        desc.metallic,
        desc.roughness,
        texture("baseColorTexture", from.base_color_texture),
        texture("metallicRoughnessTexture", from.roughness_texture),
        floats(&desc.emissive.map(|it| it / strongest)),
        texture("emissiveTexture", from.emissive_texture),
        desc.double_sided,
        extensions.join(","),
        alpha = alpha,
    )
}

/// What a file says of who is in it, and under which name.
fn person(from: &ModelCharacter) -> (&'static str, String) {
    let notes = &from.notes;
    let (title, licence) = (quoted(&notes.title), quoted(&notes.licence));
    if from.looks_along_minus_z {
        let bones: Vec<String> = (from.bones.iter())
            .map(|(bone, node)| format!(r#"{{"bone":"{}","node":{node}}}"#, bone.word()))
            .collect();
        let who = if notes.for_everybody {
            "Everyone"
        } else {
            "ExplicitlyLicensedPerson"
        };
        let text = format!(
            concat!(
                r#"{{"specVersion":"0.0","humanoid":{{"humanBones":[{}]}},"meta":{{"#,
                r#""title":{},"author":{},"allowedUserName":"{}","licenseName":{}}}}}"#
            ),
            bones.join(","),
            title,
            quoted(&notes.authors.join(", ")),
            who,
            licence
        );
        return ("VRM", text);
    }
    let bones: Vec<String> = (from.bones.iter())
        .map(|(bone, node)| format!(r#""{}":{{"node":{node}}}"#, bone.word()))
        .collect();
    let authors: Vec<String> = notes.authors.iter().map(|it| quoted(it)).collect();
    let who = if notes.for_everybody {
        "everyone"
    } else {
        "onlySeparatelyLicensedPerson"
    };
    let text = format!(
        concat!(
            r#"{{"specVersion":"1.0","humanoid":{{"humanBones":{{{}}}}},"meta":{{"#,
            r#""name":{},"authors":[{}],"avatarPermission":"{}","#,
            r#""allowRedistribution":{},"licenseUrl":{}}}}}"#
        ),
        bones.join(","),
        title,
        authors.join(","),
        who,
        notes.may_be_passed_on,
        licence
    );
    ("VRMC_vrm", text)
}

/// Writes a model as a binary glTF file. `picture` makes the file of a picture.
pub fn write_model(
    model: &ModelData,
    picture: &dyn Fn(&TextureData) -> Result<Picture, String>,
) -> Result<Vec<u8>, ModelError> {
    let mut writing = Writing::default();
    let mut meshes = Vec::new();
    let mut nodes = Vec::new();
    let mut children: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    for (number, node) in model.nodes.iter().enumerate() {
        if let Some(parent) = node.parent {
            children.entry(parent).or_default().push(number.to_string());
        }
    }
    for (number, node) in model.nodes.iter().enumerate() {
        let at = &node.local_transform;
        let mut text = format!(
            r#"{{"name":{},"translation":{},"rotation":{},"scale":{}"#,
            quoted(&node.name),
            listed(at.translation.to_array()),
            floats(&at.rotation.to_array()),
            floats(&at.scale.to_array())
        );
        if let Some(them) = children.get(&number) {
            let _ = write!(text, r#","children":[{}]"#, them.join(","));
        }
        let pieces = node
            .primitives
            .iter()
            .filter(|it| !it.mesh.indices.is_empty());
        let pieces: Vec<String> = pieces.map(|it| writing.primitive(it)).collect();
        if !pieces.is_empty() {
            let _ = write!(text, r#","mesh":{}"#, meshes.len());
            meshes.push(format!(r#"{{"primitives":[{}]}}"#, pieces.join(",")));
            if let Some(skin) = node.skin {
                let _ = write!(text, r#","skin":{skin}"#);
            }
        }
        text.push('}');
        nodes.push(text);
    }
    let mut skins = Vec::new();
    for skin in &model.skins {
        let all = skin.bones.iter().flat_map(|it| it.from_mesh).flatten();
        let bytes: Vec<u8> = all.flat_map(f32::to_le_bytes).collect();
        let places = writing.values(&kind(FLOAT, "MAT4", 64, false), &bytes, false, "");
        let joints: Vec<String> = skin.bones.iter().map(|it| it.node.to_string()).collect();
        skins.push(format!(
            r#"{{"inverseBindMatrices":{places},"joints":[{}]}}"#,
            joints.join(",")
        ));
    }
    let (mut images, mut textures) = (Vec::new(), Vec::new());
    for (number, texture) in model.textures.iter().enumerate() {
        let file = picture(texture).map_err(ModelError::Unsupported)?;
        let view = writing.view(&file.bytes, "");
        images.push(format!(
            r#"{{"bufferView":{view},"mimeType":"{}"}}"#,
            file.kind
        ));
        let sampler = usize::from(!texture.repeat);
        textures.push(format!(r#"{{"source":{number},"sampler":{sampler}}}"#));
    }

    let mut uses = vec![
        r#""KHR_materials_emissive_strength""#.to_owned(),
        r#""KHR_materials_unlit""#.to_owned(),
        r#""KHR_mesh_quantization""#.to_owned(),
    ];
    let mut extensions = String::new();
    if let Some(character) = &model.character {
        let (name, text) = person(character);
        uses.push(quoted(name));
        extensions = format!(r#","extensions":{{"{name}":{text}}}"#);
    }
    let roots: Vec<String> = (model.nodes.iter().enumerate())
        .filter(|(_, node)| node.parent.is_none())
        .map(|(number, _)| number.to_string())
        .collect();
    let mut text = format!(
        concat!(
            r#"{{"asset":{{"version":"2.0","generator":"earth-pipeline"}},"scene":0,"#,
            r#""scenes":[{{"nodes":[{}]}}],"extensionsUsed":[{}],"#,
            r#""extensionsRequired":["KHR_mesh_quantization"]{extensions}"#
        ),
        roots.join(","),
        uses.join(","),
        extensions = extensions,
    );
    // An empty list is against the rules of glTF.
    for (name, list) in [
        ("nodes", &nodes),
        ("meshes", &meshes),
        ("skins", &skins),
        ("materials", &model.materials.iter().map(material).collect()),
        ("textures", &textures),
        ("images", &images),
        ("bufferViews", &writing.views),
        ("accessors", &writing.accessors),
    ] {
        if !list.is_empty() {
            let _ = write!(text, r#","{name}":[{}]"#, list.join(","));
        }
    }
    if !textures.is_empty() {
        text.push_str(
            r#","samplers":[{"wrapS":10497,"wrapT":10497},{"wrapS":33071,"wrapT":33071}]"#,
        );
    }
    if !writing.numbers.is_empty() {
        let _ = write!(
            text,
            r#","buffers":[{{"byteLength":{}}}]"#,
            writing.numbers.len()
        );
    }
    text.push('}');
    glb::join(&text, &writing.numbers)
}
