use super::*;

impl WaterRenderer {
    /// Starts compiling the pipelines `waters` draw with on worker threads
    /// (deferred.rs): the grid's or the mesh's (including rivers), plus
    /// auxiliary spray, waterline, and front-depth pipelines as needed.
    /// `features`: the frame's (pipeline_features.rs).
    pub(crate) fn start(&self, waters: &[Water], features: Features) {
        if waters.is_empty() {
            return;
        }
        if waters.iter().any(|w| w.mesh.is_some() || w.river.is_some()) {
            self.mesh_pipeline.start(features);
        }
        if waters
            .iter()
            .any(|w| w.river.as_ref().is_some_and(|r| !r.falls().is_empty()))
        {
            crate::deferred::Start::start(&self.fall_pipeline);
        }
        if waters.iter().any(|w| w.mesh.is_none() && w.river.is_none()) {
            self.pipeline.start(features);
            if let Some((_, _, fill)) = &self.grid {
                crate::deferred::Start::start(fill);
            }
        }
        if waters.iter().any(|w| ocean(w).is_some() && w.spray > 0.0) {
            crate::deferred::Start::start(&self.spray_pipeline);
        }
        if waters
            .iter()
            .any(|w| w.underwater_density > 0.0 && w.meniscus >= 0.0)
        {
            crate::deferred::Start::start(&self.waterline_pipeline);
        }
        crate::deferred::Start::start(&self.ao_depth_pipelines);
    }

    /// Makes its pipeline if no frame used it yet (Renderer::warm).
    pub(crate) fn warm(&self) -> bool {
        let mut items: Vec<&dyn crate::deferred::Warm> = vec![
            self.pipeline.full(),
            self.mesh_pipeline.full(),
            &self.spray_pipeline,
            &self.fall_pipeline,
            &self.waterline_pipeline,
            &self.ao_depth_pipelines,
        ];
        if let Some((_, _, fill)) = &self.grid {
            items.push(fill);
        }
        crate::deferred::warm_one(&items)
    }

    /// The surfaces as the faces of a reflection probe's capture of face
    /// size `size` draw them (after [`WaterRenderer::prepare`]): through
    /// `below`, the copy of the face drawn so far, and over `scene_depth`,
    /// the face's depth prepass, so the face refracts what lies below,
    /// foams at the edges and reflects the face in screen
    /// space as the frame does; without the planar reflection.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn face_draws<'a>(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        waters: &[Water],
        size: u32,
        below: &wgpu::TextureView,
        scene_depth: &wgpu::TextureView,
        white: &wgpu::TextureView,
        mesh_buffers: &dyn Fn(
            crate::scene::MeshHandle,
        ) -> Option<(wgpu::Buffer, wgpu::Buffer, u32, i32)>,
        textures: &dyn Fn(crate::scene::TextureHandle) -> Option<&'a wgpu::TextureView>,
    ) -> Vec<WaterDraw> {
        let n = size as f32;
        waters
            .iter()
            .zip(&self.slots)
            .map(|(water, slot)| {
                let sea = slot.face.fft[0] > 0.0;
                let river = water
                    .river
                    .as_ref()
                    .and_then(|r| self.rivers.iter().find(|m| m.fits(r, water.transform)));
                let mesh = water
                    .mesh
                    .and_then(mesh_buffers)
                    .or_else(|| river.map(|m| (m.vertices.clone(), m.indices.clone(), m.count, 0)));
                let flow_view = match river {
                    Some(m) => &m.flow,
                    None => water.flow_map.and_then(textures).unwrap_or(white),
                };
                let heights = match (
                    &slot.ripples,
                    &slot.heights,
                    height_field(water),
                    slot.fft_index.and_then(|fi| self.ffts.get(fi)),
                ) {
                    (_, _, _, Some((fft, _))) if sea => &fft.view,
                    (Some(r), _, Some(_), _) => &r.view,
                    (None, Some((_, _, v)), Some(_), _) => v,
                    _ => &self.flat,
                };
                let mut face = slot.face;
                face.screen = [n, n, 1.0 / n, 1.0 / n];
                let uniform = crate::buffer_init(
                    device,
                    queue,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("water (probe face)"),
                        contents: bytemuck::bytes_of(&face),
                        usage: wgpu::BufferUsages::UNIFORM,
                    },
                );
                let tex = wgpu::BindingResource::TextureView;
                // No planar reflection nor screen AO in a face: its own
                // copy and white in their slots.
                let entries = [
                    uniform.as_entire_binding(),
                    tex(heights),
                    tex(below),
                    tex(scene_depth),
                    wgpu::BindingResource::Sampler(&self.sampler),
                    tex(below),
                    tex(water.normal_map.and_then(textures).unwrap_or(white)),
                    wgpu::BindingResource::Sampler(&self.ripple_sampler),
                    tex(white),
                    tex(flow_view),
                    tex(shore_view(&self.shores, &self.no_shore, water)),
                    tex(match &self.wakes {
                        Some(w) if face.wake[3] > 0.5 => &w.view,
                        _ => &self.no_wake,
                    }),
                    // The frame's grid: the faces draw the sea at the frame's levels.
                    tex(match &slot.grid {
                        Some((_, view)) if sea && self.grid.is_some() => view,
                        _ => &self.no_grid,
                    }),
                    tex(river
                        .and_then(|m| m.pools.as_ref())
                        .map_or(&self.no_pool, |p| p.view())),
                ];
                let entries: Vec<wgpu::BindGroupEntry> = entries
                    .into_iter()
                    .enumerate()
                    .map(|(i, resource)| wgpu::BindGroupEntry {
                        binding: i as u32,
                        resource,
                    })
                    .collect();
                let (_, center, lo, hi) = surface(water, None);
                WaterDraw {
                    group: device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("water (probe face)"),
                        layout: &self.layout,
                        entries: &entries,
                    }),
                    vertices: if mesh.is_some() || water.mesh.is_some() || water.river.is_some() {
                        0
                    } else if sea {
                        sea_vertices(slot.face.clip[1] as u32)
                    } else {
                        grid_segments(water) * grid_segments(water) * 6
                    },
                    mesh,
                    // The spray is the camera's alone (its droplets are about the view), as the waterline is.
                    spray: 0,
                    falls: river.and_then(|m| m.falls.clone()),
                    waterline: false,
                    bounds: (center, ((hi - lo) * 0.5).length()),
                }
            })
            .collect()
    }

    /// Draws the surfaces' view depth for the screen AO (`fs_ao_depth`; group 0: the frame). Returns the draw calls.
    pub(crate) fn draw_ao_depth(&self, pass: &mut wgpu::RenderPass, draws: &[WaterDraw]) -> u32 {
        let Some([grid, mesh]) = self.ao_depth_pipelines.get() else {
            return 0;
        };
        for d in draws {
            pass.set_bind_group(1, &d.group, &[]);
            match &d.mesh {
                Some((vertices, indices, count, base)) => {
                    pass.set_pipeline(mesh);
                    pass.set_vertex_buffer(0, vertices.slice(..));
                    pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..*count, *base, 0..1);
                }
                None => {
                    pass.set_pipeline(grid);
                    pass.draw(0..d.vertices, 0..1);
                }
            }
        }
        draws.len() as u32
    }

    /// Draws the surfaces (group 0: the frame, or each surface's reflection
    /// probe's: probe_select.rs). Returns the draw calls.
    pub(crate) fn draw(
        &self,
        pass: &mut wgpu::RenderPass,
        draws: &[WaterDraw],
        probes: &mut crate::probe_select::Binder,
        // The frame's features (pipeline_features.rs).
        features: Features,
    ) -> u32 {
        for d in draws {
            probes.at(pass, d.bounds.0, d.bounds.1);
            pass.set_bind_group(1, &d.group, &[]);
            match &d.mesh {
                Some((vertices, indices, count, base)) => {
                    let Some(pipeline) = self.mesh_pipeline.get(features) else {
                        continue;
                    };
                    pass.set_pipeline(pipeline);
                    pass.set_vertex_buffer(0, vertices.slice(..));
                    pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..*count, *base, 0..1);
                }
                None => {
                    let Some(pipeline) = self.pipeline.get(features) else {
                        continue;
                    };
                    pass.set_pipeline(pipeline);
                    pass.draw(0..d.vertices, 0..1);
                }
            }
        }
        probes.reset(pass);
        let mut calls = draws.len() as u32;
        // The falls' curtains over the water they fall into.
        for d in draws {
            let (Some((vertices, indices, count)), Some(pipeline)) =
                (&d.falls, self.fall_pipeline.get())
            else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &d.group, &[]);
            pass.set_vertex_buffer(0, vertices.slice(..));
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..*count, 0, 0..1);
            calls += 1;
        }
        // The spray over every surface (it lies in front of the water it leaves).
        for d in draws.iter().filter(|d| d.spray > 0) {
            let Some(spray) = self.spray_pipeline.get() else {
                break;
            };
            pass.set_pipeline(spray);
            pass.set_bind_group(1, &d.group, &[]);
            pass.draw(0..6, 0..d.spray);
            calls += 1;
        }
        // The waterline over all of it.
        for d in draws.iter().filter(|d| d.waterline) {
            let Some(waterline) = self.waterline_pipeline.get() else {
                break;
            };
            pass.set_pipeline(waterline);
            pass.set_bind_group(1, &d.group, &[]);
            pass.draw(0..3, 0..1);
            calls += 1;
        }
        calls
    }
}

/// The water module after the frame group, the light tables, the lighting,
/// the light volumes' hook, the area lights and the shared shading (the
/// surface gathers the light around it and takes the local lights as every
/// lit surface; its reflection, glitter and foam are its own), with the
/// rain's part: the rain rings it as it rings a puddle. It reads no screen
/// occlusion through the shared shading: its own binding holds it.
/// Without the features in `off` (a renderer made without them).
pub(crate) fn water_source(off: crate::pipeline_features::Features) -> String {
    off.leave_out(crate::assemble(
        &[
            crate::FRAME_WGSL,
            &crate::Shading::lit().rain().text(),
            &water_parts(),
        ],
        &[crate::Capability::ScreenAo],
    ))
}

/// The water's own parts.
fn water_parts() -> String {
    [
        crate::ocean_fft::SHORE_WGSL,
        wgsl!("water.wgsl"),
        wgsl!("water_sea.wgsl"),
        wgsl!("water_detail.wgsl"),
        wgsl!("water_below.wgsl"),
        wgsl!("water_spray.wgsl"),
        wgsl!("water_fall.wgsl"),
        wgsl!("water_waterline.wgsl"),
    ]
    .concat()
}
