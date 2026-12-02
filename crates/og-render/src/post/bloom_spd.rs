//! The bloom chain in compute (`bloom_spd.wgsl`): the fragment chain's
//! filters (bloom_chain.wgsl), a dispatch per level in two compute passes
//! (the prefilter and the downsamples, then the upsamples) in place of a
//! render pass per level.

use super::fsr::{self, B};
use crate::deferred::Deferred;

const WGSL: &str = concat!(
    wgsl_library!("fullscreen.wgsl"),
    wgsl!("bloom_chain.wgsl"),
    wgsl!("bloom_spd.wgsl"),
);

const BLOOM_SPD_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

pub(crate) const BLOOM_DOWN_TARGET: &str = "bloom-down";
pub(crate) const BLOOM_UP_TARGET: &str = "bloom-up";

pub(crate) fn source() -> String {
    WGSL.to_string()
}

/// Persistent compute bloom pyramids at the current post resolution: the
/// prefiltered half-resolution level 0 (also read by the lens flare) and the
/// downsampled levels `1..levels`, and the upsampled levels. Each pyramid
/// keeps its even levels in one texture and its odd ones in another, so a
/// dispatch never reads one mip of a texture while it writes another.
pub(crate) struct BloomSpd {
    post_size: (u32, u32),
    half_size: (u32, u32),
    active_levels: u32,
    down_even_levels: Vec<wgpu::TextureView>,
    down_odd_levels: Vec<wgpu::TextureView>,
    up_even_levels: Vec<wgpu::TextureView>,
    up_odd_levels: Vec<wgpu::TextureView>,
}

impl BloomSpd {
    pub fn new(device: &wgpu::Device, post_size: (u32, u32)) -> BloomSpd {
        let active_levels = crate::post::bloom_levels(post_size.0, post_size.1);
        let half_size = ((post_size.0 / 2).max(8), (post_size.1 / 2).max(8));
        let mips = active_levels.max(1);
        let make_tex = |label: &str, (w, h): (u32, u32), mips: u32| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: BLOOM_SPD_FORMAT,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        // An odd level's texture: its mip k is level k + 1, the size
        // `level_size` gives it.
        let odd_size = ((half_size.0 / 2).max(1), (half_size.1 / 2).max(1));
        let odd_mips = (mips - 1).max(1);
        let levels =
            |label: &str, size, mips| crate::mips::level_views(&make_tex(label, size, mips), label);
        BloomSpd {
            post_size,
            half_size,
            active_levels,
            down_even_levels: levels("bloom spd down even", half_size, mips),
            down_odd_levels: levels("bloom spd down odd", odd_size, odd_mips),
            up_even_levels: levels("bloom spd up even", half_size, mips),
            up_odd_levels: levels("bloom spd up odd", odd_size, odd_mips),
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
        if level.is_multiple_of(2) {
            &self.down_even_levels[level as usize]
        } else {
            &self.down_odd_levels[(level - 1) as usize]
        }
    }

    fn up_view(&self, level: u32) -> &wgpu::TextureView {
        if level.is_multiple_of(2) {
            &self.up_even_levels[level as usize]
        } else {
            &self.up_odd_levels[(level - 1) as usize]
        }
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
                let (device, layout, module) = (device.clone(), layout.clone(), module.clone());
                Deferred::new(move || {
                    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(label),
                        bind_group_layouts: &[Some(&layout)],
                        immediate_size: 0,
                    });
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some(label),
                            layout: Some(&pl),
                            module: module.get(),
                            entry_point: Some(entry),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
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
    /// `luminance`, with the 2D `glow`, into level 0.
    #[allow(clippy::too_many_arguments)]
    pub fn bind_prefilter(
        &self,
        device: &wgpu::Device,
        post_buffer: &wgpu::Buffer,
        sampler: &wgpu::Sampler,
        source: &wgpu::TextureView,
        luminance: &wgpu::TextureView,
        glow: &wgpu::TextureView,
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
            ],
        )
    }

    /// The downsamples' groups, level 1 from level 0 onwards.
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
        dispatch(&mut pass, self.down.wait(), downs);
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
