//! The bodies' shader (water_surface.wgsl and its parts) and its pipelines:
//! the surface over the clipmap (`vs_clip`, no vertex buffer) and over a
//! mesh (`vs_mesh`: a river's ribbon, a lake's outline), each as the main
//! pass draws it (`fs`; with the reactive target beside the HDR one,
//! `fs_marked`) and as the depth prepass does (`fs_prepass`); a river's
//! falls' curtains and mist; the waterline.

use super::fall::{
    curtain::{CURTAIN_LAYOUT, PART_LAYOUT},
    mist::MIST_LAYOUT,
};
use super::strand::STRAND_LAYOUT;
use crate::deferred::{AsModule, Deferred, Sampled};
use crate::pipeline_features::{Features, Variants};
use crate::post::reactive::MARKED;

/// The surface's module: the frame group, the light tables, the lighting,
/// the light volumes' hook, the area lights and the shared shading (the
/// surface gathers the light around it and takes the local lights as every
/// lit surface; its body, reflection, highlight and foam are its own),
/// with the rain's part (its rings ring the water as they ring a puddle),
/// then the wave composer's, the foam field's and the water's own parts.
/// It reads no screen occlusion. Without the features in `off` (a renderer
/// made without them).
pub(crate) fn surface_source(off: Features, pcss: bool) -> String {
    off.compose_lit(
        crate::assemble(
            &[
                crate::FRAME_WGSL,
                &crate::Shading::lit().rain().text(),
                &surface_parts(),
            ],
            &[crate::Capability::ScreenAo],
        ),
        pcss,
    )
}

/// The water's own parts, after the shared shading.
fn surface_parts() -> String {
    [
        wgsl!("water_swash.wgsl"),
        wgsl!("water_waves.wgsl"),
        wgsl!("water_clipmap.wgsl"),
        wgsl!("water_white.wgsl"),
        wgsl!("water_foam.wgsl"),
        wgsl!("water_gather.wgsl"),
        wgsl!("water_lamps.wgsl"),
        wgsl!("water_planar.wgsl"),
        wgsl!("water_optics.wgsl"),
        wgsl!("water_reflect.wgsl"),
        wgsl!("water_glitter.wgsl"),
        wgsl!("water_window.wgsl"),
        wgsl!("water_surface.wgsl"),
        wgsl!("wind_motor.wgsl"),
        wgsl!("water_stress.wgsl"),
        wgsl!("water_curtain.wgsl"),
        wgsl!("water_strand.wgsl"),
        wgsl!("water_mist.wgsl"),
        wgsl!("water_waterline.wgsl"),
    ]
    .concat()
}

/// A surface's pipelines in the main pass, the variant for a frame's
/// features and the full one (pipeline_features.rs).
pub(crate) type Lit = Variants<Sampled<wgpu::RenderPipeline>>;

/// Which of the surface's geometries a pipeline draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Geometry {
    /// The clipmap (`vs_clip`): indexed, no vertex buffer.
    Clip,
    /// A mesh (`vs_mesh`, `POSITION_NORMAL_UV_LAYOUT`).
    Mesh,
}

impl Geometry {
    fn vs(self) -> &'static str {
        match self {
            Geometry::Clip => "vs_clip",
            Geometry::Mesh => "vs_mesh",
        }
    }

    fn fs_prepass(self) -> &'static str {
        match self {
            Geometry::Clip => "fs_prepass",
            Geometry::Mesh => "fs_prepass_mesh",
        }
    }

    fn buffers(self) -> &'static [Option<wgpu::VertexBufferLayout<'static>>] {
        match self {
            Geometry::Clip => &[],
            Geometry::Mesh => &[Some(crate::POSITION_NORMAL_UV_LAYOUT)],
        }
    }
}

/// See the module documentation.
pub(crate) struct WaterPipelines {
    /// The main pass's, by [`Geometry`]: at the frame's samples, then made
    /// [`MARKED`], with the reactive target beside the HDR one (`fs_marked`);
    /// each gathering the field's light itself, then reading what the screen
    /// gathered (water_gather.wgsl).
    pub lit: [[[Lit; 2]; 2]; 2],
    /// The prepass's (clip, mesh): one sample, the prepass's four targets,
    /// tested against a copy of its depth and writing that.
    pub prepass: [Deferred<wgpu::RenderPipeline>; 2],
    pub stress: Deferred<wgpu::RenderPipeline>,
    pub plunge: Deferred<wgpu::RenderPipeline>,
    pub stress_layout: wgpu::BindGroupLayout,
    /// The falls' curtains (culled back faces) and mist (instanced),
    /// premultiplied over the frame, writing no depth.
    pub curtain: Sampled<wgpu::RenderPipeline>,
    pub mist: Sampled<wgpu::RenderPipeline>,
    /// The strands of what is thrown up ([`super::strand`]), as those are drawn.
    pub strand: Sampled<wgpu::RenderPipeline>,
    /// The waterline (a full-screen triangle, untested): what it takes from
    /// the frame, then what it adds.
    pub waterline: [Sampled<wgpu::RenderPipeline>; 2],
}

impl WaterPipelines {
    /// The pipelines over the frame's group (`frame_layout`) and the
    /// bodies' (`layout`), at `samples`, without the features in `off`.
    pub fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        layout: &wgpu::BindGroupLayout,
        off: Features,
        samples: u32,
        pcss: bool,
    ) -> WaterPipelines {
        let module = crate::deferred::module(device, "water", surface_source(off, pcss));
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water"),
            bind_group_layouts: &[Some(frame_layout), Some(layout)],
            immediate_size: 0,
        });
        let lit = |label: &'static str, geometry: Geometry, samples: u32, gathered: bool| {
            let (device, pl, module) = (device.clone(), pl.clone(), module.clone());
            let declared = module.declared;
            Variants::new(declared, move |features| {
                let (device, pl, module) = (device.clone(), pl.clone(), module.clone());
                let mut constants = features.constants(declared);
                constants.push(("OG_WATER_GATHERED", f64::from(gathered)));
                Sampled::anywhere(samples, move |samples| {
                    let marked = samples & MARKED != 0;
                    crate::hdr_pipeline_with(
                        &device,
                        &constants,
                        crate::HdrPipeline {
                            alpha_to_coverage: false,
                            label,
                            layout: &pl,
                            module: module.module(),
                            vs: geometry.vs(),
                            fs: if marked { "fs_marked" } else { "fs" },
                            buffers: geometry.buffers(),
                            cull: None,
                            depth_write: true,
                            depth_compare: wgpu::CompareFunction::Greater,
                            blend: None,
                            samples: if marked {
                                samples | crate::post::reactive::MARKS_ALL
                            } else {
                                samples
                            },
                        },
                    )
                })
            })
        };
        let prepass = [Geometry::Clip, Geometry::Mesh].map(|g| {
            let (device, pl, module) = (device.clone(), pl.clone(), module.clone());
            Deferred::anywhere(move || prepass_pipeline(&device, &pl, module.module(), g))
        });
        let stress_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water wind"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 63,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let stress = |plunge: bool| {
            let (device, module) = (device.clone(), module.clone());
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("water wind"),
                bind_group_layouts: &[Some(&stress_layout), Some(layout)],
                immediate_size: 0,
            });
            Deferred::anywhere(move || {
                let module = module.module();
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some("water wind"),
                        layout: Some(&layout),
                        vertex: wgpu::VertexState {
                            module,
                            entry_point: Some(if plunge { "vs_plunge" } else { "vs_stress" }),
                            compilation_options: Default::default(),
                            buffers: if plunge {
                                &[Some(crate::fluid::CONTACT_LAYOUT)]
                            } else {
                                Geometry::Mesh.buffers()
                            },
                        },
                        primitive: Default::default(),
                        depth_stencil: None,
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module,
                            entry_point: Some(if plunge { "fs_plunge" } else { "fs_stress" }),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: wgpu::TextureFormat::Rg16Float,
                                blend: plunge.then_some(wgpu::BlendState {
                                    color: wgpu::BlendComponent {
                                        src_factor: wgpu::BlendFactor::One,
                                        dst_factor: wgpu::BlendFactor::One,
                                        operation: wgpu::BlendOperation::Add,
                                    },
                                    alpha: wgpu::BlendComponent::REPLACE,
                                }),
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        let over = |label: &'static str,
                    vs: &'static str,
                    fs: &'static str,
                    buffers: &'static [Option<wgpu::VertexBufferLayout<'static>>],
                    cull: Option<wgpu::Face>,
                    compare: wgpu::CompareFunction,
                    blend: wgpu::BlendState| {
            crate::deferred_hdr(
                device,
                &pl,
                module.clone(),
                samples,
                fs == "fs_curtain",
                move |layout, module| crate::HdrPipeline {
                    alpha_to_coverage: false,
                    label,
                    layout,
                    module,
                    vs,
                    fs,
                    buffers,
                    cull,
                    depth_write: false,
                    depth_compare: compare,
                    blend: Some(blend),
                    samples,
                },
            )
        };
        WaterPipelines {
            lit: [("water", Geometry::Clip), ("water mesh", Geometry::Mesh)].map(|(label, g)| {
                [samples, 1 | MARKED]
                    .map(|s| [false, true].map(|gathered| lit(label, g, s, gathered)))
            }),
            prepass,
            stress: stress(false),
            plunge: stress(true),
            stress_layout,
            curtain: over(
                "water curtain",
                "vs_curtain",
                "fs_curtain",
                &[Some(CURTAIN_LAYOUT), Some(PART_LAYOUT)],
                Some(wgpu::Face::Back),
                wgpu::CompareFunction::Greater,
                wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            ),
            mist: over(
                "water mist",
                "vs_mist",
                "fs_mist",
                &[Some(MIST_LAYOUT)],
                None,
                wgpu::CompareFunction::Greater,
                wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            ),
            strand: over(
                "water strand",
                "vs_strand",
                "fs_strand",
                &[Some(STRAND_LAYOUT)],
                None,
                wgpu::CompareFunction::Greater,
                wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
            ),
            waterline: [
                (
                    "fs_waterline_through",
                    wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::Src,
                            operation: wgpu::BlendOperation::Add,
                        },
                        // (The frame's own alpha stays.)
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    },
                ),
                // Its alpha is 0: added, and it keeps the frame's history.
                (
                    "fs_waterline",
                    wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING,
                ),
            ]
            .map(|(fs, blend)| {
                over(
                    "water waterline",
                    "vs_waterline",
                    fs,
                    &[],
                    None,
                    wgpu::CompareFunction::Always,
                    blend,
                )
            }),
        }
    }

    /// The main pass's surface pipeline of `geometry`; `marked`: in its part
    /// with the reactive target; `gathered`: reading the light the screen
    /// gathered.
    pub fn lit(&self, geometry: Geometry, marked: bool, gathered: bool) -> &Lit {
        &self.lit[geometry as usize][usize::from(marked)][usize::from(gathered)]
    }

    /// Draw at `samples` per pixel from now on.
    pub fn set_samples(&self, samples: u32) {
        for p in self
            .lit
            .iter()
            .flat_map(|[plain, _]| plain)
            .flat_map(Lit::each)
        {
            p.set_samples(samples);
        }
        for p in [&self.curtain, &self.mist, &self.strand]
            .into_iter()
            .chain(&self.waterline)
        {
            p.set_samples(samples);
        }
    }
}

/// The prepass's pipeline of `geometry` (`fs_prepass`): the prepass's
/// targets (pbr_prepass.wgsl `PrepassTargets`) and a copy of its depth.
fn prepass_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    geometry: Geometry,
) -> wgpu::RenderPipeline {
    let target = |format| {
        Some(wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })
    };
    crate::traffic::create_render_pipeline(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some("water prepass"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(geometry.vs()),
                compilation_options: Default::default(),
                buffers: geometry.buffers(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: crate::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(geometry.fs_prepass()),
                compilation_options: Default::default(),
                targets: &[
                    target(crate::post::GBUFFER_FORMAT),
                    target(crate::post::LINDEPTH_FORMAT),
                    target(crate::post::OUTLINE_FORMAT),
                    target(crate::post::MOTION_DEPTH_FORMAT),
                ],
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::of(device).as_ref(),
        },
    )
}
