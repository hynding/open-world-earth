//! Hot air over the ground, which bends what is seen through it.

use crate::gpu::COLOR_FORMAT;
use ow_math::DVec3;
use ow_port_render::{CameraDesc, MAX_PLUMES, Projection, Shimmer};

/// How near a pole of the world's axes a place counts as being at it.
const AT_POLE: f64 = 0.999;

/// What the shader is told of the air a camera looks through, in a picture
/// `aspect` times as wide as it is high.
pub(crate) fn told(air: &Shimmer, camera: &CameraDesc, aspect: f32) -> Vec<u8> {
    let Projection::Perspective {
        fov_y_rad,
        near_m,
        far_m,
    } = camera.projection;
    let up = DVec3::new(
        f64::from(air.up.x),
        f64::from(air.up.y),
        f64::from(air.up.z),
    );
    let up = up * (1.0 / up.length().max(f64::MIN_POSITIVE));
    let pole = if up.z.abs() < AT_POLE {
        DVec3::Z
    } else {
        DVec3::X
    };
    let north = pole - up * pole.dot(up);
    let north = north * (1.0 / north.length().max(f64::MIN_POSITIVE));
    let to_view = camera.transform.rotation.as_dquat().inverse();
    let (up, north) = (to_view.rotate(up), to_view.rotate(north));
    let high = (fov_y_rad * 0.5).tan();
    let numbers = [
        up.x as f32,
        up.y as f32,
        up.z as f32,
        air.wavers.clamp(0.0, 1.0),
        north.x as f32,
        north.y as f32,
        north.z as f32,
        air.mirrors.clamp(0.0, 1.0),
        high * aspect,
        high,
        near_m,
        air.seconds,
        far_m,
        0.0,
        0.0,
        0.0,
    ];
    let seen = |at: DVec3| to_view.rotate(at - camera.transform.translation);
    let plumes = air.plumes.iter().take_while(|plume| plume.is_there());
    let mut plumes: Vec<f32> = plumes
        .flat_map(|plume| {
            let (foot, top) = (seen(plume.foot), seen(plume.top));
            [(foot, plume.wide_m), (top, 0.0)]
                .map(|(at, last)| [at.x as f32, at.y as f32, at.z as f32, last])
        })
        .flatten()
        .collect();
    plumes.resize(MAX_PLUMES * 8, 0.0);
    let all = numbers.iter().chain(&plumes);
    all.flat_map(|n| n.to_ne_bytes()).collect()
}

/// The pass that lays hot air over the finished picture.
pub(crate) struct ShimmerPass {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
}

impl ShimmerPass {
    /// Builds the pass.
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = |sample_type, multisampled| wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shimmer"),
            entries: &[
                entry(
                    0,
                    texture(wgpu::TextureSampleType::Float { filterable: true }, false),
                ),
                entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(2, texture(wgpu::TextureSampleType::Depth, true)),
                entry(
                    3,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shimmer"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shimmer.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shimmer"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shimmer"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(COLOR_FORMAT.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shimmer"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            layout,
            pipeline,
            sampler,
        }
    }

    /// Draws the picture and its depths, seen through the air `told` tells
    /// of, onto `onto`.
    pub(crate) fn draw(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        [picture, depths]: [&wgpu::TextureView; 2],
        told: &wgpu::Buffer,
        onto: &wgpu::TextureView,
    ) {
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let bound = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shimmer"),
            layout: &self.layout,
            entries: &[
                entry(0, wgpu::BindingResource::TextureView(picture)),
                entry(1, wgpu::BindingResource::Sampler(&self.sampler)),
                entry(2, wgpu::BindingResource::TextureView(depths)),
                entry(3, told.as_entire_binding()),
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shimmer"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: onto,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bound, &[]);
        pass.draw(0..3, 0..1);
    }
}
