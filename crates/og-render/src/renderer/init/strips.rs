//! The strips' pipelines made with the renderer (one a look,
//! `ribbons::StripLook`), and the GPU trails that expand strips from their
//! points where the device can.

use super::*;

pub(super) struct StripPipelinesInputs<'a> {
    pub device: &'a wgpu::Device,
    pub ribbon_pl: &'a wgpu::PipelineLayout,
    pub ribbon_shader: &'a deferred::Module,
    pub samples: u32,
    pub flags: wgpu::DownlevelFlags,
    pub frame_layout: &'a wgpu::BindGroupLayout,
    pub sprite_layout: &'a wgpu::BindGroupLayout,
    /// The effect materials' group 3 (effect.rs).
    pub effects_layout: &'a wgpu::BindGroupLayout,
    pub white: &'a wgpu::TextureView,
}

pub(super) struct StripPipelinesOutputs {
    pub ribbon_pipelines: [Sampled<wgpu::RenderPipeline>; 6],
    pub strip_pl: Option<wgpu::PipelineLayout>,
    pub gpu_trails: Option<ribbons_gpu::GpuTrails>,
}

impl Renderer {
    /// Makes the strips' pipelines and GPU trails.
    #[allow(clippy::too_many_lines)]
    pub(super) fn strip_pipelines(
        StripPipelinesInputs {
            device,
            ribbon_pl,
            ribbon_shader,
            samples,
            flags,
            frame_layout,
            sprite_layout,
            effects_layout,
            white,
        }: StripPipelinesInputs<'_>,
    ) -> StripPipelinesOutputs {
        let ribbon_state = |look: ribbons::StripLook| {
            let (fs, blend) = (
                look.fs(),
                crate::particles::blend::blend_state(look.blend()),
            );
            deferred_hdr_marks_all(
                device,
                ribbon_pl,
                ribbon_shader.clone(),
                samples,
                true,
                move |layout, module| HdrPipeline {
                    alpha_to_coverage: false,
                    label: "ribbon",
                    layout,
                    module,
                    vs: "vs",
                    fs,
                    buffers: RIBBON_BUFFERS,
                    cull: None,
                    depth_write: false,
                    depth_compare: wgpu::CompareFunction::GreaterEqual,
                    blend: Some(blend),
                    samples,
                },
            )
        };
        let ribbon_pipelines = ribbons::StripLook::ALL.map(ribbon_state);
        // The strips expanded from their points (ribbons_gpu.rs), where
        // the device can: `vs_strip` reads them from group 2.
        let mut strip_pl_out = None;
        let gpu_trails = ribbons_gpu::GpuTrails::supported(flags).then(|| {
            let points = ribbons_gpu::GpuTrails::draw_layout(device);
            let strip_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("strip"),
                bind_group_layouts: &[
                    Some(frame_layout),
                    Some(sprite_layout),
                    Some(&points),
                    Some(effects_layout),
                ],
                immediate_size: 0,
            });
            let strip_state = |look: ribbons::StripLook| {
                let (fs, blend) = (
                    look.fs(),
                    crate::particles::blend::blend_state(look.blend()),
                );
                deferred_hdr_marks_all(
                    device,
                    &strip_pl,
                    ribbon_shader.clone(),
                    samples,
                    true,
                    move |layout, module| HdrPipeline {
                        alpha_to_coverage: false,
                        label: "strip",
                        layout,
                        module,
                        vs: "vs_strip",
                        fs,
                        buffers: &[],
                        cull: None,
                        depth_write: false,
                        depth_compare: wgpu::CompareFunction::GreaterEqual,
                        blend: Some(blend),
                        samples,
                    },
                )
            };
            let pipelines = ribbons::StripLook::ALL.map(strip_state);
            strip_pl_out = Some(strip_pl);
            ribbons_gpu::GpuTrails::new(device, points, white.clone(), pipelines)
        });
        StripPipelinesOutputs {
            ribbon_pipelines,
            strip_pl: strip_pl_out,
            gpu_trails,
        }
    }
}
