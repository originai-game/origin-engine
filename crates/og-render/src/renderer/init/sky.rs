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
    /// The device draws into more than one colour target at once
    /// ([`Caps::MRT`]): the cloud pass's draws write both of theirs in one.
    pub mrt: bool,
    /// The cloud depth's format (clouds.rs `cloud_depth_format`).
    pub cloud_depth: wgpu::TextureFormat,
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
            mrt,
            cloud_depth,
        }: SkyResourcesInputs<'_>,
    ) -> SkyResourcesOutputs {
        // At the far plane, after the opaque batches: only uncovered pixels pass.
        let sky_state =
            |layout: &wgpu::PipelineLayout, entries: &'static [&'static str], procedural: bool| {
                let layout = layout.clone();
                let module = sky_shader.clone();
                let variants = if procedural {
                    2 * entries.len()
                } else {
                    entries.len()
                };
                Sampled::from_render_desc(device, samples, variants, move |samples, variant| {
                    hdr_pipeline_desc(
                        if procedural && variant < entries.len() {
                            &[("OG_AURORA", 0.0)]
                        } else {
                            &[]
                        },
                        wgpu::FrontFace::Ccw,
                        HdrPipeline {
                            alpha_to_coverage: false,
                            label: "sky",
                            layout: &layout,
                            module: module.get(),
                            vs: "vs_sky",
                            fs: entries[variant % entries.len()],
                            buffers: &[],
                            cull: None,
                            depth_write: false,
                            depth_compare: wgpu::CompareFunction::GreaterEqual,
                            blend: None,
                            samples,
                        },
                    )
                })
            };
        let sky_pipeline = sky_state(sky_pl, &["fs_sky"], false);
        // Clouds, then the aurora, as `draw_frame.rs` asks for them.
        let sky_look_pipeline = sky_state(sky_pl, &["fs_sky_clear", "fs_sky_look"], true).of_sets();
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
                    crate::gpu::layout::sampler_entry(8, wgpu::SamplerBindingType::NonFiltering),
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
            // A draw's pipelines (clouds.rs `CloudsDraw`): `fs` into the colour and the depth at once, or
            // `fs`'s `_part` into each (sky.wgsl `CLOUDS_PART`).
            let draw = |layout: &wgpu::PipelineLayout, fs: &'static str, part: &'static str| {
                let targets = [HDR_FORMAT, cloud_depth].map(|format| {
                    Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })
                });
                let pipeline = |fs: &'static str,
                                targets: Vec<Option<wgpu::ColorTargetState>>,
                                part: Option<f64>| {
                    let (layout, module) = (layout.clone(), sky_shader.clone());
                    deferred::Deferred::from_render_desc_lazy(device, move || {
                        use std::borrow::Cow;
                        let vs = "vs_sky";
                        let overrides: Vec<(Cow<'static, str>, f64)> = part
                            .map(|p| (Cow::Borrowed("CLOUDS_PART"), p))
                            .into_iter()
                            .collect();
                        deferred::note(|| format!("clouds low {vs}/{fs} {overrides:?}"));
                        let shader = module.get().clone();
                        deferred::OwnedRenderPipelineDesc {
                            label: Cow::Borrowed("clouds low"),
                            layout: Some(layout),
                            vertex_module: shader.clone(),
                            vertex_entry: Cow::Borrowed(vs),
                            vertex_buffers: Vec::new(),
                            vertex_overrides: Vec::new(),
                            primitive: wgpu::PrimitiveState::default(),
                            depth_stencil: None,
                            multisample: Default::default(),
                            fragment: Some(deferred::OwnedFragmentState {
                                module: shader,
                                entry_point: Cow::Borrowed(fs),
                                overrides,
                                targets,
                            }),
                            multiview_mask: None,
                        }
                    })
                };
                clouds::CloudsDraw(if mrt {
                    vec![pipeline(fs, targets.to_vec(), None)]
                } else {
                    targets
                        .iter()
                        .enumerate()
                        .map(|(k, target)| pipeline(part, vec![target.clone()], Some(k as f64)))
                        .collect()
                })
            };
            let over_opaque = deferred_hdr(
                device,
                &over_opaque_pl,
                sky_shader.clone(),
                samples,
                false,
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
                sky: sky_state(&sky_low_pl, &["fs_sky_look_low"], true).of_sets(),
                sky_cache: Default::default(),
                over_opaque,
                over_opaque_layout,
                over_opaque_cache: Default::default(),
                march: draw(&with_sky(&temporal), "fs_clouds_low", "fs_clouds_low_part"),
                march_depth: draw(
                    &with_sky(&depth),
                    "fs_clouds_low_depth",
                    "fs_clouds_low_depth_part",
                ),
                resolve: draw(&resolve_pl, "fs_clouds_resolve", "fs_clouds_resolve_part"),
                temporal: clouds::CloudsTemporal::new(
                    device,
                    temporal,
                    depth,
                    resolve,
                    cloud_depth,
                ),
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
