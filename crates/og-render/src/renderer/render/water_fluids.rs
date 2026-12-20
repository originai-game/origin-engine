//! The water's and the 3D fluids' frame: the water's draws through the
//! scene copy and over the scene's depth, and as each due capture face draws
//! it; the fluids' bounding sphere, their frame and visual simulation, and
//! their draws in each due capture face, in that order.

use super::*;

pub(super) struct PrepareWaterAndFluidsInputs<'a> {
    pub scene: &'a RenderScene,
    pub cam: &'a frame::CameraFrame,
    pub scene_water: &'a [crate::WaterBody],
    pub reflections: &'a [camera::PlanarReflection],
    /// The camera's unjittered view projection a frame earlier.
    pub prev_view_proj: Mat4,
    /// The water refracts the transmission's mip-chained copy of the scene,
    /// blurred by its waves and depth (`WaterQuality::refraction_blur`).
    pub water_blur: bool,
    pub probe_frame: &'a probes::ProbeFrame,
    pub probe_faces: &'a [[frame::CameraFrame; 6]],
    pub fluids_3d: bool,
    pub face_fluid: bool,
}

pub(super) struct PrepareWaterAndFluidsOutputs {
    pub water_draws: Vec<water::WaterDraw>,
    pub face_water: Vec<Vec<water::WaterDraw>>,
    pub fluid_frame: Option<fluid3d::Fluid3dFrame>,
    pub face_fluids: Vec<Option<fluid3d::Fluid3dFrame>>,
}

impl Renderer {
    /// Prepares the frame's water and 3D fluid draws.
    #[allow(clippy::too_many_lines)]
    pub(super) fn prepare_water_and_fluids(
        &mut self,
        PrepareWaterAndFluidsInputs {
            scene,
            cam,
            scene_water,
            reflections,
            prev_view_proj,
            water_blur,
            probe_frame,
            probe_faces,
            fluids_3d,
            face_fluid,
        }: PrepareWaterAndFluidsInputs<'_>,
    ) -> PrepareWaterAndFluidsOutputs {
        let scene_depth = self
            .graph
            .try_view(GraphTarget::LinDepth)
            .unwrap_or(&self.post.far_depth);
        let reflection_views: Vec<(usize, &wgpu::TextureView)> = reflections
            .iter()
            .enumerate()
            .filter_map(|(k, r)| {
                Some((r.0, self.graph.try_view(GraphTarget::Reflection(k as u8))?))
            })
            .collect();
        // The bodies through the scene's copy, over the view depth of what
        // lies under them (the prepass's before the water's prepass; far
        // without a prepass: the water counts as deep).
        let water_draws = match (
            self.graph.try_view(GraphTarget::SceneCopy),
            self.world.water.get_mut(),
        ) {
            (Some(copy), Some(water)) if !scene_water.is_empty() => {
                let (scene_color, blur_mips) = match &self.transmission {
                    Some((texture, view, _)) if water_blur => {
                        (view, texture.mip_level_count().saturating_sub(1))
                    }
                    _ => (copy, 0),
                };
                let traced = self.graph.order().contains(&FramePass::WaterPrepass)
                    && self.graph.order().contains(&FramePass::Ssr);
                let cache = &self.rw.cache;
                water.prepare(
                    &self.device,
                    &self.queue,
                    scene_water,
                    &water::WaterFrame {
                        scene,
                        seconds: water::seconds(scene),
                        screen: (self.width, self.height),
                        scene_color,
                        blur_mips,
                        under_depth: self
                            .graph
                            .try_view(GraphTarget::UnderDepth)
                            .unwrap_or(&self.post.far_depth),
                        planar: &reflection_views,
                        traced,
                        motion: [cam.view_proj, prev_view_proj],
                        caustic_grid: &self.lights.caustic_grid,
                        mesh_buffers: &|h| {
                            cache.meshes.get(h.index()).filter(|m| m.full).map(|m| {
                                let base = m.pooled.map_or(0, |(at, _)| at / 64) as i32;
                                let first_index =
                                    m.pooled_indices.map_or(0, |(at, _)| (at / 4) as u32);
                                (
                                    m.vertices.clone(),
                                    m.indices.clone(),
                                    first_index,
                                    m.index_count,
                                    base,
                                )
                            })
                        },
                    },
                )
            }
            _ => Vec::new(),
        };
        // The bodies as each due capture's faces draw them, through the
        // face's copy and over its view depth.
        let face_water: Vec<Vec<water::WaterDraw>> = match self.world.water.get() {
            Some(water) if !water_draws.is_empty() => probe_frame
                .due
                .iter()
                .map(|&(slot, _)| {
                    let t = self.probes.targets_of(slot);
                    water.face_draws(
                        &self.device,
                        &self.queue,
                        &water::Face {
                            size: t.size,
                            below: t.copy.as_ref().expect("made with the water"),
                            depth: &t.prepass.lindepth,
                        },
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        // Its views only once the 3D fluids' renderer is made: they are
        // the 3D world's engine module's (resources.rs OnDemand).
        let fluid_frame = match self.world.fluid3d.get_mut() {
            Some(fluid3d) if fluids_3d => {
                fluid3d::views(&self.graph, scene_depth).and_then(|views| {
                    fluid3d.prepare(
                        &self.device,
                        &self.queue,
                        &scene.world.fluids_3d,
                        &fluid3d::Fluid3dCamera {
                            view: cam.view,
                            proj: cam.proj,
                            orthographic: cam.orthographic,
                        },
                        (self.width, self.height),
                        &views,
                        self.world.visual_fluids.is_some(),
                    )
                })
            }
            _ => None,
        };
        if let (Some(fluids), Some(fluid3d)) =
            (self.world.visual_fluids.as_mut(), self.world.fluid3d.get())
        {
            let slots = match fluid_frame {
                Some(_) => fluid3d.visual.as_slice(),
                None => &[],
            };
            fluids.prepare(
                &self.device,
                &self.queue,
                slots,
                &scene.world.colliders,
                &scene.world.collider_motion,
                &scene.world.force_fields,
                scene.frame.tick,
                scene.frame.tick_rate,
                scene.frame.origin,
                fluid3d.instances(),
            );
        }
        // The 3D fluids as each due capture face draws them: the frame's
        // particles through the face camera into the face's own targets,
        // over its depth and through its copy (fluid3d.rs `camera_frame`).
        let face_fluids: Vec<Option<fluid3d::Fluid3dFrame>> =
            match (&fluid_frame, self.world.fluid3d.get()) {
                (Some(main), Some(fluid3d)) if face_fluid => {
                    let mut per_size: std::collections::HashMap<u32, usize> =
                        std::collections::HashMap::new();
                    probe_frame
                        .due
                        .iter()
                        .enumerate()
                        .flat_map(|(d, &(slot, _))| {
                            let t = self.probes.targets_of(slot);
                            probe_faces[d].iter().map(move |f| (t, f))
                        })
                        .map(|(t, f)| {
                            let slot_idx =
                                *per_size.entry(t.size).and_modify(|n| *n += 1).or_insert(0);
                            let targets = fluid3d.face(t.size);
                            let views = targets.views(
                                &t.prepass.lindepth,
                                t.copy.as_ref().expect("made with the fluids"),
                            );
                            fluid3d.camera_frame(
                                &self.device,
                                &self.queue,
                                &scene.world.fluids_3d,
                                main,
                                &fluid3d::Fluid3dCamera {
                                    view: f.view,
                                    proj: f.proj,
                                    orthographic: f.orthographic,
                                },
                                (t.size, t.size),
                                targets,
                                slot_idx,
                                &views,
                            )
                        })
                        .collect()
                }
                _ => Vec::new(),
            };
        PrepareWaterAndFluidsOutputs {
            water_draws,
            face_water,
            fluid_frame,
            face_fluids,
        }
    }
}
