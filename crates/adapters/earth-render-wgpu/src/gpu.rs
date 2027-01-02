//! The graphics device: what it holds and how a frame is drawn.

use crate::config::Picture;
use crate::scene::Scene;
use crate::shimmer::ShimmerPass;
use crate::wait::block_on;
use ow_math::{DQuat, DVec3};
use ow_port_render::{
    CameraDesc, InstanceDesc, LightKind, MaterialDesc, MeshData, Projection, RenderCapabilities,
    Shimmer, TextureData, TextureFormat, TextureHandle,
};
use std::collections::BTreeMap;

/// How many directional lights are drawn; any more are left out.
pub const LIGHTS_MOST: usize = 4;

/// Samples taken for each pixel, to smooth edges.
const SAMPLES: u32 = 4;
/// The format of the picture.
pub(crate) const COLOR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// The format of the depth buffer. Depth runs from 1 at the near plane to
/// 0 at the far plane, which keeps far ground apart in 32 bits.
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
/// Floats in one vertex: position, normal, texture coordinate, colour.
const VERTEX_FLOATS: usize = 12;
/// Bytes of what the shader is told about one instance.
const INSTANCE_BYTES: u64 = 128;
/// Bytes of what the shader is told about the frame.
const FRAME_BYTES: u64 = 224;
/// The largest fraction by which a surface is drawn nearer than it is.
const MAX_DEPTH_BIAS_FRACTION: f32 = 0.1;
/// The part of the light that fog lets through at its half distance.
const FOG_HALF: f32 = 0.5;
/// How many times sharper a texture may be along a slanted surface.
const ANISOTROPY: u16 = 8;
/// Rows of a picture are read back padded to this many bytes.
const ROW_ALIGNMENT: u32 = 256;
/// The calibration constant that turns an exposure value into a scale on
/// light, as photographic exposure defines it.
const EXPOSURE_CALIBRATION: f32 = 1.2;

/// A mesh on the device.
struct GpuMesh {
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    index_count: u32,
}

/// The graphics device and everything on it.
pub(crate) struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    capabilities: RenderCapabilities,
    width_px: u32,
    height_px: u32,
    /// Indexed by [`pipeline_index`].
    pipelines: Vec<wgpu::RenderPipeline>,
    shimmer: ShimmerPass,
    frame_buffer: wgpu::Buffer,
    frame_bind: wgpu::BindGroup,
    instance_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    clamp_sampler: wgpu::Sampler,
    repeat_sampler: wgpu::Sampler,
    white: wgpu::BindGroup,
    meshes: BTreeMap<u64, GpuMesh>,
    textures: BTreeMap<u64, wgpu::BindGroup>,
    /// The bytes one instance takes in the instance buffer, a multiple of
    /// what the device asks offsets to be.
    instance_stride: u64,
}

/// Which pipeline draws a material: bit 0 for both faces, bit 1 for
/// blending.
fn pipeline_index(material: &MaterialDesc) -> usize {
    usize::from(material.double_sided) + 2 * usize::from(material.alpha_blend)
}

fn push_floats(bytes: &mut Vec<u8>, values: &[f32]) {
    for value in values {
        bytes.extend_from_slice(&value.to_ne_bytes());
    }
}

/// Normals for a mesh that has none: each vertex takes the mean of the
/// faces around it, weighted by their areas.
fn computed_normals(mesh: &MeshData) -> Vec<[f32; 3]> {
    let mut sums = vec![[0.0_f32; 3]; mesh.positions.len()];
    for triangle in mesh.indices.as_chunks::<3>().0 {
        let corner = |index: u32| {
            mesh.positions
                .get(index as usize)
                .copied()
                .unwrap_or([0.0; 3])
        };
        let [a, b, c] = triangle.map(corner);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let face = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        for index in triangle {
            if let Some(sum) = sums.get_mut(*index as usize) {
                for axis in 0..3 {
                    sum[axis] += face[axis];
                }
            }
        }
    }
    for sum in &mut sums {
        let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
        *sum = if length > 0.0 {
            [sum[0] / length, sum[1] / length, sum[2] / length]
        } else {
            [0.0, 1.0, 0.0]
        };
    }
    sums
}

/// The mesh as the bytes of its vertices and of its indices.
fn mesh_bytes(mesh: &MeshData) -> (Vec<u8>, Vec<u8>) {
    let computed;
    let normals = if mesh.normals.is_empty() {
        computed = computed_normals(mesh);
        &computed
    } else {
        &mesh.normals
    };
    let mut vertices = Vec::with_capacity(mesh.positions.len() * VERTEX_FLOATS * 4);
    for (index, position) in mesh.positions.iter().enumerate() {
        push_floats(&mut vertices, position);
        push_floats(
            &mut vertices,
            normals.get(index).unwrap_or(&[0.0, 1.0, 0.0]),
        );
        push_floats(&mut vertices, mesh.uvs.get(index).unwrap_or(&[0.0, 0.0]));
        push_floats(
            &mut vertices,
            mesh.colors.get(index).unwrap_or(&[1.0, 1.0, 1.0, 1.0]),
        );
    }
    let mut indices = Vec::with_capacity(mesh.indices.len() * 4);
    for index in &mesh.indices {
        indices.extend_from_slice(&index.to_ne_bytes());
    }
    (vertices, indices)
}

/// The next smaller level of a texture: each pixel the mean of four.
fn half_size(pixels: &[u8], width: u32, height: u32) -> (Vec<u8>, u32, u32) {
    let (w, h) = (width as usize, height as usize);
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
                            .get((py * w + px) * 4 + channel)
                            .copied()
                            .unwrap_or(0),
                    )
                };
                let sum = at(x0, y0) + at(x1, y0) + at(x0, y1) + at(x1, y1);
                next.push(((sum + 2) / 4) as u8);
            }
        }
    }
    (next, next_w as u32, next_h as u32)
}

/// A projection whose depth runs from 1 at `near` to 0 at `far`, column
/// by column, for a view that looks along -Z.
fn projection(fov_y_rad: f32, aspect: f32, near_m: f32, far_m: f32) -> [f32; 16] {
    let f = 1.0 / (fov_y_rad * 0.5).tan();
    let range = (far_m - near_m).max(f32::MIN_POSITIVE);
    [
        f / aspect,
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        near_m / range,
        -1.0,
        0.0,
        0.0,
        near_m * far_m / range,
        0.0,
    ]
}

/// Puts a texture and every smaller level of it on the device, to be
/// read through `sampler`.
fn texture_bind(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    data: &TextureData,
) -> wgpu::BindGroup {
    let mut levels = vec![(data.pixels.clone(), data.width, data.height)];
    while let Some((pixels, width, height)) = levels.last() {
        if *width <= 1 && *height <= 1 {
            break;
        }
        let next = half_size(pixels, *width, *height);
        levels.push(next);
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("texture"),
        size: wgpu::Extent3d {
            width: data.width,
            height: data.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: levels.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: match data.format {
            TextureFormat::Rgba8Srgb => wgpu::TextureFormat::Rgba8UnormSrgb,
            // Nobody hands over blocks, since the capabilities say that they are not taken.
            TextureFormat::Rgba8Linear | TextureFormat::Blocks(_) => {
                wgpu::TextureFormat::Rgba8Unorm
            }
        },
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (level, (pixels, width, height)) in levels.iter().enumerate() {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(*height),
            },
            wgpu::Extent3d {
                width: *width,
                height: *height,
                depth_or_array_layers: 1,
            },
        );
    }
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("texture"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

/// One instance, placed for the frame being drawn.
struct Placed<'a> {
    desc: &'a InstanceDesc,
    material: &'a MaterialDesc,
    /// How far the instance's own origin is from the camera, in metres.
    distance_m: f64,
}

impl Gpu {
    /// Starts a graphics device and builds what every frame needs.
    pub(crate) fn new(width_px: u32, height_px: u32) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..wgpu::RequestAdapterOptions::default()
        }))
        .map_err(|error| format!("no graphics device was found: {error}"))?;
        let limits = adapter.limits();
        let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("earth-render-wgpu"),
            required_limits: limits.clone(),
            ..wgpu::DeviceDescriptor::default()
        }))
        .map_err(|error| format!("the graphics device did not start: {error}"))?;
        let info = adapter.get_info();
        let capabilities = RenderCapabilities {
            adapter_name: format!("wgpu on {:?}: {}", info.backend, info.name),
            draws_pixels: true,
            ray_tracing: false,
            mesh_shaders: false,
            compute_shaders: false,
            bones: false,
            light_masks: false,
            block_pictures: None,
            max_texture_size: limits.max_texture_dimension_2d,
            graphics_memory_bytes: None,
            low_power_device: info.device_type != wgpu::DeviceType::DiscreteGpu,
        };

        let uniform = |dynamic: bool, bytes: u64| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: dynamic,
                min_binding_size: wgpu::BufferSize::new(bytes),
            },
            count: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("frame"),
            entries: &[uniform(false, FRAME_BYTES)],
        });
        let instance_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("instance"),
            entries: &[uniform(true, INSTANCE_BYTES)],
        });
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[
                Some(&frame_layout),
                Some(&instance_layout),
                Some(&texture_layout),
                Some(&texture_layout),
            ],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let attributes = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x3,
                offset: 12,
                shader_location: 1,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x2,
                offset: 24,
                shader_location: 2,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 32,
                shader_location: 3,
            },
        ];
        let pipelines = (0..4)
            .map(|index| {
                let (both_faces, blend) = (index & 1 == 1, index & 2 == 2);
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some("scene"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &shader,
                        entry_point: Some("vertex"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        buffers: &[Some(wgpu::VertexBufferLayout {
                            array_stride: (VERTEX_FLOATS * 4) as u64,
                            step_mode: wgpu::VertexStepMode::Vertex,
                            attributes: &attributes,
                        })],
                    },
                    primitive: wgpu::PrimitiveState {
                        cull_mode: if both_faces {
                            None
                        } else {
                            Some(wgpu::Face::Back)
                        },
                        ..wgpu::PrimitiveState::default()
                    },
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        // What is seen through does not hide what is behind.
                        depth_write_enabled: Some(!blend),
                        depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: SAMPLES,
                        ..wgpu::MultisampleState::default()
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &shader,
                        entry_point: Some("fragment"),
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: COLOR_FORMAT,
                            blend: blend.then_some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
            })
            .collect();

        let frame_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: FRAME_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let frame_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame_buffer.as_entire_binding(),
            }],
        });
        let sampler = |mode: wgpu::AddressMode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("texture"),
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                anisotropy_clamp: ANISOTROPY,
                ..wgpu::SamplerDescriptor::default()
            })
        };
        let clamp_sampler = sampler(wgpu::AddressMode::ClampToEdge);
        let repeat_sampler = sampler(wgpu::AddressMode::Repeat);
        let alignment = u64::from(limits.min_uniform_buffer_offset_alignment.max(1));
        // A material with no texture is drawn with one white pixel.
        let white = texture_bind(
            &device,
            &queue,
            &texture_layout,
            &clamp_sampler,
            &TextureData {
                width: 1,
                height: 1,
                format: TextureFormat::Rgba8Linear,
                pixels: vec![255; 4],
                repeat: false,
            },
        );
        Ok(Self {
            white,
            shimmer: ShimmerPass::new(&device),
            device,
            queue,
            capabilities,
            width_px: width_px.max(1),
            height_px: height_px.max(1),
            pipelines,
            frame_buffer,
            frame_bind,
            instance_layout,
            texture_layout,
            clamp_sampler,
            repeat_sampler,
            meshes: BTreeMap::new(),
            textures: BTreeMap::new(),
            instance_stride: INSTANCE_BYTES.div_ceil(alignment) * alignment,
        })
    }

    /// What the device can do.
    pub(crate) fn capabilities(&self) -> RenderCapabilities {
        self.capabilities.clone()
    }

    fn buffer_of(&self, bytes: &[u8], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            // A buffer's size is a multiple of four bytes, and never nothing.
            size: (bytes.len() as u64).div_ceil(4).max(1) * 4,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, bytes);
        buffer
    }

    /// Gives the device what is new in the scene and lets go of what has
    /// been destroyed.
    pub(crate) fn sync(&mut self, scene: &mut Scene) {
        for handle in scene.dead_meshes.drain(..) {
            self.meshes.remove(&handle);
        }
        for handle in scene.dead_textures.drain(..) {
            self.textures.remove(&handle);
        }
        for (handle, mesh) in scene.new_meshes.drain(..) {
            let (vertices, indices) = mesh_bytes(&mesh);
            let gpu_mesh = GpuMesh {
                vertices: self.buffer_of(&vertices, wgpu::BufferUsages::VERTEX),
                indices: self.buffer_of(&indices, wgpu::BufferUsages::INDEX),
                index_count: mesh.indices.len() as u32,
            };
            self.meshes.insert(handle, gpu_mesh);
        }
        for (handle, texture) in scene.new_textures.drain(..) {
            let sampler = if texture.repeat {
                &self.repeat_sampler
            } else {
                &self.clamp_sampler
            };
            let bind = texture_bind(
                &self.device,
                &self.queue,
                &self.texture_layout,
                sampler,
                &texture,
            );
            self.textures.insert(handle, bind);
        }
    }

    /// What the shader is told about the frame.
    fn frame_bytes(&self, scene: &Scene, camera: &CameraDesc) -> Vec<u8> {
        let Projection::Perspective {
            fov_y_rad,
            near_m,
            far_m,
        } = camera.projection;
        let aspect = self.width_px as f32 / self.height_px as f32;
        let exposure = 1.0 / (2.0_f32.powf(camera.exposure_ev100) * EXPOSURE_CALIBRATION);
        let to_view = camera.transform.rotation.as_dquat().inverse();
        let mut bytes = Vec::with_capacity(FRAME_BYTES as usize);
        push_floats(&mut bytes, &projection(fov_y_rad, aspect, near_m, far_m));
        let mut drawn = 0;
        for light in scene.lights.values() {
            let LightKind::Directional { illuminance_lux } = light.kind else {
                continue;
            };
            if drawn == LIGHTS_MOST {
                break;
            }
            // A light shines along its own -Z, so +Z points back at it.
            let toward = to_view.rotate(light.transform.rotation.as_dquat().rotate(DVec3::Z));
            let strength = illuminance_lux * exposure;
            push_floats(
                &mut bytes,
                &[toward.x as f32, toward.y as f32, toward.z as f32, 1.0],
            );
            push_floats(
                &mut bytes,
                &[
                    light.color[0] * strength,
                    light.color[1] * strength,
                    light.color[2] * strength,
                    0.0,
                ],
            );
            drawn += 1;
        }
        for _ in drawn..LIGHTS_MOST {
            push_floats(&mut bytes, &[0.0; 8]);
        }
        let environment = &scene.environment;
        let ambient = environment.ambient_lux * exposure;
        push_floats(
            &mut bytes,
            &[
                environment.ambient_color[0] * ambient,
                environment.ambient_color[1] * ambient,
                environment.ambient_color[2] * ambient,
                // How far off whom the camera follows is, or 0.
                camera.follows_m.filter(|m| *m > 0.0).unwrap_or(0.0),
            ],
        );
        let density = match environment.fog_half_distance_m {
            // Fog lets exp(-density * distance) of the light through.
            Some(half) if half > 0.0 => -FOG_HALF.ln() / half,
            _ => 0.0,
        };
        push_floats(
            &mut bytes,
            &[
                environment.fog_color[0],
                environment.fog_color[1],
                environment.fog_color[2],
                density,
            ],
        );
        bytes
    }

    /// What the shader is told about one instance, measured from the
    /// camera in 64 bits and then narrowed.
    fn instance_bytes(bytes: &mut Vec<u8>, placed: &Placed<'_>, eye: DVec3, to_view: DQuat) {
        let matrix = placed.desc.transform.relative_to(eye).to_matrix();
        for (index, [x, y, z, _]) in matrix.to_cols_array().as_chunks::<4>().0.iter().enumerate() {
            let column = to_view.rotate(DVec3::new(*x, *y, *z));
            let w = if index == 3 { 1.0 } else { 0.0 };
            push_floats(
                bytes,
                &[column.x as f32, column.y as f32, column.z as f32, w],
            );
        }
        let material = placed.material;
        push_floats(bytes, &material.base_color);
        push_floats(
            bytes,
            &[
                material.emissive[0],
                material.emissive[1],
                material.emissive[2],
                material
                    .depth_bias_fraction
                    .clamp(0.0, MAX_DEPTH_BIAS_FRACTION),
            ],
        );
        let scale = placed.desc.transform.scale;
        let inverse_square = |s: f32| if s == 0.0 { 1.0 } else { 1.0 / (s * s) };
        push_floats(
            bytes,
            &[
                inverse_square(scale.x),
                inverse_square(scale.y),
                inverse_square(scale.z),
                // What the colours of a surface with swell say is not
                // drawn.
                match (material.swell.is_empty(), material.unlit) {
                    (false, _) => -1.0,
                    // Both of them a step up where there is no fog.
                    (true, true) if material.beyond_fog => 2.0,
                    (true, true) => 1.0,
                    (true, false) if material.beyond_fog => 0.25,
                    (true, false) => 0.0,
                },
            ],
        );
        // Where the wind moves a surface, its colours' alpha says only how far.
        let sways = if material.sway_m > 0.0 { 1.0 } else { 0.0 };
        push_floats(
            bytes,
            &[material.alpha_cutoff, sways, material.clear_within_m, 0.0],
        );
    }

    /// Draws the scene and reads the picture back.
    pub(crate) fn draw(&mut self, scene: &Scene) -> Result<Picture, String> {
        let camera = scene.camera.unwrap_or_default();
        let eye = camera.transform.translation;
        let to_view = camera.transform.rotation.as_dquat().inverse();
        self.queue
            .write_buffer(&self.frame_buffer, 0, &self.frame_bytes(scene, &camera));

        // Solid things first, then what is seen through from the farthest.
        let mut order: Vec<Placed<'_>> = scene
            .instances
            .values()
            .filter(|desc| desc.visible && self.meshes.contains_key(&desc.mesh.0))
            .filter_map(|desc| {
                let material = scene.materials.get(&desc.material.0)?;
                Some(Placed {
                    desc,
                    material,
                    distance_m: (desc.transform.translation - eye).length(),
                })
            })
            .collect();
        order.sort_by(|a, b| {
            let (blend_a, blend_b) = (a.material.alpha_blend, b.material.alpha_blend);
            blend_a.cmp(&blend_b).then_with(|| {
                if blend_a {
                    b.distance_m.total_cmp(&a.distance_m)
                } else {
                    pipeline_index(a.material).cmp(&pipeline_index(b.material))
                }
            })
        });
        let stride = self.instance_stride as usize;
        let mut instance_data = Vec::with_capacity(order.len().max(1) * stride);
        for placed in &order {
            Self::instance_bytes(&mut instance_data, placed, eye, to_view);
            instance_data.resize(instance_data.len().next_multiple_of(stride), 0);
        }
        instance_data.resize(instance_data.len().max(stride), 0);
        let instance_buffer = self.buffer_of(&instance_data, wgpu::BufferUsages::UNIFORM);
        let instance_bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("instance"),
            layout: &self.instance_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &instance_buffer,
                    offset: 0,
                    size: wgpu::BufferSize::new(INSTANCE_BYTES),
                }),
            }],
        });

        let size = wgpu::Extent3d {
            width: self.width_px,
            height: self.height_px,
            depth_or_array_layers: 1,
        };
        let target = |format, samples, usage| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("target"),
                size,
                mip_level_count: 1,
                sample_count: samples,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let attachment = wgpu::TextureUsages::RENDER_ATTACHMENT;
        let color = target(COLOR_FORMAT, SAMPLES, attachment);
        let hot = scene.environment.shimmer.filter(Shimmer::is_seen);
        let read_later = if hot.is_some() {
            wgpu::TextureUsages::TEXTURE_BINDING
        } else {
            wgpu::TextureUsages::empty()
        };
        let depth = target(DEPTH_FORMAT, SAMPLES, attachment | read_later);
        let finished = attachment | wgpu::TextureUsages::COPY_SRC;
        let resolved = target(COLOR_FORMAT, 1, finished | read_later);
        let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        let resolved_view = resolved.create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let clear = scene.environment.clear_color;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("scene"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: Some(&resolved_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(clear[0]),
                            g: f64::from(clear[1]),
                            b: f64::from(clear[2]),
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Discard,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: if hot.is_some() {
                            wgpu::StoreOp::Store
                        } else {
                            wgpu::StoreOp::Discard
                        },
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.frame_bind, &[]);
            for (index, placed) in order.iter().enumerate() {
                let (Some(mesh), Some(pipeline)) = (
                    self.meshes.get(&placed.desc.mesh.0),
                    self.pipelines.get(pipeline_index(placed.material)),
                ) else {
                    continue;
                };
                if mesh.index_count == 0 {
                    continue;
                }
                let picture = |handle: Option<TextureHandle>| {
                    handle
                        .and_then(|handle| self.textures.get(&handle.0))
                        .unwrap_or(&self.white)
                };
                pass.set_pipeline(pipeline);
                pass.set_bind_group(1, &instance_bind, &[(index * stride) as u32]);
                pass.set_bind_group(2, picture(placed.material.base_color_texture), &[]);
                pass.set_bind_group(3, picture(placed.material.emissive_texture), &[]);
                pass.set_vertex_buffer(0, mesh.vertices.slice(..));
                pass.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }

        let wavering = hot.map(|air| {
            let wavering = target(COLOR_FORMAT, 1, finished);
            let told = self.buffer_of(
                &crate::shimmer::told(&air, &camera, self.width_px as f32 / self.height_px as f32),
                wgpu::BufferUsages::UNIFORM,
            );
            self.shimmer.draw(
                &self.device,
                &mut encoder,
                [&resolved_view, &depth_view],
                &told,
                &wavering.create_view(&wgpu::TextureViewDescriptor::default()),
            );
            wavering
        });

        let row_bytes = self.width_px * 4;
        let padded_row = row_bytes.div_ceil(ROW_ALIGNMENT) * ROW_ALIGNMENT;
        let read = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture"),
            size: u64::from(padded_row) * u64::from(self.height_px),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: wavering.as_ref().unwrap_or(&resolved),
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row),
                    rows_per_image: Some(self.height_px),
                },
            },
            size,
        );
        self.queue.submit([encoder.finish()]);
        read.map_async(wgpu::MapMode::Read, .., |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("the picture was not drawn: {error}"))?;
        let mapped = read
            .get_mapped_range(..)
            .map_err(|error| format!("the picture was not read back: {error}"))?;
        let mut rgba = Vec::with_capacity((row_bytes * self.height_px) as usize);
        for row in mapped.chunks(padded_row as usize) {
            rgba.extend_from_slice(row.get(..row_bytes as usize).unwrap_or(row));
        }
        Ok(Picture {
            width_px: self.width_px,
            height_px: self.height_px,
            rgba,
        })
    }
}
