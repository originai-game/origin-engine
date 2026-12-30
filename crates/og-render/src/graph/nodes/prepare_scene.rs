//! Stage 1 node: world init, batches, crowds, skinned culling, camera,
//! temporal marking, reflections, and secondary view/probe culling.

use super::super::*;

impl Renderer {
    #[allow(clippy::too_many_lines)]
    pub(in crate::renderer::render) fn node_prepare_scene(
        &mut self,
        scene: &RenderScene,
        stages: &mut Stages,
    ) -> Result<(ScenePrepBoard, Option<crate::deferred::FramePolicy>), RenderError> {
        self.make_world(scene, false);
        self.world.wind_field.prepare(
            &self.device,
            &self.queue,
            scene,
            self.temporal.history.previous_wind,
        );
        self.world.trample.prepare(&self.device, &self.queue, scene);
        self.refresh_foliage_bounds(scene);
        let samples = self.samples;
        let pixel = self.prepare_frame_resources(scene);
        let samples_changed = (cfg!(not(target_arch = "wasm32")) && self.samples != samples)
            .then(|| crate::deferred::FramePolicy::open(true));
        let (probe_frame, active_probes) = self.prepare_frame_probes(scene);
        #[cfg(feature = "frame-bench")]
        let start = og_lanes::bench::now();
        let (mut batches, sorted_instances) = self.build_batches(scene)?;
        #[cfg(feature = "frame-bench")]
        og_lanes::bench::span("build_batches", start, og_lanes::bench::now());
        let mut ahead = Self::ahead_batches(
            &self.rw.cache.meshes,
            &self.rw.cache.materials,
            scene,
            &batches,
            self.rw.instances.sorted.ahead(),
        );
        let awaited = self.rw.instances.sorted.awaited();
        ahead.extend(awaited.iter().map(|d| self.draws_batch(scene, d)));
        if !scene.objects.prepare.is_empty() {
            let pairs: Vec<instances::Ahead> = scene
                .objects
                .prepare
                .iter()
                .filter(|(mesh, material)| {
                    mesh.index() < self.rw.cache.meshes.len()
                        && material.index() < self.rw.cache.materials.len()
                })
                .map(|&(mesh, material)| instances::Ahead {
                    mesh: mesh.index(),
                    material: material.index(),
                    cast: true,
                    mirrored: false,
                })
                .collect();
            ahead.extend(Self::ahead_batches(
                &self.rw.cache.meshes,
                &self.rw.cache.materials,
                scene,
                &[],
                &pairs,
            ));
        }
        let instances::Sorted {
            transforms,
            mut spheres,
            submission,
            mut sphere_box,
            revisions: sorted_revisions,
            changed: sorted_changed,
            still: sorted_still,
            objects_moved,
            content: sorted_content,
        } = sorted_instances;
        Self::note_moves(scene, &mut batches, &submission, objects_moved);
        let debris_instances = crate::debris::instances(scene);
        let mut debris_saved_spheres = Vec::new();
        if !debris_instances.is_empty() {
            for (s, &i) in submission.iter().enumerate().take(spheres.len()) {
                if i == u32::MAX {
                    continue;
                }
                if let Some(&(p, _)) = debris_instances.get(&i) {
                    debris_saved_spheres.push((s as u32, spheres[s]));
                    spheres[s] = scene.objects.debris[p].sphere();
                }
            }
            for b in &mut batches {
                let members = b.first as usize..(b.first + b.count) as usize;
                if submission[members.clone()]
                    .iter()
                    .any(|i| debris_instances.contains_key(i))
                {
                    b.reach = instances::fold_box(None, spheres[members].iter().copied());
                    b.moves = true;
                }
            }
            sphere_box = batches
                .iter()
                .filter_map(|b| b.reach)
                .fold(None, |acc, r| match acc {
                    Some((lo, hi)) => Some((lo.min(r.0), hi.max(r.1))),
                    None => Some(r),
                });
        }
        let mut origins = std::mem::take(&mut self.rw.instances.origins_scratch);
        origins.clear();
        origins.extend_from_slice(&submission);
        if let Some(records) = self.rw.visibility.records.as_mut() {
            let f = records.frame.get_or_insert_default();
            f.begin(self.temporal.frame_index, scene);
            self.rw
                .instances
                .sorted
                .record_left_out(scene, &mut f.record.instances);
        }
        self.prepare_full_meshes(scene, &batches);
        stages.end("batches");

        let crowd_motion = self.info.antialias.temporal() || scene.look.post.motion_blur.is_some();
        let mut crowd_frame = self.build_crowds(scene, crowd_motion)?;
        stages.end("crowd tables");
        let mut skinned = self.build_skinned(scene, &mut crowd_frame)?;
        let palette = &self.rw.instances.palette;
        crowd_frame.place_clips(&|c| palette.baked_offset(c));
        stages.end("skinned");

        let scene_water: &[crate::WaterBody] = &scene.world.water;
        let (aspect, temporal, camera, cam, view_frustum) = self.prepare_frame_camera(scene);
        let opaque_over = self.has_opaque_plate_over(scene);
        let taa = self.temporal() == TemporalResolve::Taa && !opaque_over;
        self.marking = match (
            taa,
            self.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND),
        ) {
            (false, _) => crate::post::reactive::Marking::None,
            (true, true) => crate::post::reactive::Marking::Attached,
            (true, false) => crate::post::reactive::Marking::Pass,
        };
        let smaa_t2x = self.temporal() == TemporalResolve::SmaaT2x && !opaque_over;
        let (volumetric_fog, underwater, reflections) =
            self.prepare_frame_reflections(scene, scene_water, &camera, &cam, &aspect);
        // Decide before pipeline warmup and refraction allocation, not just at draw time.
        let water_visible = !scene_water.is_empty()
            && (underwater.is_some()
                || !probe_frame.due.is_empty()
                || scene_water.iter().any(|w| water::in_view(w, cam.view_proj)));
        let batches::CrowdPlan {
            frame: crowd_frame,
            batches: crowd_batches,
            previous: crowd_previous,
            gpu: crowd_gpu,
            cpu_cards,
        } = self.plan_crowds(
            scene,
            crowd_frame,
            crowd_motion,
            probe_frame.due.is_empty(),
            &mut skinned,
        )?;
        skinned.baked_moved |= crowd_frame.moved;
        let (view_plans, view_skinned) = self.prepare_view_culling(scene, &camera, &mut skinned);
        let (probe_faces, probe_skinned) =
            self.prepare_probe_culling(&probe_frame, &active_probes, &camera, &mut skinned);
        let (mut skinned_visible, skinned_culled) = Self::cull_skinned(
            &mut skinned,
            &view_frustum,
            scene.frame.camera_layers,
            self.rw
                .visibility
                .records
                .as_mut()
                .and_then(|r| r.frame.as_mut())
                .map(|f| &mut f.record.skinned[..]),
        );
        let mut skinned_batches = std::mem::take(&mut skinned.batches);
        let skinned_plain = skinned_batches.len();
        if crowd_gpu {
            let stood = || {
                let drawn = crowd_batches.iter().zip(&crowd_frame.draws);
                drawn.filter(|(_, d)| d.stood).map(|(b, _)| Batch { ..*b })
            };
            skinned_batches.extend(stood());
            skinned_visible.extend(stood());
        }
        let skinned_data = std::mem::take(&mut skinned.data);
        let joint_matrices = std::mem::take(&mut skinned.matrices);
        let skinned_section = skinned.total_slots as u32;
        let joints_drawn = skinned_section + self.rw.instances.palette.baked_len() as u32;
        let (prev_joint_matrices, skinned_motion) =
            if temporal || scene.look.post.motion_blur.is_some() {
                match skin::build_previous(
                    &scene.objects.joint_palettes,
                    &scene.objects.previous_joint_palettes,
                    &scene.objects.skinned_instances,
                    &joint_matrices,
                    &skinned.previous_slots,
                    skinned.total_slots,
                ) {
                    Some((prev, moved)) => (prev, Some(moved)),
                    None => (Vec::new(), None),
                }
            } else {
                (Vec::new(), None)
            };
        let palette_slots = if skinned_motion.is_some() {
            skinned.total_slots * 2
        } else {
            skinned.total_slots
        };
        debug_assert!(crowd_previous.is_none_or(|at| at as usize == palette_slots));
        let has_dynamic_pose = !scene.objects.crowds.is_empty()
            || scene
                .objects
                .deformed_vertices
                .iter()
                .any(|d| d.garment.is_some());
        let pose_key = if has_dynamic_pose {
            None
        } else {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            skinned_data.len().hash(&mut h);
            joint_matrices.len().hash(&mut h);
            scene.objects.deformed_vertices.len().hash(&mut h);
            if !skinned_data.is_empty() {
                h.write(bytemuck::cast_slice(&skinned_data));
            }
            if !joint_matrices.is_empty() {
                h.write(bytemuck::cast_slice(&joint_matrices));
            }
            for d in &scene.objects.deformed_vertices {
                d.positions.len().hash(&mut h);
                d.normals.len().hash(&mut h);
                h.write(bytemuck::cast_slice(&d.positions));
                h.write(bytemuck::cast_slice(&d.normals));
            }
            Some(h.finish())
        };
        let view_key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::hash::DefaultHasher::new();
            h.write(bytemuck::bytes_of(&cam.view));
            h.write(bytemuck::bytes_of(&cam.proj));
            (self.width, self.height).hash(&mut h);
            h.finish()
        };
        self.temporal.history.revisions.instances = sorted_revisions;
        self.temporal.history.revisions.resource = (
            scene.material_serial(),
            scene.meshlet_serial(),
            scene.stream_serial,
        );
        match pose_key {
            Some(key) if self.temporal.history.last_pose_key == Some(key) => {}
            other => {
                self.temporal.history.last_pose_key = other;
                self.temporal.history.revisions.pose =
                    self.temporal.history.revisions.pose.wrapping_add(1);
            }
        }
        if self.temporal.history.last_view_key != Some(view_key) {
            self.temporal.history.last_view_key = Some(view_key);
            self.temporal.history.revisions.view =
                self.temporal.history.revisions.view.wrapping_add(1);
        }
        let revisions = self.temporal.history.revisions;
        stages.end("camera, crowd plan, skinned culling");

        Ok((
            ScenePrepBoard {
                pixel,
                probe_frame,
                active_probes,
                batches,
                ahead,
                transforms,
                spheres,
                submission,
                origins,
                sphere_box,
                revisions,
                sorted_changed,
                sorted_still,
                objects_moved,
                sorted_content,
                debris_instances,
                debris_saved_spheres,
                crowd_frame,
                crowd_previous,
                crowd_gpu,
                cpu_cards,
                skinned,
                skinned_batches,
                skinned_plain,
                skinned_visible,
                skinned_culled,
                skinned_data,
                joint_matrices,
                prev_joint_matrices,
                skinned_motion,
                skinned_section,
                joints_drawn,
                palette_slots,
                aspect,
                temporal,
                camera,
                cam,
                view_frustum,
                taa,
                smaa_t2x,
                volumetric_fog,
                underwater,
                water_visible,
                reflections,
                view_plans,
                view_skinned,
                probe_faces,
                probe_skinned,
            },
            samples_changed,
        ))
    }
}
