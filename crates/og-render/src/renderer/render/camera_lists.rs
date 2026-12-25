//! The main camera's lists: the frame's visibility stage opened, the
//! camera's opaque list (the GPU cull's main and occluder passes, or culled
//! on the CPU), its meshlet view, its transparent meshes back to front, and
//! whether its OIT pass runs.

use super::*;

pub(super) struct PlanCameraListsInputs<'a> {
    pub scene: &'a RenderScene,
    pub camera: &'a Camera,
    pub cam: &'a frame::CameraFrame,
    pub view_frustum: &'a Frustum,
    pub batches: &'a [Batch],
    pub gpu_cull: bool,
    pub cull_n: u32,
    pub meshlet_items: u64,
    pub meshlet_max: u64,
    pub meshlet_taken: Vec<u32>,
    pub spheres: &'a [(Vec3, f32)],
    pub transforms: &'a mut Vec<instances::GpuTransform>,
    pub origins: &'a mut Vec<u32>,
    pub submission: &'a [u32],
    pub sprite_frame: &'a sprites::SpriteFrame,
    pub skinned_visible: &'a [Batch],
    pub skinned_culled: u32,
    pub oit_frame: Option<oit::Oit>,
    pub oit_candidates: bool,
}

pub(super) struct PlanCameraListsOutputs {
    pub vis: FrameVisibility,
    pub cull_inside: CullScratch,
    pub mask: u32,
    pub oit_mode: Option<oit::Oit>,
    pub main_list: DrawList,
    pub culled: u32,
    pub blended_list: DrawList,
}

impl Renderer {
    /// Culls and sorts the main camera's meshes.
    #[allow(clippy::too_many_lines)]
    pub(super) fn plan_camera_lists(
        &mut self,
        PlanCameraListsInputs {
            scene,
            camera,
            cam,
            view_frustum,
            batches,
            gpu_cull,
            cull_n,
            meshlet_items,
            meshlet_max,
            mut meshlet_taken,
            spheres,
            transforms,
            origins,
            submission,
            sprite_frame,
            skinned_visible,
            skinned_culled,
            oit_frame,
            oit_candidates,
        }: PlanCameraListsInputs<'_>,
    ) -> PlanCameraListsOutputs {
        // The GPU cull's passes and the meshlet dispatch's views
        // (frame_visibility.rs), registered by every view below in order.
        let mut vis = FrameVisibility::new(scene.frame.camera_layers, (meshlet_items, meshlet_max));
        // Lent to every CPU cull of this frame, given back after the last.
        let mut cull_inside = std::mem::take(&mut self.rw.visibility.cull_inside);
        cull_inside.whole.clear();
        // Occlusion needs a batch that can occlude and an earlier frame's
        // camera visibility (its visible occluders); without them the
        // occluders' depth, the pyramid and the occlusion test are skipped.
        let occlusion = gpu_cull
            && !self.rw.visibility.lean
            && self
                .rw
                .visibility
                .gpu_cull
                .as_ref()
                .is_some_and(|gc| gc.primed())
            && self.rw.phases.summary().any_occluder;
        // The main camera's layers (views.rs).
        let mask = scene.frame.camera_layers;
        // The cull record's verdicts on the sorted instances: the CPU
        // cull's and the transparent sort's below (the GPU's land later).
        let mut record = self
            .rw
            .visibility
            .records
            .as_mut()
            .and_then(|r| r.frame.take());
        let mut verdict = |k: usize, c: Culled| {
            if let Some(v) = record
                .as_mut()
                .and_then(|f| f.record.instances.get_mut(submission[k] as usize))
            {
                *v = c;
            }
        };
        let bindless = self.lit.bindless.as_ref().filter(|bt| {
            gpu_cull
                && self
                    .rw
                    .visibility
                    .gpu_cull
                    .as_ref()
                    .is_some_and(|gc| gc.uses_first_instance())
                && bt.bind_group().is_some()
        });
        let (mut main_list, mut culled) = if gpu_cull {
            let g = vis.gpu_pass(cull_gpu::PassKind::Main, view_frustum, None, None);
            if occlusion {
                vis.gpu_pass(cull_gpu::PassKind::Occluders, view_frustum, None, None);
            }
            // The meshlet path draws its batches itself; the camera's
            // layers still decide (a batch off them draws nothing there).
            meshlet_taken.retain(|&b| batches[b as usize].layers & mask != 0);
            let meshlet_hash =
                og_core::hash::hash_words(meshlet_taken.iter().map(|&b| u64::from(b)));
            let slab_rev = self
                .rw
                .cache
                .mesh_allocator
                .as_ref()
                .map_or(0, crate::MeshAllocator::revision);
            let list_key = crate::renderer::phases::OpaqueListKey {
                scene_id: scene.id(),
                structure_rev: self.rw.instances.sorted.revisions().structure,
                batches_rev: self.rw.phases.batches.revision,
                asset_rev: self.rw.cache.asset_rev,
                slab_rev,
                mask,
                meshlet_hash,
                bindless_ready: bindless.is_some(),
                bindless_pipe_mask: bindless.map_or(0, |bt| bt.lit_ready_mask(self.frame_features)),
                frame_features: self.frame_features,
                lightmap_rev: self.lights.lightmaps.revision(),
            };
            if self.rw.phases.opaque.list_key != Some(list_key) {
                let can_bindless = |batch: &Batch| -> bool {
                    let Some(bt) = bindless else {
                        return false;
                    };
                    !batch.physical
                        && batch.takes_bindless(&self.rw.cache.materials[batch.material])
                        && Self::lightmap_family(&self.lights.lightmaps, batch, false).is_none()
                        && bt
                            .pipeline(batch.faces, batch.effects, self.frame_features)
                            .is_some()
                };
                let slab_of = |batch: &Batch| -> Option<crate::SlabId> {
                    if batch.foliage || batch.simulated {
                        return None;
                    }
                    self.rw.cache.meshes[batch.mesh]
                        .mdi_slot()
                        .map(|(slab, _, _)| slab)
                };
                let mut all_opaque: Vec<(u32, u32, u32)> = batches
                    .iter()
                    .enumerate()
                    .filter(|&(i, b)| {
                        !b.transparent
                            && b.layers & mask != 0
                            && meshlet_taken.binary_search(&(i as u32)).is_err()
                    })
                    .map(|(i, b)| (i as u32, b.first, b.count))
                    .collect();
                sort_opaque_ranges(&mut all_opaque, batches, can_bindless, slab_of);
                let bindless_count = all_opaque
                    .iter()
                    .take_while(|&&(id, _, _)| can_bindless(&batches[id as usize]))
                    .count();
                self.rw.phases.opaque.sorted_opaque.clear();
                self.rw
                    .phases
                    .opaque
                    .sorted_opaque
                    .extend(all_opaque.iter().map(|&(id, _, _)| id));
                self.rw.phases.opaque.bindless_count = bindless_count;
                self.rw.phases.opaque.list_key = Some(list_key);
                self.rw.phases.opaque.opaque_gen = self.rw.phases.opaque.opaque_gen.wrapping_add(1);
                self.rw.phases.opaque.frame_key = None;
            }
            let planes = cull_gpu::tested(view_frustum.planes());
            let frustum_hash = og_core::hash::hash_words(
                planes
                    .iter()
                    .flat_map(|p| p.to_array())
                    .map(|f| u64::from(f.to_bits())),
            );
            let mdi_enabled = self.mdi_slabs_enabled() && bindless.is_some();
            let frame_key = crate::renderer::phases::OpaqueFrameKey {
                opaque_gen: self.rw.phases.opaque.opaque_gen,
                bounds_rev: self.rw.instances.sorted.revisions().bounds,
                cull_n,
                pass_index: g,
                frustum_hash,
                mdi_enabled,
            };
            if self.rw.phases.opaque.frame_key != Some(frame_key) {
                let offset = (g + 1) * cull_n;
                let bindless_count = self.rw.phases.opaque.bindless_count;
                self.rw.phases.opaque.last_ranges.clear();
                self.rw.phases.opaque.last_scene_draws.clear();
                for (pos, &id) in self.rw.phases.opaque.sorted_opaque.iter().enumerate() {
                    let b = &batches[id as usize];
                    if !b.reaches(planes) {
                        continue;
                    }
                    self.rw
                        .phases
                        .opaque
                        .last_ranges
                        .push((id, offset + b.first, b.count));
                    if mdi_enabled
                        && pos < bindless_count
                        && !b.foliage
                        && !b.simulated
                        && self.rw.cache.meshes[b.mesh].blocks.is_none()
                        && let Some((_, first, base)) = self.rw.cache.meshes[b.mesh].mdi_slot()
                    {
                        self.rw
                            .phases
                            .opaque
                            .last_scene_draws
                            .push((g, id, first, base));
                    }
                }
                self.rw.phases.opaque.frame_key = Some(frame_key);
            }
            vis.scene_draws
                .extend_from_slice(&self.rw.phases.opaque.last_scene_draws);
            (
                DrawList {
                    ranges: self.rw.phases.opaque.last_ranges.clone(),
                    indirect: Some(g),
                    ..DrawList::default()
                },
                0,
            )
        } else {
            let (mut list, culled) = self.cull(
                batches,
                spheres,
                transforms,
                origins,
                &mut cull_inside,
                view_frustum,
                true,
                |b| !b.transparent && b.layers & mask != 0,
            );
            for b in batches.iter().filter(|b| !b.transparent) {
                let first = b.first as usize;
                let members = &cull_inside.inside[first..first + b.count as usize];
                for (j, &inside) in members.iter().enumerate() {
                    verdict(
                        first + j,
                        match (b.layers & mask != 0, inside) {
                            (false, _) => Culled::Layer,
                            (true, true) => Culled::Drawn,
                            (true, false) => Culled::OutsideView,
                        },
                    );
                }
            }
            let slab_of = |batch: &Batch| -> Option<crate::SlabId> {
                if batch.foliage || batch.simulated {
                    return None;
                }
                self.rw.cache.meshes[batch.mesh]
                    .mdi_slot()
                    .map(|(slab, _, _)| slab)
            };
            sort_opaque_ranges(&mut list.ranges, batches, |_| false, slab_of);
            (list, culled)
        };
        main_list.blocks = self.blocks_in_view(&main_list, batches, view_frustum);
        for &b_index in &self.rw.phases.batches.transparent_runs {
            let b = &batches[b_index as usize];
            if b.layers & mask != 0 {
                continue;
            }
            for k in b.first as usize..(b.first + b.count) as usize {
                verdict(k, Culled::Layer);
            }
        }
        // The meshlet dispatch's views: the camera's, then one per
        // reflection, view, probe face and shadow pass that fits
        // (`meshlet_view`: its index, 0 none: that pass keeps its list).
        vis.camera(meshlet_gpu::MeshletView::camera(
            &scene.frame.camera,
            view_frustum.planes(),
            std::mem::take(&mut meshlet_taken),
            self.height,
        ));
        let (blended_list, blended_culled) = self.sort_transparent(
            batches,
            spheres,
            submission,
            transforms,
            origins,
            view_frustum,
            camera.position,
            cam.forward,
            mask,
            &sprites::depths(&sprite_frame.billboards),
            |k, inside| {
                verdict(
                    k,
                    match inside {
                        true => Culled::Drawn,
                        false => Culled::OutsideView,
                    },
                )
            },
        );
        if let (Some(records), Some(f)) = (self.rw.visibility.records.as_mut(), record) {
            records.frame = Some(f);
        }
        culled += blended_culled + skinned_culled;
        // The OIT pass runs when the main camera draws a blended surface
        // after culling (`oit_frame` says the frame may). Allocate the OIT
        // arena lazily only once blended draws survive culling.
        let oit_mode = oit_frame
            .filter(|_| {
                blended_list
                    .ranges
                    .iter()
                    .any(|r| batches[r.0 as usize].blend)
                    || skinned_visible.iter().any(|b| b.transparent && b.blend)
                    || oit_candidates
            })
            .map(|_| {
                self.oit.frame_mode(
                    &self.device,
                    &self.queue,
                    self.width,
                    self.height,
                    self.samples,
                    blended_list
                        .ranges
                        .iter()
                        .any(|r| batches[r.0 as usize].transmissive)
                        || skinned_visible.iter().any(|b| b.transmissive),
                )
            });
        PlanCameraListsOutputs {
            vis,
            cull_inside,
            mask,
            oit_mode,
            main_list,
            culled,
            blended_list,
        }
    }

    /// The batches of `list` that draw a few copies of a big mesh, and which
    /// of its blocks `frustum` touches. Their draws read the sorted
    /// instances, not those a GPU cull kept: a block in view has its copy in
    /// view.
    fn blocks_in_view(
        &self,
        list: &DrawList,
        batches: &[Batch],
        frustum: &Frustum,
    ) -> Vec<(u32, Vec<std::ops::Range<u32>>)> {
        const MOST_COPIES: u32 = 4;
        let mut out: Vec<_> = (list.ranges.iter())
            .filter_map(|&(id, _, _)| {
                let b = &batches[id as usize];
                let blocks = self.rw.cache.meshes[b.mesh].blocks.as_ref()?;
                // What the GPU moves, or a shader of the game's, may lie
                // outside its box.
                let still = b.reach.is_some() && b.shader.is_none() && !b.foliage && !b.simulated;
                if !still || b.count > MOST_COPIES {
                    return None;
                }
                let places = self.rw.instances.sorted.transforms_of(b.first, b.count);
                let ranges = blocks.in_view(places, |lo, hi| frustum.intersects_box(lo, hi));
                Some((id, ranges))
            })
            .collect();
        out.sort_unstable_by_key(|x| x.0);
        out
    }
}

pub(super) fn sort_opaque_ranges(
    ranges: &mut [(u32, u32, u32)],
    batches: &[Batch],
    mut is_bindless: impl FnMut(&Batch) -> bool,
    slab_of: impl Fn(&Batch) -> Option<crate::SlabId>,
) {
    ranges.sort_unstable_by_key(|&(b, _, _)| {
        let batch = &batches[b as usize];
        if is_bindless(batch) {
            (
                0u8,
                false,
                None,
                batch.faces,
                batch.effects,
                false,
                false,
                false,
                false,
                slab_of(batch).map_or(usize::MAX, |s| s.0 as usize),
                batch.mesh,
                b,
            )
        } else {
            (
                1u8,
                batch.physical,
                batch.shader,
                batch.faces,
                batch.effects,
                batch.lean,
                batch.dissolve,
                batch.compact,
                batch.array,
                batch.material,
                batch.mesh,
                b,
            )
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stub_batch(mesh: usize, material: usize) -> Batch {
        Batch {
            mesh,
            material,
            first: 0,
            count: 1,
            transparent: false,
            blend: false,
            transmissive: false,
            faces: Faces::from(Side::Front),
            effects: true,
            shader: None,
            physical: false,
            coat: Coat::No,
            lean: false,
            dissolve: false,
            reveal: false,
            worn: false,
            compact: false,
            array: false,
            foliage: false,
            simulated: false,
            cast: true,
            layers: 1,
            reach: None,
            crowd: None,
        }
    }

    #[test]
    fn bindless_sort_preserves_contiguous_mesh_batch_runs_for_mdi() {
        // SortedInstances::rebuild orders batches by (mesh, material), so
        // mesh 0 gets batches 0, 1, 2 across distinct materials 10, 20, 30,
        // and mesh 1 gets batches 3, 4 across materials 10, 20.
        let batches = vec![
            stub_batch(0, 10),
            stub_batch(0, 20),
            stub_batch(0, 30),
            stub_batch(1, 10),
            stub_batch(1, 20),
        ];
        let mut ranges: Vec<(u32, u32, u32)> = (0..5).map(|b| (b, 0, 1)).collect();
        sort_opaque_ranges(&mut ranges, &batches, |_| true, |_| Some(crate::SlabId(0)));
        let order: Vec<u32> = ranges.iter().map(|r| r.0).collect();
        assert_eq!(order, vec![0, 1, 2, 3, 4]);
    }
}
