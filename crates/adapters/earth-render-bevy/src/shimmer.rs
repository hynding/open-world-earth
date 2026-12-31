//! Hot air over the ground, which bends what is seen through it.
//!
//! One more look at the finished scene, only while the ground is hot: dots away from the
//! horizon and those of near things are taken over as they are.

use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::schedule::Core3d;
use bevy::core_pipeline::tonemapping::tonemapping;
use bevy::core_pipeline::{FullscreenShader, core_3d::DEPTH_PREPASS_TEXTURE_SUPPORTED};
use bevy::ecs::query::QueryItem;
use bevy::post_process::bloom::bloom;
use bevy::prelude::*;
use bevy::render::extract_component::{
    ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
    UniformComponentPlugin,
};
use bevy::render::render_resource::binding_types::{
    sampler, texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedRenderPipelineId,
    ColorTargetState, ColorWrites, FilterMode, FragmentState, Operations, PipelineCache,
    RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, Sampler,
    SamplerBindingType, SamplerDescriptor, ShaderStages, ShaderType, SpecializedRenderPipeline,
    SpecializedRenderPipelines, TextureFormat, TextureSampleType, TextureUsages,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::sync_component::SyncComponent;
use bevy::render::view::{ExtractedView, ViewDepthStencilTexture, ViewTarget};
use bevy::render::{GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems};
use ow_port_render::Shimmer;

/// The hot air a camera looks through.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct HotAir(Shimmer);

/// The same as the shader reads it.
#[derive(Component, ShaderType, Debug, Clone, Copy, PartialEq)]
pub(crate) struct AirUniform {
    up: Vec4,
    north: Vec4,
    lens: Vec4,
}

/// Sets the air a camera looks through, or takes it away.
pub(crate) fn set(commands: &mut Commands, camera: Entity, shimmer: Option<Shimmer>) {
    match shimmer.filter(|air| air.wavers > 0.0 && air.up.is_finite()) {
        Some(air) => {
            commands.entity(camera).insert(HotAir(air));
        }
        None => {
            commands.entity(camera).remove::<HotAir>();
        }
    }
}

/// Lets the shader see how far off everything is while there is hot air.
fn show_depths(
    mut hot: Query<&mut Camera3d, Added<HotAir>>,
    mut cooled: RemovedComponents<HotAir>,
    mut others: Query<&mut Camera3d, Without<HotAir>>,
) {
    let seen = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
    for mut camera in &mut hot {
        camera.depth_texture_usages = seen.into();
    }
    for camera in cooled.read() {
        if let Ok(mut camera) = others.get_mut(camera) {
            camera.depth_texture_usages = Camera3d::default().depth_texture_usages;
        }
    }
}

/// What the shader needs to know of the air for a camera turned so, with such a lens.
fn uniform(air: &Shimmer, turned: Quat, lens: &PerspectiveProjection) -> AirUniform {
    let to_camera = turned.inverse();
    let up = Vec3::new(air.up.x, air.up.y, air.up.z).normalize_or(Vec3::Y);
    // The poles of the world's axes lie along Z; a place at one has no north, and any will do.
    let pole = if up.z.abs() < 0.999 { Vec3::Z } else { Vec3::X };
    let north = (pole - up * pole.dot(up)).normalize_or(Vec3::X);
    let high = (lens.fov * 0.5).tan();
    AirUniform {
        up: (to_camera * up).extend(air.wavers.clamp(0.0, 1.0)),
        north: (to_camera * north).extend(air.mirrors.clamp(0.0, 1.0)),
        lens: Vec4::new(high * lens.aspect_ratio, high, lens.near, air.seconds),
    }
}

impl SyncComponent<RenderApp> for HotAir {
    type Target = (AirUniform, AirPipeline);
}

impl ExtractComponent<RenderApp> for HotAir {
    type QueryData = (&'static Self, &'static GlobalTransform, &'static Projection);
    type QueryFilter = With<Camera3d>;
    type Out = AirUniform;

    fn extract_component(
        (air, at, projection): QueryItem<'_, '_, Self::QueryData>,
    ) -> Option<AirUniform> {
        match projection {
            Projection::Perspective(lens) if DEPTH_PREPASS_TEXTURE_SUPPORTED => {
                Some(uniform(&air.0, at.rotation(), lens))
            }
            _ => None,
        }
    }
}

/// The pipeline one camera is drawn with.
#[derive(Component)]
pub(crate) struct AirPipeline {
    id: CachedRenderPipelineId,
    layout: BindGroupLayoutDescriptor,
}

/// What every such pipeline is made from.
#[derive(Resource)]
struct AirPass {
    layouts: [BindGroupLayoutDescriptor; 2],
    sampler: Sampler,
    vertex: FullscreenShader,
    shader: Handle<Shader>,
}

/// The format of the scene, and whether several places are looked at in each dot of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct AirKey {
    format: TextureFormat,
    many: bool,
}

impl SpecializedRenderPipeline for AirPass {
    type Key = AirKey;

    fn specialize(&self, key: AirKey) -> RenderPipelineDescriptor {
        let mut shader_defs = Vec::new();
        if key.many {
            shader_defs.push("MULTISAMPLED".into());
        }
        RenderPipelineDescriptor {
            label: Some("shimmer".into()),
            layout: vec![self.layout(key.many)],
            vertex: self.vertex.to_vertex_state(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs,
                targets: vec![Some(ColorTargetState {
                    format: key.format,
                    blend: None,
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

impl AirPass {
    fn layout(&self, many: bool) -> BindGroupLayoutDescriptor {
        let [one, several] = &self.layouts;
        if many { several } else { one }.clone()
    }
}

fn begin(
    mut commands: Commands,
    device: Res<RenderDevice>,
    vertex: Res<FullscreenShader>,
    assets: Res<AssetServer>,
) {
    let layouts = [false, true].map(|many| {
        BindGroupLayoutDescriptor::new(
            "shimmer",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    if many {
                        texture_depth_2d_multisampled()
                    } else {
                        texture_depth_2d()
                    },
                    uniform_buffer::<AirUniform>(true),
                ),
            ),
        )
    });
    commands.insert_resource(AirPass {
        layouts,
        sampler: device.create_sampler(&SamplerDescriptor {
            label: Some("shimmer"),
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
        vertex: vertex.clone(),
        shader: load_embedded_asset!(assets.as_ref(), "shimmer.wesl"),
    });
}

fn prepare(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<AirPass>>,
    pass: Res<AirPass>,
    views: Query<(Entity, &ExtractedView, &Msaa), With<AirUniform>>,
) {
    for (view, extracted, msaa) in &views {
        let key = AirKey {
            format: extracted.target_format,
            many: *msaa != Msaa::Off,
        };
        commands.entity(view).insert(AirPipeline {
            id: pipelines.specialize(&cache, &pass, key),
            layout: pass.layout(key.many),
        });
    }
}

fn shimmer(
    view: ViewQuery<(
        &ViewTarget,
        &ViewDepthStencilTexture,
        &AirPipeline,
        &DynamicUniformIndex<AirUniform>,
    )>,
    pass: Res<AirPass>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<AirUniform>>,
    mut context: RenderContext,
) {
    let (view, depth, pipeline, index) = view.into_inner();
    let (Some(ready), Some(uniforms), Some(depths)) = (
        cache.get_render_pipeline(pipeline.id),
        uniforms.binding(),
        depth.attachment.depth_stencil_views().depth_only_view(),
    ) else {
        return;
    };
    let write = view.post_process_write();
    let bound = context.render_device().create_bind_group(
        "shimmer",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((write.source, &pass.sampler, depths, uniforms)),
    );
    let mut drawing = context
        .command_encoder()
        .begin_render_pass(&RenderPassDescriptor {
            label: Some("shimmer"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: write.destination,
                depth_slice: None,
                resolve_target: None,
                ops: Operations::default(),
            })],
            ..default()
        });
    drawing.set_pipeline(ready);
    drawing.set_bind_group(0, &bound, &[index.index()]);
    drawing.draw(0..3, 0..1);
}

/// Adds the pass to the application.
pub(crate) struct ShimmerPlugin;

impl Plugin for ShimmerPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shimmer.wesl");
        app.add_plugins((
            ExtractComponentPlugin::<HotAir>::default(),
            UniformComponentPlugin::<AirUniform>::default(),
        ))
        .add_systems(PostUpdate, show_depths);
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_gpu_resource::<SpecializedRenderPipelines<AirPass>>()
            .add_systems(RenderStartup, begin)
            .add_systems(Render, prepare.in_set(RenderSystems::Prepare))
            .add_systems(Core3d, shimmer.after(bloom).before(tonemapping));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_is_told_which_way_is_up_as_the_camera_sees_it() {
        let air = Shimmer {
            wavers: 0.8,
            mirrors: 0.4,
            up: ow_math::Vec3::new(0.0, 0.6, 0.8),
            seconds: 9.0,
        };
        let lens = PerspectiveProjection {
            fov: std::f32::consts::FRAC_PI_2,
            aspect_ratio: 1.5,
            near: 0.2,
            ..default()
        };
        // A camera whose own up is the world's there.
        let up = Vec3::new(0.0, 0.6, 0.8);
        let turned = Transform::default().looking_to(Vec3::X, up).rotation;
        let told = uniform(&air, turned, &lens);
        assert!(told.up.distance(Vec4::new(0.0, 1.0, 0.0, 0.8)) < 1e-5);
        assert!(told.north.xyz().dot(Vec3::Y).abs() < 1e-5);
        assert!((told.north.xyz().length() - 1.0).abs() < 1e-5);
        assert!(told.lens.distance(Vec4::new(1.5, 1.0, 0.2, 9.0)) < 1e-5);
    }
}
