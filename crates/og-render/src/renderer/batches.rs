//! Batch construction, culling and pipeline selection.

use super::*;
use crate::pipeline_features::{Features, Variants};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

mod crowds;
mod groups;
mod pipeline_jobs;
mod pipeline_select;
mod skinned;

pub(crate) use crowds::CrowdPlan;
pub(crate) use pipeline_jobs::{Made, variant_job, variants};
use pipeline_jobs::{Slot, Work, deferred};

impl Renderer {
    /// Sorts the instances into (mesh, material) batches
    /// ([`instances::SortedInstances`]: from the last frame's sort while the
    /// submission's keys hold); returns the batches and the sorted
    /// instances (transforms, world bounding spheres, submission indices),
    /// lent to the frame until [`Renderer::restore_sorted`].
    pub(crate) fn build_batches(
        &mut self,
        scene: &RenderScene,
    ) -> Result<(Vec<Batch>, instances::Sorted), RenderError> {
        let mut sort = std::mem::take(&mut self.rw.instances.sorted);
        let (asked, made) = crate::pipeline_counts();
        let idle = asked == made && crate::meshes_deferred() == 0;
        sort.begin_models(scene, idle, |s| self.skinned_part_made(s));
        let (meshes, materials) = (&self.rw.cache.meshes, &self.rw.cache.materials);
        let sorted = sort.update(
            scene,
            meshes.len(),
            |m| (meshes[m].bounds, meshes[m].index_count == 0),
            materials.len(),
            |mesh, material| Self::dequant(meshes, materials, mesh, material),
            |material| materials[material].array.is_some(),
            |material| materials[material].wire_only,
            |draws| self.draws_made(scene, draws),
        );
        self.rw.instances.sorted = sort;
        let sorted = sorted?;
        let runs = self.rw.instances.sorted.runs();
        let key = crate::renderer::phases::BatchesKey {
            scene_id: scene.id(),
            structure_rev: sorted.revisions.structure,
            asset_rev: self.rw.cache.asset_rev,
            material_serial: scene.material_serial(),
            meshlet_serial: scene.meshlet_serial(),
            foliage_serial: scene.foliage_serial(),
            mesh_count: self.rw.cache.meshes.len(),
            material_count: self.rw.cache.materials.len(),
        };
        let cached = &mut self.rw.phases.batches;
        if cached.key == Some(key)
            && cached.style == Some(scene.look.stylise.material)
            && cached.batches.len() == runs.len()
        {
            if cached.bounds_rev != sorted.revisions.bounds {
                for (b, r) in cached.batches.iter_mut().zip(runs) {
                    b.reach = r.reach;
                }
                cached.bounds_rev = sorted.revisions.bounds;
            }
        } else {
            cached.batches.clear();
            cached.batches.reserve(runs.len());
            cached.transparent_runs.clear();
            let mut summary = crate::renderer::phases::BatchSummary::default();
            for (idx, r) in runs.iter().enumerate() {
                let b = Self::batch_of(&self.rw.cache.materials, scene, r);
                let m = &self.rw.cache.materials[b.material];
                if b.transparent {
                    cached.transparent_runs.push(idx as u32);
                }
                if !b.transparent && m.outline {
                    summary.any_outline = true;
                    summary.widest_outline = summary.widest_outline.max(m.outline_width);
                }
                summary.any_foliage |= b.foliage;
                summary.any_shader |= b.shader.is_some();
                summary.any_simulated |= b.simulated;
                summary.any_occluder |= m.occluder;
                cached.batches.push(b);
            }
            cached.summary = summary;
            cached.key = Some(key);
            cached.style = Some(scene.look.stylise.material);
            cached.bounds_rev = sorted.revisions.bounds;
            cached.revision = cached.revision.wrapping_add(1);
        }
        let batches = cached.batches.clone();
        Ok((batches, sorted))
    }

    /// The batch of one run of the sorted instances.
    fn batch_of(materials: &[GpuMaterial], scene: &RenderScene, r: &instances::Run) -> Batch {
        let m = &materials[r.material];
        Batch {
            mesh: r.mesh,
            material: r.material,
            first: r.first,
            count: r.count,
            faces: Faces {
                side: m.side,
                mirrored: r.mirrored,
                shape: m.shape,
            },
            transparent: m.transparent,
            blend: m.blend,
            physical: m.physical.is_some(),
            coat: match m.physical.is_some() && m.hair && scene.mesh_strands[r.mesh].is_some() {
                false => Coat::bare(m),
                true if m.only_hair => Coat::Hair,
                true => Coat::Layered,
            },
            transmissive: m.transmissive,
            // A run fading in is cut by the dither in every
            // pass: its casters draw the material's fragment,
            // and its lean pipelines keep the discard.
            dissolve: m.dissolve || r.reveal,
            effects: m.effects,
            shader: m.shader,
            lean: m.lean && !r.worn,
            worn: r.worn,
            moves: true,
            reveal: r.reveal,
            compact: r.dequant.is_some(),
            array: r.array,
            foliage: scene.mesh_foliage_all()[r.mesh].is_some(),
            simulated: scene.mesh_simulated(r.mesh),
            cast: r.cast,
            layers: r.layers,
            reach: r.reach,
            crowd: None,
            left_out: false,
        }
    }

    /// Marks the batches none of whose instances moved since the frame before
    /// ([`Batch::moves`]); `submission`: per sorted instance, its index in
    /// the scene's list. The instances the producer promises are still are
    /// not compared, and a batch that moves stops at its first that does.
    pub(crate) fn note_moves(
        scene: &RenderScene,
        batches: &mut [Batch],
        submission: &[u32],
        objects_moved: bool,
    ) {
        let objects = &scene.objects;
        let previous = &objects.previous_transforms;
        let compared = previous.len() == objects.instances.len();
        let promised = if objects.kept.still {
            objects.kept.count
        } else {
            0
        };
        let mut dirty = objects.dirty_instances.clone();
        dirty.sort_unstable();
        let moved = |&i: &u32| {
            let at = i as usize;
            i != u32::MAX
                && (at >= promised || dirty.binary_search(&i).is_ok())
                && !instances::same_transform(&previous[at], &objects.instances[at].transform)
        };
        for b in batches {
            let members = b.first as usize..(b.first + b.count) as usize;
            b.moves = objects_moved && compared && submission[members].iter().any(moved);
        }
    }

    /// The batch an instance that draws with `draws` is in, with the frame's
    /// effects as the last one had them.
    pub(crate) fn draws_batch(&self, scene: &RenderScene, draws: &instances::Draws) -> Batch {
        let (meshes, materials) = (&self.rw.cache.meshes, &self.rw.cache.materials);
        let (a, own) = (draws.what, draws.reveal || draws.worn);
        let run = instances::Run {
            mesh: a.mesh,
            material: a.material,
            cast: a.cast,
            reveal: draws.reveal,
            worn: draws.worn,
            layers: 1,
            first: 0,
            count: 0,
            capacity: 0,
            dequant: match own {
                true => None,
                false => Self::dequant(meshes, materials, a.mesh, a.material),
            },
            array: materials[a.material].array.is_some(),
            mirrored: a.mirrored,
            is_static: false,
            reach: None,
        };
        let b = Self::batch_of(materials, scene, &run);
        Batch {
            effects: b.effects || self.lit.plain_effects,
            ..b
        }
    }

    /// The batches a frame makes pipelines for without drawing them: of
    /// each still hidden instance (`ahead`), its run fading in and its run
    /// whole, and of each run fading in now, its run whole, which it
    /// joins when its fade ends (other pipelines: no discard, the compact
    /// shadow's). So neither the frame that first draws a model streamed
    /// in nor the one that ends its fade waits for a compile
    /// ([`Renderer::ensure_ahead`]).
    pub(crate) fn ahead_batches(
        meshes: &[GpuMesh],
        materials: &[GpuMaterial],
        scene: &RenderScene,
        batches: &[Batch],
        ahead: &[instances::Ahead],
    ) -> Vec<Batch> {
        let run = |a: instances::Ahead, reveal: bool| instances::Run {
            mesh: a.mesh,
            material: a.material,
            cast: a.cast,
            reveal,
            worn: false,
            layers: 1,
            first: 0,
            count: 0,
            capacity: 0,
            dequant: match reveal {
                true => None,
                false => Self::dequant(meshes, materials, a.mesh, a.material),
            },
            array: materials[a.material].array.is_some(),
            mirrored: a.mirrored,
            is_static: false,
            reach: None,
        };
        let hidden = ahead.iter().flat_map(|&a| [run(a, true), run(a, false)]);
        let fading = batches.iter().filter(|b| b.reveal).map(|b| {
            let a = instances::Ahead {
                mesh: b.mesh,
                material: b.material,
                cast: b.cast,
                mirrored: b.faces.mirrored,
            };
            run(a, false)
        });
        let runs: Vec<instances::Run> = hidden.chain(fading).collect();
        runs.iter()
            .map(|r| Self::batch_of(materials, scene, r))
            .collect()
    }

    /// A batch for every loaded material on each kind of mesh it can
    /// draw (the first plain mesh, the first compact one), as a frame
    /// that first draws it with an instance would make it, whole, fading
    /// and dissolving: its lit, prepass, shadow and blended pipelines are
    /// those a frame reaches as soon as the game spawns something with it,
    /// or it stands before the camera. The second list is its
    /// skinned batches, whole and fading, when a skinned mesh is loaded: a
    /// character's pipelines, which no frame makes while it stands still
    /// off screen, is yet to spawn, or has not yet stood before the camera.
    pub(crate) fn loaded_batches(&self, scene: &RenderScene) -> (Vec<Batch>, Vec<Batch>) {
        let meshes = &self.rw.cache.meshes;
        let plain = |m: &&GpuMesh| m.index_count > 0 && m.foliage.is_none() && !m.simulated;
        let first = |compact: bool| {
            (meshes.iter()).position(|m| plain(&m) && m.compact.is_some() == compact)
        };
        let kinds: Vec<usize> = [first(false), first(true)].into_iter().flatten().collect();
        let (meshes, materials) = (&self.rw.cache.meshes, &self.rw.cache.materials);
        let plain: Vec<Batch> = (0..materials.len())
            .flat_map(|material| kinds.iter().map(move |&mesh| (mesh, material)))
            .flat_map(|(mesh, material)| {
                [(false, false), (true, false), (true, true)]
                    .map(|(reveal, worn)| (mesh, material, reveal, worn))
            })
            .map(|(mesh, material, reveal, worn)| {
                let run = instances::Run {
                    mesh,
                    material,
                    cast: true,
                    reveal,
                    worn,
                    layers: 1,
                    first: 0,
                    count: 0,
                    capacity: 0,
                    dequant: match reveal {
                        true => None,
                        false => Self::dequant(meshes, materials, mesh, material),
                    },
                    array: materials[material].array.is_some(),
                    mirrored: false,
                    is_static: false,
                    reach: None,
                };
                Self::batch_of(materials, scene, &run)
            })
            .collect();
        let skinned = (self.rw.cache.skins.iter())
            .position(|s| s.is_some())
            .filter(|&mesh| meshes[mesh].index_count > 0)
            .map_or(Vec::new(), |mesh| {
                (0..materials.len())
                    .flat_map(|material| [(material, false), (material, true)])
                    .map(|(material, reveal)| {
                        self.skinned_batch_of(mesh, material, true, reveal, 1, false)
                    })
                    .collect()
            });
        (plain, skinned)
    }

    /// How a (mesh, material) run undoes its vertices' quantisation
    /// ([`instances::Run::dequant`]): a plain material drawing a compact
    /// mesh draws its compact vertices; anything else the f32 ones.
    pub(crate) fn dequant(
        meshes: &[GpuMesh],
        materials: &[GpuMaterial],
        mesh: usize,
        material: usize,
    ) -> Option<Mat4> {
        (materials[material].lean && meshes[mesh].foliage.is_none())
            .then(|| meshes[mesh].compact.as_ref().map(|(_, dq)| dq.matrix()))
            .flatten()
    }

    /// The draw ranges of one pass: per batch (`include`d), every instance
    /// whose sphere touches `frustum`. With `whole`, a batch that loses
    /// less than a tenth of its instances is drawn whole from the sorted
    /// instances (cheaper than copying its transforms); otherwise, and
    /// always without `whole`, its visible instances are appended to
    /// `transforms`. A frame under GPU culling passes `whole` false: its
    /// sorted instances live in the culling's buffer, and the CPU lists
    /// (views, probe faces) draw only what they appended, from the
    /// instance buffer. `scratch` is the caller's, reused across the
    /// frame's passes; a batch drawn whole is marked in its `whole`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn cull(
        &self,
        batches: &[Batch],
        spheres: &[(Vec3, f32)],
        transforms: &mut Vec<instances::GpuTransform>,
        origins: &mut Vec<u32>,
        scratch: &mut CullScratch,
        frustum: &Frustum,
        whole: bool,
        include: impl Fn(&Batch) -> bool,
    ) -> (DrawList, u32) {
        let mut list = DrawList::default();
        let mut culled = 0;
        let mut visible = Vec::new();
        let inside = &mut scratch.inside;
        scratch.whole.resize(batches.len(), false);
        // Only the included batches' spheres are tested: they are marked
        // first, and the test leaves an unmarked one alone (no read of it
        // follows). On the lanes only from a six-figure count of bounds.
        inside.clear();
        inside.resize(spheres.len(), false);
        for b in batches.iter().filter(|b| include(b)) {
            inside[b.first as usize..(b.first + b.count) as usize].fill(true);
        }
        frustum.test_spheres(inside, spheres);
        for (b_index, b) in batches.iter().enumerate() {
            if !include(b) {
                continue;
            }
            let range = b.first as usize..(b.first + b.count) as usize;
            visible.clear();
            visible.extend(range.clone().filter(|&k| inside[k]));
            culled += b.count - visible.len() as u32;
            let index_count = self.rw.cache.meshes[b.mesh].index_count;
            list.in_view_triangles += (index_count / 3) as u64 * visible.len() as u64;
            let (first, count) = if visible.is_empty() {
                continue;
            } else if whole && visible.len() as u32 * 10 >= b.count * 9 {
                scratch.whole[b_index] = true;
                (b.first, b.count)
            } else {
                let first = transforms.len() as u32;
                for &k in &visible {
                    transforms.push(transforms[k]);
                    origins.push(origins[k]);
                }
                (first, visible.len() as u32)
            };
            list.ranges.push((b_index as u32, first, count));
            list.instances += count;
            list.triangles += (index_count / 3) as u64 * count as u64;
        }
        (list, culled)
    }

    /// Whether the effect group carries the planar reflection material
    /// shaders read ([`planar_slot`] for this renderer's planar
    /// reflections).
    pub(crate) fn planar_slot(&self) -> bool {
        planar_slot(self.info.planar_reflections)
    }

    /// The decals' atlas (`decal_atlas.rs`), or white while no decal has
    /// named a texture.
    pub(crate) fn decal_atlas_view(&self) -> &wgpu::TextureView {
        self.lights
            .decal_atlas
            .as_ref()
            .map_or(&self.shared.default_white, |a| &a.view)
    }

    /// An effect group without the planar reflection, for the lightmapped
    /// pipelines (`fx_lean_layout`); `None` where the effect group has no
    /// planar reflection and serves them itself.
    pub(crate) fn fx_lean_group(
        &self,
        buffer: &wgpu::Buffer,
        ao: &wgpu::TextureView,
        atlas: &wgpu::TextureView,
    ) -> Option<wgpu::BindGroup> {
        Some(crate::fx::fx_group(
            &self.device,
            "fx (lightmapped)",
            self.shared.fx_lean_layout.as_ref()?,
            &[
                buffer.as_entire_binding(),
                wgpu::BindingResource::TextureView(ao),
                wgpu::BindingResource::TextureView(atlas),
                wgpu::BindingResource::Sampler(&self.shared.trilinear_sampler),
            ],
            &self.lights.decal_buffers,
        ))
    }

    /// The transparent instances in view, sorted back to front by the view
    /// depth of their bounds' centre (ties keep submission order), as runs of
    /// one (mesh, material) appended to `transforms`. `billboards`: the
    /// depths, far first, of the billboards drawn among them (the pass's
    /// [`sprites::SpriteFrame::billboards`]): a run is cut where one falls
    /// between two of its instances, and [`DrawList::before`] says how many
    /// draw before each run (a billboard as far as a mesh draws after it).
    /// Returns the list and how many were outside the view; `seen` is
    /// told each tested instance (its sorted slot) and whether it is in
    /// view.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sort_transparent(
        &self,
        batches: &[Batch],
        spheres: &[(Vec3, f32)],
        submission: &[u32],
        transforms: &mut Vec<instances::GpuTransform>,
        origins: &mut Vec<u32>,
        frustum: &Frustum,
        eye: Vec3,
        forward: Vec3,
        layers: u32,
        billboards: &[f32],
        mut seen: impl FnMut(usize, bool),
    ) -> (DrawList, u32) {
        let mut keyed: Vec<(f32, u32, usize, u32)> = Vec::new();
        let mut culled = 0;
        let drawn = |b: &Batch| b.transparent && b.layers & layers != 0;
        for &b_index in &self.rw.phases.batches.transparent_runs {
            let b = &batches[b_index as usize];
            if !drawn(b) {
                continue;
            }
            for k in b.first as usize..(b.first + b.count) as usize {
                let (c, r) = spheres[k];
                let inside = frustum.intersects_sphere(c, r);
                seen(k, inside);
                if inside {
                    keyed.push(((c - eye).dot(forward), submission[k], k, b_index));
                } else {
                    culled += 1;
                }
            }
        }
        og_core::sort::sort_by(&mut keyed, |a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut list = DrawList::default();
        let mut farther = 0;
        for (depth, _, k, b) in keyed {
            let at = transforms.len() as u32;
            transforms.push(transforms[k]);
            origins.push(origins[k]);
            let before = farther;
            while farther < billboards.len() && billboards[farther] > depth {
                farther += 1;
            }
            match list.ranges.last_mut() {
                Some(r) if r.0 == b && r.1 + r.2 == at && farther == before => r.2 += 1,
                _ => {
                    list.ranges.push((b, at, 1));
                    list.before.push(farther as u32);
                }
            }
            list.instances += 1;
            list.triangles +=
                (self.rw.cache.meshes[batches[b as usize].mesh].index_count / 3) as u64;
        }
        (list, culled)
    }

    /// World bounds of every instance as (center, radius), from their box
    /// ([`instances::fold_box`]; `None`: no instance).
    pub(crate) fn instance_bounds(bounds: Option<(Vec3, Vec3)>) -> (Vec3, f32) {
        let Some((lo, hi)) = bounds else {
            return (Vec3::ZERO, 1.0);
        };
        ((lo + hi) * 0.5, ((hi - lo).length() * 0.5).max(1e-3))
    }
}

/// Reusable scratch allocations for `build_skinned` so steady-state frames
/// avoid re-allocating per-frame temporary vectors.
pub(crate) type SkinnedClipBoxCache = FxHashMap<(usize, u64, u32, u64), Option<(Vec3, Vec3)>>;

#[derive(Default)]
pub(crate) struct SkinnedScratch {
    pub(crate) offsets: Vec<(u32, u32)>,
    pub(crate) marked: Vec<bool>,
    pub(crate) order: Vec<usize>,
}

/// The instance records every pass that draws meshes reads: this
/// frame's and the previous frame's, the skinned instances', the joint
/// palette, the sway and the debris moved on the GPU.
pub(crate) struct InstanceRecords {
    /// The CPU cull's per-instance scratch ([`Renderer::cull`]), kept
    /// between frames so no pass allocates it.
    /// The sorted instances, kept across frames (`instances.rs`).
    pub(crate) sorted: instances::SortedInstances,
    pub(crate) instance_buffer: wgpu::Buffer,
    /// What `instance_buffer` holds, so a frame writes only what changed.
    pub(crate) instance_upload: upload::DirtyUpload,
    pub(crate) prev_instance_buffer: wgpu::Buffer,
    /// What `prev_instance_buffer` holds ([`upload::DirtyUpload`]).
    pub(crate) prev_instance_upload: upload::DirtyUpload,
    /// Reusable per-frame scratch buffer for previous-frame GPU transforms.
    pub(crate) prev_scratch: Vec<instances::GpuTransform>,
    /// Reusable per-frame scratch buffer for instance submission origins.
    pub(crate) origins_scratch: Vec<u32>,
    pub(crate) skinned_buffer: wgpu::Buffer,
    /// What `skinned_buffer` holds, so a frame writes only changed skinned records.
    pub(crate) skinned_upload: upload::DirtyUpload,
    /// Persistent cache of `(mesh, mesh_rev, clip, clip_hash) -> clip_box`.
    pub(crate) skinned_clip_boxes: SkinnedClipBoxCache,
    /// Reusable scratch vectors for `build_skinned`.
    pub(crate) skinned_scratch: SkinnedScratch,
    pub(crate) palette: skin::GpuPalette,
    /// Each instance's sway at the last drawn frame, by instance index
    /// ([`Instance::sway`]): a swaying vertex's motion vector starts there.
    pub(crate) previous_sway: Vec<f32>,
    /// The sorted instances' update `previous_sway` was written at
    /// ([`instances::InstanceRevisions::update`]); `None` after a restore.
    pub(crate) sway_serial: Option<u64>,
    /// The sway revision `previous_sway` was written at
    /// ([`instances::InstanceRevisions::sway`]); `None` after a restore/reset.
    pub(crate) sway_rev: Option<u64>,
    /// The structure revision `previous_sway` was written at; `None` after a restore/reset.
    pub(crate) sway_structure_rev: Option<u64>,
    /// Last seen revisions for sparse GPU previous-transform tracking.
    pub(crate) last_transform_rev: u64,
    pub(crate) last_sway_rev: u64,
    pub(crate) last_structure_rev: u64,
    /// Sorted slots patched into `GpuCulling::previous` on the previous frame
    /// (need to settle back to current transforms on the next frame).
    pub(crate) prev_dirty_slots: Vec<u32>,
    /// `(scene_id, structure_rev, sorted)` of the last synced `GpuCulling::previous`.
    pub(crate) prev_synced_key: Option<(u64, u64, usize)>,
    /// `revisions.update` of the last synced `GpuCulling::previous`.
    pub(crate) prev_synced_serial: Option<u64>,
    /// Reusable scratch for sparse `Previous::Patch` slot pairs.
    pub(crate) prev_patch_scratch: Vec<(u32, instances::GpuTransform)>,
    /// Cached `meshlet` per-instance level table key and buffer.
    pub(crate) meshlet_levels_key: Option<(u64, u64, u64, usize, usize)>,
    pub(crate) meshlet_levels_scratch: Vec<u8>,
    /// Changed sorted slots saved for incremental `previous_sway` update in `submit_frame`.
    pub(crate) last_changed_scratch: Vec<u32>,
    /// Whether `last_changed_scratch` came from `Some(changed)` on this frame.
    pub(crate) last_changed_valid: bool,
    /// The frame made pipelines ahead of instances still hidden
    /// ([`Renderer::ensure_ahead`]): its stats say whether they compile.
    pub(crate) ahead: bool,
    /// The frame left out a skinned body until its pipeline is made.
    pub(crate) withholds_skinned: bool,
    /// Whether a mirror, a view or a probe was drawn with them.
    pub(crate) secondary: bool,
    /// The debris layer's bodies (`debris.rs`).
    pub(crate) debris: debris::DebrisLayer,
}

/// Visibility: where instances are culled, and the GPU culling, indirect
/// draws and meshlets every view registers into.
pub(crate) struct Visibility {
    pub(crate) cull_inside: CullScratch,
    /// Whether the device culls on the GPU (compute and indirect draws:
    /// every tier but the GL tier, which culls on the CPU), and the GPU
    /// path's state once a frame used it.
    pub(crate) indirect: bool,
    pub(crate) gpu_cull: Option<cull_gpu::GpuCulling>,
    /// The meshlet path (meshlet_gpu.rs), once a scene has a clustered mesh.
    pub(crate) meshlet: Option<meshlet_gpu::MeshletGpu>,
    /// Whether the next frame's GPU culling counts are read back
    /// ([`Renderer::request_culling_counts`]), with the camera pass's
    /// words of the cull record.
    pub(crate) culling_counts: bool,
    /// The main camera's cull record ([`Renderer::cull_record`]): where
    /// the probe is (every build but `publish`).
    pub(crate) records: Option<crate::visibility::cull_record::Records>,
    /// This frame culls too few instances for the stages that pay off only
    /// with many ([`OCCLUSION_MIN_INSTANCES`], and no crowd): occlusion
    /// and the visibility buffer's software rasteriser are left out (each
    /// costs the frame's pixels whatever it draws).
    pub(crate) lean: bool,
    /// This lean frame's clusters are tested for occlusion among
    /// themselves ([`CLUSTER_OCCLUSION_TRIANGLES`]); the other instances
    /// neither hide nor are hidden.
    pub(crate) clusters_occlude: bool,
    /// The last frame's plan had the meshlet path take what it can, with a
    /// prepass or without: a clustered batch new to the picture is made for
    /// it.
    pub(crate) clusters_drawn: Option<bool>,
    /// The clustered batches this frame draws with the ordinary pipelines
    /// while those of their clusters are made, which it asks for.
    pub(crate) clusters_awaited: Vec<Batch>,
}

impl Visibility {
    pub(super) fn culling(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        per_draw: bool,
    ) -> &mut cull_gpu::GpuCulling {
        self.gpu_cull.get_or_insert_with(|| {
            let limits = device.limits();
            let max = limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size);
            cull_gpu::GpuCulling::new(device, queue, max, per_draw)
        })
    }

    pub(super) fn clusters(
        &mut self,
        device: &wgpu::Device,
        wind: &wgpu::TextureView,
    ) -> &mut meshlet_gpu::MeshletGpu {
        self.meshlet.get_or_insert_with(|| {
            let limits = device.limits();
            let max = limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size);
            meshlet_gpu::MeshletGpu::new(device, max, wind.clone())
        })
    }
}
