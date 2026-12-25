//! The frame's culling decisions: the passes it can cull at most, the
//! batches the meshlet path takes and its work items, whether the GPU
//! culls (and takes the skinned batches), the instance regions' length, the
//! auxiliary instance records, and the meshlet batches the shadow casters
//! and lit views take.

use super::*;

pub(super) struct PlanCullingInputs<'a> {
    pub scene: &'a RenderScene,
    pub batches: &'a [Batch],
    pub view_plans: &'a [views::ViewPlan],
    pub reflection: Option<&'a camera::PlanarReflection>,
    pub shelter_redraw: bool,
    pub ground_redraw: bool,
    pub sorted: u32,
    pub spheres: &'a [(Vec3, f32)],
    pub submission: &'a [u32],
    pub view_frustum: &'a Frustum,
    pub skinned_n: u32,
    pub crowd_gpu: bool,
    pub object_space: bool,
    pub prepass: bool,
    pub skinned_batches: &'a [Batch],
    pub skinned_visible: &'a mut Vec<Batch>,
    pub skinned_culled: &'a mut u32,
    pub previous_valid: bool,
    pub blur_motion: bool,
    pub temporal: bool,
}

pub(super) struct PlanCullingOutputs {
    pub max_passes: usize,
    pub meshlet_taken: Vec<u32>,
    pub meshlet_max: u64,
    pub meshlet_items: u64,
    pub gpu_cull: bool,
    pub skinned_gpu: bool,
    pub cull_n: u32,
    pub object_motion: bool,
    pub auxiliary_instances: bool,
    pub meshlet_casters: Vec<u32>,
    pub meshlet_all: Vec<u32>,
    pub meshlet_firsts: Vec<u32>,
}

impl Renderer {
    /// Decides whether a lean frame's clusters are tested for occlusion
    /// ([`CLUSTER_OCCLUSION_TRIANGLES`]). What that draws with is made from
    /// the lower bound on, in the background, and it starts only when made.
    fn plan_cluster_occlusion(
        &mut self,
        scene: &RenderScene,
        batches: &[Batch],
        taken: &[u32],
        (spheres, submission): (&[(Vec3, f32)], &[u32]),
        view_frustum: &Frustum,
    ) {
        let v = &mut self.rw.visibility;
        let was = std::mem::take(&mut v.clusters_occlude);
        let (Some(gc), Some(m)) = (v.gpu_cull.as_mut(), v.meshlet.as_mut()) else {
            return;
        };
        if !v.lean || taken.is_empty() {
            return;
        }
        let (meshes, materials) = (&self.rw.cache.meshes, &self.rw.cache.materials);
        let mode = std::env::var("OG_TMP_OCCL").unwrap_or_default();
        let bound = match mode.as_str() {
            "off" => return,
            "on" => 0..0,
            "" => CLUSTER_OCCLUSION_TRIANGLES,
            n => {
                let n: u64 = n.parse().unwrap();
                n * 3 / 4..n
            }
        };
        let probe = std::env::var_os("OG_TMP_LOG").is_some();
        let bound_end = if probe { u64::MAX } else { bound.end };
        let started = std::time::Instant::now();
        let picked = &scene.objects.instance_levels;
        let triangles = meshlet_gpu::triangles_in_view(
            scene,
            batches,
            taken,
            cull_gpu::tested(view_frustum.planes()),
            self.height,
            (bound.start, bound_end.max(1)),
            |k| spheres[k],
            |k| (picked.get(submission[k] as usize).copied()).filter(|&l| l != u8::MAX),
            |mesh| meshes[mesh].bounds.map_or(0.0, |(_, e)| e.length()),
        );
        let took = started.elapsed();
        if probe {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            eprintln!(
                "TMPEST {n} was={was} triangles={triangles} us={:.1} batches={}",
                took.as_secs_f64() * 1e6,
                taken.len()
            );
            if n % 120 == 60 {
                let scattered: std::collections::HashSet<usize> = scene
                    .world
                    .scatters
                    .iter()
                    .flat_map(|s| {
                        std::iter::once(s.mesh).chain(s.lods.iter().flatten().map(|l| l.0))
                    })
                    .map(|m| m.0 as usize)
                    .collect();
                let mut all: Vec<(u64, usize, u32, bool)> = taken
                    .iter()
                    .map(|&b| {
                        let b = &batches[b as usize];
                        let t = scene.mesh_clusters_all()[b.mesh]
                            .as_deref()
                            .map_or(0, |c| u64::from(c.levels[0].count / 3));
                        (
                            t * u64::from(b.count),
                            b.mesh,
                            b.count,
                            scattered.contains(&b.mesh),
                        )
                    })
                    .collect();
                all.sort_by(|a, b| b.cmp(a));
                let clustered = scattered
                    .iter()
                    .filter(|&&m| scene.mesh_clusters_all()[m].is_some())
                    .count();
                eprintln!(
                    "TMPSCAT {n} scatters={} scattered_meshes={} of_them_clustered={clustered} batches_all={} taken={} taken_with_scattered_mesh={} full_level0={} biggest={:?}",
                    scene.world.scatters.len(),
                    scattered.len(),
                    batches.len(),
                    taken.len(),
                    all.iter().filter(|a| a.3).count(),
                    all.iter().map(|a| a.0).sum::<u64>(),
                    &all[..all.len().min(6)]
                );
            }
        }
        if triangles < bound.start {
            return;
        }
        let faces = (taken.iter().map(|&b| &batches[b as usize]))
            .filter(|b| materials[b.material].occluder)
            .map(|b| b.faces);
        let ready = m.depth_ready(&self.device, faces, 1)
            && gc.pyramid_ready(&self.device, (self.width, self.height));
        v.clusters_occlude = was || (ready && triangles >= bound.end);
    }

    /// Decides how the frame culls: GPU or CPU, and what the meshlet path takes.
    #[allow(clippy::too_many_lines)]
    pub(super) fn plan_culling(
        &mut self,
        PlanCullingInputs {
            scene,
            batches,
            view_plans,
            reflection,
            shelter_redraw,
            ground_redraw,
            sorted,
            spheres,
            submission,
            view_frustum,
            skinned_n,
            crowd_gpu,
            object_space,
            prepass,
            skinned_batches,
            skinned_visible,
            skinned_culled,
            previous_valid,
            blur_motion,
            temporal,
        }: PlanCullingInputs<'_>,
    ) -> PlanCullingOutputs {
        // The passes this frame can cull at most: the camera, the
        // occluders, the planar reflection, the cascades and the far static
        // view and the shadowed local lights' faces (of the lights the quality lets cast, the
        // most faces as many of them as it shadows can take: lights_stage.rs
        // picks which). The buffers must fit them; `encode` sizes them for
        // the frame's actual passes and regrows when that grows.
        let quality = &scene.frame.quality;
        let mut faces: Vec<usize> = scene
            .lighting
            .lights
            .iter()
            .filter(|l| l.cast_shadows && self.kept_kind(l))
            .map(|l| match l.kind {
                LightKind::Point => 6,
                LightKind::Spot { .. } => 1,
                LightKind::Rect { two_sided, .. } => 1 + two_sided as usize,
            })
            .collect();
        faces.sort_unstable_by(|a, b| b.cmp(a));
        let shadowed = self.info.shadowed_lights.min(quality.shadowed_lights) as usize;
        let max_passes = 2
            + view_plans.len()
            + shelter_redraw as usize
            + ground_redraw as usize
            + reflection.is_some() as usize
            + if scene.lighting.light.cast_shadows {
                self.frame_cascades(scene) as usize + quality.far_shadows as usize
            } else {
                0
            }
            + faces.iter().take(shadowed).sum::<usize>();
        // The batches the meshlet path draws in the camera pass. It follows
        // GPU culling, which every device with compute and indirect draws
        // takes (a device without them, the GL tier, draws a clustered
        // batch as any mesh, culled on the CPU, at the level og-runtime
        // picked for its model). Never with stylise's object pass, which
        // redraws the camera list's instances. Its cluster pools
        // (meshlet_gpu.rs) are kept by the mesh uploads (uploads.rs
        // `sync_meshlet_pool`).
        let meshlet_on = self.meshlets(scene)
            && !object_space
            && scene.mesh_clusters_all().iter().any(Option::is_some);
        let mut meshlet_taken: Vec<u32> = match self.rw.visibility.meshlet.as_ref() {
            Some(m) if meshlet_on => batches
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    meshlet_gpu::takes(
                        scene,
                        b,
                        m.clustered(b.mesh),
                        self.lights.lightmaps.group(b.mesh).is_some(),
                    ) && !self.rw.cache.materials[b.material].wire_only
                })
                .map(|(i, _)| i as u32)
                .collect(),
            _ => Vec::new(),
        };
        // The work items the dispatch writes, within the device's storage
        // binding limit: the camera's first, then each shadow view while
        // they fit (a view past it culls and draws its casters as before).
        let meshlet_max = self
            .rw
            .visibility
            .meshlet
            .as_ref()
            .map_or(0, |m| m.max_items());
        let mut meshlet_items = match self.rw.visibility.meshlet.as_ref() {
            Some(m) => m.items(batches, &meshlet_taken, true),
            None => None,
        }
        .unwrap_or(u64::MAX);
        if meshlet_items > meshlet_max {
            meshlet_taken.clear();
            meshlet_items = 0;
        }
        self.rw.visibility.lean = !crowd_gpu && sorted + skinned_n < OCCLUSION_MIN_INSTANCES;
        let fits = self.gpu_culls() && (!batches.is_empty() || skinned_n > 0 || crowd_gpu) && {
            let gc =
                self.rw
                    .visibility
                    .culling(&self.device, &self.queue, self.info.indirect_per_draw);
            gc.fits(sorted, skinned_n, max_passes)
                && gc.draws_fit((batches.len() + skinned_batches.len()) as u32, max_passes)
        };
        let gpu_cull = fits
            // Culled on the CPU while the cull's pipelines (or the meshlet
            // path's, which follows it) are not ready, and the host draws
            // the frame again (gpu/deferred.rs): the GPU path's frame (the
            // foliage's sway) is the one it shows. Crowds take the GPU path
            // alone, and wait at their dispatch.
            && (crowd_gpu
                || (self.rw.visibility.gpu_cull.as_ref().is_some_and(|gc| gc.ready())
                    && (meshlet_taken.is_empty()
                        || self.rw.visibility.meshlet.as_ref().is_none_or(|m| m.ready()))));
        if !gpu_cull {
            // The dispatch needs the cull kernels; the render descriptors
            // only need the batches that fit. Start them on the first web
            // attempt, before the retry waits for the entire compile queue.
            if self.awaiting_display
                && fits
                && !meshlet_taken.is_empty()
                && let Some(m) = self.rw.visibility.meshlet.as_mut()
                && m.frame.is_empty()
            {
                let ahead: Vec<_> = meshlet_taken
                    .iter()
                    .map(|&i| &batches[i as usize])
                    .filter(|b| b.count != 0)
                    .collect();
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
                    &ahead,
                    prepass,
                    self.samples,
                    self.frame_features,
                );
                m.ensure_shadow_pipelines(
                    &self.device,
                    (
                        &self.shared.shadow_bind_layout,
                        &self.shared.material_layout,
                    ),
                    batches,
                    &ahead,
                );
            }
            meshlet_taken.clear();
        }
        self.plan_cluster_occlusion(
            scene,
            batches,
            &meshlet_taken,
            (spheres, submission),
            view_frustum,
        );
        // Under GPU culling every skinned batch is the camera's list, each
        // drawing what the camera pass kept (`draw_skinned`'s `cull_pass`); the
        // instance regions are as long as both kinds together.
        let skinned_gpu = gpu_cull && skinned_n > 0;
        let cull_n = sorted + if skinned_gpu { skinned_n } else { 0 };
        if skinned_gpu {
            *skinned_visible = skinned_batches.iter().map(|b| Batch { ..*b }).collect();
            *skinned_culled = 0;
        }
        let object_motion = prepass && previous_valid && (blur_motion || temporal);
        let auxiliary_instances = object_motion;
        // The shadow casters among them: every shadow pass takes each one
        // (on any layer) through its own view of the dispatch.
        let meshlet_casters: Vec<u32> = meshlet_taken
            .iter()
            .copied()
            .filter(|&b| batches[b as usize].cast)
            .collect();
        // Every batch the path takes, on any layer: each lit view takes
        // those on its layers. A list leaves out a batch its view draws
        // (`in_meshlet`, by its instances' first slot).
        let meshlet_all = meshlet_taken.clone();
        let meshlet_firsts: Vec<u32> = {
            let mut f: Vec<u32> = meshlet_all
                .iter()
                .map(|&b| &batches[b as usize])
                .filter(|b| b.count > 0)
                .map(|b| b.first)
                .collect();
            f.sort_unstable();
            f
        };
        PlanCullingOutputs {
            max_passes,
            meshlet_taken,
            meshlet_max,
            meshlet_items,
            gpu_cull,
            skinned_gpu,
            cull_n,
            object_motion,
            auxiliary_instances,
            meshlet_casters,
            meshlet_all,
            meshlet_firsts,
        }
    }
}
