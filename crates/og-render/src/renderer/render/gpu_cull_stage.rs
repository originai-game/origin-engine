//! The frame's GPU culling: the sorted instances' records and previous
//! transforms uploaded and culled for every pass the frame registered
//! (`FrameVisibility`), then the clustered batches' culling after it.

use super::*;

pub(super) struct GpuCullInputs<'a> {
    pub scene: &'a RenderScene,
    pub batches: &'a [Batch],
    pub ahead: &'a [Batch],
    pub transforms: &'a [instances::GpuTransform],
    pub origins: &'a [u32],
    pub sorted: u32,
    pub vis: &'a FrameVisibility,
    pub max_passes: usize,
    pub auxiliary_instances: bool,
    pub previous_valid: bool,
    pub object_motion: bool,
    pub objects_moved: bool,
    pub sorted_still: bool,
    pub sorted_revisions: instances::InstanceRevisions,
    pub prepass: bool,
    pub skinned: Option<cull_gpu::SkinnedCull<'a>>,
    pub cam: &'a frame::CameraFrame,
    pub copy_counts: bool,
    pub content: u64,
}

impl Renderer {
    /// Encodes the GPU culling and the meshlets' culling after it, and
    /// answers their command buffers with the counts read back (lagged)
    /// and the occluders drawn.
    #[allow(clippy::type_complexity)]
    pub(super) fn encode_gpu_cull(
        &mut self,
        GpuCullInputs {
            scene,
            batches,
            ahead,
            transforms,
            origins,
            sorted,
            vis,
            max_passes,
            auxiliary_instances,
            previous_valid,
            object_motion,
            objects_moved,
            sorted_still,
            sorted_revisions,
            prepass,
            skinned,
            cam,
            copy_counts,
            content,
        }: GpuCullInputs<'_>,
    ) -> (Vec<wgpu::CommandBuffer>, (Option<cull_gpu::GpuCounts>, u32)) {
        let sway_matches = self.instances.sway_serial
            == Some(sorted_revisions.update.wrapping_sub(1))
            && self.instances.sway_rev == Some(sorted_revisions.sway)
            && self.instances.previous_sway.len() == scene.objects.instances.len();
        let steady = !objects_moved && sorted_still && sway_matches;
        let previous_sway = if self.instances.previous_sway.len() == scene.objects.instances.len() {
            self.instances.previous_sway.as_slice()
        } else {
            &[]
        };
        let gc = self
            .visibility
            .gpu_cull
            .as_mut()
            .expect("made when gpu_cull was decided");
        if gc.in_flight() {
            let _ = crate::traffic::poll(&self.device, wgpu::PollType::Poll);
        }
        let lagged = gc.poll_counts();
        // A frame's cull record whose GPU words landed (cull_record.rs).
        if let Some((f, words)) = gc.take_seen()
            && let Some(records) = self.visibility.records.as_mut()
        {
            records.landed(f, &words);
        }
        debug_assert!(vis.cull_passes.len() <= max_passes);
        // The sorted instances' previous transforms (as the CPU path's
        // below), compacted with the camera pass's and, for foliage,
        // every pass that reads its current sway.
        let total_instances = sorted as usize + skinned.as_ref().map_or(0, |s| s.len() as usize);
        let prev_scratch = &mut self.instances.prev_scratch;
        let previous_sorted = if !auxiliary_instances {
            cull_gpu::Previous::Absent
        } else if steady && gc.previous_still_valid(content, vis.cull_passes.len(), total_instances)
        {
            cull_gpu::Previous::Same
        } else {
            let (meshes, materials) = (&self.cache.meshes, &self.cache.materials);
            prev_scratch.clear();
            prev_scratch.extend(
                origins[..sorted as usize]
                    .iter()
                    .zip(&transforms[..sorted as usize])
                    .map(|(&i, now)| {
                        if i == u32::MAX {
                            return instances::GpuTransform::default();
                        }
                        let i = i as usize;
                        let inst = &scene.objects.instances[i];
                        let p = if previous_valid {
                            scene.objects.previous_transforms[i]
                        } else {
                            inst.transform
                        };
                        // One that did not move has the columns its run
                        // gave it now (the same dequantisation; a third of
                        // a 94,784-instance frame's upload was this
                        // product, a still town's every instance).
                        let mut t = if bytemuck::cast_ref::<Mat4, [u32; 16]>(&p)
                            == bytemuck::cast_ref::<Mat4, [u32; 16]>(&inst.transform)
                        {
                            instances::GpuTransform {
                                columns: now.columns,
                                ..Default::default()
                            }
                        } else {
                            let d = Self::dequant(
                                meshes,
                                materials,
                                inst.mesh.index(),
                                inst.material.index(),
                            );
                            instances::gpu_transform(&d.map_or(p, |d| p * d))
                        };
                        // Previous sway packed in meta_bits (`foliage_sway`).
                        let sway = previous_sway.get(i).copied().unwrap_or(inst.sway);
                        t.meta_bits = instances::meta_bits(None, sway, inst.receive_shadows);
                        t
                    }),
            );
            cull_gpu::Previous::Data {
                transforms: prev_scratch.as_slice(),
                steady,
            }
        };
        let (commands, occluder_draws) = gc.encode(
            &self.device,
            &self.queue,
            &transforms[..sorted as usize],
            previous_sorted,
            batches,
            skinned.as_ref(),
            &self.cache.meshes,
            &self.cache.materials,
            &vis.cull_passes,
            &vis.scene_draws,
            cam.jittered_view_proj,
            (self.width, self.height),
            self.frame_index,
            lagged.unwrap_or_default(),
            copy_counts,
            content,
            // A serial frame submits its passes one by one, before the
            // copies of the draws' args would run.
            super::settings::gpu_serial(self.frame_index),
        );
        let mut commands = vec![commands];
        let dither = self.phase() as u32;
        // The clustered batches' culling, after GPU culling's (it
        // reads the camera pass's survivors and the pyramid).
        if let Some(m) = self.visibility.meshlet.as_mut() {
            let gc = self.visibility.gpu_cull.as_ref().expect("made above");
            // Last frame's transforms at the same (sorted) slots: with
            // object motion, region 0 of GPU culling's `previous`.
            let previous = if object_motion {
                &gc.previous
            } else {
                &gc.instances
            };
            // The levels callers picked, at the sorted slots.
            let levels: Vec<u8> = if scene.objects.instance_levels.is_empty() {
                Vec::new()
            } else {
                origins[..sorted as usize]
                    .iter()
                    .map(|&i| {
                        if i == u32::MAX {
                            return u8::MAX;
                        }
                        let i = i as usize;
                        scene
                            .objects
                            .instance_levels
                            .get(i)
                            .copied()
                            .unwrap_or(u8::MAX)
                    })
                    .collect()
            };
            let (meshes, materials) = (&self.cache.meshes, &self.cache.materials);
            let lean = self.visibility.lean;
            commands.extend(m.encode(
                &self.device,
                &self.queue,
                scene,
                batches,
                &vis.meshlet_views,
                gc,
                cam.jittered_view_proj,
                (self.width, self.height),
                previous,
                &levels,
                self.instances.sorted.revisions().structure,
                {
                    let (w, f) = crate::foliage::foliage_winds(
                        scene,
                        self.history.previous_wind,
                        self.world.wind_field.grids(),
                    );
                    (w, f, self.world.wind_field.lean_cap())
                },
                dither,
                |mesh| meshes[mesh].vertex_binding(),
                // No visibility buffer in a lean frame (`Visibility::lean`).
                |b| !lean && materials[b.material].occluder,
            ));
            // A reveal can be the first cutout on an otherwise opaque mesh.
            // Native compiles both ends in the background. Web shares the
            // discard variant and gates presentation on pending requests.
            let clustered: Vec<_> = if cfg!(target_arch = "wasm32") {
                Vec::new()
            } else {
                ahead
                    .iter()
                    .filter(|b| {
                        meshlet_gpu::takes(
                            scene,
                            b,
                            m.clustered(b.mesh),
                            self.lights.lightmaps.group(b.mesh).is_some(),
                        ) && !materials[b.material].wire_only
                    })
                    .collect()
            };
            if !m.frame.is_empty() || !clustered.is_empty() {
                m.ensure_pipelines(
                    &self.device,
                    [&self.frame_layout, &self.material_layout, &self.fx_layout],
                    planar_slot(self.info.planar_reflections),
                    &self.info,
                    &self.lit.pbr_shader,
                    batches,
                    &clustered,
                    prepass,
                    self.samples,
                    self.frame_features,
                );
                m.ensure_shadow_pipelines(
                    &self.device,
                    (&self.shadow_bind_layout, &self.material_layout),
                    batches,
                    &clustered,
                );
            }
        }
        if self
            .visibility
            .meshlet
            .as_ref()
            .is_some_and(|m| !m.frame.is_empty())
            && let Some(gc) = self.visibility.gpu_cull.as_mut()
        {
            gc.counted_by_meshlets(&vis.meshlet_views[0].taken);
        }
        (commands, (lagged, occluder_draws))
    }
}
