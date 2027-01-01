//! The model port implemented with the `gltf` library.
//!
//! [`GltfModels`] reads one kind of file: binary glTF 2.0 that holds all it
//! needs. The files come from strangers. The library reads the text of one and
//! checks what it says against itself. The numbers in it are read here, each
//! place worked out and looked at before it is gone to and each count held to
//! the limits before room is made for it. Pictures in the file go to the codec
//! port. No type of the library appears in this crate's interface.
//!
//! What a file may hold and is not shown: normal and occlusion maps, a second
//! set of texture coordinates beside that of the base colour, animations and
//! morph targets, whose meshes are shown as they stand, more than four bones to
//! a corner, cameras and lights. Meshes may be packed with meshoptimizer or
//! Draco and pictures may be KTX2, where the codec port reads it: `unpack`
//! takes them apart first. A file that says it cannot do without an extension
//! this adapter does not know is refused.
//!
//! A VRM file is binary glTF with somebody in it, whom `person` finds.
//! [`write_model`] makes a file of a model, for the tools.

mod follows;
mod glb;
mod numbers;
mod person;
mod unpack;
mod write;

pub use write::{Picture, write_model};

use gltf::image::Source;
use gltf::json::validation::Checked;
use gltf::json::{Root, Value, deserialize};
use gltf::material::AlphaMode;
use gltf::mesh::Mode;
use gltf::texture::{Info, WrappingMode};
use gltf::{Document, Semantic};
use numbers::Numbers;
use ow_math::{DVec3, Quat, Transform, Vec3};
use ow_port_codec::{CodecError, CodecPort, PictureAsk};
use ow_port_models::{
    ModelData, ModelError, ModelLimits, ModelMaterial, ModelNode, ModelPort, ModelPrimitive,
    ModelSkin, SkinBone, VertexBones,
};
use ow_port_render::{MaterialDesc, MeshData, TextureFormat};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The longest name of a node that is kept, in characters.
const LONGEST_NAME: usize = 64;
/// What is said to be below which alpha a surface is not there, where a
/// material leaves out such places and does not say.
const USUAL_CUTOFF: f32 = 0.5;
/// The most bones of all skins, for each node there may be: a person in several
/// pieces has the same bones in a skin for each.
const MOST_BONES_PER_NODE: usize = 8;
/// What a bone without a matrix has: nothing is moved.
const STAYS: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// The model port adapter for binary glTF.
pub struct GltfModels {
    pictures: Arc<dyn CodecPort>,
}

impl GltfModels {
    /// An adapter that has the pictures in models decoded by `pictures`.
    pub fn new(pictures: Arc<dyn CodecPort>) -> Self {
        Self { pictures }
    }
}

fn malformed(why: &str) -> ModelError {
    ModelError::Malformed(why.to_owned())
}

/// A number from 0 to 1, for one that may be anything.
fn share(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// What a file is read into.
struct Reading<'a> {
    document: &'a Document,
    numbers: Numbers<'a>,
    limits: ModelLimits,
    pictures: &'a dyn CodecPort,
    model: ModelData,
    vertices: usize,
    indices: usize,
    /// Where the materials that were met are, by their numbers in the file.
    materials: BTreeMap<usize, usize>,
    /// Where the textures are, by the number of the picture, whether its
    /// values are linear and whether it repeats.
    textures: BTreeMap<(usize, bool, bool), usize>,
    /// Where the nodes of the file are in the model.
    places: BTreeMap<usize, usize>,
    /// Where its skins are, for those that something is tied to.
    skins: BTreeMap<usize, usize>,
}

impl Reading<'_> {
    /// Reads the nodes of the scene, each after the one it is on.
    fn nodes(&mut self) -> Result<(), ModelError> {
        let document = self.document;
        let scene = document
            .default_scene()
            .or_else(|| document.scenes().next())
            .ok_or_else(|| malformed("there is no scene in it"))?;
        let mut seen = BTreeSet::new();
        let mut waiting: Vec<(gltf::Node<'_>, Option<usize>)> =
            scene.nodes().map(|node| (node, None)).collect();
        waiting.reverse();
        while let Some((node, parent)) = waiting.pop() {
            // A node is on one other at most, or there would be no end to it.
            if !seen.insert(node.index()) {
                return Err(malformed("a node is there more than once"));
            }
            if self.model.nodes.len() >= self.limits.max_nodes {
                return Err(ModelError::TooLarge("too many nodes".to_owned()));
            }
            let number = self.model.nodes.len();
            self.places.insert(node.index(), number);
            let bones = node.skin().map(|skin| skin.joints().count());
            let mut primitives = Vec::new();
            for primitive in node.mesh().iter().flat_map(gltf::Mesh::primitives) {
                primitives.push(self.primitive(&primitive, bones)?);
            }
            let is_tied = primitives.iter().any(|it| it.bones.is_some());
            let skin = node.skin().filter(|_| is_tied).map(|skin| {
                let next = self.skins.len();
                *self.skins.entry(skin.index()).or_insert(next)
            });
            self.model.nodes.push(ModelNode {
                name: (node.name().unwrap_or_default().chars())
                    .take(LONGEST_NAME)
                    .collect(),
                parent,
                local_transform: transform(&node)?,
                primitives,
                skin,
            });
            let from = waiting.len();
            waiting.extend(node.children().map(|child| (child, Some(number))));
            if let Some(children) = waiting.get_mut(from..) {
                children.reverse();
            }
            if waiting.len() > self.limits.max_nodes {
                return Err(ModelError::TooLarge("too many nodes".to_owned()));
            }
        }
        Ok(())
    }

    /// Reads the skins that something is tied to, once every node is known.
    fn skins(&mut self) -> Result<(), ModelError> {
        let most = self.limits.max_nodes.saturating_mul(MOST_BONES_PER_NODE);
        let mut left = most;
        let mut read = vec![ModelSkin::default(); self.skins.len()];
        for skin in self.document.skins() {
            let place = self.skins.get(&skin.index());
            let Some(slot) = place.and_then(|place| read.get_mut(*place)) else {
                continue;
            };
            let long = skin.joints().count();
            left = (left.checked_sub(long))
                .ok_or_else(|| ModelError::TooLarge("too many bones".to_owned()))?;
            let matrices = match skin.inverse_bind_matrices() {
                Some(matrices) => self.numbers.matrices(&matrices, most)?,
                None => vec![STAYS; long],
            };
            if matrices.len() < long {
                return Err(malformed("a bone is at no place"));
            }
            for (joint, from_mesh) in skin.joints().zip(matrices) {
                let node = self.places.get(&joint.index()).copied();
                let node = node.ok_or_else(|| malformed("a bone is not in the scene"))?;
                slot.bones.push(SkinBone { node, from_mesh });
            }
        }
        self.model.skins = read;
        Ok(())
    }

    fn primitive(
        &mut self,
        from: &gltf::Primitive<'_>,
        bones: Option<usize>,
    ) -> Result<ModelPrimitive, ModelError> {
        if from.mode() != Mode::Triangles {
            return Err(ModelError::Unsupported(
                "points, lines and strips of triangles".to_owned(),
            ));
        }
        let positions = from
            .get(&Semantic::Positions)
            .ok_or_else(|| malformed("a mesh has no positions"))?;
        let too_many =
            || ModelError::TooLarge(format!("more than {} vertices", self.limits.max_vertices));
        let indices = from.indices();
        let long = (indices.as_ref()).map_or(positions.count(), |it| it.count());
        self.indices = self.indices.saturating_add(long);
        if self.indices > self.limits.max_indices() {
            return Err(too_many());
        }
        // Several pieces of a model may share one list of corners. Each gets
        // those that are its own, or a person would count ten times.
        let (indices, used) = match &indices {
            Some(indices) => {
                let order = self.numbers.indices(indices)?;
                let mut used = order.clone();
                used.sort_unstable();
                used.dedup();
                (order, Some(used))
            }
            None => (Vec::new(), None),
        };
        let used = used.filter(|used| used.len() != positions.count());
        let count = used.as_ref().map_or(positions.count(), Vec::len);
        self.vertices = self.vertices.saturating_add(count);
        if self.vertices > self.limits.max_vertices {
            return Err(too_many());
        }
        let indices = match &used {
            _ if from.indices().is_none() => (0..count as u32).collect(),
            Some(used) => (indices.iter())
                .map(|corner| used.binary_search(corner).unwrap_or(0) as u32)
                .collect(),
            None => indices,
        };
        let used = used.as_deref();
        let numbers = &self.numbers;
        let positions = numbers.floats::<3>(&positions, used)?;
        let normals = match from.get(&Semantic::Normals) {
            Some(normals) => (numbers.floats::<3>(&normals, used)?.into_iter())
                .map(|normal| Vec3::from_array(normal).normalize_or(Vec3::Y).to_array())
                .collect(),
            None => Vec::new(),
        };
        let material = from.material();
        let base = material.pbr_metallic_roughness().base_color_texture();
        let set = base.as_ref().map_or(0, |texture| {
            let moved = texture.texture_transform().and_then(|it| it.tex_coord());
            moved.unwrap_or(texture.tex_coord())
        });
        let uvs = match from.get(&Semantic::TexCoords(set)) {
            Some(uvs) => moved(numbers.floats::<2>(&uvs, used)?, base.as_ref()),
            None => Vec::new(),
        };
        let colors = match from.get(&Semantic::Colors(0)) {
            Some(colors) => (numbers.colors(&colors, used)?.into_iter())
                .map(|color| color.map(share))
                .collect(),
            None => Vec::new(),
        };
        let bones = match bones {
            Some(bones) => self.tied(from, used, bones, count)?,
            None => None,
        };
        let mesh = MeshData {
            positions,
            normals,
            uvs,
            colors,
            indices,
        };
        mesh.validate()
            .map_err(|error| ModelError::Malformed(error.to_string()))?;
        Ok(ModelPrimitive {
            mesh,
            bones,
            material: self.material(&material)?,
        })
    }

    /// Which of so many bones move the corners of a mesh, if it says.
    fn tied(
        &self,
        from: &gltf::Primitive<'_>,
        used: Option<&[u32]>,
        bones: usize,
        corners: usize,
    ) -> Result<Option<VertexBones>, ModelError> {
        let (Some(joints), Some(weights)) = (
            from.get(&Semantic::Joints(0)),
            from.get(&Semantic::Weights(0)),
        ) else {
            return Ok(None);
        };
        let joints = self.numbers.floats::<4>(&joints, used)?;
        let weights = self.numbers.floats::<4>(&weights, used)?;
        if joints.len() != corners || weights.len() != corners {
            return Err(malformed("not every corner is tied to bones"));
        }
        let mut tied = VertexBones::default();
        for (joints, weights) in joints.into_iter().zip(weights) {
            let weights = weights.map(share);
            let all: f32 = weights.iter().sum();
            // What goes with no bone goes with the first.
            let shares = if all > 0.0 {
                weights.map(|it| it / all)
            } else {
                [1.0, 0.0, 0.0, 0.0]
            };
            // Files name bones that are not there where they have no share.
            let mut these = [0_u16; 4];
            for ((slot, bone), part) in these.iter_mut().zip(joints).zip(shares) {
                if part > 0.0 {
                    if bone < 0.0 || bone as usize >= bones {
                        return Err(malformed("a corner is tied to a bone that is not there"));
                    }
                    *slot = bone as u16;
                }
            }
            tied.bones.push(these);
            tied.shares.push(shares);
        }
        Ok(Some(tied))
    }

    /// Reads a material once, and says where it is. `None` for the one that
    /// meshes without any have.
    fn material(&mut self, from: &gltf::Material<'_>) -> Result<Option<usize>, ModelError> {
        let Some(index) = from.index() else {
            return Ok(None);
        };
        if let Some(known) = self.materials.get(&index) {
            return Ok(Some(*known));
        }
        if self.model.materials.len() >= self.limits.max_materials {
            return Err(ModelError::TooLarge("too many materials".to_owned()));
        }
        let look = from.pbr_metallic_roughness();
        let strength = from.emissive_strength().unwrap_or(1.0);
        let emissive = from.emissive_factor().map(|part| {
            let light = share(part) * strength;
            if light.is_finite() {
                light.max(0.0)
            } else {
                0.0
            }
        });
        let material = ModelMaterial {
            desc: MaterialDesc {
                base_color: look.base_color_factor().map(share),
                metallic: share(look.metallic_factor()),
                roughness: share(look.roughness_factor()),
                emissive,
                unlit: from.unlit(),
                double_sided: from.double_sided(),
                alpha_blend: from.alpha_mode() == AlphaMode::Blend,
                alpha_cutoff: if from.alpha_mode() == AlphaMode::Mask {
                    share(from.alpha_cutoff().unwrap_or(USUAL_CUTOFF))
                } else {
                    0.0
                },
                ..MaterialDesc::default()
            },
            base_color_texture: self.texture(look.base_color_texture(), false)?,
            roughness_texture: self.texture(look.metallic_roughness_texture(), true)?,
            emissive_texture: self.texture(from.emissive_texture(), false)?,
        };
        let number = self.model.materials.len();
        self.model.materials.push(material);
        self.materials.insert(index, number);
        Ok(Some(number))
    }

    /// Has a picture decoded once for each way it is used, and says where it
    /// is.
    fn texture(
        &mut self,
        from: Option<Info<'_>>,
        is_linear: bool,
    ) -> Result<Option<usize>, ModelError> {
        let Some(texture) = from.map(|info| info.texture()) else {
            return Ok(None);
        };
        let repeats = texture.sampler().wrap_s() != WrappingMode::ClampToEdge;
        let picture = texture.source();
        let key = (picture.index(), is_linear, repeats);
        if let Some(known) = self.textures.get(&key) {
            return Ok(Some(*known));
        }
        if self.model.textures.len() >= self.limits.max_textures {
            return Err(ModelError::TooLarge("too many pictures".to_owned()));
        }
        let Source::View { view, .. } = picture.source() else {
            return Err(ModelError::Unsupported(
                "pictures in files beside it".to_owned(),
            ));
        };
        let bytes = self.numbers.view(&view)?;
        let ask = PictureAsk {
            max_size: self.limits.max_texture_size,
            // Blocks hold colours and not other values.
            blocks: self.limits.blocks.filter(|_| !is_linear),
        };
        let mut data = (self.pictures)
            .decode_picture(bytes, ask)
            .map_err(|error| match error {
                CodecError::LimitExceeded(what) => {
                    ModelError::TooLarge(format!("a picture in it: {what}"))
                }
                CodecError::UnsupportedFormat(what) => {
                    ModelError::Unsupported(format!("pictures: {what}"))
                }
                other => ModelError::Malformed(format!("a picture in it: {other}")),
            })?;
        data.repeat = repeats;
        if is_linear {
            data.format = TextureFormat::Rgba8Linear;
        }
        data.validate()
            .map_err(|error| ModelError::Malformed(error.to_string()))?;
        let number = self.model.textures.len();
        self.model.textures.push(data);
        self.textures.insert(key, number);
        Ok(Some(number))
    }
}

/// Texture coordinates after the picture was moved, turned and made larger or
/// smaller on the surface, where the file says so of the base colour.
fn moved(mut uvs: Vec<[f32; 2]>, base: Option<&Info<'_>>) -> Vec<[f32; 2]> {
    let Some(how) = base.and_then(Info::texture_transform) else {
        return uvs;
    };
    let ([x, y], [wide, high]) = (how.offset(), how.scale());
    let (sin, cos) = how.rotation().sin_cos();
    for uv in &mut uvs {
        let [u, v] = [uv[0] * wide, uv[1] * high];
        let to = [x + cos * u + sin * v, y - sin * u + cos * v];
        *uv = to.map(|it| if it.is_finite() { it } else { 0.0 });
    }
    uvs
}

/// Where a node is on the one it is on.
fn transform(node: &gltf::Node<'_>) -> Result<Transform, ModelError> {
    let (at, turned, scale) = node.transform().decomposed();
    let all = at.iter().chain(&turned).chain(&scale);
    if !all.clone().all(|number| number.is_finite()) {
        return Err(malformed("a node is at no place"));
    }
    let [x, y, z, w] = turned;
    Ok(Transform {
        translation: DVec3::new(at[0].into(), at[1].into(), at[2].into()),
        rotation: Quat::from_xyzw(x, y, z, w).normalize(),
        scale: Vec3::from_array(scale),
    })
}

/// Refuses a file that cannot do without what this adapter does not know, by
/// the name it goes by.
fn check_needs(text: &Value) -> Result<(), ModelError> {
    let needs = text.get("extensionsRequired").and_then(Value::as_array);
    let mut needs = needs.into_iter().flatten().filter_map(Value::as_str);
    match needs.find(|name| !gltf::json::extensions::ENABLED_EXTENSIONS.contains(name)) {
        Some(name) => Err(ModelError::Unsupported(format!(
            "extension {}",
            name.chars().take(LONGEST_NAME).collect::<String>()
        ))),
        None => Ok(()),
    }
}

/// Refuses what the library takes on trust and would stop the program over:
/// that a mesh has its positions among the numbers of the file, and that a
/// picture is somewhere.
fn look_over(text: &gltf::json::Root) -> Result<(), ModelError> {
    let positions = Checked::Valid(Semantic::Positions);
    let meshes = text.meshes.iter().flat_map(|mesh| &mesh.primitives);
    if meshes
        .filter_map(|mesh| mesh.attributes.get(&positions))
        .any(|index| index.value() >= text.accessors.len())
    {
        return Err(malformed("a mesh has its positions nowhere"));
    }
    let is_somewhere = |picture: &gltf::json::Image| match picture.buffer_view {
        Some(_) => picture.mime_type.is_some(),
        None => picture.uri.is_some(),
    };
    if !text.images.iter().all(is_somewhere) {
        return Err(malformed(
            "it does not say where a picture is, or of what kind",
        ));
    }
    Ok(())
}

impl ModelPort for GltfModels {
    fn supported_extensions(&self) -> Vec<String> {
        vec!["glb".to_owned(), "vrm".to_owned()]
    }

    fn decode(&self, bytes: &[u8], limits: ModelLimits) -> Result<ModelData, ModelError> {
        let (text, numbers) = glb::split(bytes)?;
        let in_text = |error: gltf::json::Error| ModelError::Malformed(error.to_string());
        let mut text: Value = deserialize::from_slice(text).map_err(in_text)?;
        let numbers = unpack::unpack(&mut text, numbers, &limits)?;
        check_needs(&text)?;
        let text: Root = deserialize::from_value(text).map_err(in_text)?;
        look_over(&text)?;
        let refused = |error: gltf::Error| ModelError::Malformed(error.to_string());
        let document = Document::from_json(text).map_err(refused)?;
        let mut reading = Reading {
            document: &document,
            numbers: Numbers::new(&numbers),
            limits,
            pictures: self.pictures.as_ref(),
            model: ModelData::default(),
            vertices: 0,
            indices: 0,
            materials: BTreeMap::new(),
            textures: BTreeMap::new(),
            places: BTreeMap::new(),
            skins: BTreeMap::new(),
        };
        reading.nodes()?;
        follows::hang_on_limbs(&document, &mut reading.model, &mut reading.places);
        reading.skins()?;
        let extension = |name: &str| document.extension_value(name).cloned();
        reading.model.character = person::person(extension, &reading.places)?;
        Ok(reading.model)
    }
}

#[cfg(test)]
mod tests;
