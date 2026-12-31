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
    pub sorted_changed: Option<&'a [u32]>,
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
            sorted_changed,
            prepass,
            skinned,
            cam,
            copy_counts,
            content,
        }: GpuCullInputs<'_>,
    ) -> (Vec<wgpu::CommandBuffer>, (Option<cull_gpu::GpuCounts>, u32)) {
        let sway_matches = self.rw.instances.sway_serial
            == Some(sorted_revisions.update.wrapping_sub(1))
            && self.rw.instances.sway_rev == Some(sorted_revisions.sway)
            && self.rw.instances.previous_sway.len() == scene.objects.instances.len();
        let transform_or_sway_moved = !sorted_still
            && (sorted_revisions.transform != self.rw.instances.last_transform_rev
                || sorted_revisions.sway != self.rw.instances.last_sway_rev
                || sorted_revisions.structure != self.rw.instances.last_structure_rev);
        let steady = !objects_moved && !transform_or_sway_moved && sway_matches;
        let previous_sway =
            if self.rw.instances.previous_sway.len() == scene.objects.instances.len() {
                self.rw.instances.previous_sway.as_slice()
            } else {
                &[]
            };
        let gc = self
            .rw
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
            && let Some(records) = self.rw.visibility.records.as_mut()
        {
            records.landed(f, &words);
        }
        debug_assert!(vis.cull_passes.len() <= max_passes);
        // The sorted instances' previous transforms (as the CPU path's
        // below), compacted with the camera pass's and, for foliage,
        // every pass that reads its current sway.
        let kept_prev_valid = !previous_valid
            || (scene.objects.kept.still
                && scene.objects.kept.from != 0
                && scene.objects.kept.count >= scene.objects.instances.len());
        let prev_key = (scene.id(), sorted_revisions.structure, sorted as usize);
        let can_patch_prev = auxiliary_instances
            && sway_matches
            && kept_prev_valid
            && self.rw.instances.prev_synced_key == Some(prev_key)
            && gc.previous_patch_ready(sorted as usize)
            && sorted_changed.is_some_and(|c| {
                c.len() + self.rw.instances.prev_dirty_slots.len() <= 256
                    && self.rw.instances.prev_synced_serial.is_some_and(|s| {
                        s.wrapping_add(1) == sorted_revisions.update
                            || (s == sorted_revisions.update && c.is_empty())
                    })
            });
        let (meshes, materials) = (&self.rw.cache.meshes, &self.rw.cache.materials);
        let prev_of = |k: usize| -> instances::GpuTransform {
            let raw = origins[k];
            if raw == u32::MAX {
                return instances::GpuTransform::default();
            }
            let i = raw as usize;
            let inst = &scene.objects.instances[i];
            let now = &transforms[k];
            let p = if previous_valid {
                scene.objects.previous_transforms[i]
            } else {
                inst.transform
            };
            let mut t = if bytemuck::cast_ref::<Mat4, [u32; 16]>(&p)
                == bytemuck::cast_ref::<Mat4, [u32; 16]>(&inst.transform)
            {
                instances::GpuTransform {
                    columns: now.columns,
                    ..Default::default()
                }
            } else {
                let d = Self::dequant(meshes, materials, inst.mesh.index(), inst.material.index());
                instances::gpu_transform(&d.map_or(p, |d| p * d))
            };
            let sway = previous_sway.get(i).copied().unwrap_or(inst.sway);
            t.meta_bits = instances::meta_bits(None, sway, inst.receive_shadows);
            t
        };
        let previous_sorted = if !auxiliary_instances {
            self.rw.instances.prev_synced_key = None;
            self.rw.instances.prev_synced_serial = None;
            self.rw.instances.prev_dirty_slots.clear();
            cull_gpu::Previous::Absent
        } else if steady && gc.previous_still_valid(content, sorted as usize) {
            self.rw.instances.prev_dirty_slots.clear();
            self.rw.instances.prev_synced_key = Some(prev_key);
            self.rw.instances.prev_synced_serial = Some(sorted_revisions.update);
            cull_gpu::Previous::Same
        } else if can_patch_prev {
            let changed = sorted_changed.expect("checked above");
            let prev_dirty = &mut self.rw.instances.prev_dirty_slots;
            let patch = &mut self.rw.instances.prev_patch_scratch;
            patch.clear();
            let (mut a, mut b) = (0usize, 0usize);
            while a < changed.len() || b < prev_dirty.len() {
                let next = match (changed.get(a), prev_dirty.get(b)) {
                    (Some(&x), Some(&y)) if x < y => {
                        a += 1;
                        x
                    }
                    (Some(&x), Some(&y)) if y < x => {
                        b += 1;
                        y
                    }
                    (Some(&x), Some(_)) => {
                        a += 1;
                        b += 1;
                        x
                    }
                    (Some(&x), None) => {
                        a += 1;
                        x
                    }
                    (None, Some(&y)) => {
                        b += 1;
                        y
                    }
                    (None, None) => break,
                };
                if (next as usize) < sorted as usize {
                    patch.push((next, prev_of(next as usize)));
                }
            }
            prev_dirty.clear();
            prev_dirty.extend_from_slice(changed);
            self.rw.instances.prev_synced_serial = Some(sorted_revisions.update);
            cull_gpu::Previous::Patch {
                pairs: patch.as_slice(),
                steady,
            }
        } else {
            let prev_scratch = &mut self.rw.instances.prev_scratch;
            prev_scratch.clear();
            prev_scratch.extend((0..sorted as usize).map(prev_of));
            self.rw.instances.prev_dirty_slots.clear();
            if steady {
                self.rw.instances.prev_synced_key = Some(prev_key);
                self.rw.instances.prev_synced_serial = Some(sorted_revisions.update);
            } else if let Some(c) = sorted_changed
                && c.len() <= 256
                && kept_prev_valid
                && sway_matches
            {
                self.rw.instances.prev_synced_key = Some(prev_key);
                self.rw.instances.prev_synced_serial = Some(sorted_revisions.update);
                self.rw.instances.prev_dirty_slots.extend_from_slice(c);
            } else {
                self.rw.instances.prev_synced_key = None;
                self.rw.instances.prev_synced_serial = None;
            }
            cull_gpu::Previous::Data {
                transforms: prev_scratch.as_slice(),
                steady,
            }
        };
        let batch_key = (
            scene.id(),
            self.rw.phases.batches.revision,
            self.rw.cache.asset_rev,
            self.rw.cache.mesh_bounds_rev,
        );
        let (commands, occluder_draws) = gc.encode(
            &self.device,
            &self.queue,
            &transforms[..sorted as usize],
            previous_sorted,
            batches,
            skinned.as_ref(),
            &self.rw.cache.meshes,
            &self.rw.cache.materials,
            &vis.cull_passes,
            &vis.scene_draws,
            cam.jittered_view_proj,
            (self.width, self.height),
            self.temporal.frame_index,
            lagged.unwrap_or_default(),
            copy_counts,
            content,
            sorted_revisions.update,
            sorted_changed,
            batch_key,
            self.rw.visibility.clusters_occlude,
            // A serial frame submits its passes one by one, before the
            // copies of the draws' args would run.
            super::settings::gpu_serial(self.temporal.frame_index),
        );
        self.rw.instances.last_transform_rev = sorted_revisions.transform;
        self.rw.instances.last_sway_rev = sorted_revisions.sway;
        self.rw.instances.last_structure_rev = sorted_revisions.structure;
        let mut commands = vec![commands];
        let dither = self.phase() as u32;
        let camera = self.camera_features();
        let without = self.withholds().then_some((prepass, camera));
        // The clustered batches' culling, after GPU culling's (it
        // reads the camera pass's survivors and the pyramid).
        if let Some(m) = self.rw.visibility.meshlet.as_mut() {
            let gc = self.rw.visibility.gpu_cull.as_ref().expect("made above");
            // Last frame's transforms at the same (sorted) slots: with
            // object motion, region 0 of GPU culling's `previous`.
            let previous = if object_motion {
                &gc.previous
            } else {
                &gc.instances
            };
            // The levels callers picked, at the sorted slots (cached across steady frames).
            let levels: &[u8] = if scene.objects.instance_levels.is_empty() {
                self.rw.instances.meshlet_levels_key = None;
                &[]
            } else {
                let kept = scene.objects.kept;
                let n = scene.objects.instances.len();
                let levels_len = scene.objects.instance_levels.len();
                let reuse = kept.list != 0
                    && scene.objects.dirty_instances.is_empty()
                    && kept.count >= n
                    && self.rw.instances.meshlet_levels_scratch.len() == sorted as usize
                    && self.rw.instances.meshlet_levels_key.is_some_and(|k| {
                        k.0 == scene.id()
                            && k.1 == sorted_revisions.structure
                            && (k.2 == kept.list || (kept.from != 0 && k.2 == kept.from))
                            && k.3 == sorted as usize
                            && k.4 == levels_len
                    });
                if reuse {
                    self.rw.instances.meshlet_levels_key = Some((
                        scene.id(),
                        sorted_revisions.structure,
                        kept.list,
                        sorted as usize,
                        levels_len,
                    ));
                } else {
                    self.rw.instances.meshlet_levels_scratch.clear();
                    self.rw.instances.meshlet_levels_scratch.extend(
                        origins[..sorted as usize].iter().map(|&i| {
                            if i == u32::MAX {
                                return u8::MAX;
                            }
                            scene
                                .objects
                                .instance_levels
                                .get(i as usize)
                                .copied()
                                .unwrap_or(u8::MAX)
                        }),
                    );
                    self.rw.instances.meshlet_levels_key = (kept.list != 0).then_some((
                        scene.id(),
                        sorted_revisions.structure,
                        kept.list,
                        sorted as usize,
                        levels_len,
                    ));
                }
                self.rw.instances.meshlet_levels_scratch.as_slice()
            };
            let (meshes, materials) = (&self.rw.cache.meshes, &self.rw.cache.materials);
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
                levels,
                self.rw.instances.sorted.revisions().structure,
                {
                    let (w, f) = crate::foliage::foliage_winds(
                        scene,
                        self.temporal.history.previous_wind,
                        self.world.wind_field.grids(),
                    );
                    (w, f, self.world.wind_field.lean_cap())
                },
                dither,
                |mesh| meshes[mesh].vertex_binding(),
                |b| materials[b.material].occluder,
                !self.rw.visibility.lean,
                without,
            ));
            // What the path is to draw once it can: the batches that draw
            // without their clusters until then, and those not drawn yet (a
            // reveal can be the first cutout on an otherwise opaque mesh).
            // In the background: a browser holds its first frame for the
            // others.
            let ahead = ahead.iter().filter(|b| {
                meshlet_gpu::takes(
                    scene,
                    b,
                    m.clustered(b.mesh),
                    self.lights.lightmaps.group(b.mesh).is_some(),
                ) && !materials[b.material].wire_only
            });
            let clustered: Vec<_> = (self.rw.visibility.clusters_awaited.iter())
                .chain(ahead)
                .collect();
            let clustered = (&clustered[..], crate::deferred::Priority::Background);
            if !m.frame.is_empty() || !clustered.0.is_empty() {
                m.ensure_pipelines(
                    &self.device,
                    [
                        &self.shared.frame_layout,
                        &self.shared.material_layout,
                        &self.shared.fx_layout,
                    ],
                    planar_slot(self.info.planar_reflections),
                    &self.info,
                    &self.lit.pbr_shader,
                    batches,
                    clustered,
                    prepass,
                    self.samples,
                    (camera, self.lit.gathers),
                );
                m.ensure_shadow_pipelines(
                    &self.device,
                    (
                        &self.shared.shadow_bind_layout,
                        &self.shared.material_layout,
                    ),
                    batches,
                    clustered,
                );
            }
        }
        if self
            .rw
            .visibility
            .meshlet
            .as_ref()
            .is_some_and(|m| !m.frame.is_empty())
            && let Some(gc) = self.rw.visibility.gpu_cull.as_mut()
        {
            gc.counted_by_meshlets(&vis.meshlet_views[0].taken);
        }
        (commands, (lagged, occluder_draws))
    }
}
