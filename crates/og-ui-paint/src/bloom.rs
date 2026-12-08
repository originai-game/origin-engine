//! Half-resolution HDR emissive UI bloom (`ui_bloom.wgsl`), allocated lazily
//! only when a frame contains glowing UI quads (`glow-*`).

use super::*;
use og_gpu::deferred::{Deferred, Priority};

const BLOOM_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const LEVELS: usize = 4;

/// The UI bloom module WGSL (validated by `og-render`'s shader tests).
pub fn source() -> String {
    format!("{}{}", og_render_data::LIBRARY_WGSL, wgsl!("ui_bloom.wgsl"))
}

pub(super) struct Bloom {
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    emissive: Deferred<wgpu::RenderPipeline>,
    down: Deferred<wgpu::RenderPipeline>,
    up: Deferred<wgpu::RenderPipeline>,
    composite: Deferred<wgpu::RenderPipeline>,
    warmed: bool,
    size: (u32, u32),
    levels: Vec<Level>,
    half_uniform: Option<wgpu::Buffer>,
    half_group0: Option<wgpu::BindGroup>,
    /// The upload whose glow the levels hold: drawn from it again, the
    /// glow is the same, and only its composite is drawn.
    kept: Option<Uploaded>,
}

struct Level {
    view: wgpu::TextureView,
    _params: wgpu::Buffer,
    bind: wgpu::BindGroup,
}

impl Bloom {
    pub(super) fn new(
        device: &wgpu::Device,
        paint_module: &wgpu::ShaderModule,
        paint_pl: &wgpu::PipelineLayout,
        target_format: wgpu::TextureFormat,
    ) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui bloom"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ui bloom"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let bloom_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ui bloom"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let bloom_src = source();
        let bloom_module = og_gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("ui bloom"),
                source: wgpu::ShaderSource::Wgsl(bloom_src.as_str().into()),
            },
        );

        let add_hdr = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let add_composite = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };

        let make_emissive = {
            let (device, pl, module) = (device.clone(), paint_pl.clone(), paint_module.clone());
            Deferred::anywhere(move || {
                og_gpu::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("ui paint emissive"),
                        layout: Some(&pl),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs_paint"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some("fs_paint_glow"),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: BLOOM_FORMAT,
                                blend: Some(add_hdr),
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: og_gpu::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };

        let make_bloom = |label: &'static str,
                          entry: &'static str,
                          format: wgpu::TextureFormat,
                          blend: Option<wgpu::BlendState>| {
            let (device, pl, module) = (device.clone(), bloom_pl.clone(), bloom_module.clone());
            Deferred::anywhere(move || {
                og_gpu::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some(label),
                        layout: Some(&pl),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs_bloom"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some(entry),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format,
                                blend,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: og_gpu::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };

        Self {
            layout,
            sampler,
            emissive: make_emissive,
            down: make_bloom("ui bloom down", "fs_bloom_down", BLOOM_FORMAT, None),
            up: make_bloom("ui bloom up", "fs_bloom_up", BLOOM_FORMAT, Some(add_hdr)),
            composite: make_bloom(
                "ui bloom composite",
                "fs_bloom_composite",
                target_format,
                Some(add_composite),
            ),
            warmed: false,
            size: (0, 0),
            levels: Vec::new(),
            half_uniform: None,
            half_group0: None,
            kept: None,
        }
    }

    pub(super) fn warm(&mut self) {
        if !self.warmed {
            self.warmed = true;
            for p in [&self.emissive, &self.down, &self.up, &self.composite] {
                p.start_at(Priority::Background);
            }
        }
    }

    pub(super) fn invalidate_group0(&mut self) {
        self.half_group0 = None;
    }

    fn ensure_targets(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size: (u32, u32)) {
        if self.size == size && self.levels.len() == LEVELS {
            return;
        }
        self.size = size;
        self.kept = None;
        self.levels.clear();
        let mut w = (size.0 / 2).max(2);
        let mut h = (size.1 / 2).max(2);
        for level in 0..LEVELS {
            let tex = og_gpu::target_texture(
                device,
                "ui bloom level",
                w,
                h,
                BLOOM_FORMAT,
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            );
            let view = tex.create_view(&Default::default());
            let params = og_gpu::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("ui bloom params"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            let data: [f32; 4] = [1.0 / w as f32, 1.0 / h as f32, 1.25, level as f32];
            og_gpu::traffic::write_buffer(queue, &params, 0, bytemuck::cast_slice(&data));
            let bind = og_gpu::bind_group(
                device,
                "ui bloom",
                &self.layout,
                &[
                    wgpu::BindingResource::TextureView(&view),
                    wgpu::BindingResource::Sampler(&self.sampler),
                    params.as_entire_binding(),
                ],
            );
            self.levels.push(Level {
                view,
                _params: params,
                bind,
            });
            w = (w / 2).max(1);
            h = (h / 2).max(1);
        }
    }

    /// Renders `glow_runs` into half-res linear HDR, runs the 4-level Kawase
    /// pyramid, and additively composites the soft-knee HDR glow onto `target`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        paint: &PaintRenderer,
        encoder: &mut dyn crate::Passes,
        cx: &GroupCx<'_>,
        target: &wgpu::TextureView,
        full_size: (u32, u32),
        scale: f32,
        fx_results: &[Option<wgpu::BindGroup>],
    ) -> u32 {
        self.warm();
        if self.emissive.ready().is_none()
            || self.down.ready().is_none()
            || self.up.ready().is_none()
            || self.composite.ready().is_none()
            || full_size.0 == 0
            || full_size.1 == 0
            || paint.glow_runs.is_empty()
        {
            return 0;
        }
        self.ensure_targets(cx.device, cx.queue, full_size);
        // A filter group's result is drawn afresh each frame it is not
        // kept; a glow that reads one is drawn again with it.
        let key = paint.uploaded.filter(|_| {
            !paint
                .glow_runs
                .iter()
                .any(|r| matches!(r.bind, PaintBind::Group(_)))
        });
        let kept = key.is_some() && self.kept == key;
        self.kept = None;
        let half_w = (full_size.0 / 2).max(2);
        let half_h = (full_size.1 / 2).max(2);
        if self.half_uniform.is_none() {
            let b = og_gpu::traffic::create_buffer(
                cx.device,
                &wgpu::BufferDescriptor {
                    label: Some("ui bloom half frame"),
                    size: UNIFORM_SIZE,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            og_gpu::traffic::write_buffer(cx.queue, &b, 48, &preblend_table());
            self.half_uniform = Some(b);
            self.half_group0 = None;
        }
        let u_buf = self.half_uniform.as_ref().expect("created above");
        let half_scale = scale * (half_h as f32 / full_size.1 as f32);
        let header: [f32; 12] = [
            half_w as f32,
            half_h as f32,
            half_scale,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            half_w as f32,
            half_h as f32,
            0.0,
            0.0,
        ];
        og_gpu::traffic::write_buffer(cx.queue, u_buf, 0, bytemuck::cast_slice(&header));
        if self.half_group0.is_none() {
            self.half_group0 = Some(paint.group0(cx.device, u_buf));
        }
        let group0 = self.half_group0.as_ref().expect("created above");
        let (Some(emissive), Some(down), Some(up), Some(composite)) = (
            self.emissive.ready(),
            self.down.ready(),
            self.up.ready(),
            self.composite.ready(),
        ) else {
            return 0;
        };

        let mut draws = 0u32;
        // The levels hold this upload's glow already: composite it again.
        if !kept {
            // 1) Rasterize only glowing quads into half-res linear HDR target.
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ui paint emissive"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.levels[0].view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(emissive);
                pass.set_bind_group(0, group0, &[]);
                for r in &paint.glow_runs {
                    let bound = match r.bind {
                        PaintBind::Glyphs(tier, page) => {
                            let Some(p) = paint.glyph_pages[tier as usize].get(page as usize)
                            else {
                                continue;
                            };
                            &p.group
                        }
                        PaintBind::Group(k) => {
                            let Some(g) = fx_results.get(k as usize).and_then(Option::as_ref)
                            else {
                                continue;
                            };
                            g
                        }
                        bind => (cx.group1)(bind),
                    };
                    pass.set_bind_group(1, bound, &[]);
                    pass.draw(0..6, r.first..r.first + r.count);
                    draws += 1;
                }
            }
            // 2) Downsample pyramid (0 -> 1 -> 2 -> 3).
            for i in 0..LEVELS - 1 {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ui bloom down"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.levels[i + 1].view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(down);
                pass.set_bind_group(0, &self.levels[i].bind, &[]);
                pass.draw(0..3, 0..1);
                draws += 1;
            }
            // 3) Additive tent upsample (3 -> 2 -> 1 -> 0).
            for i in (1..LEVELS).rev() {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("ui bloom up"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.levels[i - 1].view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(up);
                pass.set_bind_group(0, &self.levels[i].bind, &[]);
                pass.draw(0..3, 0..1);
                draws += 1;
            }
        }
        self.kept = key;
        // 4) Soft-knee HDR additive composite onto the UI target.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui bloom composite"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(composite);
            pass.set_bind_group(0, &self.levels[0].bind, &[]);
            pass.draw(0..3, 0..1);
            draws += 1;
        }
        draws
    }
}
