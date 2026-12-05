//! Compute 256-bin luminance histogram auto-exposure
//! (`exposure_hist.wgsl`): in place of the fragment meter and its
//! reductions, one compute pass (the histogram and its mean over the
//! window, exposure_meter.wgsl, as the fragment meter takes it). Its
//! parameters ([`ExposureHistPass::params`]) are the fragment meter's too.

use super::fsr::{self, B};
use crate::deferred::Deferred;

pub(super) fn raster_pipeline(
    device: &wgpu::Device,
    module: &(impl super::AsModule + Clone + crate::deferred::Anywhere + 'static),
    layout: &wgpu::PipelineLayout,
) -> Deferred<wgpu::RenderPipeline> {
    let (device, module, layout) = (device.clone(), module.clone(), layout.clone());
    Deferred::anywhere(move || {
        let add = wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        };
        crate::traffic::create_render_pipeline(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("meter votes"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: module.module(),
                    entry_point: Some("vs_vote"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::PointList,
                    ..Default::default()
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                fragment: Some(wgpu::FragmentState {
                    module: module.module(),
                    entry_point: Some("fs_vote"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: super::HDR_FORMAT,
                        blend: Some(wgpu::BlendState {
                            color: add,
                            alpha: add,
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                cache: crate::pipeline_cache::of(&device).as_ref(),
            },
        )
    })
}

const WGSL: &str = wgsl_library!("exposure_meter.wgsl", "exposure_hist.wgsl");

/// The same 1x1 log luminance as the raster meter, in a format valid for
/// write-only storage even on WebGPU Compat.
pub(crate) const HIST_METER_FORMAT: wgpu::TextureFormat = super::HDR_FORMAT;

pub(crate) fn source() -> String {
    format!("const TILE_Y = 8u;\n{WGSL}")
}

pub(crate) fn source_sg() -> String {
    format!(
        "{}{WGSL}{}",
        crate::cull_gpu::SUBGROUP_HEADER,
        wgsl!("exposure_hist_sg.wgsl")
    )
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct HistParams {
    flags: [f32; 4],
    /// x, y: the window's low and high fractions, z: the centre weight
    /// ([`crate::ExposureMeter`]).
    window: [f32; 4],
}

pub(crate) struct ExposureHistPass {
    layout: wgpu::BindGroupLayout,
    histogram: Deferred<wgpu::ComputePipeline>,
    average: Deferred<wgpu::ComputePipeline>,
    params: wgpu::Buffer,
    bins: wgpu::Buffer,
    subgroup: bool,
}

impl ExposureHistPass {
    pub fn new(device: &wgpu::Device) -> ExposureHistPass {
        let subgroup = crate::cull_gpu::supports_subgroup_256(device);
        let bindings = [
            B::Uniform,
            B::Tex(false),
            B::Rw,
            B::Storage(HIST_METER_FORMAT),
        ];
        let entries: Vec<_> = bindings
            .iter()
            .enumerate()
            .map(|(i, &b)| wgpu::BindGroupLayoutEntry {
                binding: i as u32,
                visibility: wgpu::ShaderStages::COMPUTE,
                ty: fsr::binding_type(b),
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("exposure histogram"),
            entries: &entries,
        });
        let wgsl = if subgroup { source_sg() } else { source() };
        let module = crate::deferred::module(device, "exposure histogram", wgsl);
        let make = |label: &'static str, entry: &'static str| {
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
        let params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("exposure hist params"),
                size: std::mem::size_of::<HistParams>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        // Zero-initialized 256 x u32 atomic histogram; `cs_average` zeros it
        // back to 0 at the end of every frame via `atomicExchange`.
        let bins = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("exposure hist bins"),
                size: 256 * 4,
                usage: wgpu::BufferUsages::STORAGE,
                mapped_at_creation: false,
            },
        );
        let histogram = make("exposure histogram", "cs_histogram");
        let average = make(
            "exposure average",
            if subgroup {
                "cs_average_sg"
            } else {
                "cs_average"
            },
        );
        ExposureHistPass {
            layout,
            histogram,
            average,
            params,
            bins,
            subgroup,
        }
    }

    /// The meters' parameters: whether the lit image's alpha is its
    /// tone-mapped fraction, and `meter`'s window and centre weight.
    pub fn write_params(
        &self,
        queue: &wgpu::Queue,
        untonemapped: bool,
        meter: crate::ExposureMeter,
    ) {
        let (low, high) = meter.window();
        let u = HistParams {
            flags: [f32::from(u8::from(untonemapped)), 0.0, 0.0, 0.0],
            window: [low, high, meter.centre.clamp(0.0, 1.0), 0.0],
        };
        crate::traffic::write_buffer(queue, &self.params, 0, bytemuck::bytes_of(&u));
    }

    /// The meters' parameters (`HistParams`, luminance.wgsl `MeterParams`).
    pub fn params(&self) -> &wgpu::Buffer {
        &self.params
    }

    pub fn bind(
        &self,
        device: &wgpu::Device,
        source: &wgpu::TextureView,
        metered_out: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("exposure histogram"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(source),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.bins.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(metered_out),
                },
            ],
        })
    }

    pub fn encode(
        &self,
        encoder: &mut crate::Encoder,
        group: &wgpu::BindGroup,
        size: (u32, u32),
    ) -> u32 {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("meter histogram"),
            timestamp_writes: None,
        });
        let tile_y = if self.subgroup { 32 } else { 16 };
        pass.set_pipeline(self.histogram.wait());
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(size.0.div_ceil(32), size.1.div_ceil(tile_y), 1);
        pass.set_pipeline(self.average.wait());
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        2
    }
}
