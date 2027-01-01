//! The irradiance field gathered on the screen (probe_light.wgsl), the
//! `probe-light` compute pass between the prepass and the main pass: one
//! gather for each side of the surface every second pixel, into layers two
//! and three of the AO's array ([`LAYERS`]), which the lit passes already
//! bind. An opaque fragment takes the harmonics of the texels on its own
//! surface (screen_ao.wgsl `screen_probes`) and gathers the field itself
//! where none is; blended surfaces, views, reflections and probe faces
//! always gather.
//!
//! The water's surface has a pass of its own after its prepass
//! (`water-light`, [`Surfaces::Water`]): the opaque surfaces keep theirs,
//! which the ground under the water is lit by.
//!
//! Cost: two gathers for every four pixels, however many fragments and
//! sides the lit passes shade there; the water's, one for every four pixels
//! it covers.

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
        "sky_sh.wgsl",
        "gi_seen.wgsl",
        "probe_light.wgsl"
    )
    .to_string()
}

/// The surfaces a pass gathers the field for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Surfaces {
    /// The prepass's, by its normals (the gbuffer), both sides.
    Opaque,
    /// The water's over them, where the view depth is not the one under it.
    Water,
}

pub(crate) struct ProbeLightPass {
    surfaces: Surfaces,
    layout: wgpu::BindGroupLayout,
    pipeline: Deferred<wgpu::ComputePipeline>,
}

/// What the pass reads: the prepass's view depth and what tells its
/// surfaces ([`Surfaces`]: the gbuffer, the view depth under the water), the
/// field's buffer and moments and the sampler they are read with; and the
/// layers it writes, two for the opaque surfaces, one for the water.
pub(crate) struct ProbeLightInputs<'a> {
    pub fx: &'a wgpu::Buffer,
    pub depth: &'a wgpu::TextureView,
    pub surface: &'a wgpu::TextureView,
    pub field: (&'a wgpu::Buffer, &'a wgpu::TextureView),
    pub sampler: &'a wgpu::Sampler,
    pub out: &'a [&'a wgpu::TextureView],
}

/// The frame's bind group and its dispatch.
pub(crate) struct ProbeLightBind {
    group: wgpu::BindGroup,
    groups: (u32, u32),
}

impl Surfaces {
    fn label(self) -> &'static str {
        match self {
            Surfaces::Opaque => "probe-light",
            Surfaces::Water => "water-light",
        }
    }

    /// The binding of [`ProbeLightInputs::surface`].
    fn binding(self) -> u32 {
        match self {
            Surfaces::Opaque => 2,
            Surfaces::Water => 8,
        }
    }
}

impl ProbeLightPass {
    pub fn new(device: &wgpu::Device, surfaces: Surfaces) -> ProbeLightPass {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let out = || fsr::binding_type(B::Storage(crate::ssgi::GI_FORMAT));
        let mut entries = vec![
            entry(0, fsr::binding_type(B::Uniform)),
            entry(1, fsr::binding_type(B::Tex(false))),
            entry(surfaces.binding(), fsr::binding_type(B::Tex(false))),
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
        ];
        if surfaces == Surfaces::Opaque {
            entries.push(entry(7, out()));
        }
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(surfaces.label()),
            entries: &entries,
        });
        let module = crate::deferred::module(device, "probe light", source());
        let (d, l) = (device.clone(), layout.clone());
        let pipeline = Deferred::from_compute_desc_lazy(device, move || {
            use std::borrow::Cow;
            crate::deferred::OwnedComputePipelineDesc {
                label: Cow::Borrowed(surfaces.label()),
                layout: Some(d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some(surfaces.label()),
                    bind_group_layouts: &[Some(&l)],
                    immediate_size: 0,
                })),
                module: module.get().clone(),
                entry_point: Cow::Borrowed(match surfaces {
                    Surfaces::Opaque => "cs_probe_light",
                    Surfaces::Water => "cs_water_light",
                }),
                overrides: Vec::new(),
            }
        });
        ProbeLightPass {
            surfaces,
            layout,
            pipeline,
        }
    }

    /// Asks for the pipeline; whether it is made.
    pub(crate) fn ahead(&self) -> bool {
        self.pipeline.ahead()
    }

    pub fn bind(&self, device: &wgpu::Device, i: &ProbeLightInputs) -> ProbeLightBind {
        let tex = wgpu::BindingResource::TextureView;
        let size = i.out[0].texture().size();
        let mut resources = vec![
            (0, i.fx.as_entire_binding()),
            (1, tex(i.depth)),
            (self.surfaces.binding(), tex(i.surface)),
            (3, i.field.0.as_entire_binding()),
            (4, tex(i.field.1)),
            (5, wgpu::BindingResource::Sampler(i.sampler)),
        ];
        resources.extend((6..).zip(i.out.iter().map(|o| tex(o))));
        ProbeLightBind {
            group: crate::volumetric::bind_at(
                device,
                self.surfaces.label(),
                &self.layout,
                &resources,
            ),
            groups: ((size.width / 2).div_ceil(8), (size.height / 2).div_ceil(8)),
        }
    }

    pub fn encode(&self, encoder: &mut crate::Encoder, bind: &ProbeLightBind) -> u32 {
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some(self.surfaces.label()),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.pipeline.wait());
        pass.set_bind_group(0, &bind.group, &[]);
        pass.dispatch_workgroups(bind.groups.0, bind.groups.1, 1);
        1
    }
}
