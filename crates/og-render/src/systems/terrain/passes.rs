use super::*;

impl TerrainPasses {
    pub(super) fn shares_depth(&self) -> bool {
        crate::post::shares_prepass_depth(self.mrt, self.lit[0][0].full().samples())
    }

    // The prepass already cut the holes. Both lit variants then use fs_over
    // with identical depth state, so request and draw through the same slot.
    pub(super) fn lit_for(
        &self,
        holes: bool,
        mirrored: usize,
    ) -> &Variants<crate::deferred::Sampled<wgpu::RenderPipeline>> {
        &self.lit[usize::from(holes && !self.shares_depth())][mirrored]
    }
}

pub(super) const DEPTH_FORMATS: [wgpu::TextureFormat; 4] = [
    crate::post::GBUFFER_FORMAT,
    crate::post::LINDEPTH_FORMAT,
    crate::post::OUTLINE_FORMAT,
    crate::post::MOTION_DEPTH_FORMAT,
];

/// The ground over an object's foot by its share. The target's alpha says
/// what the tonemap curves (`UNTONEMAPPED_BLEND`): left as it is.
const SEAM_BLEND: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

/// The pipelines in [`TerrainPasses`] over `layouts`, from these modules
/// (`lit_sources`: the ground's and plain stamps', and the aged stamps').
pub(super) fn terrain_passes(
    device: &wgpu::Device,
    layouts: TerrainPassLayouts,
    samples: u32,
    mrt: bool,
    lit_sources: [String; 2],
    shadow_source: String,
    corners_source: String,
) -> TerrainPasses {
    // Made when a terrain is first drawn (deferred.rs).
    let [lit_source, aged_source] = lit_sources;
    let lit_modules = [
        crate::deferred::unbounded_module(device, "terrain", lit_source),
        crate::deferred::unbounded_module(device, "terrain aged", aged_source),
    ];
    let shadow_module = crate::deferred::unbounded_module(device, "terrain shadow", shadow_source);
    let corners_module = crate::deferred::module(device, "terrain corners", corners_source);
    let pl = |label, layouts: &[&wgpu::BindGroupLayout]| {
        let layouts: Vec<_> = layouts.iter().map(|l| Some(*l)).collect();
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &layouts,
            immediate_size: 0,
        })
    };
    let lit_layout = pl(
        "terrain",
        &[layouts.frame, layouts.terrain, layouts.corners, layouts.fx],
    );
    let prepass_layout = pl(
        "terrain prepass",
        &[layouts.frame, layouts.terrain, layouts.corners, layouts.fx],
    );
    let shadow_layout = pl(
        "terrain shadow",
        &[layouts.shadow, layouts.terrain, layouts.corners],
    );
    let corners_layout = pl("terrain corners", &[layouts.corners_write, layouts.terrain]);
    let stamp_lit_layout = pl(
        "terrain stamp",
        &[layouts.frame, layouts.terrain, layouts.stamp, layouts.fx],
    );
    let stamp_prepass_layout = pl(
        "terrain stamp prepass",
        &[layouts.frame, layouts.terrain, layouts.stamp, layouts.fx],
    );
    let seam_layout = pl(
        "terrain seams",
        &[layouts.frame, layouts.terrain, layouts.seam, layouts.fx],
    );
    let stamp_shadow_layout = pl(
        "terrain stamp shadow",
        &[layouts.shadow, layouts.terrain, layouts.stamp],
    );
    let declared = lit_modules[0].declared;
    // What the stamps' prepass alone reads makes no variant of a lit pass.
    let lit_declared = declared.lit();
    const STAMP_BUFFERS: &[Option<wgpu::VertexBufferLayout<'static>>] =
        &[Some(crate::VERTEX_LAYOUT)];
    // A mirrored terrain's or stamp's triangles wind the other way on
    // screen: its pipelines take clockwise as the front (`Faces::front`).
    let front = |mirrored: bool| {
        crate::Faces {
            side: crate::Side::Front,
            mirrored,
            shape: false,
        }
        .front()
    };
    // What a weathered stamp's rock lets out wets it as the weather does,
    // whether the frame has any or not.
    let constants = |features: Features, declared: Features, aged: bool| {
        features.with(Features::WEATHER, aged).constants(declared)
    };
    // `over`: the lit pass over the depth the prepass laid for the ground
    // (post::shares_prepass_depth). Only that pass can omit the hole test.
    let lit = |label: &'static str,
               layout: &wgpu::PipelineLayout,
               vs: &'static str,
               fs: [&'static str; 2],
               buffers: &'static [Option<wgpu::VertexBufferLayout<'static>>],
               mirrored: bool,
               aged: bool| {
        let module = &lit_modules[usize::from(aged)];
        let (device, layout, module) = (device.clone(), layout.clone(), module.clone());
        Variants::new(lit_declared, move |features| {
            let (device, layout, module) = (device.clone(), layout.clone(), module.clone());
            let constants = constants(features, lit_declared, aged);
            crate::deferred::Sampled::anywhere(samples, move |samples| {
                let over = crate::post::shares_prepass_depth(mrt, samples);
                crate::hdr_pipeline_facing(
                    &device,
                    &constants,
                    front(mirrored),
                    crate::HdrPipeline {
                        alpha_to_coverage: false,
                        label,
                        layout: &layout,
                        module: module.module(),
                        vs,
                        fs: fs[usize::from(over)],
                        buffers,
                        cull: Some(wgpu::Face::Back),
                        depth_write: !over,
                        depth_compare: if over {
                            wgpu::CompareFunction::Equal
                        } else {
                            crate::LIT_DEPTH_COMPARE
                        },
                        blend: None,
                        samples,
                    },
                )
            })
        })
    };
    let target = |format| {
        Some(wgpu::ColorTargetState {
            format,
            blend: None,
            write_mask: wgpu::ColorWrites::ALL,
        })
    };
    let depth = |write| {
        Some(wgpu::DepthStencilState {
            format: crate::DEPTH_FORMAT,
            depth_write_enabled: Some(write),
            depth_compare: Some(wgpu::CompareFunction::Greater),
            stencil: Default::default(),
            bias: Default::default(),
        })
    };
    let prepass = |label: &'static str,
                   layout: &wgpu::PipelineLayout,
                   vs: &'static str,
                   fs: &'static str,
                   buffers: &'static [Option<wgpu::VertexBufferLayout<'static>>],
                   mirrored: bool,
                   aged: bool| {
        let module = &lit_modules[usize::from(aged)];
        let (device, layout, module) = (device.clone(), layout.clone(), module.clone());
        let declared = declared.prepass();
        Variants::new(declared, move |features| {
            let (device, layout, module) = (device.clone(), layout.clone(), module.clone());
            let constants = constants(features, declared, aged);
            Deferred::anywhere(move || {
                let module = module.module();
                let options = || wgpu::PipelineCompilationOptions {
                    constants: &constants,
                    ..Default::default()
                };
                crate::traffic::create_render_pipeline(
                    &device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some(label),
                        layout: Some(&layout),
                        vertex: wgpu::VertexState {
                            module,
                            entry_point: Some(vs),
                            compilation_options: options(),
                            buffers,
                        },
                        primitive: wgpu::PrimitiveState {
                            front_face: front(mirrored),
                            cull_mode: Some(wgpu::Face::Back),
                            ..Default::default()
                        },
                        depth_stencil: depth(true),
                        multisample: Default::default(),
                        fragment: Some(wgpu::FragmentState {
                            module,
                            entry_point: Some(fs),
                            compilation_options: options(),
                            targets: &DEPTH_FORMATS.map(target),
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        })
    };
    // An open surface: both faces cast (the bias in the lit pass keeps
    // its own lit side from shadowing itself); a stamp's back faces too.
    let shadow = |label: &'static str,
                  layout: &wgpu::PipelineLayout,
                  vs: &'static str,
                  fs: Option<&'static str>,
                  buffers: &'static [Option<wgpu::VertexBufferLayout<'static>>]| {
        let (device, layout, module) = (device.clone(), layout.clone(), shadow_module.clone());
        Deferred::anywhere(move || {
            let module = module.module();
            crate::traffic::create_render_pipeline(
                &device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module,
                        entry_point: Some(vs),
                        compilation_options: Default::default(),
                        buffers,
                    },
                    primitive: wgpu::PrimitiveState {
                        cull_mode: crate::caster_cull(crate::Side::Double),
                        unclipped_depth: device
                            .features()
                            .contains(wgpu::Features::DEPTH_CLIP_CONTROL),
                        ..Default::default()
                    },
                    depth_stencil: Some(crate::caster_depth()),
                    multisample: Default::default(),
                    fragment: fs.map(|fs| wgpu::FragmentState {
                        module,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets: &[],
                    }),
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(&device).as_ref(),
                },
            )
        })
    };
    TerrainPasses {
        mrt,
        lit: [
            [false, true].map(|m| {
                lit(
                    "terrain (solid)",
                    &lit_layout,
                    "vs",
                    ["fs_over", "fs_over"],
                    &[],
                    m,
                    false,
                )
            }),
            [false, true].map(|m| {
                lit(
                    "terrain",
                    &lit_layout,
                    "vs",
                    ["fs", "fs_over"],
                    &[],
                    m,
                    false,
                )
            }),
        ],
        prepass: [
            [false, true].map(|m| {
                prepass(
                    "terrain prepass (solid)",
                    &prepass_layout,
                    "vs",
                    "fs_prepass_solid",
                    &[],
                    m,
                    false,
                )
            }),
            [false, true].map(|m| {
                prepass(
                    "terrain prepass",
                    &prepass_layout,
                    "vs",
                    "fs_prepass",
                    &[],
                    m,
                    false,
                )
            }),
        ],
        shadow: [
            shadow(
                "terrain shadow (solid)",
                &shadow_layout,
                "vs_shadow",
                None,
                &[],
            ),
            shadow(
                "terrain shadow",
                &shadow_layout,
                "vs_shadow",
                Some("fs_shadow"),
                &[],
            ),
        ],
        stamp_lit: [false, true].map(|aged| {
            [false, true].map(|m| {
                lit(
                    ["terrain stamp", "terrain stamp (aged)"][usize::from(aged)],
                    &stamp_lit_layout,
                    "vs_stamp",
                    ["fs_stamp"; 2],
                    STAMP_BUFFERS,
                    m,
                    aged,
                )
            })
        }),
        stamp_prepass: [false, true].map(|aged| {
            [false, true].map(|m| {
                prepass(
                    ["terrain stamp prepass", "terrain stamp prepass (aged)"][usize::from(aged)],
                    &stamp_prepass_layout,
                    "vs_stamp",
                    "fs_stamp_prepass",
                    STAMP_BUFFERS,
                    m,
                    aged,
                )
            })
        }),
        stamp_shadow: shadow(
            "terrain stamp shadow",
            &stamp_shadow_layout,
            "vs_stamp_shadow",
            None,
            STAMP_BUFFERS,
        ),
        seam: {
            let (device, module) = (device.clone(), lit_modules[0].clone());
            Variants::new(lit_declared, move |features| {
                let (device, layout, module) =
                    (device.clone(), seam_layout.clone(), module.clone());
                let constants = features.constants(lit_declared);
                crate::deferred::Sampled::anywhere(samples, move |samples| {
                    crate::hdr_pipeline_with(
                        &device,
                        &constants,
                        crate::HdrPipeline {
                            alpha_to_coverage: false,
                            label: "terrain seams",
                            layout: &layout,
                            module: module.module(),
                            vs: "vs_seam",
                            fs: "fs_seam",
                            buffers: &[],
                            cull: None,
                            depth_write: false,
                            depth_compare: wgpu::CompareFunction::Always,
                            blend: Some(SEAM_BLEND),
                            samples,
                        },
                    )
                })
            })
        },
        corners: {
            let device = device.clone();
            Deferred::anywhere(move || {
                crate::traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("terrain corners"),
                        layout: Some(&corners_layout),
                        module: corners_module.module(),
                        entry_point: Some("write_corners"),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        },
    }
}
