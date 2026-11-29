//! The sky's resources made with the renderer: its two pipelines (the sky
//! cube's and the procedural look's, at the far plane after the opaque
//! batches), the IBL generator, the cloud noise and aurora placeholders and
//! the sky parameters.

use super::*;

pub(super) struct SkyResourcesInputs<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub sky_pl: &'a wgpu::PipelineLayout,
    pub frame_layout: &'a wgpu::BindGroupLayout,
    pub sky_layout: &'a wgpu::BindGroupLayout,
    pub sky_shader: &'a deferred::Module,
    pub samples: u32,
}

pub(super) struct SkyResourcesOutputs {
    pub sky_pipeline: Sampled<wgpu::RenderPipeline>,
    pub sky_look_pipeline: Sampled<wgpu::RenderPipeline>,
    pub clouds_low: clouds::CloudsLow,
    pub ground: ground_heights::GroundCatcher,
    pub ibl: ibl::IblGenerator,
    pub cloud_noise: clouds::CloudNoise,
    pub cloud_shadow: clouds::CloudShadow,
    pub sky_params: wgpu::Buffer,
    pub aurora_map: aurora::AuroraMap,
    pub sky_lut: crate::media::sky_lut::SkyLut,
}

impl Renderer {
    /// Makes the sky's pipelines and resources.
    #[allow(clippy::too_many_lines)]
    pub(super) fn sky_resources(
        SkyResourcesInputs {
            device,
            queue,
            sky_pl,
            frame_layout,
            sky_layout,
            sky_shader,
            samples,
        }: SkyResourcesInputs<'_>,
    ) -> SkyResourcesOutputs {
        // At the far plane, after the opaque batches: only uncovered pixels pass.
        let sky_state = |layout: &wgpu::PipelineLayout, vs: &'static str, fs: &'static str| {
            deferred_hdr(
                device,
                layout,
                sky_shader.clone(),
                samples,
                move |layout, module| HdrPipeline {
                    alpha_to_coverage: false,
                    label: "sky",
                    layout,
                    module,
                    vs,
                    fs,
                    buffers: &[],
                    cull: None,
                    depth_write: false,
                    depth_compare: wgpu::CompareFunction::GreaterEqual,
                    blend: None,
                    samples,
                },
            )
        };
        let sky_pipeline = sky_state(sky_pl, "vs_sky", "fs_sky");
        let sky_look_pipeline = sky_state(sky_pl, "vs_sky", "fs_sky_look");
        // The main camera's clouds at half the frame's size: their march into the cloud target (group 2: the
        // history's step, with the frame's view depth in a frame with a prepass), the resolve that reprojects the
        // history around a march of one texel in four (group 2: the step, this frame's march, the history), and the
        // sky drawn under them, with the target as its group 2.
        let clouds_low = {
            use crate::gpu::layout::uniform_entry;
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("clouds low"),
                entries: &[texture_entry(0, true, wgpu::TextureViewDimension::D2)],
            });
            let over_opaque_layout =
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("clouds over opaque"),
                    entries: &[
                        texture_entry(0, true, wgpu::TextureViewDimension::D2),
                        texture_entry(1, false, wgpu::TextureViewDimension::D2),
                        texture_entry(7, false, wgpu::TextureViewDimension::D2),
                    ],
                });
            let sky_low_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sky over low clouds"),
                bind_group_layouts: &[Some(frame_layout), Some(sky_layout), Some(&layout)],
                immediate_size: 0,
            });
            let over_opaque_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("clouds over opaque"),
                bind_group_layouts: &[Some(frame_layout), None, Some(&over_opaque_layout)],
                immediate_size: 0,
            });
            let step = uniform_entry(2, wgpu::ShaderStages::FRAGMENT);
            let temporal = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("clouds low march"),
                entries: &[step],
            });
            let depth = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("clouds low depth"),
                entries: &[
                    texture_entry(1, false, wgpu::TextureViewDimension::D2),
                    step,
                ],
            });
            let resolve = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("clouds low resolve"),
                entries: &[
                    step,
                    texture_entry(3, true, wgpu::TextureViewDimension::D2),
                    texture_entry(4, true, wgpu::TextureViewDimension::D2),
                    texture_entry(5, false, wgpu::TextureViewDimension::D2),
                    texture_entry(6, false, wgpu::TextureViewDimension::D2),
                ],
            });
            let with_sky = |group: &wgpu::BindGroupLayout| {
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("clouds low"),
                    bind_group_layouts: &[Some(frame_layout), Some(sky_layout), Some(group)],
                    immediate_size: 0,
                })
            };
            let resolve_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("clouds low resolve"),
                bind_group_layouts: &[Some(frame_layout), None, Some(&resolve)],
                immediate_size: 0,
            });
            let march = |layout: &wgpu::PipelineLayout, vs: &'static str, fs: &'static str| {
                let (device, layout, module) = (device.clone(), layout.clone(), sky_shader.clone());
                deferred::Deferred::anywhere(move || {
                    deferred::note(|| format!("clouds low {vs}/{fs}"));
                    crate::traffic::create_render_pipeline(
                        &device,
                        &wgpu::RenderPipelineDescriptor {
                            label: Some("clouds low"),
                            layout: Some(&layout),
                            vertex: wgpu::VertexState {
                                module: module.get(),
                                entry_point: Some(vs),
                                compilation_options: Default::default(),
                                buffers: &[],
                            },
                            primitive: wgpu::PrimitiveState::default(),
                            depth_stencil: None,
                            multisample: Default::default(),
                            fragment: Some(wgpu::FragmentState {
                                module: module.get(),
                                entry_point: Some(fs),
                                compilation_options: Default::default(),
                                targets: &[
                                    Some(wgpu::ColorTargetState {
                                        format: HDR_FORMAT,
                                        blend: None,
                                        write_mask: wgpu::ColorWrites::ALL,
                                    }),
                                    Some(wgpu::ColorTargetState {
                                        format: clouds::CLOUD_DEPTH_FORMAT,
                                        blend: None,
                                        write_mask: wgpu::ColorWrites::ALL,
                                    }),
                                ],
                            }),
                            multiview_mask: None,
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                })
            };
            let over_opaque = deferred_hdr(
                device,
                &over_opaque_pl,
                sky_shader.clone(),
                samples,
                move |layout, module| HdrPipeline {
                    alpha_to_coverage: false,
                    label: "clouds over opaque",
                    layout,
                    module,
                    vs: "vs_sky",
                    fs: "fs_clouds_over_opaque",
                    buffers: &[],
                    cull: None,
                    depth_write: false,
                    // Reverse-Z: sky sits at 0.0, opaque/water at > 0.0; Less passes only opaque/water.
                    depth_compare: wgpu::CompareFunction::Less,
                    blend: Some(wgpu::BlendState {
                        color: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::One,
                            dst_factor: wgpu::BlendFactor::SrcAlpha,
                            operation: wgpu::BlendOperation::Add,
                        },
                        alpha: wgpu::BlendComponent {
                            src_factor: wgpu::BlendFactor::Zero,
                            dst_factor: wgpu::BlendFactor::One,
                            operation: wgpu::BlendOperation::Add,
                        },
                    }),
                    samples,
                },
            );
            clouds::CloudsLow {
                sky: sky_state(&sky_low_pl, "vs_sky", "fs_sky_look_low"),
                over_opaque,
                over_opaque_layout,
                over_opaque_cache: Default::default(),
                march: march(&with_sky(&temporal), "vs_sky", "fs_clouds_low"),
                march_depth: march(&with_sky(&depth), "vs_sky", "fs_clouds_low_depth"),
                resolve: march(&resolve_pl, "vs_sky", "fs_clouds_resolve"),
                temporal: clouds::CloudsTemporal::new(device, temporal, depth, resolve),
                layout,
            }
        };
        // The grounded ground's catcher (ground_heights.rs): made when first drawn.
        let ground =
            ground_heights::GroundCatcher::new(device, [frame_layout, sky_layout], samples);
        let ibl = ibl::IblGenerator::new(device);
        let cloud_noise = clouds::CloudNoise::placeholder(device);
        let cloud_shadow = clouds::CloudShadow::placeholder(device);
        let sky_params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("sky params"),
                size: std::mem::size_of::<SkyParams>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let aurora_map = aurora::AuroraMap::placeholder(device, queue);
        let sky_lut = crate::media::sky_lut::SkyLut::placeholder(device);
        SkyResourcesOutputs {
            sky_pipeline,
            sky_look_pipeline,
            clouds_low,
            ground,
            ibl,
            cloud_noise,
            cloud_shadow,
            sky_params,
            aurora_map,
            sky_lut,
        }
    }
}
