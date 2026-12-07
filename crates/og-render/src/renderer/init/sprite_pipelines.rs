//! The sprites' pipelines, made with the renderer: plain, additive,
//! untonemapped, cover, text (MSDF) and glow.

use super::*;

pub(super) struct SpritePipelinesInputs<'a> {
    pub device: &'a wgpu::Device,
    pub sprite_pl: &'a wgpu::PipelineLayout,
    /// The frame's and dual-slot plate bind groups (`plate.wgsl`).
    pub plate_pl: &'a wgpu::PipelineLayout,
    pub sprite_shader: &'a deferred::Module,
    pub samples: u32,
}

pub(super) struct SpritePipelinesOutputs {
    pub sprite_pipeline: Sampled<wgpu::RenderPipeline>,
    pub sprite_additive_pipeline: Sampled<wgpu::RenderPipeline>,
    pub sprite_untonemapped_pipeline: Sampled<wgpu::RenderPipeline>,
    pub sprite_clean_edge_pipelines: [Sampled<wgpu::RenderPipeline>; 3],
    pub sprite_cover_pipeline: Sampled<wgpu::RenderPipeline>,
    pub plate_pipeline: Sampled<wgpu::RenderPipeline>,
    pub plate_over_pipeline: Sampled<wgpu::RenderPipeline>,
    pub msdf_pipeline: Sampled<wgpu::RenderPipeline>,
    pub sprite_glow_pipeline: Deferred<wgpu::RenderPipeline>,
}

impl Renderer {
    /// Makes the sprites' pipelines.
    #[allow(clippy::too_many_lines)]
    pub(super) fn sprite_pipelines(
        SpritePipelinesInputs {
            device,
            sprite_pl,
            plate_pl,
            sprite_shader,
            samples,
        }: SpritePipelinesInputs<'_>,
    ) -> SpritePipelinesOutputs {
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let sprite_state = |label: &'static str,
                            fs: &'static str,
                            blend,
                            extra: &'static [(&'static str, f64)]| {
            deferred_hdr_with(
                device,
                sprite_pl,
                sprite_shader.clone(),
                samples,
                fs == "fs",
                extra,
                move |layout, module| HdrPipeline {
                    alpha_to_coverage: false,
                    label,
                    layout,
                    module,
                    vs: "vs",
                    fs,
                    buffers: SPRITE_BUFFERS,
                    cull: None,
                    depth_write: false,
                    depth_compare: wgpu::CompareFunction::GreaterEqual,
                    blend: Some(blend),
                    samples,
                },
            )
        };
        let sprite_pipeline = sprite_state("sprite", "fs", wgpu::BlendState::ALPHA_BLENDING, &[]);
        let sprite_additive_pipeline = sprite_state("sprite additive", "fs", additive, &[]);
        let sprite_untonemapped_pipeline = sprite_state(
            "sprite untonemapped",
            "fs_untonemapped",
            UNTONEMAPPED_BLEND,
            &[],
        );
        const CLEAN_EDGE: &[(&str, f64)] = &[("OG_SPRITE_CLEAN_EDGE", 1.0)];
        let sprite_clean_edge_pipelines = [
            sprite_state(
                "sprite (cleanEdge)",
                "fs",
                wgpu::BlendState::ALPHA_BLENDING,
                CLEAN_EDGE,
            ),
            sprite_state("sprite additive (cleanEdge)", "fs", additive, CLEAN_EDGE),
            sprite_state(
                "sprite untonemapped (cleanEdge)",
                "fs_untonemapped",
                UNTONEMAPPED_BLEND,
                CLEAN_EDGE,
            ),
        ];
        // The colour kept, the alpha replaced by 1, over every pixel. No
        // groups: whichever sprite or array group is bound stays valid.
        let cover_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite cover"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let sprite_cover_pipeline = deferred_hdr(
            device,
            &cover_pl,
            sprite_shader.clone(),
            samples,
            false,
            move |layout, module| HdrPipeline {
                alpha_to_coverage: false,
                label: "sprite cover",
                layout,
                module,
                vs: "vs_cover",
                fs: "fs_cover",
                buffers: &[],
                cull: None,
                depth_write: false,
                depth_compare: wgpu::CompareFunction::Always,
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::Zero,
                        dst_factor: wgpu::BlendFactor::One,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent::REPLACE,
                }),
                samples,
            },
        );
        // Full-screen video / camera plates (plate.wgsl):
        // - `plate_pipeline`: under-scene background at the far plane (`HDR.a = 0`).
        // - `plate_over_pipeline`: over-scene plate after sprites and before Tonemap/Stylise,
        //   blending colour by coverage and scaling HDR alpha by `1 - coverage` so covered video
        //   pixels bypass HDR tone-curve compression while uncovered 3D pixels stay tone-mapped.
        let plate_shader =
            deferred::module(device, "plate", crate::sprites::PLATE_WGSL.to_string());
        let plate_pipeline = deferred_hdr(
            device,
            plate_pl,
            plate_shader.clone(),
            samples,
            false,
            move |layout, module| HdrPipeline {
                alpha_to_coverage: false,
                label: "plate",
                layout,
                module,
                vs: "vs",
                fs: "fs_plate",
                buffers: &[],
                cull: None,
                depth_write: false,
                depth_compare: wgpu::CompareFunction::GreaterEqual,
                blend: None,
                samples,
            },
        );
        let plate_over_pipeline = deferred_hdr(
            device,
            plate_pl,
            plate_shader,
            samples,
            false,
            move |layout, module| HdrPipeline {
                alpha_to_coverage: false,
                label: "plate over",
                layout,
                module,
                vs: "vs",
                fs: "fs_plate_over",
                buffers: &[],
                cull: None,
                depth_write: false,
                depth_compare: wgpu::CompareFunction::Always,
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent::OVER,
                    alpha: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::Zero,
                        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                        operation: wgpu::BlendOperation::Add,
                    },
                }),
                samples,
            },
        );
        let msdf_pipeline = sprite_state(
            "msdf text",
            "fs_msdf",
            wgpu::BlendState::ALPHA_BLENDING,
            &[],
        );
        // The glow buffer: no depth, one sample, added.
        let sprite_glow_pipeline = {
            let (sprite_pl, sprite_shader) = (sprite_pl.clone(), sprite_shader.clone());
            Deferred::from_render_desc_lazy(device, move || {
                use std::borrow::Cow;
                let shader = sprite_shader.get().clone();
                crate::deferred::OwnedRenderPipelineDesc {
                    label: Cow::Borrowed("sprite glow"),
                    layout: Some(sprite_pl),
                    vertex_module: shader.clone(),
                    vertex_entry: Cow::Borrowed("vs"),
                    vertex_buffers: SPRITE_BUFFERS
                        .iter()
                        .map(|b| {
                            b.clone()
                                .map(crate::deferred::OwnedVertexBufferLayout::from)
                        })
                        .collect(),
                    vertex_overrides: Vec::new(),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(crate::deferred::OwnedFragmentState {
                        module: shader,
                        entry_point: Cow::Borrowed("fs_glow"),
                        overrides: Vec::new(),
                        targets: vec![Some(wgpu::ColorTargetState {
                            format: HDR_FORMAT,
                            blend: Some(wgpu::BlendState {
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
                }
            })
        };
        SpritePipelinesOutputs {
            sprite_pipeline,
            sprite_additive_pipeline,
            sprite_untonemapped_pipeline,
            sprite_clean_edge_pipelines,
            sprite_cover_pipeline,
            plate_pipeline,
            plate_over_pipeline,
            msdf_pipeline,
            sprite_glow_pipeline,
        }
    }
}
