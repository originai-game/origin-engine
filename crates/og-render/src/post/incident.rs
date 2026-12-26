//! The incident meter samples visible surfaces after the depth prepass,
//! before any HDR colour is written. It measures white diffuse radiance
//! under the same local lights, sun, sky and GI as the lit pass, without
//! confusing a surface's albedo with its illumination.

use std::cell::{OnceCell, RefCell};

/// How many points of the frame are metered, across and down. Under a canopy
/// a point is in the sun or stops darker by the place of one leaf: a few
/// dozen points leave their mean a quarter of a stop of chance, which moves
/// the whole image's brightness; these leave a few hundredths.
const GRID: [u32; 2] = [64, 40];
/// How many points a side of each cell they are summed by
/// (exposure_incident_cells.wgsl).
const CELL: u32 = 8;

/// The meter's module: the frame group's text, the sun's shadow and the
/// meter (`crate::shaders` validates it).
pub(crate) fn source(hardware: bool, msaa: bool) -> String {
    let depth = if msaa {
        "@group(1) @binding(0) var meter_depth: texture_multisampled_2d<f32>; fn meter_z(p: vec2<i32>) -> f32 { return textureLoad(meter_depth, p, 0).r; }"
    } else {
        "@group(1) @binding(0) var meter_depth: texture_2d<f32>; fn meter_z(p: vec2<i32>) -> f32 { return textureLoad(meter_depth, p, 0).r; }"
    };
    format!(
        "{}{}{}{}{}{depth} const HARDWARE_DEPTH: bool = {hardware}; const GRID = vec2<f32>({}.0, {}.0);\n{}",
        crate::FRAME_WGSL,
        og_render_data::clusters::wgsl(),
        og_render_data::shader_source::LIGHTING_WGSL,
        og_render_data::shader_source::AREA_WGSL,
        og_render_data::shader_source::NO_CONTACT,
        GRID[0],
        GRID[1],
        wgsl!("exposure_incident.wgsl")
    )
}

/// The module that sums the samples by cell (`crate::shaders` validates it).
pub(crate) fn cells_source() -> String {
    format!(
        "{}const CELL = {CELL};\n{}",
        super::FULLSCREEN_WGSL,
        wgsl!("exposure_incident_cells.wgsl")
    )
}

/// The incident meter's share of what auto exposure meters this frame
/// (`ExposureMeter::incident`; 0 without auto exposure, and with the eye
/// `submerged`: the water between it and a surface takes most of that one's
/// light and scatters its own in, which only the frame's meter sees).
pub(crate) fn weight(scene: &crate::RenderScene, submerged: bool) -> f32 {
    match scene.frame.camera.exposure {
        _ if submerged => 0.0,
        crate::Exposure::Auto { .. } => scene.look.post.exposure_meter.incident.clamp(0.0, 1.0),
        crate::Exposure::Manual { .. } => 0.0,
    }
}

fn slot_index(hardware: bool, msaa: bool) -> usize {
    (usize::from(hardware) << 1) | usize::from(msaa)
}

type Cells = crate::deferred::Deferred<wgpu::RenderPipeline>;

/// The meter's samples, their sums by cell (`view`) and its pipelines (made
/// on its first frame, over the renderer's frame layout).
pub(crate) struct IncidentMeter {
    pub view: wgpu::TextureView,
    samples: wgpu::TextureView,
    cells: OnceCell<(Cells, wgpu::BindGroup)>,
    pipelines: [OnceCell<crate::deferred::Deferred<wgpu::RenderPipeline>>; 4],
    surfaces: [wgpu::BindGroupLayout; 2],
    groups: [RefCell<crate::gpu::bind_cache::SingleBindCache<[wgpu::TextureView; 2]>>; 4],
}

impl IncidentMeter {
    pub fn new(device: &wgpu::Device) -> IncidentMeter {
        let target = |label, [width, height]: [u32; 2], format| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&Default::default())
        };
        IncidentMeter {
            view: target(
                "incident light",
                GRID.map(|n| n / CELL),
                super::INCIDENT_CELLS_FORMAT,
            ),
            samples: target("incident samples", GRID, super::INCIDENT_FORMAT),
            cells: OnceCell::new(),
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
                view: &self.samples,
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
        drop(pass);
        let (pipeline, group) = self.cells(device);
        super::fullscreen_pass(
            encoder,
            "incident cells",
            &self.view,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            Some(pipeline.wait()),
            group,
        );
    }

    /// The sums' pipeline and what it reads.
    pub(crate) fn cells(&self, device: &wgpu::Device) -> &(Cells, wgpu::BindGroup) {
        self.cells.get_or_init(|| self.make_cells(device))
    }

    fn make_cells(&self, device: &wgpu::Device) -> (Cells, wgpu::BindGroup) {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("incident cells"),
            entries: &[super::layout_entry(0, super::float_texture(false))],
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("incident cells"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&self.samples),
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("incident cells"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = super::deferred_fullscreen(
            device,
            "incident cells",
            &crate::deferred::module(device, "incident cells", cells_source()),
            "fs_incident_cells",
            &layout,
            super::INCIDENT_CELLS_FORMAT,
            None,
        );
        (pipeline, group)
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
