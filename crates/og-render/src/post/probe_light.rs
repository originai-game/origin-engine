//! The irradiance field gathered on the screen (probe_light.wgsl), the
//! `probe-light` compute pass between the prepass and the main pass: one
//! gather for each side of the surface every second pixel, into layers two
//! and three of the AO's array ([`LAYERS`]), which the lit passes already
//! bind. An opaque fragment takes the harmonics of the texels on its own
//! surface (screen_ao.wgsl `screen_probes`) and gathers the field itself
//! where none is; blended surfaces, views, reflections and probe faces
//! always gather.
//!
//! Cost: two gathers for every four pixels, however many fragments and
//! sides the lit passes shade there.

use super::fsr::{self, B};
use crate::deferred::Deferred;

/// The AO array's layers with this pass (two without).
pub(crate) const LAYERS: u32 = 4;

/// The module's source, for validation and pipeline creation.
pub(crate) fn source() -> String {
    wgsl_library!(
        "fxpost_uniform.wgsl",
        "line_geometry.wgsl",
        "gi_common.wgsl",
        "gi_sample.wgsl",
        "probe_light.wgsl"
    )
    .to_string()
}

pub(crate) struct ProbeLightPass {
    layout: wgpu::BindGroupLayout,
    pipeline: Deferred<wgpu::ComputePipeline>,
}

/// What the pass reads: the prepass's view depth and gbuffer, the field's
/// buffer and moments and the sampler they are read with.
pub(crate) struct ProbeLightInputs<'a> {
    pub fx: &'a wgpu::Buffer,
    pub depth: &'a wgpu::TextureView,
    pub gbuffer: &'a wgpu::TextureView,
    pub field: (&'a wgpu::Buffer, &'a wgpu::TextureView),
    pub sampler: &'a wgpu::Sampler,
    pub out: [&'a wgpu::TextureView; 2],
}

/// The frame's bind group and its dispatch.
pub(crate) struct ProbeLightBind {
    group: wgpu::BindGroup,
    groups: (u32, u32),
}

impl ProbeLightPass {
    pub fn new(device: &wgpu::Device) -> ProbeLightPass {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let out = || fsr::binding_type(B::Storage(crate::ssgi::GI_FORMAT));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("probe light"),
            entries: &[
                entry(0, fsr::binding_type(B::Uniform)),
                entry(1, fsr::binding_type(B::Tex(false))),
                entry(2, fsr::binding_type(B::Tex(false))),
                entry(3, fsr::binding_type(B::Ro)),
                entry(
                    4,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(5, fsr::binding_type(B::Sampler)),
                entry(6, out()),
                entry(7, out()),
            ],
        });
        let module = crate::deferred::module(device, "probe light", source());
        let (d, l) = (device.clone(), layout.clone());
        let pipeline = Deferred::from_compute_desc_lazy(device, move || {
            use std::borrow::Cow;
            crate::deferred::OwnedComputePipelineDesc {
                label: Cow::Borrowed("probe light"),
                layout: Some(d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("probe light"),
                    bind_group_layouts: &[Some(&l)],
                    immediate_size: 0,
                })),
                module: module.get().clone(),
                entry_point: Cow::Borrowed("cs_probe_light"),
                overrides: Vec::new(),
            }
        });
        ProbeLightPass { layout, pipeline }
    }

    /// Asks for the pipeline; whether it is made.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn ahead(&self) -> bool {
        self.pipeline.ahead()
    }

    pub fn bind(&self, device: &wgpu::Device, i: &ProbeLightInputs) -> ProbeLightBind {
        let tex = wgpu::BindingResource::TextureView;
        let size = i.out[0].texture().size();
        ProbeLightBind {
            group: crate::volumetric::bind_at(
                device,
                "probe light",
                &self.layout,
                &[
                    (0, i.fx.as_entire_binding()),
                    (1, tex(i.depth)),
                    (2, tex(i.gbuffer)),
                    (3, i.field.0.as_entire_binding()),
                    (4, tex(i.field.1)),
                    (5, wgpu::BindingResource::Sampler(i.sampler)),
                    (6, tex(i.out[0])),
                    (7, tex(i.out[1])),
                ],
            ),
            groups: ((size.width / 2).div_ceil(8), (size.height / 2).div_ceil(8)),
        }
    }

    pub fn encode(&self, encoder: &mut crate::Encoder, bind: &ProbeLightBind) -> u32 {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("probe-light"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.pipeline.wait());
        pass.set_bind_group(0, &bind.group, &[]);
        pass.dispatch_workgroups(bind.groups.0, bind.groups.1, 1);
        1
    }
}
