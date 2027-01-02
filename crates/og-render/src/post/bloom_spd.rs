//! The bloom chain in compute (`bloom_spd.wgsl`): the fragment chain's
//! filters (bloom_chain.wgsl), a dispatch per level in two compute passes
//! (the prefilter and the downsamples, then the upsamples) in place of a
//! render pass per level.

use super::fsr::{self, B};
use crate::deferred::Deferred;

const WGSL: &str = concat!(
    wgsl_library!("fullscreen.wgsl"),
    wgsl!("bloom_chain.wgsl"),
    wgsl!("glare.wgsl"),
    wgsl!("bloom_spd.wgsl"),
);

const BLOOM_SPD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(crate) fn source() -> String {
    WGSL.to_string()
}

/// Persistent compute bloom pyramids at the current post resolution: the
/// prefiltered half-resolution level 0 (also read by the lens flare) and the
/// downsampled levels `1..levels`, and the upsampled levels. Each level is
/// stored in its own single-mip texture so every downsample dispatch reads
/// level `i - 1` while writing level `i` with the exact 13-tap Jimenez filter
/// without texture usage aliasing.
pub(crate) struct BloomSpd {
    post_size: (u32, u32),
    half_size: (u32, u32),
    active_levels: u32,
    down_levels: Vec<wgpu::TextureView>,
    up_levels: Vec<wgpu::TextureView>,
}

impl BloomSpd {
    pub fn new(device: &wgpu::Device, post_size: (u32, u32)) -> BloomSpd {
        let active_levels = crate::post::bloom_levels(post_size.0, post_size.1).max(1);
        let half_size = ((post_size.0 / 2).max(8), (post_size.1 / 2).max(8));
        let make_level = |label: &str, (w, h): (u32, u32)| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: BLOOM_SPD_FORMAT,
                    usage: wgpu::TextureUsages::STORAGE_BINDING
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
                .create_view(&wgpu::TextureViewDescriptor {
                    label: Some(label),
                    ..Default::default()
                })
        };
        let level_dim = |level: u32| ((half_size.0 >> level).max(1), (half_size.1 >> level).max(1));
        let down_levels = (0..active_levels)
            .map(|i| make_level("bloom spd down", level_dim(i)))
            .collect();
        let up_levels = (0..active_levels)
            .map(|i| make_level("bloom spd up", level_dim(i)))
            .collect();
        BloomSpd {
            post_size,
            half_size,
            active_levels,
            down_levels,
            up_levels,
        }
    }

    pub fn post_size(&self) -> (u32, u32) {
        self.post_size
    }

    pub fn half_size(&self) -> (u32, u32) {
        self.half_size
    }

    /// Prefiltered half-resolution level (read by lens flare before upsampling).
    pub fn prefilter_view(&self) -> &wgpu::TextureView {
        self.down_view(0)
    }

    /// Final upsampled bloom level (read by tonemap).
    pub fn output_view(&self) -> &wgpu::TextureView {
        if self.active_levels <= 1 {
            self.down_view(0)
        } else {
            self.up_view(0)
        }
    }

    fn level_size(&self, level: u32) -> (u32, u32) {
        (
            (self.half_size.0 >> level).max(1),
            (self.half_size.1 >> level).max(1),
        )
    }

    fn down_view(&self, level: u32) -> &wgpu::TextureView {
        &self.down_levels[level as usize]
    }

    fn up_view(&self, level: u32) -> &wgpu::TextureView {
        &self.up_levels[level as usize]
    }
}

pub(crate) struct BloomSpdPass {
    prefilter_layout: wgpu::BindGroupLayout,
    down_layout: wgpu::BindGroupLayout,
    up_layout: wgpu::BindGroupLayout,
    prefilter: Deferred<wgpu::ComputePipeline>,
    down: Deferred<wgpu::ComputePipeline>,
    up: Deferred<wgpu::ComputePipeline>,
}

/// A level's dispatch: its group and its size.
pub(crate) type LevelDispatch = (wgpu::BindGroup, (u32, u32));

impl BloomSpdPass {
    /// Asks for its pipelines; whether they are made.
    pub(crate) fn ahead(&self) -> bool {
        let made = [self.prefilter.ahead(), self.down.ahead(), self.up.ahead()];
        made.iter().all(|&m| m)
    }

    pub fn new(device: &wgpu::Device) -> BloomSpdPass {
        let make_layout = |label: &str, entries: &[(u32, B)]| {
            let list: Vec<_> = entries
                .iter()
                .map(|&(binding, b)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: fsr::binding_type(b),
                    count: None,
                })
                .collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &list,
            })
        };
        let prefilter_layout = make_layout(
            "bloom spd prefilter",
            &[
                (0, B::Uniform),
                (1, B::Sampler),
                (2, B::Tex(true)),
                (3, B::Tex(false)),
                (4, B::Tex(true)),
                (5, B::Storage(BLOOM_SPD_FORMAT)),
                (6, B::Tex(true)),
            ],
        );
        let down_layout = make_layout(
            "bloom spd down",
            &[
                (0, B::Uniform),
                (1, B::Sampler),
                (2, B::Tex(true)),
                (5, B::Storage(BLOOM_SPD_FORMAT)),
            ],
        );
        let up_layout = make_layout(
            "bloom spd up",
            &[
                (0, B::Uniform),
                (1, B::Sampler),
                (2, B::Tex(true)),
                (3, B::Tex(false)),
                (5, B::Storage(BLOOM_SPD_FORMAT)),
            ],
        );
        let module = crate::deferred::module(device, "bloom spd", WGSL.to_string());
        let make_pipe =
            |label: &'static str, layout: &wgpu::BindGroupLayout, entry: &'static str| {
                let (d, layout, module) = (device.clone(), layout.clone(), module.clone());
                Deferred::from_compute_desc_lazy(device, move || {
                    use std::borrow::Cow;
                    let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(label),
                        bind_group_layouts: &[Some(&layout)],
                        immediate_size: 0,
                    });
                    crate::deferred::OwnedComputePipelineDesc {
                        label: Cow::Borrowed(label),
                        layout: Some(pl),
                        module: module.get().clone(),
                        entry_point: Cow::Borrowed(entry),
                        overrides: Vec::new(),
                    }
                })
            };
        let prefilter = make_pipe(
            "bloom spd prefilter",
            &prefilter_layout,
            "cs_bloom_prefilter",
        );
        let down = make_pipe("bloom spd down", &down_layout, "cs_bloom_down");
        let up = make_pipe("bloom spd up", &up_layout, "cs_bloom_up");
        BloomSpdPass {
            prefilter_layout,
            down_layout,
            up_layout,
            prefilter,
            down,
            up,
        }
    }

    /// The prefilter's group: the lit image `source` under the exposure of
    /// `luminance`, its `glare` taken down, with the 2D `glow`, into level 0.
    #[allow(clippy::too_many_arguments)]
    pub fn bind_prefilter(
        &self,
        device: &wgpu::Device,
        post_buffer: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        source: &wgpu::TextureView,
        luminance: &wgpu::TextureView,
        glow: &wgpu::TextureView,
        glare: &wgpu::TextureView,
        spd: &BloomSpd,
    ) -> wgpu::BindGroup {
        crate::volumetric::bind_at(
            device,
            "bloom spd prefilter",
            &self.prefilter_layout,
            &[
                (0, post_buffer.as_entire_binding()),
                (1, wgpu::BindingResource::Sampler(sampler)),
                (2, wgpu::BindingResource::TextureView(source)),
                (3, wgpu::BindingResource::TextureView(luminance)),
                (4, wgpu::BindingResource::TextureView(glow)),
                (5, wgpu::BindingResource::TextureView(spd.down_view(0))),
                (6, wgpu::BindingResource::TextureView(glare)),
            ],
        )
    }

    /// The downsamples' groups, one 13-tap Jimenez dispatch per level `1..active_levels`.
    pub fn bind_downs(
        &self,
        device: &wgpu::Device,
        post_buffer: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        spd: &BloomSpd,
    ) -> Vec<LevelDispatch> {
        (1..spd.active_levels)
            .map(|i| {
                let group = crate::volumetric::bind_at(
                    device,
                    "bloom spd down",
                    &self.down_layout,
                    &[
                        (0, post_buffer.as_entire_binding()),
                        (1, wgpu::BindingResource::Sampler(sampler)),
                        (2, wgpu::BindingResource::TextureView(spd.down_view(i - 1))),
                        (5, wgpu::BindingResource::TextureView(spd.down_view(i))),
                    ],
                );
                (group, spd.level_size(i))
            })
            .collect()
    }

    /// The upsamples' groups, from the smallest level up to level 0.
    pub fn bind_ups(
        &self,
        device: &wgpu::Device,
        post_buffer: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        spd: &BloomSpd,
    ) -> Vec<LevelDispatch> {
        if spd.active_levels <= 1 {
            return Vec::new();
        }
        let last = spd.active_levels - 2;
        (0..=last)
            .rev()
            .map(|i| {
                let lower = if i == last {
                    spd.down_view(i + 1)
                } else {
                    spd.up_view(i + 1)
                };
                let group = crate::volumetric::bind_at(
                    device,
                    "bloom spd up",
                    &self.up_layout,
                    &[
                        (0, post_buffer.as_entire_binding()),
                        (1, wgpu::BindingResource::Sampler(sampler)),
                        (2, wgpu::BindingResource::TextureView(lower)),
                        (3, wgpu::BindingResource::TextureView(spd.down_view(i))),
                        (5, wgpu::BindingResource::TextureView(spd.up_view(i))),
                    ],
                );
                (group, spd.level_size(i))
            })
            .collect()
    }

    /// The prefilter into level 0, then each downsample, in one compute pass.
    pub fn encode_down(
        &self,
        encoder: &mut crate::Encoder,
        prefilter: &wgpu::BindGroup,
        downs: &[LevelDispatch],
        spd: &BloomSpd,
    ) -> u32 {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("bloom spd"),
            timestamp_writes: None,
        });
        let (hw, hh) = spd.half_size();
        pass.set_pipeline(self.prefilter.wait());
        pass.set_bind_group(0, prefilter, &[]);
        pass.dispatch_workgroups(hw.div_ceil(8), hh.div_ceil(8), 1);
        if !downs.is_empty() {
            dispatch(&mut pass, self.down.wait(), downs);
        }
        1 + downs.len() as u32
    }

    pub fn encode_up(&self, encoder: &mut crate::Encoder, ups: &[LevelDispatch]) -> u32 {
        if ups.is_empty() {
            return 0;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("bloom spd up"),
            timestamp_writes: None,
        });
        dispatch(&mut pass, self.up.wait(), ups);
        ups.len() as u32
    }
}

/// One dispatch of `pipeline` per level of `levels`, in order.
fn dispatch(
    pass: &mut wgpu::ComputePass,
    pipeline: &wgpu::ComputePipeline,
    levels: &[LevelDispatch],
) {
    pass.set_pipeline(pipeline);
    for (group, (w, h)) in levels {
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
    }
}
