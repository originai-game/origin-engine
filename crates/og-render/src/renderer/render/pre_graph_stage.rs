//! The frame's encoder, and the compute nodes the graph begins with
//! (pre_graph.rs): the crowds' cull, GPU culling's counts' copy, the wind
//! and trample steps, the water's fields, the trails, the Sky-View
//! LUT, the visual meshes, the surfaces, the terrain levels'
//! corners, the grass blades and the scattered copies, each encoded when
//! execute.rs reaches it.

use super::*;

/// What the compute before the frame's draws reads.
pub(super) struct PreGraphInputs<'a> {
    pub scene: &'a RenderScene,
    pub camera: &'a Camera,
    pub cam: &'a frame::CameraFrame,
    pub view_frustum: &'a Frustum,
    pub cascades: &'a [crate::Cascade],
    pub crowd_frame: &'a crate::crowd::CrowdFrame,
    pub crowd_previous: Option<u32>,
    pub vis: &'a FrameVisibility,
    pub gpu_cull: bool,
    pub skinned: &'a SkinnedFrame,
    pub skinned_motion: Option<bool>,
    pub skinned_section: u32,
    pub joint_matrices: &'a [[[f32; 4]; 4]],
    pub prev_joint_matrices: &'a [[[f32; 4]; 4]],
    pub terrain_draws: &'a [terrain::TerrainDraw],
    pub grass_frame: &'a blades::GrassFrame,
    pub cover_frame: &'a crate::systems::cover::field::CoverFieldFrame,
    /// The frame's batches: which simulated surfaces it draws.
    pub batches: &'a [Batch],
}

impl Renderer {
    /// Opens the frame's encoder, with the queries this frame's passes
    /// write their timestamps into (`timing.rs`): the encoder puts a pair
    /// around every pass.
    pub(super) fn open_frame_encoder(&mut self) -> Encoder {
        let gpu_set = match (&mut self.timing.gpu_timer, self.timing.clock) {
            (Some(t), Some(_)) => t.begin(&self.device),
            _ => None,
        };
        let mut encoder = Encoder::new(
            self.device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("frame"),
                }),
            gpu_set,
        );
        encoder.expect(self.info.caps, self.info.caps);
        encoder
    }

    /// Records the compute node `pass`; answers the GPU queries it lists
    /// under their own names (the crowds' cull's, the water's fields', the
    /// scatter's).
    pub(super) fn encode_pre_graph_pass(
        &mut self,
        pass: FramePass,
        encoder: &mut Encoder,
        &PreGraphInputs {
            scene,
            camera,
            cam,
            view_frustum,
            cascades,
            crowd_frame,
            crowd_previous,
            vis,
            gpu_cull,
            skinned,
            skinned_motion,
            skinned_section,
            joint_matrices,
            prev_joint_matrices,
            terrain_draws,
            grass_frame,
            cover_frame,
            batches,
        }: &PreGraphInputs<'_>,
    ) -> Vec<(String, std::ops::Range<u32>)> {
        match pass {
            // The crowds' cull, before any pass draws them (pre_graph.rs).
            FramePass::CrowdCull => pre_graph::encode_crowd_cull(
                encoder,
                (&self.device, &self.queue, (self.width, self.height)),
                self.rw.visibility.gpu_cull.as_ref().expect("made above"),
                self.world
                    .crowd_gpu
                    .as_mut()
                    .expect("made when crowd_gpu was decided"),
                scene,
                crowd_frame,
                &vis.cull_passes,
                (camera, cam),
                crowd_previous,
                self.rw.instances.palette.view(),
            )
            .map(|q| ("cull: crowds".to_string(), q))
            .into_iter()
            .collect(),
            // GPU culling's counts' readback, after every cull that writes them.
            FramePass::CullCounts => {
                if gpu_cull && let Some(gc) = self.rw.visibility.gpu_cull.as_mut() {
                    gc.copy_counts(encoder);
                }
                Vec::new()
            }
            // The wind field and the trample map step before any pass reads them.
            FramePass::Wind => {
                self.world.wind_field.encode(encoder);
                self.world.trample.encode(encoder);
                Vec::new()
            }
            // The water's fields this frame's prepare planned, before any
            // pass draws water or reads the caustics.
            FramePass::WaterFields => self
                .world
                .water
                .get_mut()
                .and_then(|w| w.encode_fields(encoder, self.world.visual_fluids.as_ref()))
                .map(|q| ("water fields".to_string(), q))
                .into_iter()
                .collect(),
            // The trails' histories, before the strips are drawn.
            FramePass::Trails => {
                if let Some(trails) = &mut self.strips.gpu_trails {
                    trails.encode(encoder);
                }
                Vec::new()
            }
            // The physical Sky-View LUT, before any pass reads the sky.
            FramePass::SkyLut => {
                self.sky.sky_lut.encode(encoder);
                Vec::new()
            }
            FramePass::CloudShadow => {
                self.sky
                    .cloud_shadow
                    .encode(&self.device, &self.sky.cloud_noise, encoder);
                Vec::new()
            }
            FramePass::Visual => {
                if let Some(pipelines) = &self.world.visual {
                    for surface in self.rw.cache.surfaces.iter_mut().flatten() {
                        if let Some(v) = surface.visual.as_mut() {
                            pipelines.encode(encoder, v, false);
                        }
                    }
                }
                if let Some(fluids) = &self.world.visual_fluids {
                    fluids.encode(encoder);
                }
                Vec::new()
            }
            FramePass::Surfaces => {
                let cache = &self.rw.cache;
                let mut drawn = vec![false; cache.meshes.len()];
                for b in batches {
                    if let Some(slot) = drawn.get_mut(b.mesh) {
                        *slot = true;
                    }
                }
                let cut = scene.frame.camera_cut;
                for (i, mesh) in cache.meshes.iter().enumerate() {
                    if let (Some(pipelines), Some(surface)) =
                        (&self.world.surfaces, &cache.surfaces[i])
                    {
                        pipelines.encode(encoder, surface, &mesh.vertices, cut, drawn[i]);
                    }
                    if let (Some(pipelines), Some(strands)) =
                        (&self.world.strands, &cache.strands[i])
                    {
                        pipelines.encode(encoder, strands, &mesh.vertices, cut, drawn[i]);
                    }
                }
                if let Some(pipelines) = &self.world.strands {
                    pipelines.encode_volumes(encoder, &cache.strands);
                }
                if let Some(pipelines) = &self.world.garments {
                    if !skinned.garments.is_empty() {
                        pipelines.encode(
                            &self.device,
                            &self.queue,
                            encoder,
                            &mut self.rw.cache.garments,
                            scene,
                            &skinned.garments,
                            self.rw.instances.palette.view(),
                            skinned_motion.map(|_| skinned_section),
                            self.world.visual.as_ref(),
                        );
                    } else {
                        self.rw.cache.garments.clear();
                    }
                }
                if let Some(pre_skin) = &mut self.world.pre_skin
                    && !skinned.pre_skin.is_empty()
                {
                    let meshes = &self.rw.cache.meshes;
                    pre_skin.encode(
                        &self.device,
                        &self.queue,
                        encoder,
                        &skinned.pre_skin,
                        joint_matrices,
                        prev_joint_matrices,
                        |m| (&meshes[m].vertices, meshes[m].pooled),
                        &self.rw.cache.skins,
                        self.rw.instances.palette.morphs_view(),
                        self.rw.instances.palette.view(),
                        skinned_motion.map(|_| skinned_section),
                    );
                }
                Vec::new()
            }
            // Every terrain level's corners, before every pass that draws them.
            FramePass::TerrainCorners => {
                if let Some(t) = self.world.terrain.get_mut() {
                    terrain::encode_corners(encoder, terrain_draws, t);
                }
                Vec::new()
            }
            // The cover field, before the blades and every pass that reads it.
            FramePass::CoverField => {
                self.world
                    .cover_field
                    .encode(encoder, cover_frame, terrain_draws);
                Vec::new()
            }
            // The grass's blades, generated before every pass that draws them.
            FramePass::Grass => {
                if let Some(g) = self.world.grass.get_mut() {
                    g.encode(encoder, grass_frame, terrain_draws);
                }
                Vec::new()
            }
            // The scattered copies placed on the GPU this frame, then those the
            // main camera sees, culled on the GPU against its view and the
            // depth pyramid the culling drew.
            FramePass::Scatter => {
                let textures = &self.rw.cache.textures;
                let Some(scatter) = self.world.scatter.get_mut() else {
                    return Vec::new();
                };
                scatter
                    .encode(
                        &self.device,
                        &self.queue,
                        encoder,
                        &scatter_cull::CullView {
                            view_proj: cam.jittered_view_proj,
                            planes: view_frustum.planes(),
                            cascades,
                            clip_receivers: !cam.orthographic
                                && !scene.frame.quality.shadow_cascades_sliced,
                            camera: camera.position,
                            wind: (
                                crate::foliage::foliage_winds(
                                    scene,
                                    self.temporal.history.previous_wind,
                                    self.world.wind_field.grids(),
                                )
                                .1,
                                &self.world.wind_field.lean_view,
                            ),
                            trample: (self.world.trample.grid(), &self.world.trample.view),
                            size: (self.width, self.height),
                            pyramid: self
                                .rw
                                .visibility
                                .gpu_cull
                                .as_ref()
                                .filter(|_| gpu_cull)
                                .and_then(|gc| gc.pyramid()),
                            frame: self.temporal.frame_index,
                            counts: self.rw.visibility.culling_counts,
                        },
                        &|h| textures.get(h.index()).map(|t| &t.view),
                        terrain_draws,
                    )
                    .into_iter()
                    .map(|(n, q)| (n.to_string(), q))
                    .collect()
            }
            other => unreachable!("{other:?} is not compute before the graph"),
        }
    }
}
