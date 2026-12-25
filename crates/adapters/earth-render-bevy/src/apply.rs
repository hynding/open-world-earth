//! Applying queued render calls to Bevy's entities and assets.

use crate::host::SharedResource;
use crate::shared::RenderCommand;
use crate::water::{WaterMaterial, Waves, has_waves};
use crate::wind::{LeafMaterial, Sway, has_sway};
use bevy::asset::RenderAssetUsages;
use bevy::camera::Exposure;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat as GpuTextureFormat,
};
use ow_math::DVec3;
use ow_port_render::{
    CameraDesc, EnvironmentDesc, InstanceDesc, LightDesc, LightKind, MaterialDesc, MeshData,
    SeaDesc, TextureData, TextureFormat, TextureHandle,
};
use std::collections::HashMap;

/// How many samples a picture seen at a shallow angle may take along the
/// stretched direction. Ground seen towards the horizon needs this to stay
/// sharp; 8 is within what every WebGPU device offers.
const ANISOTROPY: u16 = 8;
/// How many of the depth buffer's smallest steps make up a surface's whole
/// distance. Depth is stored as a 32-bit float that shrinks with distance,
/// and the graphics card measures a bias in steps of the float's last
/// place, so a bias of this many steps times a fraction moves a surface by
/// that fraction of its distance, however far away it is.
const DEPTH_STEPS: f32 = 8_388_608.0;
/// The largest depth bias honoured, as a fraction of distance.
const MAX_DEPTH_BIAS_FRACTION: f32 = 0.1;
/// The fraction of light fog lets through at its half distance.
const FOG_HALF: f32 = 0.5;

/// A material as Bevy holds it.
#[derive(Clone)]
enum Surface {
    /// Bevy's own lit material.
    Plain(Handle<StandardMaterial>),
    /// The same with waves.
    Water(Handle<WaterMaterial>),
    /// The same, moved by the wind.
    Leaf(Handle<LeafMaterial>),
}

/// Bevy's side of every handle the core holds, plus the values needed to
/// re-place everything when the origin moves.
#[derive(Resource, Default)]
pub(crate) struct Mirror {
    origin: DVec3,
    meshes: HashMap<u64, Handle<Mesh>>,
    textures: HashMap<u64, Handle<Image>>,
    materials: HashMap<u64, Surface>,
    instances: HashMap<u64, (Entity, ow_math::Transform)>,
    lights: HashMap<u64, (Entity, LightDesc)>,
    camera: Option<(Entity, CameraDesc)>,
    environment: Option<EnvironmentDesc>,
    sea: SeaDesc,
}

/// Narrows a world transform to Bevy's 32-bit transform, relative to the origin.
fn place(transform: &ow_math::Transform, origin: DVec3) -> Transform {
    let local = transform.relative_to(origin);
    let t = local.translation.as_vec3();
    let r = local.rotation;
    Transform {
        translation: Vec3::new(t.x, t.y, t.z),
        rotation: Quat::from_xyzw(r.x, r.y, r.z, r.w),
        scale: Vec3::new(local.scale.x, local.scale.y, local.scale.z),
    }
}

fn linear(rgb: [f32; 3]) -> Color {
    Color::linear_rgb(rgb[0], rgb[1], rgb[2])
}

fn build_mesh(data: MeshData) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    let has_normals = !data.normals.is_empty();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, data.positions);
    if has_normals {
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, data.normals);
    }
    if !data.uvs.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, data.uvs);
    }
    if !data.colors.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, data.colors);
    }
    mesh.insert_indices(Indices::U32(data.indices));
    if !has_normals {
        mesh.compute_normals();
    }
    mesh
}

fn build_image(data: TextureData) -> Image {
    let format = match data.format {
        TextureFormat::Rgba8Srgb => GpuTextureFormat::Rgba8UnormSrgb,
        TextureFormat::Rgba8Linear => GpuTextureFormat::Rgba8Unorm,
    };
    let size = Extent3d {
        width: data.width,
        height: data.height,
        depth_or_array_layers: 1,
    };
    let (pixels, mip_levels) = with_mip_chain(data.pixels, data.width, data.height);
    let mut image = Image::new_uninit(
        size,
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(pixels);
    image.texture_descriptor.mip_level_count = mip_levels;
    let address_mode = if data.repeat {
        ImageAddressMode::Repeat
    } else {
        ImageAddressMode::ClampToEdge
    };
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address_mode,
        address_mode_v: address_mode,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: ANISOTROPY,
        ..ImageSamplerDescriptor::linear()
    });
    image
}

/// Appends smaller copies of a four-byte-per-pixel picture, each half the
/// size of the one before down to a single pixel, and returns the bytes with
/// the number of levels. Without them a picture seen from far away or at a
/// shallow angle shimmers.
///
/// Each smaller pixel is the plain average of the four it covers. For
/// colour stored with the sRGB curve that is very slightly darker than an
/// average of light would be, which is not visible in ground pictures.
fn with_mip_chain(mut pixels: Vec<u8>, width: u32, height: u32) -> (Vec<u8>, u32) {
    let (mut w, mut h) = (width as usize, height as usize);
    if pixels.len() != w * h * 4 || w == 0 || h == 0 {
        return (pixels, 1);
    }
    let mut levels = 1;
    let mut start = 0;
    while w > 1 || h > 1 {
        let (next_w, next_h) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = Vec::with_capacity(next_w * next_h * 4);
        for y in 0..next_h {
            for x in 0..next_w {
                let (x0, y0) = ((x * 2).min(w - 1), (y * 2).min(h - 1));
                let (x1, y1) = ((x * 2 + 1).min(w - 1), (y * 2 + 1).min(h - 1));
                for channel in 0..4 {
                    let at = |px: usize, py: usize| {
                        u32::from(
                            pixels
                                .get(start + (py * w + px) * 4 + channel)
                                .copied()
                                .unwrap_or(0),
                        )
                    };
                    let sum = at(x0, y0) + at(x1, y0) + at(x0, y1) + at(x1, y1);
                    next.push(((sum + 2) / 4) as u8);
                }
            }
        }
        start = pixels.len();
        pixels.extend_from_slice(&next);
        (w, h) = (next_w, next_h);
        levels += 1;
    }
    (pixels, levels)
}

fn build_material(desc: &MaterialDesc, textures: &HashMap<u64, Handle<Image>>) -> StandardMaterial {
    let [r, g, b, a] = desc.base_color;
    let picture = |texture: Option<TextureHandle>| {
        texture.and_then(|texture| textures.get(&texture.0).cloned())
    };
    StandardMaterial {
        base_color: Color::linear_rgba(r, g, b, a),
        base_color_texture: picture(desc.base_color_texture),
        emissive_texture: picture(desc.emissive_texture),
        metallic: desc.metallic,
        perceptual_roughness: desc.roughness,
        emissive: LinearRgba::rgb(desc.emissive[0], desc.emissive[1], desc.emissive[2]),
        unlit: desc.unlit,
        double_sided: desc.double_sided,
        cull_mode: if desc.double_sided {
            None
        } else {
            Some(bevy::render::render_resource::Face::Back)
        },
        alpha_mode: if desc.alpha_blend {
            AlphaMode::Blend
        } else {
            AlphaMode::Opaque
        },
        depth_bias: desc.depth_bias_fraction.clamp(0.0, MAX_DEPTH_BIAS_FRACTION) * DEPTH_STEPS,
        ..StandardMaterial::default()
    }
}

fn insert_light(commands: &mut Commands, entity: Entity, desc: &LightDesc, origin: DVec3) {
    let mut target = commands.entity(entity);
    target.remove::<(DirectionalLight, PointLight, SpotLight)>();
    target.insert(place(&desc.transform, origin));
    let color = linear(desc.color);
    match desc.kind {
        LightKind::Directional { illuminance_lux } => {
            target.insert(DirectionalLight {
                color,
                illuminance: illuminance_lux,
                shadow_maps_enabled: desc.casts_shadows,
                ..DirectionalLight::default()
            });
        }
        LightKind::Point {
            power_lumens,
            range_m,
        } => {
            target.insert(PointLight {
                color,
                intensity: power_lumens,
                range: range_m,
                shadow_maps_enabled: desc.casts_shadows,
                ..PointLight::default()
            });
        }
        LightKind::Spot {
            power_lumens,
            range_m,
            outer_angle_rad,
        } => {
            target.insert(SpotLight {
                color,
                intensity: power_lumens,
                range: range_m,
                outer_angle: outer_angle_rad,
                inner_angle: outer_angle_rad * 0.8,
                shadow_maps_enabled: desc.casts_shadows,
                ..SpotLight::default()
            });
        }
    }
}

fn camera_bundle(desc: &CameraDesc, origin: DVec3) -> (Transform, Projection, Exposure) {
    let ow_port_render::Projection::Perspective {
        fov_y_rad,
        near_m,
        far_m,
    } = desc.projection;
    let projection = Projection::Perspective(PerspectiveProjection {
        fov: fov_y_rad,
        near: near_m,
        far: far_m,
        ..PerspectiveProjection::default()
    });
    (
        place(&desc.transform, origin),
        projection,
        Exposure {
            ev100: desc.exposure_ev100,
        },
    )
}

fn insert_fog(commands: &mut Commands, camera: Entity, environment: &EnvironmentDesc) {
    match environment.fog_half_distance_m {
        Some(half) if half > 0.0 => {
            // Exponential fog passes exp(-density * distance) of the light.
            let density = -FOG_HALF.ln() / half;
            commands.entity(camera).insert(DistanceFog {
                color: linear(environment.fog_color),
                falloff: FogFalloff::Exponential { density },
                ..DistanceFog::default()
            });
        }
        _ => {
            commands.entity(camera).remove::<DistanceFog>();
        }
    }
}

/// Re-places everything after the origin has moved.
fn replace_all(commands: &mut Commands, mirror: &Mirror) {
    for (entity, transform) in mirror.instances.values() {
        commands
            .entity(*entity)
            .insert(place(transform, mirror.origin));
    }
    for (entity, desc) in mirror.lights.values() {
        commands
            .entity(*entity)
            .insert(place(&desc.transform, mirror.origin));
    }
    if let Some((entity, desc)) = &mirror.camera {
        commands
            .entity(*entity)
            .insert(place(&desc.transform, mirror.origin));
    }
}

/// Applies every render call the core made this frame.
#[expect(
    clippy::too_many_arguments,
    reason = "a Bevy system names each resource it touches as a parameter"
)]
pub(crate) fn apply_commands(
    shared: Res<SharedResource>,
    mut mirror: ResMut<Mirror>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut waters: ResMut<Assets<WaterMaterial>>,
    mut leaves: ResMut<Assets<LeafMaterial>>,
    mut clear_color: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    let queued = std::mem::take(&mut shared.0.lock().commands);
    for command in queued {
        match command {
            RenderCommand::CreateMesh(handle, data) => {
                mirror.meshes.insert(handle, meshes.add(build_mesh(data)));
            }
            RenderCommand::DestroyMesh(handle) => {
                if let Some(mesh) = mirror.meshes.remove(&handle) {
                    meshes.remove(&mesh);
                }
            }
            RenderCommand::CreateTexture(handle, data) => {
                mirror
                    .textures
                    .insert(handle, images.add(build_image(data)));
            }
            RenderCommand::DestroyTexture(handle) => {
                if let Some(image) = mirror.textures.remove(&handle) {
                    images.remove(&image);
                }
            }
            RenderCommand::CreateMaterial(handle, desc) => {
                let material = build_material(&desc, &mirror.textures);
                let surface = if has_waves(&desc) {
                    Surface::Water(waters.add(WaterMaterial {
                        base: material,
                        extension: Waves::new(&desc, &mirror.sea),
                    }))
                } else if has_sway(&desc) {
                    Surface::Leaf(leaves.add(LeafMaterial {
                        base: material,
                        extension: Sway::new(&desc, &mirror.sea),
                    }))
                } else {
                    Surface::Plain(materials.add(material))
                };
                mirror.materials.insert(handle, surface);
            }
            RenderCommand::DestroyMaterial(handle) => match mirror.materials.remove(&handle) {
                Some(Surface::Plain(material)) => {
                    materials.remove(&material);
                }
                Some(Surface::Water(material)) => {
                    waters.remove(&material);
                }
                Some(Surface::Leaf(material)) => {
                    leaves.remove(&material);
                }
                None => {}
            },
            RenderCommand::SpawnInstance(handle, desc) => {
                let InstanceDesc {
                    mesh,
                    material,
                    transform,
                    casts_shadows,
                    visible,
                } = desc;
                let (Some(mesh), Some(material)) = (
                    mirror.meshes.get(&mesh.0),
                    mirror.materials.get(&material.0),
                ) else {
                    continue;
                };
                let visibility = if visible {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                let mut entity = commands.spawn((
                    Mesh3d(mesh.clone()),
                    place(&transform, mirror.origin),
                    visibility,
                ));
                match material {
                    Surface::Plain(material) => entity.insert(MeshMaterial3d(material.clone())),
                    Surface::Water(material) => entity.insert(MeshMaterial3d(material.clone())),
                    Surface::Leaf(material) => entity.insert(MeshMaterial3d(material.clone())),
                };
                if !casts_shadows {
                    entity.insert(NotShadowCaster);
                }
                let entity = entity.id();
                mirror.instances.insert(handle, (entity, transform));
            }
            RenderCommand::SetInstanceTransform(handle, transform) => {
                let origin = mirror.origin;
                if let Some((entity, stored)) = mirror.instances.get_mut(&handle) {
                    *stored = transform;
                    commands.entity(*entity).insert(place(&transform, origin));
                }
            }
            RenderCommand::SetInstanceVisible(handle, visible) => {
                if let Some((entity, _)) = mirror.instances.get(&handle) {
                    let visibility = if visible {
                        Visibility::Inherited
                    } else {
                        Visibility::Hidden
                    };
                    commands.entity(*entity).insert(visibility);
                }
            }
            RenderCommand::DespawnInstance(handle) => {
                if let Some((entity, _)) = mirror.instances.remove(&handle) {
                    commands.entity(entity).despawn();
                }
            }
            RenderCommand::SpawnLight(handle, desc) => {
                let entity = commands.spawn(Transform::IDENTITY).id();
                insert_light(&mut commands, entity, &desc, mirror.origin);
                mirror.lights.insert(handle, (entity, desc));
            }
            RenderCommand::UpdateLight(handle, desc) => {
                let origin = mirror.origin;
                if let Some((entity, stored)) = mirror.lights.get_mut(&handle) {
                    *stored = desc;
                    insert_light(&mut commands, *entity, &desc, origin);
                }
            }
            RenderCommand::DespawnLight(handle) => {
                if let Some((entity, _)) = mirror.lights.remove(&handle) {
                    commands.entity(entity).despawn();
                }
            }
            RenderCommand::SetCamera(desc) => {
                let bundle = camera_bundle(&desc, mirror.origin);
                let entity = match mirror.camera {
                    Some((entity, _)) => {
                        commands.entity(entity).insert(bundle);
                        entity
                    }
                    None => {
                        let entity = commands.spawn((Camera3d::default(), bundle)).id();
                        if let Some(environment) = &mirror.environment {
                            insert_fog(&mut commands, entity, environment);
                        }
                        entity
                    }
                };
                mirror.camera = Some((entity, desc));
            }
            RenderCommand::SetEnvironment(environment) => {
                clear_color.0 = linear(environment.clear_color);
                ambient.color = linear(environment.ambient_color);
                // A surface lit by E lux from every direction has a luminance
                // of E / pi, which is the unit Bevy's ambient brightness uses.
                ambient.brightness = environment.ambient_lux / std::f32::consts::PI;
                if let Some((camera, _)) = mirror.camera {
                    insert_fog(&mut commands, camera, &environment);
                }
                mirror.environment = Some(environment);
            }
            RenderCommand::SetSea(sea) => {
                if sea != mirror.sea {
                    mirror.sea = sea;
                    for surface in mirror.materials.values() {
                        match surface {
                            Surface::Plain(_) => {}
                            Surface::Water(water) => {
                                if let Some(mut water) = waters.get_mut(water) {
                                    water.extension.set(&sea);
                                }
                            }
                            Surface::Leaf(leaf) => {
                                if let Some(mut leaf) = leaves.get_mut(leaf) {
                                    leaf.extension.set(&sea);
                                }
                            }
                        }
                    }
                }
            }
            RenderCommand::SetOrigin(origin) => {
                mirror.origin = origin;
                replace_all(&mut commands, &mirror);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::with_mip_chain;

    #[test]
    fn a_picture_gains_every_smaller_level_down_to_one_pixel() {
        // 4 by 2 pixels: left half white, right half black.
        let mut pixels = Vec::new();
        for _row in 0..2 {
            for column in 0..4 {
                let value = if column < 2 { 255 } else { 0 };
                pixels.extend_from_slice(&[value, value, value, 255]);
            }
        }
        let (chain, levels) = with_mip_chain(pixels, 4, 2);
        assert_eq!(levels, 3);
        assert_eq!(chain.len(), (8 + 2 + 1) * 4);
        assert_eq!(&chain[32..40], &[255, 255, 255, 255, 0, 0, 0, 255]);
        assert_eq!(&chain[40..44], &[128, 128, 128, 255]);
    }

    #[test]
    fn a_picture_of_the_wrong_length_is_left_alone() {
        assert_eq!(with_mip_chain(vec![1, 2, 3], 2, 2), (vec![1, 2, 3], 1));
    }
}
