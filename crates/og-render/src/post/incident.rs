//! The incident meter (exposure_incident.wgsl): the light arriving at the
//! eye, metered each frame of auto exposure before the main pass, through
//! the frame group (the sun through its cascades and the clouds, the
//! irradiance field, the sky), into a 1×1 texel that the adaptation
//! (exposure.wgsl `fs_adapt`) mixes with the frame's own metered luminance
//! by [`crate::ExposureMeter::incident`]. A meter of the luminance alone
//! takes a white world under little light for a grey one under more; one
//! of the light alone keeps the snow white and the coal black.

use std::cell::OnceCell;

/// The meter's module: the frame group's text, the sun's shadow and the
/// meter (`crate::shaders` validates it).
pub(crate) fn source() -> String {
    format!(
        "{}{}{}",
        crate::FRAME_WGSL,
        crate::SHADOW_SUN_WGSL,
        wgsl!("exposure_incident.wgsl")
    )
}

/// The incident meter's share of what auto exposure meters this frame
/// (`ExposureMeter::incident`; 0 without auto exposure, when it is not
/// drawn).
pub(crate) fn weight(scene: &crate::RenderScene) -> f32 {
    match scene.frame.camera.exposure {
        crate::Exposure::Auto { .. } => scene.look.post.exposure_meter.incident.clamp(0.0, 1.0),
        crate::Exposure::Manual { .. } => 0.0,
    }
}

/// The meter's texel and its pipeline (made on its first frame, over the
/// renderer's frame layout).
pub(crate) struct IncidentMeter {
    pub view: wgpu::TextureView,
    pipeline: OnceCell<wgpu::RenderPipeline>,
}

impl IncidentMeter {
    pub fn new(device: &wgpu::Device) -> IncidentMeter {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("incident light"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::EXPOSURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        IncidentMeter {
            view: texture.create_view(&Default::default()),
            pipeline: OnceCell::new(),
        }
    }

    /// Meters the light at the eye through `frame_group` (laid out as
    /// `frame_layout`).
    pub fn encode(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        encoder: &mut crate::Encoder,
        frame_group: &wgpu::BindGroup,
    ) {
        let pipeline = self.pipeline.get_or_init(|| {
            let module = crate::gpu::shader_module(
                device,
                wgpu::ShaderModuleDescriptor {
                    label: Some("incident meter"),
                    source: wgpu::ShaderSource::Wgsl(source().into()),
                },
            );
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("incident meter"),
                bind_group_layouts: &[Some(frame_layout)],
                immediate_size: 0,
            });
            crate::traffic::create_render_pipeline(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("incident meter"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_incident"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_incident"),
                        compilation_options: Default::default(),
                        targets: &[Some(super::EXPOSURE_FORMAT.into())],
                    }),
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(device).as_ref(),
                },
            )
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("incident meter"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, frame_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
