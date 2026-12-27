//! The skinned instances' batches, palettes and culling.

use super::*;
use crate::instances::mirrors;

impl Renderer {
    /// The skinned instances as (mesh, material) batches over the skinned
    /// instance buffer, their instance data, and the frame's joint matrices.
    /// Place the crowds' vertex bakes after the clips they play.
    #[allow(clippy::type_complexity)]
    pub(crate) fn build_skinned(
        &mut self,
        scene: &RenderScene,
        crowds: &mut crate::crowd::CrowdFrame,
    ) -> Result<SkinnedFrame, RenderError> {
        let mut offsets = std::mem::take(&mut self.rw.instances.skinned_scratch.offsets);
        offsets.clear();
        offsets.reserve(scene.objects.joint_palettes.len());
        let mut matrices = Vec::new();
        let mut garments = Vec::new();
        for p in &scene.objects.joint_palettes {
            offsets.push((matrices.len() as u32, p.matrices.len() as u32));
            matrices.extend(p.matrices.iter().map(|m| m.to_cols_array_2d()));
        }
        if matrices.len() > MAX_JOINTS {
            self.rw.instances.skinned_scratch.offsets = offsets;
            return Err(RenderError::InvalidData(format!(
                "{} joints in the frame's palettes (at most {MAX_JOINTS})",
                matrices.len()
            )));
        }
        for (i, s) in scene.objects.skinned_instances.iter().enumerate() {
            let mesh = s.mesh.index();
            if mesh >= self.rw.cache.meshes.len() {
                self.rw.instances.skinned_scratch.offsets = offsets;
                return Err(RenderError::InvalidHandle(format!(
                    "skinned instance {i}: mesh {mesh} has neither a skin nor morph targets"
                )));
            }
            if self.rw.cache.meshes[mesh].revision == crate::DEFERRED_REVISION {
                continue;
            }
            if self.rw.cache.skins[mesh].is_none() {
                self.rw.instances.skinned_scratch.offsets = offsets;
                return Err(RenderError::InvalidHandle(format!(
                    "skinned instance {i}: mesh {mesh} has neither a skin nor morph targets"
                )));
            }
            if s.material.index() >= self.rw.cache.materials.len() {
                self.rw.instances.skinned_scratch.offsets = offsets;
                return Err(RenderError::InvalidHandle(format!(
                    "skinned instance {i}: material {}",
                    s.material.index()
                )));
            }
            match &s.baked {
                Some(b) => {
                    for c in [b.clip, b.previous_clip] {
                        let ok = scene.objects.baked_clips.get(c as usize).is_some_and(|c| {
                            c.joints > 0
                                && c.frames.len() % c.joints as usize == 0
                                && c.frame_count() >= 2
                        });
                        if !ok {
                            self.rw.instances.skinned_scratch.offsets = offsets;
                            return Err(RenderError::InvalidData(format!(
                                "skinned instance {i}: baked clip {c} of {} (a clip holds whole frames, at least two)",
                                scene.objects.baked_clips.len()
                            )));
                        }
                    }
                    if s.deformed.is_some() {
                        self.rw.instances.skinned_scratch.offsets = offsets;
                        return Err(RenderError::InvalidData(format!(
                            "skinned instance {i}: a baked clip and deformed vertices"
                        )));
                    }
                }
                None if s.palette as usize >= offsets.len() => {
                    let count = offsets.len();
                    self.rw.instances.skinned_scratch.offsets = offsets;
                    return Err(RenderError::InvalidHandle(format!(
                        "skinned instance {i}: palette {} of {count}",
                        s.palette,
                    )));
                }
                None => {}
            }
        }
        // The clips the skinned instances and the crowds play, now or the
        // frame before (marked, not inserted one by one); the crowds'
        // members were read once, by their tables.
        let mut marked = std::mem::take(&mut self.rw.instances.skinned_scratch.marked);
        marked.clear();
        marked.extend_from_slice(&crowds.played);
        marked.resize(scene.objects.baked_clips.len(), false);
        let mark = |b: &skin::BakedPose| {
            for c in [b.clip, b.previous_clip] {
                if let Some(m) = marked.get_mut(c as usize) {
                    *m = true;
                }
            }
        };
        scene
            .objects
            .skinned_instances
            .iter()
            .filter_map(|s| s.baked.as_ref())
            .for_each(mark);
        // And the clips crowds' impostors are baked from.
        for i in scene
            .objects
            .crowds
            .iter()
            .filter_map(|c| c.impostor.as_ref())
        {
            if let Some(m) = marked.get_mut(i.clip as usize) {
                *m = true;
            }
        }
        let used: std::collections::BTreeSet<u32> = marked
            .iter()
            .enumerate()
            .filter(|(_, m)| **m)
            .map(|(i, _)| i as u32)
            .collect();
        self.rw.instances.skinned_scratch.marked = marked;
        let baked_joints: usize = used
            .iter()
            .map(|&i| scene.objects.baked_clips[i as usize].frames.len())
            .sum();
        if baked_joints + matrices.len() > MAX_JOINTS {
            self.rw.instances.skinned_scratch.offsets = offsets;
            return Err(RenderError::InvalidData(format!(
                "{} joints in the frame's palettes and bakes (at most {MAX_JOINTS})",
                baked_joints + matrices.len()
            )));
        }
        let vat = if self.world.crowd_indirect {
            crate::crowd::vat::plan(scene, crowds, baked_joints * 3, |id| {
                let m = &self.rw.cache.materials[id];
                m.shader.is_none() && !m.dissolve && !m.transparent && !m.transmissive
            })
        } else {
            Default::default()
        };
        self.rw
            .instances
            .palette
            .prepare_bakes(&self.device, &self.queue, scene, &used, vat);
        let mut order = std::mem::take(&mut self.rw.instances.skinned_scratch.order);
        order.clear();
        order.extend(0..scene.objects.skinned_instances.len());
        // A (mesh, material)'s casters first, its non-casters a batch of
        // their own (left out of the shadow passes).
        og_core::sort::sort_by_key(&mut order, |&i| {
            let s = &scene.objects.skinned_instances[i];
            (
                s.mesh,
                s.material,
                !s.cast_shadows,
                s.fx.hidden_steps() != 0 || s.fx.sightlines != 0,
                views::layer_of(&scene.objects.skinned_layers, i),
                mirrors(&s.transform),
            )
        });
        let mut batches: Vec<Batch> = Vec::new();
        let mut data = Vec::with_capacity(order.len());
        // Each drawn instance, its mesh's bounds, its clip's box and its
        // morphs' reach: what its own box is made of.
        let mut boxed = Vec::with_capacity(order.len());
        let mut origins = Vec::with_capacity(order.len());
        // Persistent `(mesh, mesh_rev, baked_clip, clip_hash)` bounding-box cache
        // across frames so `skin::clip_box` is never recomputed on unchanged clips.
        if self.rw.instances.skinned_clip_boxes.len() > 2048 {
            self.rw.instances.skinned_clip_boxes.clear();
        }
        let mut pre_skin: Vec<crate::mesh::pre_skin::PreSkinJob> = Vec::new();
        let mut pre_skin_cache = std::collections::HashMap::new();
        let mut pending_garments: Vec<(usize, u32, usize)> = Vec::new();
        let mut pending_pre_skin_refs: Vec<(usize, usize)> = Vec::new();
        let mut reserved_gpu_slots: usize = 0;
        let mut previous_slots = Vec::new();
        let mut baked_moved = false;
        let taa = self.info.antialias.temporal() || scene.look.post.motion_blur.is_some();
        let joint_boxes = &self.rw.cache.joint_boxes;
        for &i in &order {
            let s = &scene.objects.skinned_instances[i];
            let (mesh, material, cast) = (s.mesh.index(), s.material.index(), s.cast_shadows);
            // Fading in (`InstanceFx::reveal`): a batch of its own, whose
            // casters draw the fragment the dither cuts.
            let reveal = s.fx.hidden_steps() != 0 || s.fx.sightlines != 0;
            let layers = views::layer_of(&scene.objects.skinned_layers, i);
            let mirrored = mirrors(&s.transform);
            if self.rw.cache.meshes[mesh].index_count == 0 {
                continue;
            }
            match batches.last_mut() {
                Some(b)
                    if b.mesh == mesh
                        && b.material == material
                        && b.cast == cast
                        && b.reveal == reveal
                        && b.layers == layers
                        && b.faces.mirrored == mirrored =>
                {
                    b.count += 1;
                    b.simulated |= s.deformed.is_some();
                }
                _ => batches.push(Batch {
                    first: data.len() as u32,
                    count: 1,
                    simulated: s.deformed.is_some(),
                    ..self.skinned_batch_of(mesh, material, cast, reveal, layers, mirrored)
                }),
            }
            let (morph_first, targets) = self.rw.cache.morph_ranges[mesh];
            let clip = s.baked.and_then(|b| {
                let key = (
                    mesh,
                    self.rw.cache.meshes[mesh].revision,
                    b.clip,
                    self.rw.instances.palette.baked_hash(b.clip),
                );
                *self
                    .rw
                    .instances
                    .skinned_clip_boxes
                    .entry(key)
                    .or_insert_with(|| {
                        let joints = joint_boxes.get(mesh).map_or(&[][..], Vec::as_slice);
                        skin::clip_box(joints, &scene.objects.baked_clips[b.clip as usize])
                    })
            });
            let reach: f32 = self.rw.cache.morph_reaches[mesh]
                .iter()
                .zip(&s.morph_weights)
                .map(|(r, w)| r * w.abs())
                .sum();
            boxed.push((s, self.rw.cache.meshes[mesh].bounds, clip, reach));
            origins.push(i as u32);
            if let Some(b) = s.baked {
                // Bakes stay in their own buffer; only the previous
                // transform belongs to the frame's dynamic palette.
                let clip = &scene.objects.baked_clips[b.clip as usize];
                let (k, t) = clip.at(b.frame);
                let now = self.rw.instances.palette.baked_offset(b.clip) + k * clip.joints as usize;
                let before = &scene.objects.baked_clips[b.previous_clip as usize];
                let (pk, pt) = before.at(b.previous_frame);
                let then = self.rw.instances.palette.baked_offset(b.previous_clip)
                    + pk * before.joints as usize;
                // Motion effects read it; otherwise a crowd costs its clips alone.
                let mut transform_at = 0;
                if taa {
                    transform_at = matrices.len() + 1;
                    matrices.push(b.previous_transform.to_cols_array_2d());
                    previous_slots.push(b.previous_transform.to_cols_array_2d());
                }
                baked_moved |= b.clip != b.previous_clip
                    || b.frame != b.previous_frame
                    || b.previous_transform != s.transform;
                data.push(skin::SkinnedInstanceGpu {
                    transform: instances::gpu_columns(&s.transform),
                    palette: [now as f32, clip.joints as f32, morph_first as f32, -1.0 - t],
                    morph0: [0.0, 0.0, 0.0, (data.len() + 1) as f32],
                    morph1: [
                        transform_at as f32,
                        then as f32,
                        pt,
                        -(before.joints as f32),
                    ],
                    look: {
                        let [fx_packed, flash_rgb, tint_rgb] = instances::fx_bits(
                            &s.fx,
                            instances::metres(&s.transform)
                                * clip.frames.first().map_or(1.0, instances::metres),
                        );
                        [
                            instances::meta_bits(None, 0.0, s.receive_shadows),
                            fx_packed,
                            flash_rgb,
                            tint_rgb,
                        ]
                    },
                });
                continue;
            }
            let (first, count) = offsets[s.palette as usize];
            // Its weights' slots after the joints (`skin.rs`, the layout);
            // none while every weight is zero.
            let targets_n = targets as usize;
            let mut weights_at = 0.0;
            if targets_n > 0 && s.morph_weights[..targets_n].iter().any(|&w| w != 0.0) {
                weights_at = (matrices.len() + 1) as f32;
                matrices.extend(skin::weight_slots(&s.morph_weights, targets_n));
                let before = scene
                    .objects
                    .previous_morph_weights
                    .get(i)
                    .filter(|_| {
                        scene.objects.previous_morph_weights.len()
                            == scene.objects.skinned_instances.len()
                    })
                    .unwrap_or(&s.morph_weights);
                previous_slots.extend(skin::weight_slots(before, targets_n));
            }
            // Its own vertices (a garment), after its weights.
            let mut deformed_at = 0.0;
            let preskinned_at = 0.0;
            if let Some(d) = s.deformed {
                let Some(now) = scene.objects.deformed_vertices.get(d as usize) else {
                    self.rw.instances.skinned_scratch.offsets = offsets;
                    self.rw.instances.skinned_scratch.order = order;
                    return Err(RenderError::InvalidData(format!(
                        "skinned instance {i}: deformed vertices {d} of {}",
                        scene.objects.deformed_vertices.len()
                    )));
                };
                let n = scene.mesh(s.mesh).map_or(0, |m| m.vertices.len());
                if now.vertex_count() != n || (now.garment.is_none() && now.normals.len() != n) {
                    self.rw.instances.skinned_scratch.offsets = offsets;
                    self.rw.instances.skinned_scratch.order = order;
                    return Err(RenderError::InvalidData(format!(
                        "skinned instance {i}: {} deformed positions and {} normals for a mesh of {n} vertices",
                        now.positions.len(),
                        now.normals.len()
                    )));
                }
                deformed_at = (matrices.len() + 1) as f32;
                let before = scene
                    .objects
                    .previous_deformed_vertices
                    .get(d as usize)
                    .filter(|b| {
                        scene.objects.previous_deformed_vertices.len()
                            == scene.objects.deformed_vertices.len()
                            && b.vertex_count() == n
                            && (b.garment.is_some() || b.normals.len() == n)
                    })
                    .unwrap_or(now);
                if self.world.garments.is_some() && now.garment.is_some() {
                    let slots_needed = n.div_ceil(2);
                    pending_garments.push((data.len(), d, slots_needed));
                    reserved_gpu_slots += slots_needed;
                    deformed_at = 0.0;
                } else {
                    matrices.extend(skin::deformed_slots(now));
                    previous_slots.extend(skin::deformed_slots(before));
                }
            } else if self.world.pre_skin.is_some()
                && self.rw.cache.meshes[mesh].full
                && (count > 0 || weights_at > 0.0)
            {
                let n = scene.mesh(s.mesh).map_or(0, |m| m.vertices.len());
                let slots_needed = n.div_ceil(2);
                if n > 0 {
                    // Current vertices are local; the previous joint palette
                    // is already world-space. Only the jointless morph path
                    // reads the transform, and has a unique weight slot.
                    let key = (mesh, s.palette, weights_at as u32);
                    if let Some(&job_idx) = pre_skin_cache.get(&key) {
                        pending_pre_skin_refs.push((data.len(), job_idx));
                    } else if (matrices.len() + reserved_gpu_slots + slots_needed) * 2 <= MAX_JOINTS
                        && matrices.len() + reserved_gpu_slots + slots_needed + baked_joints
                            <= MAX_JOINTS
                    {
                        let job_idx = pre_skin.len();
                        pre_skin_cache.insert(key, job_idx);
                        pre_skin.push(crate::mesh::pre_skin::PreSkinJob {
                            mesh,
                            vertex_count: n as u32,
                            palette_first: first,
                            palette_count: count,
                            morph_first,
                            morph_targets: targets,
                            weights_slot: weights_at as u32,
                            out_slot: 0,
                            transform: s.transform,
                        });
                        reserved_gpu_slots += slots_needed;
                        pending_pre_skin_refs.push((data.len(), job_idx));
                    }
                }
            }
            data.push(skin::SkinnedInstanceGpu {
                transform: instances::gpu_columns(&s.transform),
                palette: [
                    first as f32,
                    count as f32,
                    morph_first as f32,
                    targets as f32,
                ],
                morph0: [
                    weights_at,
                    deformed_at,
                    preskinned_at,
                    (data.len() + 1) as f32,
                ],
                morph1: [0.0; 4],
                look: {
                    let [fx_packed, flash_rgb, tint_rgb] = instances::fx_bits(
                        &s.fx,
                        instances::metres(&s.transform)
                            * scene.objects.joint_palettes[s.palette as usize]
                                .matrices
                                .first()
                                .map_or(1.0, instances::metres),
                    );
                    [
                        instances::meta_bits(None, 0.0, s.receive_shadows),
                        fx_packed,
                        flash_rgb,
                        tint_rgb,
                    ]
                },
            });
        }
        let palettes = &scene.objects.joint_palettes;
        let boxes = og_lanes::map(
            og_lanes::Site::Cull,
            &boxed,
            8,
            |&(s, bind, clip, reach)| {
                let joints = joint_boxes.get(s.mesh.index());
                let palette = match s.baked {
                    Some(_) => &[],
                    None => palettes[s.palette as usize].matrices.as_slice(),
                };
                let joints = joints.map_or(&[][..], Vec::as_slice);
                skin::skinned_box(s, bind, joints, palette, clip, reach)
            },
        );
        // Each batch's reach: the box of its instances' posed boxes.
        for b in &mut batches {
            b.reach = boxes[b.first as usize..(b.first + b.count) as usize]
                .iter()
                .copied()
                .reduce(|(lo, hi), (l, h)| (lo.min(l), hi.max(h)));
        }
        // Assign GPU-only garment and pre-skin output slots after all CPU
        // matrices/weights so zero bytes are never uploaded from CPU to GPU.
        let mut total_slots = matrices.len();
        for (data_idx, d, slots_needed) in pending_garments {
            let out_slot = total_slots as u32;
            garments.push((d, out_slot));
            data[data_idx].morph0[1] = (out_slot + 1) as f32;
            total_slots += slots_needed;
        }
        let mut pre_skin_slots = vec![0u32; pre_skin.len()];
        for (job_idx, job) in pre_skin.iter_mut().enumerate() {
            let out_slot = total_slots as u32;
            job.out_slot = out_slot;
            pre_skin_slots[job_idx] = out_slot;
            total_slots += (job.vertex_count as usize).div_ceil(2);
        }
        for (data_idx, job_idx) in pending_pre_skin_refs {
            data[data_idx].morph0[2] = (pre_skin_slots[job_idx] + 1) as f32;
        }
        self.rw.instances.skinned_scratch.offsets = offsets;
        self.rw.instances.skinned_scratch.order = order;
        if total_slots + baked_joints > MAX_JOINTS {
            return Err(RenderError::InvalidData(format!(
                "{} joints, blendshape weight and deformed vertex slots in the frame's palette (at most {MAX_JOINTS})",
                total_slots + baked_joints
            )));
        }
        Ok(SkinnedFrame {
            batches,
            garments,
            pre_skin,
            data,
            boxes,
            origins,
            matrices,
            total_slots,
            previous_slots,
            baked_moved,
        })
    }

    /// Drops the pre-skinning of the instances no pass of a GPU-culled
    /// frame may draw (`mesh/pre_skin.rs`): one whose posed box is in none
    /// of the cull's `passes` (on their layers, inside their tested
    /// planes) and that no CPU-culled list copied (the views', the
    /// probes'). Their `records` (`batches` over the first ones, then the
    /// lists' copies, each naming its original in `morph0[3]`) then skin
    /// in the vertex stage, as any skinned instance without a job: a pass
    /// that draws one anyway draws it. Each job skins its current and its
    /// previous pose from the frame's palettes, so one that resumes gives
    /// the same motion as if it had never stopped.
    pub(crate) fn drop_unseen_pre_skin(
        frame: &mut SkinnedFrame,
        batches: &[Batch],
        records: &mut [skin::SkinnedInstanceGpu],
        passes: &[crate::cull_gpu::CullPass],
    ) {
        if frame.pre_skin.is_empty() {
            return;
        }
        let originals = frame.boxes.len();
        let volumes: Vec<(&[glam::Vec4], u32)> = passes
            .iter()
            .map(|p| (crate::cull_gpu::tested(&p.planes), p.layers))
            .collect();
        let mut seen = vec![false; originals];
        for b in batches {
            let range = b.first as usize..(b.first + b.count) as usize;
            for (s, pose) in seen
                .iter_mut()
                .zip(&frame.boxes)
                .skip(range.start)
                .take(range.len())
            {
                *s = volumes.iter().any(|&(planes, layers)| {
                    b.layers & layers != 0 && instances::reaches(Some(*pose), planes)
                });
            }
        }
        for r in records.iter().skip(originals) {
            if let Some(s) = seen.get_mut((r.morph0[3] as usize).wrapping_sub(1)) {
                *s = true;
            }
        }
        // The jobs a seen instance reads (by their output slot).
        let mut kept: Vec<u32> = records[..originals.min(records.len())]
            .iter()
            .zip(&seen)
            .filter(|&(r, &s)| s && r.morph0[2] > 0.0)
            .map(|(r, _)| r.morph0[2] as u32 - 1)
            .collect();
        og_core::sort::sort(&mut kept);
        kept.dedup();
        frame
            .pre_skin
            .retain(|j| kept.binary_search(&j.out_slot).is_ok());
        for r in records.iter_mut() {
            if r.morph0[2] > 0.0 && kept.binary_search(&(r.morph0[2] as u32 - 1)).is_err() {
                r.morph0[2] = 0.0;
            }
        }
    }

    /// The skinned batches the camera sees: instances whose posed box
    /// touches `frustum`, appended to `frame.data` as new runs.
    /// Only the batches on a layer of `layers` (`views.rs`). With `seen`
    /// (the cull record's, per skinned instance), what it made of each.
    pub(crate) fn cull_skinned(
        frame: &mut SkinnedFrame,
        frustum: &Frustum,
        layers: u32,
        mut seen: Option<&mut [crate::Culled]>,
    ) -> (Vec<Batch>, u32) {
        let SkinnedFrame {
            batches,
            data,
            boxes,
            origins,
            ..
        } = frame;
        let mut record = |k: usize, c: crate::Culled| {
            if let Some(v) = seen
                .as_deref_mut()
                .and_then(|s| s.get_mut(origins[k] as usize))
            {
                *v = c;
            }
        };
        let mut visible = Vec::new();
        let mut culled = 0;
        for b in batches.iter() {
            let members = b.first as usize..(b.first + b.count) as usize;
            if b.layers & layers == 0 {
                members.for_each(|k| record(k, crate::Culled::Layer));
                continue;
            }
            let first = data.len() as u32;
            for k in members {
                let (lo, hi) = boxes[k];
                if frustum.intersects_box(lo, hi) {
                    let d = data[k];
                    data.push(d);
                    record(k, crate::Culled::Drawn);
                } else {
                    culled += 1;
                    record(k, crate::Culled::OutsideView);
                }
            }
            let count = data.len() as u32 - first;
            if count > 0 {
                visible.push(Batch { first, count, ..*b });
            }
        }
        (visible, culled)
    }
}

impl Renderer {
    /// A skinned batch of `material` on `mesh` with no instance yet.
    pub(crate) fn skinned_batch_of(
        &self,
        mesh: usize,
        material: usize,
        cast: bool,
        reveal: bool,
        layers: u32,
        mirrored: bool,
    ) -> Batch {
        let m = &self.rw.cache.materials[material];
        Batch {
            mesh,
            material,
            first: 0,
            count: 0,
            faces: Faces {
                side: m.side,
                mirrored,
            },
            transparent: m.transparent,
            blend: m.blend,
            physical: m.physical.is_some(),
            coat: Coat::bare(m),
            transmissive: m.transmissive,
            dissolve: m.dissolve || reveal,
            effects: m.effects,
            shader: m.shader,
            lean: false,
            reveal,
            // (A skinned batch says nothing of it: `Batch::own_weather`.)
            worn: false,
            moves: true,
            compact: false,
            array: m.array.is_some(),
            foliage: false,
            simulated: false,
            cast,
            layers,
            reach: None,
            crowd: None,
        }
    }
}
