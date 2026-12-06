//! Compute 256-bin luminance histogram auto-exposure (`exposure_hist.wgsl`)
//! with piggybacked 20-byte `GpuTelemetryHeader` readback (`Seam 5`).
//!
//! In `publish` builds the telemetry staging buffer and readback path are
//! completely compiled out (zero binary or memory overhead).

use super::fsr::{self, B};
use crate::deferred::Deferred;
#[cfg(not(feature = "publish"))]
use std::sync::{Arc, Mutex};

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

#[cfg(not(feature = "publish"))]
#[derive(Default)]
struct TelemetryState {
    requested: bool,
    copied: bool,
    mapping: bool,
    mapped_ok: bool,
    size: (u32, u32),
    latest: Option<Vec<u8>>,
}

#[cfg(not(feature = "publish"))]
struct TelemetryReadback {
    staging: wgpu::Buffer,
    state: Arc<Mutex<TelemetryState>>,
}

#[cfg(not(feature = "publish"))]
impl TelemetryReadback {
    fn new(device: &wgpu::Device) -> Self {
        let staging = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("exposure telemetry readback"),
                size: og_render_data::TELEMETRY_BUFFER_BYTES as u64,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        Self {
            staging,
            state: Arc::new(Mutex::new(TelemetryState::default())),
        }
    }

    fn request(&self) {
        if let Ok(mut s) = self.state.lock() {
            s.requested = true;
        }
    }

    fn is_requested(&self) -> bool {
        self.state.lock().is_ok_and(|s| s.requested)
    }

    fn take_copy_trigger(&self, size: (u32, u32)) -> bool {
        let Ok(mut s) = self.state.lock() else {
            return false;
        };
        if s.requested && !s.copied && !s.mapping {
            s.requested = false;
            s.copied = true;
            s.size = size;
            true
        } else {
            false
        }
    }

    fn after_submit(&self) {
        let should_map = {
            let Ok(mut s) = self.state.lock() else {
                return;
            };
            if s.copied && !s.mapping {
                s.copied = false;
                s.mapping = true;
                s.mapped_ok = false;
                true
            } else {
                false
            }
        };
        if !should_map {
            return;
        }
        let state = self.state.clone();
        crate::traffic::map_async(&self.staging.slice(..), wgpu::MapMode::Read, move |res| {
            if let Ok(mut s) = state.lock() {
                s.mapped_ok = res.is_ok();
            }
        });
    }

    fn drain_mapped(&self, exposure_ev100: f32) -> Option<og_render_data::FrameTelemetry> {
        let (ready, size) = {
            let s = self.state.lock().ok()?;
            if s.mapping && s.mapped_ok {
                (true, s.size)
            } else {
                (false, s.size)
            }
        };
        if ready {
            if let Ok(view) = self.staging.slice(..).get_mapped_range() {
                let bytes = view.to_vec();
                drop(view);
                self.staging.unmap();
                if let Ok(mut s) = self.state.lock() {
                    s.mapping = false;
                    s.mapped_ok = false;
                    s.latest = Some(bytes);
                }
            } else {
                self.staging.unmap();
                if let Ok(mut s) = self.state.lock() {
                    s.mapping = false;
                    s.mapped_ok = false;
                }
            }
        }
        let s = self.state.lock().ok()?;
        let bytes = s.latest.as_deref()?;
        og_render_data::FrameTelemetry::from_gpu_bytes(bytes, size.0, size.1, exposure_ev100)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn finish(
        &self,
        device: &wgpu::Device,
        exposure_ev100: f32,
    ) -> Option<og_render_data::FrameTelemetry> {
        let in_flight = self.state.lock().is_ok_and(|s| s.mapping && !s.mapped_ok);
        if in_flight {
            let _ = crate::traffic::poll(device, wgpu::PollType::wait_indefinitely());
        }
        self.drain_mapped(exposure_ev100)
    }
}

pub(crate) struct ExposureHistPass {
    layout: wgpu::BindGroupLayout,
    histogram: Deferred<wgpu::ComputePipeline>,
    average: Deferred<wgpu::ComputePipeline>,
    params: wgpu::Buffer,
    bins: wgpu::Buffer,
    subgroup: bool,
    #[cfg(not(feature = "publish"))]
    telemetry: TelemetryReadback,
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
        // Zero-initialized 20B GpuTelemetryHeader + 256 x u32 atomic histogram (1,044 B);
        // `cs_average` zeros all 261 words back to 0 at the end of every frame.
        #[cfg(not(feature = "publish"))]
        let bins_usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC;
        #[cfg(feature = "publish")]
        let bins_usage = wgpu::BufferUsages::STORAGE;
        let bins = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("exposure hist bins"),
                size: og_render_data::TELEMETRY_BUFFER_BYTES as u64,
                usage: bins_usage,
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
            #[cfg(not(feature = "publish"))]
            telemetry: TelemetryReadback::new(device),
        }
    }

    /// Requests a one-shot 1,044-byte GPU telemetry readback on the next metered frame.
    #[cfg(not(feature = "publish"))]
    pub fn request_telemetry(&self) {
        self.telemetry.request();
    }

    /// Whether a telemetry readback has been requested for the upcoming frame.
    #[cfg(not(feature = "publish"))]
    pub fn telemetry_requested(&self) -> bool {
        self.telemetry.is_requested()
    }

    /// Starts async map on the telemetry staging buffer if copied during this frame.
    #[cfg(not(feature = "publish"))]
    pub fn after_submit(&self) {
        self.telemetry.after_submit();
    }

    /// Polls (non-blocking) for the most recent completed telemetry snapshot.
    #[cfg(not(feature = "publish"))]
    #[allow(dead_code)]
    pub fn poll_telemetry(&self, exposure_ev100: f32) -> Option<og_render_data::FrameTelemetry> {
        self.telemetry.drain_mapped(exposure_ev100)
    }

    /// Waits for any in-flight telemetry map on native and decodes [`FrameTelemetry`].
    #[cfg(all(not(feature = "publish"), not(target_arch = "wasm32")))]
    pub fn finish_telemetry(
        &self,
        device: &wgpu::Device,
        exposure_ev100: f32,
    ) -> Option<og_render_data::FrameTelemetry> {
        self.telemetry.finish(device, exposure_ev100)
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
        let tile_y = if self.subgroup { 32 } else { 16 };
        #[cfg(not(feature = "publish"))]
        let copy_telemetry = self.telemetry.take_copy_trigger(size);
        #[cfg(feature = "publish")]
        let copy_telemetry = false;

        if copy_telemetry {
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("meter histogram"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(self.histogram.wait());
                pass.set_bind_group(0, group, &[]);
                pass.dispatch_workgroups(size.0.div_ceil(32), size.1.div_ceil(tile_y), 1);
            }
            #[cfg(not(feature = "publish"))]
            encoder.copy_buffer_to_buffer(
                &self.bins,
                0,
                &self.telemetry.staging,
                0,
                og_render_data::TELEMETRY_BUFFER_BYTES as u64,
            );
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("meter average"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(self.average.wait());
                pass.set_bind_group(0, group, &[]);
                pass.dispatch_workgroups(1, 1, 1);
            }
        } else {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("meter histogram"),
                timestamp_writes: None,
            });
            pass.set_pipeline(self.histogram.wait());
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(size.0.div_ceil(32), size.1.div_ceil(tile_y), 1);
            pass.set_pipeline(self.average.wait());
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(1, 1, 1);
        }
        2
    }
}
