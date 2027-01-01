//! The soft shade in corners and under things.
//!
//! Light from all around hardly gets into a corner, and where that is not shown rooms look flat
//! and things seem to float over the ground. Bevy's own way needs the whole scene drawn once
//! more ahead of the rest, and a kind of picture that browsers do not have. This one goes by how
//! far off everything is that has just been drawn, so that nothing is drawn twice, and looks at
//! that for one dot in four. What blends, such as glass and water, comes after it.

use bevy::asset::{embedded_asset, load_embedded_asset};
use bevy::core_pipeline::FullscreenShader;
use bevy::core_pipeline::core_3d::{
    DEPTH_PREPASS_TEXTURE_SUPPORTED, main_opaque_pass_3d, main_transparent_pass_3d,
};
use bevy::core_pipeline::schedule::Core3d;
use bevy::ecs::query::QueryItem;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::extract_component::{
    ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin,
    UniformComponentPlugin,
};
use bevy::render::render_resource::binding_types::{
    texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, BlendComponent,
    BlendFactor, BlendOperation, BlendState, CachedRenderPipelineId, ColorTargetState, ColorWrites,
    Extent3d, FragmentState, LoadOp, MultisampleState, Operations, PipelineCache,
    RenderPassColorAttachment, RenderPassDescriptor, RenderPipelineDescriptor, ShaderStages,
    ShaderType, SpecializedRenderPipeline, SpecializedRenderPipelines, StoreOp, TextureDescriptor,
    TextureDimension, TextureFormat, TextureSampleType, TextureUsages, TextureView,
};
use bevy::render::renderer::{RenderContext, RenderDevice, ViewQuery};
use bevy::render::sync_component::SyncComponent;
use bevy::render::texture::{CachedTexture, TextureCache};
use bevy::render::view::{ExtractedView, ViewDepthStencilTexture, ViewTarget};
use bevy::render::{GpuResourceAppExt, Render, RenderApp, RenderStartup, RenderSystems};

/// How many dots of the scene one of the shade is, each way.
const COARSER: u32 = 2;
/// What the shade is kept in until it is laid over the scene: how much light is left, and how
/// far off the place is.
const KEPT_IN: TextureFormat = TextureFormat::Rg16Float;
/// Shade fainter than this is not worth working out.
const FAINTEST: f32 = 0.01;

/// How dark corners are for a camera, from above 0 to 1.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub(crate) struct Corners(f32);

/// Sets how dark corners are for a camera, from 0 for no shade to 1.
pub(crate) fn set(commands: &mut Commands, camera: Entity, dark: f32) {
    if dark > FAINTEST {
        commands.entity(camera).insert(Corners(dark.min(1.0)));
    } else {
        commands.entity(camera).remove::<Corners>();
    }
}

/// What the shaders need to know of the lens.
#[derive(Component, ShaderType, Debug, Clone, Copy, PartialEq)]
pub(crate) struct LensUniform {
    half_view: Vec4,
}

impl SyncComponent<RenderApp> for Corners {
    type Target = (LensUniform, CornerShade);
}

impl ExtractComponent<RenderApp> for Corners {
    type QueryData = (&'static Self, &'static Projection);
    type QueryFilter = With<Camera3d>;
    type Out = LensUniform;

    fn extract_component(
        (corners, projection): QueryItem<'_, '_, Self::QueryData>,
    ) -> Option<LensUniform> {
        match projection {
            Projection::Perspective(lens) if DEPTH_PREPASS_TEXTURE_SUPPORTED => {
                let high = (lens.fov * 0.5).tan();
                Some(LensUniform {
                    half_view: Vec4::new(high * lens.aspect_ratio, high, lens.near, corners.0),
                })
            }
            _ => None,
        }
    }
}

/// What one camera's shade is worked out with and kept in.
#[derive(Component)]
pub(crate) struct CornerShade {
    steps: [(CachedRenderPipelineId, BindGroupLayoutDescriptor); 3],
    found: CachedTexture,
    smoothed: CachedTexture,
}

/// What every pipeline is made from.
#[derive(Resource)]
struct CornerPass {
    vertex: FullscreenShader,
    shader: Handle<Shader>,
}

/// What is done one after the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Step {
    /// Finds how much light is left in each place.
    Find,
    /// Smooths that.
    Smooth,
    /// Lays it over the scene.
    Lay,
}

/// Which step, the format of what it draws on, and at how many places each dot of
/// the scene is looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CornerKey {
    step: Step,
    format: TextureFormat,
    samples: u32,
}

impl CornerKey {
    fn layout(self) -> BindGroupLayoutDescriptor {
        let depths = if self.samples > 1 {
            texture_depth_2d_multisampled()
        } else {
            texture_depth_2d()
        };
        let lens = uniform_buffer::<LensUniform>(true);
        let entries = if self.step != Step::Find {
            let kept = texture_2d(TextureSampleType::Float { filterable: false });
            BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (depths, lens, kept))
                .to_vec()
        } else {
            BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (depths, lens)).to_vec()
        };
        BindGroupLayoutDescriptor::new("corner shade", &entries)
    }
}

impl SpecializedRenderPipeline for CornerPass {
    type Key = CornerKey;

    fn specialize(&self, key: CornerKey) -> RenderPipelineDescriptor {
        let mut shader_defs = Vec::new();
        if key.samples > 1 {
            shader_defs.push("MULTISAMPLED".into());
        }
        match key.step {
            Step::Find => {}
            Step::Smooth => shader_defs.push("SMOOTHS".into()),
            Step::Lay => shader_defs.push("LAYS".into()),
        }
        let lays = key.step == Step::Lay;
        // What is there is multiplied by what is drawn.
        let times = BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::Src,
            operation: BlendOperation::Add,
        };
        let same = BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };
        RenderPipelineDescriptor {
            label: Some("corner shade".into()),
            layout: vec![key.layout()],
            vertex: self.vertex.to_vertex_state(),
            multisample: MultisampleState {
                count: if lays { key.samples } else { 1 },
                ..default()
            },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs,
                targets: vec![Some(ColorTargetState {
                    format: key.format,
                    blend: lays.then_some(BlendState {
                        color: times,
                        alpha: same,
                    }),
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

fn begin(mut commands: Commands, vertex: Res<FullscreenShader>, assets: Res<AssetServer>) {
    commands.insert_resource(CornerPass {
        vertex: vertex.clone(),
        shader: load_embedded_asset!(assets.as_ref(), "corners.wesl"),
    });
}

/// How large the picture of the shade is for a scene of a size, in dots.
fn kept_px(scene_px: UVec2) -> UVec2 {
    UVec2::new(scene_px.x.div_ceil(COARSER), scene_px.y.div_ceil(COARSER)).max(UVec2::ONE)
}

fn prepare(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    mut pipelines: ResMut<SpecializedRenderPipelines<CornerPass>>,
    mut textures: ResMut<TextureCache>,
    device: Res<RenderDevice>,
    pass: Res<CornerPass>,
    views: Query<(Entity, &ExtractedView, &ExtractedCamera, &Msaa), With<LensUniform>>,
) {
    for (view, extracted, camera, msaa) in &views {
        let Some(size) = camera.physical_target_size.map(kept_px) else {
            continue;
        };
        let steps = [
            (Step::Find, KEPT_IN),
            (Step::Smooth, KEPT_IN),
            (Step::Lay, extracted.target_format),
        ]
        .map(|(step, format)| {
            let key = CornerKey {
                step,
                format,
                samples: msaa.samples(),
            };
            (pipelines.specialize(&cache, &pass, key), key.layout())
        });
        let kept = TextureDescriptor {
            label: Some("corner shade"),
            size: Extent3d {
                width: size.x,
                height: size.y,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: KEPT_IN,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        };
        let found = textures.get(&device, kept.clone());
        let smoothed = textures.get(&device, kept);
        commands.entity(view).insert(CornerShade {
            steps,
            found,
            smoothed,
        });
    }
}

fn shade_corners(
    view: ViewQuery<(
        &ViewTarget,
        &ViewDepthStencilTexture,
        &CornerShade,
        &DynamicUniformIndex<LensUniform>,
    )>,
    cache: Res<PipelineCache>,
    uniforms: Res<ComponentUniforms<LensUniform>>,
    mut context: RenderContext,
) {
    let (view, depth, shade, index) = view.into_inner();
    let (Some(lens), Some(depths)) = (
        uniforms.binding(),
        depth.attachment.depth_stencil_views().depth_only_view(),
    ) else {
        return;
    };
    let [find, smooth, lay] = &shade.steps;
    let ready = |step: &(CachedRenderPipelineId, _)| cache.get_render_pipeline(step.0);
    let (Some(finds), Some(smooths), Some(lays)) = (ready(find), ready(smooth), ready(lay)) else {
        return;
    };
    let (found, smoothed) = (&shade.found.default_view, &shade.smoothed.default_view);
    let bound = |layout: &BindGroupLayoutDescriptor, from: Option<&TextureView>| {
        let layout = cache.get_bind_group_layout(layout);
        let device = context.render_device();
        match from {
            Some(from) => device.create_bind_group(
                "corner shade",
                &layout,
                &BindGroupEntries::sequential((depths, lens.clone(), from)),
            ),
            None => device.create_bind_group(
                "corner shade",
                &layout,
                &BindGroupEntries::sequential((depths, lens.clone())),
            ),
        }
    };
    let onto = |view| RenderPassColorAttachment {
        view,
        depth_slice: None,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(default()),
            store: StoreOp::Store,
        },
    };
    let steps = [
        (finds, bound(&find.1, None), onto(found)),
        (smooths, bound(&smooth.1, Some(found)), onto(smoothed)),
        (
            lays,
            bound(&lay.1, Some(smoothed)),
            view.get_color_attachment(),
        ),
    ];
    for (pipeline, bound, onto) in steps {
        let mut drawing = context
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                label: Some("corner shade"),
                color_attachments: &[Some(onto)],
                ..default()
            });
        drawing.set_pipeline(pipeline);
        drawing.set_bind_group(0, &bound, &[index.index()]);
        drawing.draw(0..3, 0..1);
    }
}

/// Adds the shade to the application.
pub(crate) struct CornersPlugin;

impl Plugin for CornersPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "corners.wesl");
        app.add_plugins((
            ExtractComponentPlugin::<Corners>::default(),
            UniformComponentPlugin::<LensUniform>::default(),
        ));
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app
            .init_gpu_resource::<SpecializedRenderPipelines<CornerPass>>()
            .add_systems(RenderStartup, begin)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareResources))
            .add_systems(
                Core3d,
                shade_corners
                    .after(main_opaque_pass_3d)
                    .before(main_transparent_pass_3d),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shade_has_a_dot_for_every_four_of_the_scene_and_never_none() {
        assert_eq!(kept_px(UVec2::new(1280, 720)), UVec2::new(640, 360));
        assert_eq!(kept_px(UVec2::new(641, 1)), UVec2::new(321, 1));
        assert_eq!(kept_px(UVec2::ZERO), UVec2::ONE);
    }

    #[test]
    fn a_camera_has_corners_only_while_they_are_dark() {
        let mut world = World::new();
        let camera = world.spawn_empty().id();
        for (dark, kept) in [
            (0.6, Some(0.6)),
            (7.0, Some(1.0)),
            (0.0, None),
            (f32::NAN, None),
        ] {
            set(&mut world.commands(), camera, dark);
            world.flush();
            assert_eq!(world.get::<Corners>(camera).map(|one| one.0), kept);
        }
    }
}
