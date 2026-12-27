//! Half-resolution soft particle depth downsample and depth-aware bilateral
//! upsample (`shaders/fx_upsample.wgsl`).
//!
//! Large soft-depth billboard clouds/smoke/fireballs draw into a half-res HDR
//! target (`fx.half`, premultiplied radiance in `.rgb` and remaining background
//! transmittance in `.a`) against a 2x2 max/min linear depth target
//! (`fx.half_depth`), cutting overdraw fillrate 4x while preserving crisp depth
//! silhouettes on composite onto the full-resolution HDR target.

use crate::deferred::{Deferred, Sampled};
use crate::particles::blend::{KEEP_ALPHA, TONE_SHARE};
use std::sync::Mutex;

pub(crate) const FX_UPSAMPLE_WGSL: &str = wgsl_library!("fx_upsample.wgsl");

/// Premultiplied radiance + transmittance composite (`C + hdr * T`).
const COMPOSITE_BLEND: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::SrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: KEEP_ALPHA,
};

type DownsampleKey = wgpu::TextureView;
type UpsampleKey = (wgpu::TextureView, wgpu::TextureView, wgpu::TextureView);

pub(crate) struct HalfResFx {
    downsample_layout: wgpu::BindGroupLayout,
    upsample_layout: wgpu::BindGroupLayout,
    downsample: Deferred<wgpu::RenderPipeline>,
    pub(crate) upsample: Sampled<wgpu::RenderPipeline>,
    /// The composite with the reactive target beside the HDR one.
    upsample_marked: Deferred<wgpu::RenderPipeline>,
    /// The composite's tone-mapped share ([`TONE_SHARE`]).
    share: Sampled<wgpu::RenderPipeline>,
    /// Their mark in the reactive target (post/reactive.rs).
    reactive: Deferred<wgpu::RenderPipeline>,
    downsample_cache: Mutex<Option<(DownsampleKey, wgpu::BindGroup)>>,
    upsample_cache: Mutex<Option<(UpsampleKey, wgpu::BindGroup)>>,
}

fn unfilterable_2d(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

impl HalfResFx {
    pub(crate) fn new(device: &wgpu::Device, samples: u32) -> Self {
        let module = crate::deferred::module(device, "fx upsample", FX_UPSAMPLE_WGSL.to_string());
        let downsample_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fx half depth downsample"),
            entries: &[unfilterable_2d(0)],
        });
        let upsample_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fx half bilateral upsample"),
            entries: &[unfilterable_2d(0), unfilterable_2d(1), unfilterable_2d(2)],
        });
        let downsample = {
            let (device, layout, module) =
                (device.clone(), downsample_layout.clone(), module.clone());
            Deferred::anywhere(move || {
                let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("fx half depth downsample"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                });
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("fx half depth downsample"),
                        layout: Some(&pl),
                        vertex: wgpu::VertexState {
                            module: module.get(),
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: None,
                        multisample: wgpu::MultisampleState::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: module.get(),
                            entry_point: Some("fs_downsample"),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: crate::post::LINDEPTH_FORMAT,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        let upsample_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("fx half bilateral upsample"),
            bind_group_layouts: &[Some(&upsample_layout)],
            immediate_size: 0,
        });
        let composite = |label: &'static str, fs: &'static str, blend: wgpu::BlendState| {
            let (device, pl, module) = (device.clone(), upsample_pl.clone(), module.clone());
            move |samples| {
                crate::hdr_pipeline(
                    &device,
                    crate::HdrPipeline {
                        alpha_to_coverage: false,
                        label,
                        layout: &pl,
                        module: module.get(),
                        vs: "vs",
                        fs,
                        buffers: &[],
                        cull: None,
                        depth_write: false,
                        depth_compare: wgpu::CompareFunction::Always,
                        blend: Some(blend),
                        samples,
                    },
                )
            }
        };
        let share = Sampled::anywhere(samples, composite("fx half share", "fs_share", TONE_SHARE));
        let upsample = {
            let make = composite("fx half bilateral upsample", "fs_upsample", COMPOSITE_BLEND);
            let marked = make.clone();
            (
                Sampled::anywhere(samples, make),
                // Its twin with the reactive target, writing the coverage
                // and the light the effects leave (post/reactive.rs).
                Deferred::anywhere(move || {
                    use crate::post::reactive::{MARKED, MARKS_ALL};
                    marked(1 | MARKED | MARKS_ALL)
                }),
            )
        };
        let (upsample, upsample_marked) = upsample;
        let reactive = {
            let (device, pl, module) = (device.clone(), upsample_pl.clone(), module.clone());
            Deferred::anywhere(move || {
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("fx half reactive"),
                        layout: Some(&pl),
                        vertex: wgpu::VertexState {
                            module: module.get(),
                            entry_point: Some("vs"),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: Some(crate::post::reactive::depth(
                            wgpu::CompareFunction::Always,
                        )),
                        multisample: wgpu::MultisampleState::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: module.get(),
                            entry_point: Some("fs_reactive"),
                            compilation_options: Default::default(),
                            targets: &crate::post::reactive::target(),
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        HalfResFx {
            downsample_layout,
            upsample_layout,
            downsample,
            upsample,
            upsample_marked,
            share,
            reactive,
            downsample_cache: Mutex::new(None),
            upsample_cache: Mutex::new(None),
        }
    }

    pub(crate) fn start(&self) {
        crate::deferred::Start::start(&self.downsample);
        crate::deferred::Start::start(&self.upsample);
        crate::deferred::Start::start(&self.upsample_marked);
        crate::deferred::Start::start(&self.reactive);
    }

    /// Asks for the share's pipelines (`marked`: the twin beside the
    /// reactive target too), for a scene part of which keeps its authored
    /// colour.
    pub(crate) fn start_share(&self, marked: bool) {
        crate::deferred::Start::start(self.share.cell());
        if marked {
            crate::deferred::Start::start(self.share.extra());
        }
    }

    pub(crate) fn set_samples(&self, samples: u32) {
        self.upsample.set_samples(samples);
        self.share.set_samples(samples);
    }

    fn upsample_group(
        &self,
        device: &wgpu::Device,
        full_depth: &wgpu::TextureView,
        fx_half: &wgpu::TextureView,
        half_depth: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let key = (full_depth.clone(), fx_half.clone(), half_depth.clone());
        let mut cache = self.upsample_cache.lock().expect("fx half upsample");
        if let Some((k, g)) = &*cache
            && *k == key
        {
            g.clone()
        } else {
            let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("fx half bilateral upsample"),
                layout: &self.upsample_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(full_depth),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(fx_half),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(half_depth),
                    },
                ],
            });
            *cache = Some((key, g.clone()));
            g
        }
    }

    /// Downsamples full-resolution `full_depth` (`lindepth`) into half-res
    /// `half_depth` (`fx.half_depth`, storing `(max_d, min_d)`).
    pub(crate) fn encode_downsample(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        full_depth: &wgpu::TextureView,
        half_depth: &wgpu::TextureView,
    ) -> u32 {
        let Some(pipeline) = self.downsample.get() else {
            return 0;
        };
        let group = {
            let mut cache = self.downsample_cache.lock().expect("fx half downsample");
            if let Some((k, g)) = &*cache
                && *k == *full_depth
            {
                g.clone()
            } else {
                let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("fx half depth downsample"),
                    layout: &self.downsample_layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(full_depth),
                    }],
                });
                *cache = Some((full_depth.clone(), g.clone()));
                g
            }
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("fx half depth"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: half_depth,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    // SAFETY: Fullscreen triangle overwrites every pixel of the half-res depth target.
                    load: wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        1
    }

    /// Composites half-res `fx_half` onto the active HDR render pass using
    /// depth-aware bilateral weights against `full_depth` and `half_depth`;
    /// `marked`: a pass with the reactive target, which it marks.
    pub(crate) fn composite(
        &self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass<'_>,
        full_depth: &wgpu::TextureView,
        fx_half: &wgpu::TextureView,
        half_depth: &wgpu::TextureView,
        marked: bool,
    ) -> u32 {
        let Some(pipeline) = (if marked {
            self.upsample_marked.get()
        } else {
            self.upsample.get()
        }) else {
            return 0;
        };
        let group = self.upsample_group(device, full_depth, fx_half, half_depth);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        1
    }

    /// Right after [`HalfResFx::composite`], with its group: the effects'
    /// tone-mapped share, over a scene part of which keeps its authored
    /// colour.
    pub(crate) fn draw_share(&self, pass: &mut wgpu::RenderPass<'_>, marked: bool) -> u32 {
        let Some(pipeline) = crate::post::reactive::pick(&self.share, marked) else {
            return 0;
        };
        pass.set_pipeline(pipeline);
        pass.draw(0..3, 0..1);
        1
    }

    /// Marks the half-resolution effects in the open reactive pass
    /// (post/reactive.rs) from `fx_half`, upsampled as the composite does;
    /// its group 0 is left as this.
    pub(crate) fn draw_reactive(
        &self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass<'_>,
        full_depth: &wgpu::TextureView,
        fx_half: &wgpu::TextureView,
        half_depth: &wgpu::TextureView,
    ) -> u32 {
        let Some(pipeline) = self.reactive.get() else {
            return 0;
        };
        let group = self.upsample_group(device, full_depth, fx_half, half_depth);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
        1
    }
}
