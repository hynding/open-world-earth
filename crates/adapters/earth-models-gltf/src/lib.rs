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
//! set of texture coordinates beside that of the base colour, animations,
//! skins and morph targets, whose meshes are shown as they stand, cameras and
//! lights. A file that says it cannot do without an extension this adapter
//! does not know is refused, and with it meshes packed with Draco or meshopt.

mod numbers;

use gltf::image::Source;
use gltf::json::validation::Checked;
use gltf::material::AlphaMode;
use gltf::mesh::Mode;
use gltf::texture::{Info, WrappingMode};
use gltf::{Document, Gltf, Semantic};
use numbers::Numbers;
use ow_math::{DVec3, Quat, Transform, Vec3};
use ow_port_codec::{CodecError, CodecPort};
use ow_port_models::{
    ModelData, ModelError, ModelLimits, ModelMaterial, ModelNode, ModelPort, ModelPrimitive,
};
use ow_port_render::{MaterialDesc, MeshData, TextureFormat};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The longest name of a node that is kept, in characters.
const LONGEST_NAME: usize = 64;
/// What is said to be below which alpha a surface is not there, where a
/// material leaves out such places and does not say.
const USUAL_CUTOFF: f32 = 0.5;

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
            let mut primitives = Vec::new();
            for primitive in node.mesh().iter().flat_map(gltf::Mesh::primitives) {
                primitives.push(self.primitive(&primitive)?);
            }
            self.model.nodes.push(ModelNode {
                name: (node.name().unwrap_or_default().chars())
                    .take(LONGEST_NAME)
                    .collect(),
                parent,
                local_transform: transform(&node)?,
                primitives,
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

    fn primitive(&mut self, from: &gltf::Primitive<'_>) -> Result<ModelPrimitive, ModelError> {
        if from.mode() != Mode::Triangles {
            return Err(ModelError::Unsupported(
                "points, lines and strips of triangles".to_owned(),
            ));
        }
        let positions = from
            .get(&Semantic::Positions)
            .ok_or_else(|| malformed("a mesh has no positions"))?;
        let count = positions.count();
        self.vertices = self.vertices.saturating_add(count);
        let indices = from.indices();
        self.indices =
            (self.indices).saturating_add(indices.as_ref().map_or(count, |it| it.count()));
        if self.vertices > self.limits.max_vertices || self.indices > self.limits.max_indices() {
            return Err(ModelError::TooLarge(format!(
                "more than {} vertices",
                self.limits.max_vertices
            )));
        }
        let numbers = &self.numbers;
        let positions = numbers.floats::<3>(&positions)?;
        let normals = match from.get(&Semantic::Normals) {
            Some(normals) => (numbers.floats::<3>(&normals)?.into_iter())
                .map(|normal| Vec3::from_array(normal).normalize_or(Vec3::Y).to_array())
                .collect(),
            None => Vec::new(),
        };
        let material = from.material();
        let base = material.pbr_metallic_roughness().base_color_texture();
        let set = base.map_or(0, |texture| texture.tex_coord());
        let uvs = match from.get(&Semantic::TexCoords(set)) {
            Some(uvs) => numbers.floats::<2>(&uvs)?,
            None => Vec::new(),
        };
        let colors = match from.get(&Semantic::Colors(0)) {
            Some(colors) => (numbers.colors(&colors)?.into_iter())
                .map(|color| color.map(share))
                .collect(),
            None => Vec::new(),
        };
        let indices = match &indices {
            Some(indices) => numbers.indices(indices)?,
            None => (0..count as u32).collect(),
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
            material: self.material(&material)?,
        })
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
        let mut data = self
            .pictures
            .decode_image(bytes, self.limits.max_texture_size)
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
        vec!["glb".to_owned()]
    }

    fn decode(&self, bytes: &[u8], limits: ModelLimits) -> Result<ModelData, ModelError> {
        if !bytes.starts_with(b"glTF") {
            return Err(malformed("it is not binary glTF"));
        }
        let refused = |error: gltf::Error| ModelError::Malformed(error.to_string());
        let Gltf { document, blob } =
            Gltf::from_slice_without_validation(bytes).map_err(refused)?;
        let text = document.into_json();
        look_over(&text)?;
        let document = Document::from_json(text).map_err(refused)?;
        let mut reading = Reading {
            document: &document,
            numbers: Numbers::new(blob.as_deref().unwrap_or_default()),
            limits,
            pictures: self.pictures.as_ref(),
            model: ModelData::default(),
            vertices: 0,
            indices: 0,
            materials: BTreeMap::new(),
            textures: BTreeMap::new(),
        };
        reading.nodes()?;
        Ok(reading.model)
    }
}

#[cfg(test)]
mod tests;
