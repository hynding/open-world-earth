//! Applying queued render calls to Bevy's entities and assets.

use crate::bones::{Joints, tie};
use crate::boxes::Boxes;
use crate::capture::{Wanted, keep_frame};
use crate::composing::{PageMaterial, Unchanged};
use crate::corners;
use crate::film::undeveloped;
use crate::finish::{self, Finished, FinishedMaterial};
use crate::grain::{GroundGrain, GroundMaterial};
use crate::host::SharedResource;
use crate::nearer::{Laid, LaidMaterial, nearer, share};
use crate::pack::{pack_normals, pack_positions, pack_uvs};
use crate::relief::{WallMaterial, WallRelief};
use crate::sea_clock::SeaClock;
use crate::shared::RenderCommand;
use crate::sharpness::Sharpness;
use crate::shimmer;
use crate::sky::{AsGiven, SkyMaterial, is_as_given};
use crate::skymirror::SkyMirror;
use crate::turns::{HeldShaders, KindsInTurn, kind_of_material, kind_of_mesh};
use crate::water::{WaterMaterial, Waves, has_waves};
use crate::wind::{LeafMaterial, Sway, has_sway, sight_m};
use bevy::asset::RenderAssetUsages;
use bevy::camera::Exposure;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{
    CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightTexture, NotShadowCaster,
};
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::mesh::{
    AttributeQuantization, Indices, MeshVertexAttribute, PrimitiveTopology, VertexAttributeValues,
    VertexFormat,
};
use bevy::pbr::{DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat as GpuTextureFormat, TextureUsages,
};
use ow_math::DVec3;
use ow_port_render::{
    BlockFormat, CameraDesc, ColorPacking, EnvironmentDesc, Focus, InstanceDesc, LightDesc,
    LightKind, MaterialDesc, MeshData, MeshPacking, SeaDesc, TextureData, TextureFormat,
    TextureHandle, ten_bits,
};
use std::collections::HashMap;

/// The glare of the eye round what is far brighter than the rest: lamps and headlights at
/// night, flames, and the sun on water and glass.
const GLARE: Bloom = Bloom {
    intensity: 0.07,
    ..Bloom::NATURAL
};
/// How high the film in a camera is, in metres, and how wide a blurred point may be drawn, in
/// pixels.
const SENSOR_M: f32 = 0.018_66;
const MOST_BLUR_PX: f32 = 64.0;
/// The film the picture is developed on: one with deep shade and strong colours.
const FILM: Tonemapping = Tonemapping::AcesFitted;
/// Its shade is too deep for a night: how much more light from all around there is then, in
/// stops, at the exposure of a night and below, and the exposure from which on there is no
/// more than the scene has, both as EV100 values.
const NIGHT_STOPS: f32 = 1.7;
const NIGHT_EV100: f32 = 3.5;
const DAY_EV100: f32 = 13.0;
/// How many maps the sun's shadows are drawn in, each for what is further
/// away than the one before.
const SHADOW_CASCADES: usize = 3;
/// How far from the camera the sharpest of them reaches, in metres.
const SHARPEST_SHADOWS_TO_M: f32 = 14.0;
/// How many samples a picture seen at a shallow angle may take along the
/// stretched direction. Ground seen towards the horizon needs this to stay
/// sharp; 8 is within what every WebGPU device offers.
const ANISOTROPY: u16 = 8;
/// How much farther to the front what blends is put in order for the whole of its distance
/// that it counts as nearer, in metres: past everything that does not. Its depth is moved by
/// the shaders, see [`crate::nearer`].
const TO_THE_FRONT_M: f32 = 8_388_608.0;
/// The fraction of light fog lets through at its half distance.
const FOG_HALF: f32 = 0.5;
/// How far the tide goes before the ground under the sea is told, in metres.
const TIDE_STEP_M: f32 = 0.04;

/// A material as Bevy holds it.
#[derive(Clone)]
enum Surface {
    /// Bevy's own lit material.
    Plain(Handle<StandardMaterial>),
    /// The same in a page.
    InPage(Handle<PageMaterial>),
    /// The same with waves.
    Water(Handle<WaterMaterial>),
    /// The same with the fine pattern of ground.
    Ground(Handle<GroundMaterial>),
    /// The same, moved by the wind.
    Leaf(Handle<LeafMaterial>),
    /// The same with windows and bricks that have depth.
    Wall(Handle<WallMaterial>),
    /// The same, lying on something else.
    Laid(Handle<LaidMaterial>),
    /// The same, of cloth, skin, hair, paint or glass.
    Finished(Handle<FinishedMaterial>),
    /// In just the colours it was given.
    Sky(Handle<SkyMaterial>),
}

/// Bevy's side of every handle the core holds, plus the values needed to
/// re-place everything when the origin moves.
#[derive(Resource, Default)]
pub(crate) struct Mirror {
    origin: DVec3,
    meshes: HashMap<u64, Handle<Mesh>>,
    /// See [`crate::boxes`].
    pub(crate) boxes: Boxes,
    textures: HashMap<u64, Handle<Image>>,
    materials: HashMap<u64, Surface>,
    instances: HashMap<u64, (Entity, ow_math::Transform)>,
    /// What the meshes and instances that bend have beside that.
    joints: Joints,
    lights: HashMap<u64, (Entity, LightDesc)>,
    camera: Option<(Entity, CameraDesc)>,
    environment: Option<EnvironmentDesc>,
    clock: SeaClock,
    /// How far off whom the camera follows was when leaves were last told, in metres, or 0.
    sight_m: f32,
    /// How the sea was when the ground under it was last told.
    under: SeaDesc,
    sky: SkyMirror,
    turns: Option<Turns>,
}

/// What it takes to show new kinds of things one after the other, as a page does.
#[derive(Default)]
struct Turns {
    kinds: KindsInTurn,
    /// The part of its kind that goes by each mesh and by each material.
    meshes: HashMap<u64, u64>,
    materials: HashMap<u64, u64>,
}

impl Mirror {
    /// An empty one. In a page new kinds of things are shown one after the other.
    pub(crate) fn new(in_page: bool) -> Self {
        Self {
            turns: in_page.then(Turns::default),
            ..Self::default()
        }
    }

    /// Holds a mesh, and the box it is measured in.
    fn hold(&mut self, handle: u64, mesh: Mesh, meshes: &mut Assets<Mesh>) {
        if let Some(turns) = &mut self.turns {
            turns.meshes.insert(handle, kind_of_mesh(&mesh));
        }
        let kept = mesh.final_aabb;
        let mesh = meshes.add(mesh);
        if let Some(kept) = kept {
            self.boxes.insert(mesh.id(), kept);
        }
        self.meshes.insert(handle, mesh);
    }

    /// The way up round the origin.
    fn up(&self) -> Vec3 {
        let up = self.origin.normalize_or(DVec3::Y).as_vec3();
        Vec3::new(up.x, up.y, up.z)
    }

    fn forget_material(&mut self, handle: u64) -> Option<Surface> {
        if let Some(turns) = &mut self.turns {
            turns.materials.remove(&handle);
        }
        self.materials.remove(&handle)
    }
}

impl Surface {
    /// A number for which material it is.
    fn number(&self) -> u8 {
        match self {
            Self::Plain(_) => 0,
            Self::Water(_) => 1,
            Self::Ground(_) => 2,
            Self::Leaf(_) => 3,
            Self::Wall(_) => 4,
            Self::Laid(_) => 5,
            Self::Sky(_) => 6,
            Self::InPage(_) => 7,
            Self::Finished(_) => 8,
        }
    }
}

/// Whether the light on the floor of the sea is much the same in both.
fn lights_alike(was: &SeaDesc, is: &SeaDesc) -> bool {
    (was.tide_m - is.tide_m).abs() < TIDE_STEP_M && (was.dapples - is.dapples).abs() < 0.01
}

/// Narrows a world transform to Bevy's 32-bit transform, relative to the origin.
pub(crate) fn place(transform: &ow_math::Transform, origin: DVec3) -> Transform {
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

/// The mesh as Bevy holds it, packed as `packing` says.
pub(crate) fn build_mesh(data: MeshData, packing: MeshPacking) -> Mesh {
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
        if packing.colors == ColorPacking::TenBits {
            let colors = data.colors.into_iter().map(ten_bits).collect();
            mesh.insert_attribute(
                TEN_BIT_COLOR,
                VertexAttributeValues::Unorm10_10_10_2(colors),
            );
        } else {
            mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, data.colors);
        }
    }
    mesh.insert_indices(Indices::U32(data.indices));
    if !has_normals {
        mesh.compute_normals();
    }
    packed(mesh, packing)
}

/// The place of the colours of a vertex, with ten bits a channel.
pub(crate) const TEN_BIT_COLOR: MeshVertexAttribute = MeshVertexAttribute {
    format: VertexFormat::Unorm10_10_10_2,
    ..Mesh::ATTRIBUTE_COLOR
};

/// The same mesh in less memory. A normal always takes 4 bytes instead of 12. Texture
/// coordinates that stay within one picture take 4 instead of 8: a step is then a 32nd of a
/// dot of a picture 2048 dots wide. Those of streets are metres and stay as they are.
fn packed(mut mesh: Mesh, packing: MeshPacking) -> Mesh {
    if packing.packs_positions {
        pack_positions(&mut mesh);
    }
    pack_normals(&mut mesh);
    if packing.packs_uvs == Some(true) {
        pack_uvs(&mut mesh);
    }
    if packing.colors == ColorPacking::Halves {
        // A mesh without colours has none to pack.
        let color = Mesh::ATTRIBUTE_COLOR.id;
        let _ = mesh.quantize_float32_attribute(color, AttributeQuantization::Float16);
    }
    mesh.compress_indices();
    mesh
}

fn build_image(data: TextureData) -> Image {
    let format = match data.format {
        TextureFormat::Rgba8Srgb => GpuTextureFormat::Rgba8UnormSrgb,
        TextureFormat::Rgba8Linear => GpuTextureFormat::Rgba8Unorm,
        TextureFormat::Blocks(BlockFormat::Bc1) => GpuTextureFormat::Bc1RgbaUnormSrgb,
        TextureFormat::Blocks(BlockFormat::Etc2) => GpuTextureFormat::Etc2Rgb8UnormSrgb,
    };
    let size = Extent3d {
        width: data.width,
        height: data.height,
        depth_or_array_layers: 1,
    };
    let (pixels, mip_levels) = match data.format {
        // Those bring their smaller copies.
        TextureFormat::Blocks(_) => (data.pixels, data.width.max(data.height).ilog2() + 1),
        _ => with_mip_chain(data.pixels, data.width, data.height),
    };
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
    // All the smaller copies together are a third of the size of the first.
    pixels.reserve(pixels.len() / 3 + 4 * (usize::BITS as usize));
    let mut levels = 1;
    let mut start = 0;
    while w > 1 || h > 1 {
        let (next_w, next_h) = ((w / 2).max(1), (h / 2).max(1));
        let end = pixels.len();
        pixels.resize(end + next_w * next_h * 4, 0);
        let (before, next) = pixels.split_at_mut(end);
        let level = before.get(start..).unwrap_or_default();
        for (y, out) in next.chunks_exact_mut(next_w * 4).enumerate() {
            let row = |y: usize| {
                let at = y.min(h - 1) * w * 4;
                level.get(at..at + w * 4).unwrap_or_default()
            };
            halve_rows(row(y * 2), row(y * 2 + 1), out);
        }
        start = end;
        (w, h) = (next_w, next_h);
        levels += 1;
    }
    (pixels, levels)
}

/// Averages two rows of four-byte pixels, one over the other, into a row of
/// half as many. Rows one pixel wide are averaged down to that one.
fn halve_rows(upper: &[u8], lower: &[u8], out: &mut [u8]) {
    let mean = |a: u8, b: u8, c: u8, d: u8| {
        ((u16::from(a) + u16::from(b) + u16::from(c) + u16::from(d) + 2) / 4) as u8
    };
    if let ([a0, a1, a2, a3], [b0, b1, b2, b3]) = (upper, lower) {
        let one = [(a0, b0), (a1, b1), (a2, b2), (a3, b3)];
        for (out, (a, b)) in out.iter_mut().zip(one) {
            *out = mean(*a, *a, *b, *b);
        }
        return;
    }
    let (upper, _) = upper.as_chunks::<8>();
    let (lower, _) = lower.as_chunks::<8>();
    let (out, _) = out.as_chunks_mut::<4>();
    for ((out, a), b) in out.iter_mut().zip(upper).zip(lower) {
        *out = [
            mean(a[0], a[4], b[0], b[4]),
            mean(a[1], a[5], b[1], b[5]),
            mean(a[2], a[6], b[2], b[6]),
            mean(a[3], a[7], b[3], b[7]),
        ];
    }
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
        metallic_roughness_texture: picture(desc.roughness_texture),
        metallic: desc.metallic,
        perceptual_roughness: desc.roughness,
        emissive: LinearRgba::rgb(desc.emissive[0], desc.emissive[1], desc.emissive[2]),
        unlit: desc.unlit,
        fog_enabled: !desc.beyond_fog,
        double_sided: desc.double_sided,
        cull_mode: if desc.double_sided {
            None
        } else {
            Some(bevy::render::render_resource::Face::Back)
        },
        alpha_mode: if desc.alpha_blend {
            AlphaMode::Blend
        } else if desc.alpha_cutoff > 0.0 {
            AlphaMode::Mask(desc.alpha_cutoff)
        } else {
            AlphaMode::Opaque
        },
        depth_bias: share(desc) * TO_THE_FRONT_M,
        ..StandardMaterial::default()
    }
}

/// How the sun's shadows are spread over what is seen: sharpest near by.
fn cascades(to_m: f32) -> CascadeShadowConfig {
    let to_m = to_m.max(2.0 * SHARPEST_SHADOWS_TO_M);
    CascadeShadowConfigBuilder {
        num_cascades: SHADOW_CASCADES,
        first_cascade_far_bound: SHARPEST_SHADOWS_TO_M,
        maximum_distance: to_m,
        ..CascadeShadowConfigBuilder::default()
    }
    .build()
}

/// The picture a light shines through, as Bevy holds it.
fn mask_image(desc: &LightDesc, textures: &HashMap<u64, Handle<Image>>) -> Option<Handle<Image>> {
    let mask = desc.mask?;
    textures.get(&mask.picture.0).cloned()
}

fn insert_light(
    commands: &mut Commands,
    entity: Entity,
    desc: &LightDesc,
    mask: Option<Handle<Image>>,
    origin: DVec3,
) {
    let mut target = commands.entity(entity);
    target.remove::<(
        DirectionalLight,
        DirectionalLightTexture,
        PointLight,
        SpotLight,
    )>();
    let mut placed = place(&desc.transform, origin);
    if let (Some(size), Some(image)) = (desc.mask, mask)
        && matches!(desc.kind, LightKind::Directional { .. })
    {
        // Bevy lays the picture over the light from -1 to 1 each way.
        let [wide_m, tall_m] = size.across_m;
        placed.scale = Vec3::new(wide_m / 2.0, tall_m / 2.0, 1.0);
        target.insert(DirectionalLightTexture { image, tiled: true });
    }
    target.insert(placed);
    let color = linear(desc.color);
    let casts_shadows = desc.shadows_to_m.is_finite() && desc.shadows_to_m > 0.0;
    match desc.kind {
        LightKind::Directional { illuminance_lux } => {
            target.insert(DirectionalLight {
                color,
                illuminance: illuminance_lux,
                shadow_maps_enabled: casts_shadows,
                ..DirectionalLight::default()
            });
            if casts_shadows {
                target.insert(cascades(desc.shadows_to_m));
            }
        }
        LightKind::Point {
            power_lumens,
            range_m,
        } => {
            target.insert(PointLight {
                color,
                intensity: power_lumens,
                range: range_m,
                shadow_maps_enabled: casts_shadows,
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
                shadow_maps_enabled: casts_shadows,
                ..SpotLight::default()
            });
        }
    }
}

/// How many times the light from all around the film needs at an exposure of `ev100`.
fn fill(ev100: f32) -> f32 {
    let dark = (DAY_EV100 - ev100) / (DAY_EV100 - NIGHT_EV100);
    (NIGHT_STOPS * dark.clamp(0.0, 1.0)).exp2()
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

/// A camera whose measure of how far off everything is can be read after the scene is drawn: the
/// shade in corners and hot air go by it.
fn eye_that_measures() -> Camera3d {
    let read = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
    Camera3d {
        depth_texture_usages: read.into(),
        ..Camera3d::default()
    }
}

/// The lens that blurs as much as is asked for.
///
/// Bevy works out how wide a point becomes from a focal length and an f-number, and the focal
/// length from how much is seen. What is asked for is the width itself, far behind what is
/// sharp, so that a long lens blurs no more than a wide one: the f-number follows from it.
fn blur(focus: Focus, desc: &CameraDesc) -> DepthOfField {
    let ow_port_render::Projection::Perspective { fov_y_rad, .. } = desc.projection;
    let focal_m = SENSOR_M * 0.5 / (fov_y_rad * 0.5).tan().max(1e-3);
    let at_m = focus.at_m.max(focal_m * 2.0).max(0.2);
    let spot_m = (focus.spot.clamp(1e-4, 1.0) * SENSOR_M).max(1e-7);
    DepthOfField {
        mode: DepthOfFieldMode::Gaussian,
        focal_distance: at_m,
        sensor_height: SENSOR_M,
        aperture_f_stops: focal_m * focal_m / ((at_m - focal_m) * spot_m),
        max_circle_of_confusion_diameter: MOST_BLUR_PX,
        ..DepthOfField::default()
    }
}

fn insert_fog(commands: &mut Commands, camera: Entity, environment: &EnvironmentDesc) {
    match environment.fog_half_distance_m {
        Some(half) if half > 0.0 => {
            // Exponential fog passes exp(-density * distance) of the light.
            let density = -FOG_HALF.ln() / half;
            commands.entity(camera).insert(DistanceFog {
                color: linear(undeveloped(environment.fog_color)),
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
        if let Some(environment) = &mirror.environment {
            shimmer::set(commands, *entity, environment.shimmer, mirror.origin);
        }
    }
}

/// Has the next new kind of thing be seen, once the shaders are there: those that were shown
/// before would all need theirs in the same frame.
pub(crate) fn show_next_kind(
    shaders: Res<HeldShaders>,
    mut mirror: ResMut<Mirror>,
    mut commands: Commands,
) {
    if let Some(turns) = mirror.turns.as_mut().filter(|_| shaders.are_in()) {
        turns.kinds.show_next(&mut commands);
    }
}

/// The materials whose shaders a page's helpers put together, which are there only in a page.
type PageMaterials<'w> = Option<ResMut<'w, Assets<PageMaterial>>>;

/// The materials of the sky and of what is skin, cloth, hair, paint or glass.
type SkiesAndFinished<'w> = (
    ResMut<'w, Assets<SkyMaterial>>,
    ResMut<'w, Assets<FinishedMaterial>>,
);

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
    mut grounds: ResMut<Assets<GroundMaterial>>,
    mut leaves: ResMut<Assets<LeafMaterial>>,
    mut walls: ResMut<Assets<WallMaterial>>,
    mut laids: ResMut<Assets<LaidMaterial>>,
    // Bevy takes no more than sixteen of these, so some come as one.
    ((mut skies, mut finished), mut in_page, mut at_rest): (
        SkiesAndFinished<'_>,
        PageMaterials<'_>,
        ResMut<Assets<SkinnedMeshInverseBindposes>>,
    ),
    mut clear_color: ResMut<ClearColor>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut sharpness: ResMut<Sharpness>,
    time: Res<Time>,
) {
    let queued = std::mem::take(&mut shared.0.lock().commands);
    let mut wanted = Vec::new();
    for command in queued {
        match command {
            RenderCommand::CreateMesh(handle, data, within_m) => {
                let packing = MeshPacking::of(&data, within_m);
                mirror.hold(handle, build_mesh(data, packing), &mut meshes);
            }
            RenderCommand::AddMesh(handle, mesh) => mirror.hold(handle, *mesh, &mut meshes),
            RenderCommand::CreateBonedMesh(handle, data, bones) => {
                mirror.joints.meshes.insert(handle, bones.count);
                // Its places stay as they are, for it is bent from there.
                let packing = MeshPacking::of(&data, 0.0);
                mirror.hold(handle, tie(build_mesh(data, packing), bones), &mut meshes);
            }
            RenderCommand::DestroyMesh(handle) => {
                if let Some(turns) = &mut mirror.turns {
                    turns.meshes.remove(&handle);
                }
                mirror.joints.meshes.remove(&handle);
                if let Some(mesh) = mirror.meshes.remove(&handle) {
                    mirror.boxes.remove(&mesh.id());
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
                let plain = mirror.turns.is_some().then(|| material.clone());
                let surface = if has_waves(&desc) {
                    Surface::Water(waters.add(WaterMaterial {
                        base: material,
                        extension: Waves::new(&desc, &mirror.clock),
                    }))
                } else if let Some(grain) = &desc.grain {
                    Surface::Ground(grounds.add(GroundMaterial {
                        base: material,
                        extension: GroundGrain::new(grain, &mirror.under, nearer(&desc)),
                    }))
                } else if has_sway(&desc) {
                    Surface::Leaf(leaves.add(LeafMaterial {
                        base: material,
                        extension: {
                            let mut sway = Sway::new(&desc, &mirror.clock, mirror.sight_m);
                            sway.stand(mirror.up());
                            sway
                        },
                    }))
                } else if let Some(relief) = &desc.relief {
                    Surface::Wall(walls.add(WallMaterial {
                        base: material,
                        extension: WallRelief::new(relief, nearer(&desc)),
                    }))
                } else if let Some(finish) = desc.finish {
                    Surface::Finished(finished.add(FinishedMaterial {
                        base: finish::under(finish, material),
                        extension: Finished::new(finish, nearer(&desc), mirror.up()),
                    }))
                } else if is_as_given(&desc) {
                    Surface::Sky(skies.add(SkyMaterial {
                        base: material,
                        extension: AsGiven {
                            nearer: nearer(&desc),
                        },
                    }))
                } else if share(&desc) > 0.0 {
                    Surface::Laid(laids.add(LaidMaterial {
                        base: material,
                        extension: Laid::new(&desc),
                    }))
                } else if let Some(in_page) = &mut in_page {
                    Surface::InPage(in_page.add(PageMaterial {
                        base: material,
                        extension: Unchanged::default(),
                    }))
                } else {
                    Surface::Plain(materials.add(material))
                };
                if let (Some(turns), Some(plain)) = (&mut mirror.turns, plain) {
                    let kind = kind_of_material(surface.number(), &plain);
                    turns.materials.insert(handle, kind);
                }
                mirror.materials.insert(handle, surface);
            }
            RenderCommand::SetMaterialLook(handle, [r, g, b, a], roughness) => {
                let look = |material: &mut StandardMaterial| {
                    material.base_color = Color::linear_rgba(r, g, b, a);
                    material.perceptual_roughness = roughness;
                };
                match mirror.materials.get(&handle) {
                    Some(Surface::Plain(id)) => {
                        if let Some(mut one) = materials.get_mut(id) {
                            look(&mut one);
                        }
                    }
                    Some(Surface::InPage(id)) => {
                        let one = in_page.as_mut().and_then(|all| all.get_mut(id));
                        if let Some(mut one) = one {
                            look(&mut one.base);
                        }
                    }
                    Some(Surface::Water(id)) => {
                        if let Some(mut one) = waters.get_mut(id) {
                            look(&mut one.base);
                        }
                    }
                    Some(Surface::Ground(id)) => {
                        if let Some(mut one) = grounds.get_mut(id) {
                            look(&mut one.base);
                        }
                    }
                    Some(Surface::Leaf(id)) => {
                        if let Some(mut one) = leaves.get_mut(id) {
                            look(&mut one.base);
                        }
                    }
                    Some(Surface::Wall(id)) => {
                        if let Some(mut one) = walls.get_mut(id) {
                            look(&mut one.base);
                        }
                    }
                    Some(Surface::Laid(id)) => {
                        if let Some(mut one) = laids.get_mut(id) {
                            look(&mut one.base);
                        }
                    }
                    Some(Surface::Finished(id)) => {
                        if let Some(mut one) = finished.get_mut(id) {
                            look(&mut one.base);
                        }
                    }
                    Some(Surface::Sky(id)) => {
                        if let Some(mut one) = skies.get_mut(id) {
                            look(&mut one.base);
                        }
                    }
                    None => {}
                }
            }
            RenderCommand::DestroyMaterial(handle) => match mirror.forget_material(handle) {
                Some(Surface::Plain(material)) => {
                    materials.remove(&material);
                }
                Some(Surface::InPage(material)) => {
                    if let Some(in_page) = &mut in_page {
                        in_page.remove(&material);
                    }
                }
                Some(Surface::Water(material)) => {
                    waters.remove(&material);
                }
                Some(Surface::Ground(material)) => {
                    grounds.remove(&material);
                }
                Some(Surface::Leaf(material)) => {
                    leaves.remove(&material);
                }
                Some(Surface::Wall(material)) => {
                    walls.remove(&material);
                }
                Some(Surface::Laid(material)) => {
                    laids.remove(&material);
                }
                Some(Surface::Finished(material)) => {
                    finished.remove(&material);
                }
                Some(Surface::Sky(material)) => {
                    skies.remove(&material);
                }
                None => {}
            },
            RenderCommand::SpawnInstance(handle, desc) => {
                let InstanceDesc {
                    mesh: mesh_handle,
                    material: material_handle,
                    transform,
                    casts_shadows,
                    visible,
                } = desc;
                let (Some(mesh), Some(material)) = (
                    mirror.meshes.get(&mesh_handle.0),
                    mirror.materials.get(&material_handle.0),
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
                    Surface::InPage(material) => entity.insert(MeshMaterial3d(material.clone())),
                    Surface::Water(material) => entity.insert(MeshMaterial3d(material.clone())),
                    Surface::Ground(material) => entity.insert(MeshMaterial3d(material.clone())),
                    Surface::Leaf(material) => entity.insert(MeshMaterial3d(material.clone())),
                    Surface::Wall(material) => entity.insert(MeshMaterial3d(material.clone())),
                    Surface::Laid(material) => entity.insert(MeshMaterial3d(material.clone())),
                    Surface::Finished(material) => entity.insert(MeshMaterial3d(material.clone())),
                    Surface::Sky(material) => entity.insert(MeshMaterial3d(material.clone())),
                };
                if !casts_shadows {
                    entity.insert(NotShadowCaster);
                }
                let entity = entity.id();
                if let Some(turns) = &mut mirror.turns {
                    let mesh = turns.meshes.get(&mesh_handle.0).copied();
                    let material = turns.materials.get(&material_handle.0).copied();
                    let kind = (material.unwrap_or_default(), mesh.unwrap_or_default());
                    let kinds = &mut turns.kinds;
                    kinds.take_in(kind, casts_shadows, entity, &mut commands);
                }
                mirror.instances.insert(handle, (entity, transform));
                if let Some(count) = mirror.joints.meshes.get(&mesh_handle.0).copied() {
                    let joints = &mut mirror.joints;
                    joints.spawn(&mut commands, &mut at_rest, handle, entity, count);
                }
            }
            RenderCommand::SetInstanceBones(handle, bones) => {
                mirror.joints.bend(&mut commands, handle, &bones);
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
                // Its joints go with it, for they are on it.
                mirror.joints.instances.remove(&handle);
                if let Some((entity, _)) = mirror.instances.remove(&handle) {
                    commands.entity(entity).despawn();
                }
            }
            RenderCommand::SpawnLight(handle, desc) => {
                let entity = commands.spawn(Transform::IDENTITY).id();
                let mask = mask_image(&desc, &mirror.textures);
                insert_light(&mut commands, entity, &desc, mask, mirror.origin);
                mirror.lights.insert(handle, (entity, desc));
            }
            RenderCommand::UpdateLight(handle, desc) => {
                let origin = mirror.origin;
                let mask = mask_image(&desc, &mirror.textures);
                if let Some((entity, stored)) = mirror.lights.get_mut(&handle) {
                    *stored = desc;
                    insert_light(&mut commands, *entity, &desc, mask, origin);
                }
            }
            RenderCommand::DespawnLight(handle) => {
                if let Some((entity, _)) = mirror.lights.remove(&handle) {
                    commands.entity(entity).despawn();
                }
            }
            RenderCommand::SetCamera(desc) => {
                let bundle = camera_bundle(&desc, mirror.origin);
                let focus = desc.focus.map(|focus| blur(focus, &desc));
                let entity = match mirror.camera {
                    Some((entity, _)) => {
                        commands.entity(entity).insert(bundle);
                        entity
                    }
                    None => {
                        let entity = commands
                            .spawn((eye_that_measures(), GLARE, FILM, bundle))
                            .id();
                        if let Some(environment) = &mirror.environment {
                            insert_fog(&mut commands, entity, environment);
                            shimmer::set(&mut commands, entity, environment.shimmer, mirror.origin);
                            corners::set(&mut commands, entity, environment.corner_shade);
                        }
                        entity
                    }
                };
                match focus {
                    Some(focus) => {
                        commands.entity(entity).insert(focus);
                    }
                    None => {
                        commands.entity(entity).remove::<DepthOfField>();
                    }
                }
                let sight_m = sight_m(desc.follows_m, mirror.sight_m);
                if sight_m != mirror.sight_m {
                    mirror.sight_m = sight_m;
                    for surface in mirror.materials.values() {
                        if let Surface::Leaf(leaf) = surface
                            && let Some(mut leaf) = leaves.get_mut(leaf)
                        {
                            leaf.extension.follow(sight_m);
                        }
                    }
                }
                mirror.camera = Some((entity, desc));
            }
            RenderCommand::SetEnvironment(environment) => {
                clear_color.0 = linear(undeveloped(environment.clear_color));
                // The light from all around comes with the sky that is mirrored.
                ambient.brightness = 0.0;
                if let Some((camera, _)) = mirror.camera {
                    insert_fog(&mut commands, camera, &environment);
                    shimmer::set(&mut commands, camera, environment.shimmer, mirror.origin);
                    corners::set(&mut commands, camera, environment.corner_shade);
                }
                mirror.environment = Some(environment);
            }
            RenderCommand::SetSea(sea) => {
                if !lights_alike(&mirror.under, &sea) {
                    mirror.under = sea;
                    for surface in mirror.materials.values() {
                        if let Surface::Ground(ground) = surface
                            && grounds
                                .get(ground)
                                .is_some_and(|one| one.extension.is_under())
                            && let Some(mut ground) = grounds.get_mut(ground)
                        {
                            ground.extension.set(&sea);
                        }
                    }
                }
                let (now_s, shows_s) = (time.elapsed_secs_f64(), time.elapsed_secs_wrapped());
                if !mirror.clock.holds(&sea, now_s, shows_s) {
                    let clock = SeaClock::set(sea, now_s, shows_s);
                    mirror.clock = clock;
                    for surface in mirror.materials.values() {
                        match surface {
                            Surface::Plain(_)
                            | Surface::InPage(_)
                            | Surface::Ground(_)
                            | Surface::Wall(_)
                            | Surface::Laid(_)
                            | Surface::Finished(_)
                            | Surface::Sky(_) => {}
                            Surface::Water(water) => {
                                if let Some(mut water) = waters.get_mut(water) {
                                    water.extension.set(&clock);
                                }
                            }
                            Surface::Leaf(leaf) => {
                                if let Some(mut leaf) = leaves.get_mut(leaf) {
                                    leaf.extension.set(&clock);
                                }
                            }
                        }
                    }
                }
            }
            RenderCommand::SetSharpness(share) => sharpness.share = share,
            RenderCommand::SetOrigin(origin) => {
                mirror.origin = origin;
                replace_all(&mut commands, &mirror);
                let up = mirror.up();
                for surface in mirror.materials.values() {
                    match surface {
                        Surface::Leaf(leaf) => {
                            if let Some(mut leaf) = leaves.get_mut(leaf) {
                                leaf.extension.stand(up);
                            }
                        }
                        Surface::Finished(one) => {
                            if let Some(mut one) = finished.get_mut(one) {
                                one.extension.stand(up);
                            }
                        }
                        _ => {}
                    }
                }
            }
            RenderCommand::TakePicture(file) => wanted.push(Wanted::File(file)),
            RenderCommand::CopyPicture(number, most_px) => {
                wanted.push(Wanted::Copy(number, most_px));
            }
        }
    }
    keep_frame(&mut commands, wanted);
    let up = mirror.up();
    let Mirror {
        camera: Some((camera, desc)),
        environment: Some(environment),
        sky,
        ..
    } = &mut *mirror
    else {
        return;
    };
    let mut light = sky.light(&mut images, environment, desc.exposure_ev100, up);
    light.intensity *= fill(desc.exposure_ev100);
    commands.entity(*camera).insert(light);
}

#[cfg(test)]
mod tests {
    use super::with_mip_chain;
    use bevy::mesh::Mesh;
    use ow_port_render::{MeshData, MeshPacking};

    fn build_mesh(data: MeshData, within_m: f32) -> Mesh {
        let packing = MeshPacking::of(&data, within_m);
        super::build_mesh(data, packing)
    }

    #[test]
    fn shade_is_filled_at_night_and_left_by_day() {
        assert_eq!(super::fill(15.0), 1.0);
        assert!(super::fill(3.5) > 3.0 && super::fill(3.5) == super::fill(-2.0));
        assert!(super::fill(9.0) > super::fill(10.0));
    }

    #[test]
    fn a_mesh_is_kept_in_the_size_the_layers_count_with() {
        let data = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [600.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0], [600.0, 0.0], [0.0, 2.0]],
            // A flame is brighter than white.
            colors: vec![[6.0, 0.02, 0.0, 1.0]; 3],
            indices: vec![0, 1, 2],
        };
        let mesh = build_mesh(data, 0.0);
        assert_eq!(mesh.get_vertex_buffer_size(), 3 * (12 + 4 + 8 + 8));
        assert_eq!(mesh.get_index_buffer_bytes().map(<[u8]>::len), Some(6));
    }

    #[test]
    fn texture_coordinates_within_one_picture_take_half_the_room() {
        let wall = |right: f32| MeshData {
            positions: vec![[0.0, 0.0, 0.0], [6.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            // Rounding leaves some a hair outside.
            uvs: vec![[-1e-16, 0.0], [right, 0.0], [0.0, 1.0]],
            colors: vec![[0.5, 0.5, 0.5, 1.0]; 3],
            indices: vec![0, 1, 2],
        };
        assert_eq!(
            build_mesh(wall(1.0), 0.0).get_vertex_buffer_size(),
            3 * (12 + 4 + 4 + 4)
        );
        assert_eq!(
            build_mesh(wall(1.5), 0.0).get_vertex_buffer_size(),
            3 * (12 + 4 + 8 + 4)
        );
    }

    #[test]
    fn a_rough_mesh_takes_what_the_layers_count_and_keeps_its_box() {
        let data = MeshData {
            positions: vec![[0.0, 0.0, 0.0], [600.0, 0.0, 0.0], [0.0, 2.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0], [600.0, 0.0], [0.0, 2.0]],
            colors: vec![[0.5, 0.5, 0.5, 1.0]; 3],
            indices: vec![0, 1, 2],
        };
        let counted = data.packed_bytes(0.02);
        let mesh = build_mesh(data, 0.02);
        assert_eq!(mesh.get_vertex_buffer_size(), 3 * (8 + 4 + 8 + 4));
        let indices = mesh.get_index_buffer_bytes().map_or(0, <[u8]>::len);
        assert_eq!((mesh.get_vertex_buffer_size() + indices) as u64, counted);
        assert!(mesh.final_aabb.is_some());
    }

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
    fn a_smaller_level_is_the_mean_of_the_four_pixels_under_each_of_its_own() {
        for (width, height) in [(1, 1), (1, 6), (6, 1), (5, 3), (16, 16), (7, 12)] {
            let pixels: Vec<u8> = (0..width * height * 4)
                .map(|at| (at * 37 % 251) as u8)
                .collect();
            let (chain, levels) = with_mip_chain(pixels, width as u32, height as u32);
            let (mut w, mut h, mut start) = (width, height, 0);
            for _ in 1..levels {
                let (next_w, next_h) = ((w / 2).max(1), (h / 2).max(1));
                let next = start + w * h * 4;
                for at in 0..next_w * next_h * 4 {
                    let (x, y, channel) = (at / 4 % next_w, at / 4 / next_w, at % 4);
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .map(|(right, down)| {
                            let (x, y) = ((x * 2 + right).min(w - 1), (y * 2 + down).min(h - 1));
                            u32::from(chain[start + (y * w + x) * 4 + channel])
                        })
                        .iter()
                        .sum();
                    assert_eq!(u32::from(chain[next + at]), (sum + 2) / 4);
                }
                (w, h, start) = (next_w, next_h, next);
            }
            assert_eq!((w, h, chain.len()), (1, 1, start + 4));
        }
    }

    #[test]
    fn a_picture_of_the_wrong_length_is_left_alone() {
        assert_eq!(with_mip_chain(vec![1, 2, 3], 2, 2), (vec![1, 2, 3], 1));
    }
}
