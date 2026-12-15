//! Mip chains for uploaded textures, generated with render passes.

use crate::deferred::Deferred;
use std::collections::HashMap;

pub(crate) struct MipGenerator {
    shader: wgpu::ShaderModule,
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    sampler: wgpu::Sampler,
    /// One a format ([`MipGenerator::prepare`]), those of the uploaded
    /// textures started on the compile workers with the renderer
    /// ([`UPLOAD_FORMATS`]).
    pipelines: HashMap<wgpu::TextureFormat, Deferred<wgpu::RenderPipeline>>,
}

/// The formats of the textures the renderer uploads with generated levels
/// (`upload_texture`): natively their pipelines start compiling when the
/// renderer is made, so a scene's first sync does not stop to make one
/// (about 60 ms on Metal, before any of the first frame's compiles began).
const UPLOAD_FORMATS: [wgpu::TextureFormat; 2] = [
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Rgba8Unorm,
];

/// The number of levels down to 1x1.
pub(crate) fn mip_count(width: u32, height: u32) -> u32 {
    32 - width.max(height).max(1).leading_zeros()
}

/// A view of level `level` of `texture` alone: what a pass that fills one
/// level of a chain draws into or stores to, and what the pass after it
/// reads.
pub(crate) fn level_view(texture: &wgpu::Texture, label: &str, level: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        label: Some(label),
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

/// [`level_view`] of every level of `texture`, from 0.
pub(crate) fn level_views(texture: &wgpu::Texture, label: &str) -> Vec<wgpu::TextureView> {
    (0..texture.mip_level_count())
        .map(|level| level_view(texture, label, level))
        .collect()
}

impl MipGenerator {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let shader = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("mipmap"),
                source: wgpu::ShaderSource::Wgsl(MIPMAP_WGSL.into()),
            },
        );
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mipmap"),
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
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mipmap"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("mipmap"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mut mips = MipGenerator {
            shader,
            layout,
            pipeline_layout,
            sampler,
            pipelines: HashMap::new(),
        };
        if !cfg!(target_arch = "wasm32") {
            for format in UPLOAD_FORMATS {
                mips.prepare(device, format);
                crate::deferred::Start::start(&mips.pipelines[&format]);
            }
        }
        mips
    }

    /// Records passes filling levels 1.. of `texture` from level 0.
    pub(crate) fn generate(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        texture: &wgpu::Texture,
    ) {
        self.prepare(device, texture.format());
        self.record(device, encoder, texture);
    }

    /// Asks for the pipeline for `format` ([`MipGenerator::record`] needs
    /// it): made when a chain of the format is first recorded, and waited
    /// for there if it was started.
    pub(crate) fn prepare(&mut self, device: &wgpu::Device, format: wgpu::TextureFormat) {
        if self.pipelines.contains_key(&format) {
            return;
        }
        let (device, layout, shader) = (
            device.clone(),
            self.pipeline_layout.clone(),
            self.shader.clone(),
        );
        self.pipelines.insert(
            format,
            Deferred::anywhere(move || pipeline(&device, &layout, &shader, format)),
        );
    }

    /// [`MipGenerator::generate`] for a format made with [`MipGenerator::prepare`].
    pub(crate) fn record(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        texture: &wgpu::Texture,
    ) {
        self.record_chain(encoder, &self.chain(device, texture));
    }

    /// The views and bind groups that fill `texture`'s levels: made once
    /// for a texture whose levels are filled every frame
    /// ([`MipGenerator::record_chain`]). Making them each frame was 20
    /// views and 10 bind groups a frame for a 1280 x 720 copy, and a view
    /// of a texture the GPU is still reading waited for it on lavapipe.
    pub(crate) fn chain(&self, device: &wgpu::Device, texture: &wgpu::Texture) -> MipChain {
        let levels = level_views(texture, "mip");
        let groups = levels
            .iter()
            .take(levels.len().saturating_sub(1))
            .map(|source| self.group(device, source, &self.sampler))
            .collect();
        MipChain {
            format: texture.format(),
            levels,
            groups,
        }
    }

    fn group(
        &self,
        device: &wgpu::Device,
        source: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mipmap"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    /// Records passes filling levels 1.. of `chain`'s texture from level 0.
    pub(crate) fn record_chain(&self, encoder: &mut crate::Encoder, chain: &MipChain) {
        let pipeline = self.pipelines[&chain.format].wait();
        for (target, bind_group) in chain.levels.iter().skip(1).zip(&chain.groups) {
            draw_level(encoder, pipeline, target, bind_group, 0..3);
        }
    }

    /// Resample a data map into the first level and box-filter the rest.
    /// Alpha is data too (height or cell id), never a weight for RGB.
    pub(crate) fn record_data(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        source: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        levels: &[wgpu::TextureView],
    ) {
        let format = levels[0].texture().format();
        self.prepare(device, format);
        let pipeline = self.pipelines[&format].wait();
        for (input, target) in std::iter::once(source).chain(levels).zip(levels) {
            let group = self.group(device, input, sampler);
            draw_level(encoder, pipeline, target, &group, 3..6);
        }
    }
}

fn draw_level(
    encoder: &mut crate::Encoder,
    pipeline: &wgpu::RenderPipeline,
    target: &wgpu::TextureView,
    bind_group: &wgpu::BindGroup,
    vertices: std::ops::Range<u32>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("mipmap"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                // SAFETY: Fullscreen triangle overwrites every pixel of this mip level.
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
    pass.set_bind_group(0, bind_group, &[]);
    pass.draw(vertices, 0..1);
}

/// A texture's levels as views, and the bind group that reads each level
/// but the last ([`MipGenerator::chain`]).
pub(crate) struct MipChain {
    format: wgpu::TextureFormat,
    levels: Vec<wgpu::TextureView>,
    groups: Vec<wgpu::BindGroup>,
}

/// The mip generator's pipeline into a target of `format`.
fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    crate::traffic::create_render_pipeline(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some("mipmap"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module: shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::of(device).as_ref(),
        },
    )
}

/// The mip generator's module (`crate::shaders` validates it).
pub(crate) const MIPMAP_WGSL: &str = wgsl_library!("mipmap.wgsl");
