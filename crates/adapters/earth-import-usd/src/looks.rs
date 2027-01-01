//! Materials of a scene, as far as their preview surfaces say how they look.

use crate::files::Folder;
use crate::values;
use openusd::ar::split_package_relative_path_inner;
use openusd::sdf::{AssetPath, Path};
use openusd::usd::{Prim, PrimPredicate, Stage};
use openusd::usdz::package_entry;
use openusd::vt::Value;
use ow_port_codec::{CodecPort, PictureAsk};
use ow_port_models::{ModelData, ModelError, ModelLimits, ModelMaterial};
use ow_port_render::{MaterialDesc, TextureData, TextureFormat};
use std::collections::BTreeMap;

/// The shader that every renderer knows, and the one that reads a picture.
const SURFACE: &str = "UsdPreviewSurface";
const PICTURE: &str = "UsdUVTexture";
/// What a surface has where nobody says.
const USUAL_GREY: f32 = 0.18;
const USUAL_ROUGHNESS: f32 = 0.5;

/// The materials that were read so far.
pub(crate) struct Looks<'a> {
    pub(crate) stage: &'a Stage,
    pub(crate) folder: &'a Folder,
    pub(crate) pictures: &'a dyn CodecPort,
    pub(crate) limits: ModelLimits,
    pub(crate) known: BTreeMap<String, usize>,
    /// The pictures, by their names and by whether their values are linear.
    pub(crate) textures: BTreeMap<(String, bool), Option<usize>>,
    pub(crate) notes: Vec<String>,
}

fn identifier(prim: &Prim) -> Option<String> {
    values::of(prim, "info:id").and_then(|it| values::word(&it))
}

fn share(value: f64) -> f32 {
    value.clamp(0.0, 1.0) as f32
}

impl Looks<'_> {
    /// The material a thing is bound to, or something it is on.
    pub(crate) fn of(
        &mut self,
        prim: &Prim,
        is_double_sided: bool,
        model: &mut ModelData,
    ) -> Result<Option<usize>, ModelError> {
        let mut on = Some(prim.clone());
        while let Some(here) = on {
            for name in ["material:binding", "material:binding:preview"] {
                let targets = here.relationship(name).forwarded_targets();
                if let Some(path) = targets.ok().and_then(|it| it.into_iter().next()) {
                    return self.material(&path, is_double_sided, model);
                }
            }
            on = here.parent();
        }
        Ok(None)
    }

    fn material(
        &mut self,
        path: &Path,
        is_double_sided: bool,
        model: &mut ModelData,
    ) -> Result<Option<usize>, ModelError> {
        let key = format!("{path} {is_double_sided}");
        if let Some(known) = self.known.get(&key) {
            return Ok(Some(*known));
        }
        if model.materials.len() >= self.limits.max_materials {
            return Err(ModelError::TooLarge("too many materials".to_owned()));
        }
        let Ok(prim) = self.stage.prim(path.clone()) else {
            return Ok(None);
        };
        let inside = prim.filtered_subtree(PrimPredicate::DEFAULT_PROXIES);
        let mut inside = inside.into_iter().flatten().flatten();
        let surface = inside.find(|it| identifier(it).as_deref() == Some(SURFACE));
        let mut desc = MaterialDesc {
            base_color: [USUAL_GREY, USUAL_GREY, USUAL_GREY, 1.0],
            roughness: USUAL_ROUGHNESS,
            double_sided: is_double_sided,
            ..MaterialDesc::default()
        };
        let mut material = ModelMaterial::default();
        if let Some(surface) = surface {
            let value = |name: &str| values::of(&surface, &format!("inputs:{name}"));
            let number = |name: &str| value(name).and_then(|it| values::number(&it));
            if let Some(color) = value("diffuseColor").and_then(|it| values::three(&it)) {
                let [r, g, b] = color.map(share);
                desc.base_color = [r, g, b, 1.0];
            }
            if let Some(light) = value("emissiveColor").and_then(|it| values::three(&it)) {
                desc.emissive = light.map(|it| it.clamp(0.0, 1_000.0) as f32);
            }
            desc.roughness = number("roughness").map_or(desc.roughness, share);
            desc.metallic = number("metallic").map_or(0.0, share);
            let cutoff = number("opacityThreshold").map_or(0.0, share);
            let opacity = number("opacity").map_or(1.0, share);
            desc.base_color[3] = opacity;
            material.base_color_texture = self.picture(&surface, "diffuseColor", false, model)?;
            material.roughness_texture = self.picture(&surface, "roughness", true, model)?;
            material.emissive_texture = self.picture(&surface, "emissiveColor", false, model)?;
            // A picture takes the place of the number, and is not multiplied.
            if material.base_color_texture.is_some() {
                desc.base_color = [1.0, 1.0, 1.0, opacity];
            }
            if material.roughness_texture.is_some() {
                desc.roughness = 1.0;
            }
            if material.emissive_texture.is_some() {
                desc.emissive = [1.0; 3];
            }
            let has_holes = surface.attribute("inputs:opacity").connections();
            let has_holes = has_holes.is_ok_and(|it| !it.is_empty());
            desc.alpha_cutoff = if cutoff > 0.0 { cutoff } else { 0.0 };
            desc.alpha_blend = cutoff <= 0.0 && (opacity < 1.0 || has_holes);
        } else {
            self.notes
                .push(format!("{path} has no preview surface and is grey"));
        }
        material.desc = desc;
        let number = model.materials.len();
        model.materials.push(material);
        self.known.insert(key, number);
        Ok(Some(number))
    }

    /// The picture that an input of a surface is connected to.
    fn picture(
        &mut self,
        surface: &Prim,
        input: &str,
        is_linear: bool,
        model: &mut ModelData,
    ) -> Result<Option<usize>, ModelError> {
        let input = surface.attribute(format!("inputs:{input}"));
        let from = input
            .connections()
            .ok()
            .and_then(|it| it.into_iter().next());
        let Some(from) = from else { return Ok(None) };
        let Ok(shader) = self.stage.prim(from.prim_path()) else {
            return Ok(None);
        };
        if identifier(&shader).as_deref() != Some(PICTURE) {
            return Ok(None);
        }
        let Some(Value::AssetPath(path)) = values::of(&shader, "inputs:file") else {
            return Ok(None);
        };
        let Some((name, bytes)) = self.file(&path) else {
            return Ok(None);
        };
        let key = (name.clone(), is_linear);
        if let Some(known) = self.textures.get(&key) {
            return Ok(*known);
        }
        if model.textures.len() >= self.limits.max_textures {
            return Err(ModelError::TooLarge("too many pictures".to_owned()));
        }
        let ask = PictureAsk {
            max_size: self.limits.max_texture_size,
            blocks: self.limits.blocks.filter(|_| !is_linear),
        };
        let read = self.pictures.decode_picture(&bytes, ask);
        let read = read.map(|picture| TextureData {
            repeat: true,
            format: if is_linear {
                TextureFormat::Rgba8Linear
            } else {
                picture.format
            },
            ..picture
        });
        let number = match read {
            Ok(picture) if picture.validate().is_ok() => {
                model.textures.push(picture);
                Some(model.textures.len() - 1)
            }
            Ok(_) => None,
            Err(error) => {
                self.notes.push(format!("{name} is left out: {error}"));
                None
            }
        };
        self.textures.insert(key, number);
        Ok(number)
    }

    /// The bytes of a picture, and the name it was found under.
    fn file(&self, path: &AssetPath) -> Option<(String, Vec<u8>)> {
        let name = path.resolved_path().unwrap_or_else(|| path.as_str());
        if let Some((package, inner)) = split_package_relative_path_inner(name) {
            let bytes = package_entry(self.folder, &package, &inner).ok()?;
            return Some((name.to_owned(), bytes.to_vec()));
        }
        let bytes = self.folder.bytes(name)?;
        Some((name.to_owned(), bytes.to_vec()))
    }
}
