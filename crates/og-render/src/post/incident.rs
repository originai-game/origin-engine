//! The incident meter samples visible surfaces after the depth prepass,
//! before any HDR colour is written. It measures white diffuse radiance
//! under the same local lights, sun, sky and GI as the lit pass, without
//! confusing a surface's albedo with its illumination.

use std::cell::{OnceCell, RefCell};

/// The meter's module: the frame group's text, the sun's shadow and the
/// meter (`crate::shaders` validates it).
pub(crate) fn source(hardware: bool, msaa: bool) -> String {
    let depth = if msaa {
        "@group(1) @binding(0) var meter_depth: texture_multisampled_2d<f32>; fn meter_z(p: vec2<i32>) -> f32 { return textureLoad(meter_depth, p, 0).r; }"
    } else {
        "@group(1) @binding(0) var meter_depth: texture_2d<f32>; fn meter_z(p: vec2<i32>) -> f32 { return textureLoad(meter_depth, p, 0).r; }"
    };
    format!(
        "{}{}{}{}{}{depth} const HARDWARE_DEPTH: bool = {hardware};\n{}",
        crate::FRAME_WGSL,
        og_render_data::clusters::wgsl(),
        og_render_data::shader_source::LIGHTING_WGSL,
        og_render_data::shader_source::AREA_WGSL,
        og_render_data::shader_source::NO_CONTACT,
        wgsl!("exposure_incident.wgsl")
    )
}

/// The incident meter's share of what auto exposure meters this frame
/// (`ExposureMeter::incident`; 0 without auto exposure).
pub(crate) fn weight(scene: &crate::RenderScene) -> f32 {
    match scene.frame.camera.exposure {
        crate::Exposure::Auto { .. } => scene.look.post.exposure_meter.incident.clamp(0.0, 1.0),
        crate::Exposure::Manual { .. } => 0.0,
    }
}

fn slot_index(hardware: bool, msaa: bool) -> usize {
    (usize::from(hardware) << 1) | usize::from(msaa)
}

/// The meter's texel and its pipeline (made on its first frame, over the
/// renderer's frame layout).
pub(crate) struct IncidentMeter {
    pub view: wgpu::TextureView,
    pipelines: [OnceCell<crate::deferred::Deferred<wgpu::RenderPipeline>>; 4],
    surfaces: [wgpu::BindGroupLayout; 2],
    groups: [RefCell<crate::gpu::bind_cache::SingleBindCache<[wgpu::TextureView; 2]>>; 4],
}

impl IncidentMeter {
    pub fn new(device: &wgpu::Device) -> IncidentMeter {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("incident light"),
            size: wgpu::Extent3d {
                width: 8,
                height: 5,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: super::INCIDENT_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        IncidentMeter {
            view: texture.create_view(&Default::default()),
            pipelines: Default::default(),
            surfaces: [false, true].map(|msaa| {
                device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("incident surfaces"),
                    entries: &[0, 1].map(|i| {
                        let mut ty = super::float_texture(false);
                        if let wgpu::BindingType::Texture { multisampled, .. } = &mut ty {
                            *multisampled = msaa && i == 0;
                        }
                        super::layout_entry(i, ty)
                    }),
                })
            }),
            groups: Default::default(),
        }
    }

    pub(crate) fn pipeline(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        hardware: bool,
        msaa: bool,
    ) -> &crate::deferred::Deferred<wgpu::RenderPipeline> {
        let kind = slot_index(hardware, msaa);
        self.pipelines[kind].get_or_init(|| {
            let dev = device.clone();
            let frame_layout = frame_layout.clone();
            let surface_layout = self.surfaces[usize::from(msaa)].clone();
            crate::deferred::Deferred::from_render_desc_lazy(device, move || {
                let module = crate::gpu::shader_module(
                    &dev,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("incident meter"),
                        source: wgpu::ShaderSource::Wgsl(source(hardware, msaa).into()),
                    },
                );
                let layout = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("incident meter"),
                    bind_group_layouts: &[Some(&frame_layout), Some(&surface_layout)],
                    immediate_size: 0,
                });
                let mut desc = super::fullscreen_pipeline_desc(
                    "incident meter",
                    &module,
                    "fs_incident",
                    &layout,
                    super::INCIDENT_FORMAT,
                    None,
                    &[],
                );
                desc.vertex_entry = "vs_incident".into();
                desc
            })
        })
    }

    /// Meters the prepass surfaces under the lit pass's lights and shadows.
    pub fn encode(
        &self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        encoder: &mut crate::Encoder,
        frame_group: &wgpu::BindGroup,
        surfaces: [&wgpu::TextureView; 2],
        hardware: bool,
    ) {
        let msaa = surfaces[0].texture().sample_count() > 1;
        let layout = &self.surfaces[usize::from(msaa)];
        let kind = slot_index(hardware, msaa);
        let Some(pipeline) = self.pipeline(device, frame_layout, hardware, msaa).ready() else {
            return;
        };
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
        let mut groups = self.groups[kind].borrow_mut();
        let group = groups.get_or_insert_with(surfaces.map(Clone::clone), || {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("incident surfaces"),
                layout,
                entries: &[0, 1].map(|binding| wgpu::BindGroupEntry {
                    binding,
                    resource: wgpu::BindingResource::TextureView(surfaces[binding as usize]),
                }),
            })
        });
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_index_maps_all_four_hardware_msaa_pairs_distinctly() {
        assert_eq!(slot_index(false, false), 0);
        assert_eq!(slot_index(false, true), 1);
        assert_eq!(slot_index(true, false), 2);
        assert_eq!(slot_index(true, true), 3);
    }
}
