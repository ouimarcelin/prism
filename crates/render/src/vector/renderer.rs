//! Drawing of the triangles of a scene on the GPU.

use std::num::NonZeroU64;

use prism_core::vector::Scene;
use prism_core::{BlendMode, MediaSource, Resolution};

use super::draw_list::{MeshCache, StateFade, Vertex, draw_list_fading};
use crate::gpu::{Gpu, WORKING_FORMAT};

/// Samples per pixel when the GPU can resolve them in the working format.
const SAMPLES: u32 = 4;

/// Size of the settings block of the shader.
const PARAMS_SIZE: u64 = 16;

struct Growing {
    buffer: wgpu::Buffer,
    capacity: u64,
}

struct Multisampled {
    view: wgpu::TextureView,
    resolution: Resolution,
}

/// A scene drawn as one layer of a frame.
#[derive(Clone, Copy)]
pub struct SceneLayer<'a> {
    /// The scene.
    pub scene: &'a Scene,
    /// Items of the scene changing state.
    pub fades: &'a [StateFade],
    /// How much of the scene shows, from 0 to 1.
    pub opacity: f32,
}

/// One image of [`VectorRenderer::encode_targets`]: the scenes drawn into it
/// and where.
#[derive(Clone, Copy)]
pub struct LayerTarget<'a> {
    /// Scenes drawn one over the other, the first at the back.
    pub layers: &'a [SceneLayer<'a>],
    /// How far the drawing moves, in scene pixels, so that scenes of one
    /// canvas land at their place in the image.
    pub shift: [f32; 2],
    /// The image: [`WORKING_FORMAT`], usable as a render attachment.
    pub view: &'a wgpu::TextureView,
}

/// One draw of a blend mode: how colour and alpha combine with the target,
/// and which channels it writes.
struct Pass {
    color: wgpu::BlendComponent,
    alpha: wgpu::BlendComponent,
    mask: wgpu::ColorWrites,
}

const fn component(
    src: wgpu::BlendFactor,
    dst: wgpu::BlendFactor,
    operation: wgpu::BlendOperation,
) -> wgpu::BlendComponent {
    wgpu::BlendComponent {
        src_factor: src,
        dst_factor: dst,
        operation,
    }
}

/// The passes that draw premultiplied triangles in `mode`.
///
/// Colours are mixed as `(1 - sa) * dst + (1 - da) * src + sa * da * B`, the
/// formula of the layer compositor. Where what is below is opaque the modes
/// are exact, and where it is empty the triangles show as they are. Fixed
/// function blending cannot do `Difference` and `Overlay`: they take the
/// nearest mode that it can, `Exclusion` and `Multiply`.
fn passes(mode: BlendMode) -> Vec<Pass> {
    use wgpu::BlendFactor as F;
    use wgpu::BlendOperation as Op;
    use wgpu::ColorWrites as W;
    // Alpha always unions: `sa + da * (1 - sa)`.
    let union = component(F::One, F::OneMinusSrcAlpha, Op::Add);
    let one = |color| {
        vec![Pass {
            color,
            alpha: union,
            mask: W::ALL,
        }]
    };
    // Colour only, then the part of the triangle over an empty target, then
    // the alpha, so that each pass reads the alpha of the target as it was.
    let three = |first| {
        vec![
            Pass {
                color: first,
                alpha: union,
                mask: W::RED | W::GREEN | W::BLUE,
            },
            Pass {
                color: component(F::OneMinusDstAlpha, F::One, Op::Add),
                alpha: union,
                mask: W::RED | W::GREEN | W::BLUE,
            },
            Pass {
                color: union,
                alpha: union,
                mask: W::ALPHA,
            },
        ]
    };
    match mode {
        BlendMode::Normal => one(union),
        BlendMode::Add => one(component(F::One, F::One, Op::Add)),
        BlendMode::Screen => one(component(F::One, F::OneMinusSrc, Op::Add)),
        BlendMode::Exclusion | BlendMode::Difference => {
            one(component(F::OneMinusDst, F::OneMinusSrc, Op::Add))
        }
        BlendMode::Lighten => one(component(F::One, F::One, Op::Max)),
        BlendMode::Multiply | BlendMode::Overlay => {
            three(component(F::Dst, F::OneMinusSrcAlpha, Op::Add))
        }
        BlendMode::Darken => three(component(F::One, F::One, Op::Min)),
        BlendMode::Subtract => three(component(F::DstAlpha, F::One, Op::ReverseSubtract)),
    }
}

/// Draws vector scenes into [`WORKING_FORMAT`] images.
pub struct VectorRenderer {
    /// The passes that draw triangles of each blend mode, in the order of
    /// [`BlendMode::ALL`].
    pipelines: Vec<Vec<wgpu::RenderPipeline>>,
    bind_group: wgpu::BindGroup,
    image_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// A white pixel, read by the paints that are not an image.
    white: wgpu::TextureView,
    params: wgpu::Buffer,
    samples: u32,
    vertices: Option<Growing>,
    indices: Option<Growing>,
    multisampled: Option<Multisampled>,
    cache: MeshCache,
}

fn image_groups(
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    device: &wgpu::Device,
    view: &wgpu::TextureView,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("vector image"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn grown<'a>(
    slot: &'a mut Option<Growing>,
    device: &wgpu::Device,
    label: &'static str,
    usage: wgpu::BufferUsages,
    needed: u64,
) -> &'a wgpu::Buffer {
    if slot.as_ref().is_none_or(|g| g.capacity < needed) {
        let capacity = needed.next_power_of_two().max(1024);
        *slot = Some(Growing {
            buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: capacity,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            capacity,
        });
    }
    &slot.as_ref().expect("filled just above").buffer
}

impl VectorRenderer {
    /// Prepares the pipeline on the GPU's device.
    pub fn new(gpu: &Gpu) -> Self {
        let device = &gpu.device;
        let features = gpu.adapter.get_texture_format_features(WORKING_FORMAT);
        let samples = if features.flags.sample_count_supported(SAMPLES)
            && features
                .flags
                .contains(wgpu::TextureFormatFeatureFlags::MULTISAMPLE_RESOLVE)
        {
            SAMPLES
        } else {
            1
        };
        let shader = device.create_shader_module(wgpu::include_wgsl!("vector.wgsl"));
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vector"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: NonZeroU64::new(PARAMS_SIZE),
                },
                count: None,
            }],
        });
        let image_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("vector image"),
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
            label: Some("vector"),
            bind_group_layouts: &[Some(&bind_group_layout), Some(&image_layout)],
            immediate_size: 0,
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4];
        let pipelines: Vec<Vec<wgpu::RenderPipeline>> = BlendMode::ALL
            .iter()
            .map(|&mode| {
                passes(mode)
                    .into_iter()
                    .map(|pass| {
                        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                            label: Some("vector"),
                            layout: Some(&layout),
                            vertex: wgpu::VertexState {
                                module: &shader,
                                entry_point: Some("vs_main"),
                                compilation_options: Default::default(),
                                buffers: &[Some(wgpu::VertexBufferLayout {
                                    array_stride: std::mem::size_of::<Vertex>() as u64,
                                    step_mode: wgpu::VertexStepMode::Vertex,
                                    attributes: &attributes,
                                })],
                            },
                            fragment: Some(wgpu::FragmentState {
                                module: &shader,
                                entry_point: Some("fs_main"),
                                compilation_options: Default::default(),
                                targets: &[Some(wgpu::ColorTargetState {
                                    format: WORKING_FORMAT,
                                    blend: Some(wgpu::BlendState {
                                        color: pass.color,
                                        alpha: pass.alpha,
                                    }),
                                    write_mask: pass.mask,
                                })],
                            }),
                            primitive: wgpu::PrimitiveState::default(),
                            depth_stencil: None,
                            multisample: wgpu::MultisampleState {
                                count: samples,
                                ..Default::default()
                            },
                            multiview_mask: None,
                            cache: None,
                        })
                    })
                    .collect()
            })
            .collect();
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("vector params"),
            size: PARAMS_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("vector"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: params.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("vector image"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let white_texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("vector white"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        gpu.queue.write_texture(
            white_texture.as_image_copy(),
            &[255, 255, 255, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        Self {
            pipelines,
            bind_group,
            image_layout,
            sampler,
            white: white_texture.create_view(&Default::default()),
            params,
            samples,
            vertices: None,
            indices: None,
            multisampled: None,
            cache: MeshCache::default(),
        }
    }

    /// Records, in `encoder`, the drawing of `scene` into `target`: a
    /// [`WORKING_FORMAT`] view of `resolution`, usable as a render
    /// attachment. The target is cleared to transparent first.
    ///
    /// `fades` lists the items changing state. `images` holds the current image of each animated source the scene
    /// paints with, premultiplied and in a non-sRGB format; a source with
    /// no image yet is left undrawn.
    ///
    /// The triangles are written when the encoder is submitted: call it at
    /// most once per submission.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        images: &[(MediaSource, &wgpu::TextureView)],
        fades: &[StateFade],
        target: &wgpu::TextureView,
        resolution: Resolution,
    ) {
        let layer = SceneLayer {
            scene,
            fades,
            opacity: 1.0,
        };
        self.encode_layers(device, queue, encoder, &[layer], images, target, resolution);
    }

    /// Draws `layers` one over the other, the first at the back, into
    /// `target`: the way a scene fades into another. Same rules as
    /// [`VectorRenderer::encode`].
    #[allow(clippy::too_many_arguments)]
    pub fn encode_layers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        layers: &[SceneLayer<'_>],
        images: &[(MediaSource, &wgpu::TextureView)],
        target: &wgpu::TextureView,
        resolution: Resolution,
    ) {
        let one = LayerTarget {
            layers,
            shift: [0.0, 0.0],
            view: target,
        };
        self.encode_targets(device, queue, encoder, &[one], images, resolution);
    }

    /// Draws several images in one go: each of `targets` gets its own
    /// `layers`, drawn into its `view` (all of `resolution`, cleared to
    /// transparent first), shifted by its `shift`. The triangles of all of
    /// them are written once, when the encoder is submitted: call it at most
    /// once per submission.
    #[allow(clippy::too_many_arguments)]
    pub fn encode_targets(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        targets: &[LayerTarget<'_>],
        images: &[(MediaSource, &wgpu::TextureView)],
        resolution: Resolution,
    ) {
        let mut draw = super::draw_list::Draw::default();
        // The batches of each target, in the one list.
        let mut ranges: Vec<std::ops::Range<usize>> = Vec::with_capacity(targets.len());
        for target in targets {
            let start = draw.batches.len();
            for layer in target.layers {
                let mut part = draw_list_fading(layer.scene, &mut self.cache, layer.fades);
                part.fade(layer.opacity.clamp(0.0, 1.0));
                part.translate(target.shift[0], target.shift[1]);
                draw.append(part);
            }
            ranges.push(start..draw.batches.len());
        }
        let size = [resolution.width as f32, resolution.height as f32, 0.0, 0.0];
        queue.write_buffer(&self.params, 0, bytemuck::cast_slice(&size));
        let has_triangles = !draw.indices.is_empty();
        if has_triangles {
            let vertex_bytes: &[u8] = bytemuck::cast_slice(&draw.vertices);
            let index_bytes: &[u8] = bytemuck::cast_slice(&draw.indices);
            let vertices = grown(
                &mut self.vertices,
                device,
                "vector vertices",
                wgpu::BufferUsages::VERTEX,
                vertex_bytes.len() as u64,
            );
            queue.write_buffer(vertices, 0, vertex_bytes);
            let indices = grown(
                &mut self.indices,
                device,
                "vector indices",
                wgpu::BufferUsages::INDEX,
                index_bytes.len() as u64,
            );
            queue.write_buffer(indices, 0, index_bytes);
        }
        if self.samples > 1
            && self
                .multisampled
                .as_ref()
                .is_none_or(|m| m.resolution != resolution)
        {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("vector multisampled"),
                size: wgpu::Extent3d {
                    width: resolution.width,
                    height: resolution.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: self.samples,
                dimension: wgpu::TextureDimension::D2,
                format: WORKING_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            self.multisampled = Some(Multisampled {
                view: texture.create_view(&Default::default()),
                resolution,
            });
        }
        for (target, range) in targets.iter().zip(ranges) {
            let (view, resolve, store) = match (&self.multisampled, self.samples > 1) {
                (Some(m), true) => (&m.view, Some(target.view), wgpu::StoreOp::Discard),
                _ => (target.view, None, wgpu::StoreOp::Store),
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("vector"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: resolve,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let (true, Some(vertices), Some(indices)) =
                (has_triangles, &self.vertices, &self.indices)
            {
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_vertex_buffer(0, vertices.buffer.slice(..));
                pass.set_index_buffer(indices.buffer.slice(..), wgpu::IndexFormat::Uint32);
                for batch in &draw.batches[range] {
                    let view = match batch.source {
                        None => Some(&self.white),
                        Some(index) => draw
                            .sources
                            .get(index)
                            .and_then(|source| images.iter().find(|(s, _)| s == source))
                            .map(|(_, view)| *view),
                    };
                    // A source with no image yet shows nothing.
                    let Some(view) = view else { continue };
                    pass.set_bind_group(
                        1,
                        &image_groups(&self.image_layout, &self.sampler, device, view),
                        &[],
                    );
                    let mode = BlendMode::ALL
                        .iter()
                        .position(|m| *m == batch.blend)
                        .unwrap_or(0);
                    for each in &self.pipelines[mode] {
                        pass.set_pipeline(each);
                        pass.draw_indexed(batch.indices.clone(), 0, 0..1);
                    }
                }
            }
        }
    }
}
