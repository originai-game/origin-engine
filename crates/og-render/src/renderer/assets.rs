//! Scene resource synchronization.

use super::*;

/// The most materials that take a new sampler in one frame.
const RESAMPLED_PER_FRAME: usize = 32;

/// How much more than one on show a frame drawn unseen uploads: a few are all
/// the time a camera cut has to bring what it shows.
const UNSEEN_UPLOADS: u64 = 4;

impl Renderer {
    /// Whether this scene texture's current revision reached the GPU,
    /// rather than its upload being deferred behind the frame budget.
    pub fn texture_uploaded(&self, scene: &RenderScene, texture: TextureHandle) -> bool {
        self.rw.cache.scene_id == scene.id()
            && scene.contains_texture(texture)
            && self.rw.cache.texture_revisions.get(texture.index())
                == Some(&scene.texture_revision(texture.index()))
    }

    /// The scene's textures a display frame would draw with none of their
    /// own texels: no revision of them reached the GPU yet, or only the 1x1
    /// a texture shows while it is decoded. One drawn from an earlier
    /// revision (a streamed texture's mip tail under its whole chain) is
    /// not among them.
    pub fn textures_awaited(
        &self,
        scene: &RenderScene,
    ) -> std::collections::HashSet<TextureHandle> {
        let cache = &self.rw.cache;
        let same = cache.scene_id == scene.id();
        let revisions = scene.texture_revisions();
        (0..scene.texture_count())
            .filter_map(|i| {
                let on_gpu = cache.texture_revisions.get(i).filter(|_| same);
                if on_gpu == Some(&revisions[i]) {
                    return None;
                }
                let (handle, added) = scene.texture_added(i)?;
                let own = on_gpu.is_some_and(|&r| {
                    let texture = cache.textures[i].view.texture();
                    r != DEFERRED_REVISION
                        && r >= added
                        && (texture.width(), texture.height()) != (1, 1)
                });
                (!own).then_some(handle)
            })
            .collect()
    }

    /// Whether this scene mesh's current revision reached the GPU,
    /// rather than its upload being deferred behind the frame budget.
    pub fn mesh_uploaded(&self, scene: &RenderScene, mesh: MeshHandle) -> bool {
        self.rw.cache.scene_id == scene.id()
            && scene.contains_mesh(mesh)
            && self.rw.cache.meshes.get(mesh.index()).map(|m| m.revision)
                == Some(scene.mesh_revisions()[mesh.index()])
    }

    /// The environment maps, texture arrays and palettes the scene added,
    /// refilled or removed since the last frame: each slot whose revision
    /// moved is uploaded again, or freed when the scene removed it. Answers
    /// the bytes uploaded, which the frame's texture budget counts.
    fn sync_assets(&mut self, scene: &RenderScene) -> Result<u64, RenderError> {
        let mut uploaded = 0u64;
        let revisions = scene.environment_map_revisions();
        for (i, &revision) in revisions.iter().enumerate() {
            let fresh = i >= self.rw.cache.environment_maps.len();
            if !fresh && self.rw.cache.environment_map_revisions[i] == revision {
                continue;
            }
            let gpu = if let Some(image) = scene
                .environment_equirect(i)
                .filter(|_| scene.environment_map_slot(i).0)
            {
                // An uncooked image: prefiltered here, on the GPU.
                image
                    .validate()
                    .map_err(|e| RenderError::InvalidData(format!("environment map {i}: {e}")))?;
                let (texture, view) =
                    self.lights
                        .ibl
                        .bake_equirect(&self.device, &self.queue, image);
                Some(GpuEnvironmentMap {
                    _texture: texture,
                    view,
                    background: None,
                    bytes: 8 * environment::EnvironmentMapData::texel_count(image.size) as u64,
                })
            } else if scene.environment_map_slot(i).0 {
                let map = &scene.environment_maps()[i];
                map.validate()
                    .map_err(|e| RenderError::InvalidData(format!("environment map {i}: {e}")))?;
                let (texture, view) = environment::upload(&self.device, &self.queue, map, false);
                let background = (!map.background.is_empty())
                    .then(|| environment::upload(&self.device, &self.queue, map, true));
                Some(GpuEnvironmentMap {
                    _texture: texture,
                    view,
                    background,
                    bytes: 4 * (map.texels.len() + map.background.len()) as u64,
                })
            } else {
                None
            };
            uploaded += gpu.as_ref().map_or(0, |m| m.bytes);
            if fresh {
                self.rw.cache.environment_maps.push(gpu);
                self.rw.cache.environment_map_revisions.push(revision);
            } else {
                self.rw.cache.environment_maps[i] = gpu;
                self.rw.cache.environment_map_revisions[i] = revision;
            }
        }
        let revisions = scene.texture_array_revisions();
        for (i, &revision) in revisions.iter().enumerate() {
            let fresh = i >= self.rw.cache.texture_arrays.len();
            if !fresh && self.rw.cache.texture_array_revisions[i] == revision {
                continue;
            }
            let (live, generation) = scene.texture_array_slot(i);
            let gpu = if live {
                let data = &scene.texture_arrays()[i];
                let bad = |e: String| RenderError::InvalidData(format!("texture array {i}: {e}"));
                let info = data.info().map_err(bad)?;
                if info.format != TextureFormat::Rgba8
                    && !self.info.texture_formats.supported.contains(&info.format)
                {
                    return Err(bad(format!("{} is not supported here", info.format.name())));
                }
                let mut gpu =
                    texture_array::upload(&self.device, &self.queue, data, info).map_err(bad)?;
                gpu.generation = generation;
                uploaded += gpu.info.bytes;
                Some(gpu)
            } else {
                None
            };
            if fresh {
                self.rw.cache.texture_arrays.push(gpu);
                self.rw.cache.texture_array_revisions.push(revision);
                self.rw.cache.sprite_array_groups.push(None);
            } else {
                self.rw.cache.texture_arrays[i] = gpu;
                self.rw.cache.texture_array_revisions[i] = revision;
                self.rw.cache.sprite_array_groups[i] = None;
            }
        }
        let revisions = scene.palette_revisions();
        for (i, &revision) in revisions.iter().enumerate() {
            let fresh = i >= self.rw.cache.palettes.len();
            if !fresh && self.rw.cache.palette_revisions[i] == revision {
                continue;
            }
            let view = scene.palette_live(i).then(|| {
                let palette = &scene.palettes()[i];
                let rgba = crate::stylise::palette_lut(&palette.colors);
                post::texture_from_rgba8(
                    &self.device,
                    &self.queue,
                    "palette lut",
                    crate::stylise::PALETTE_LUT_WIDTH,
                    crate::stylise::PALETTE_LUT_HEIGHT,
                    wgpu::TextureFormat::Rgba8UnormSrgb,
                    &rgba,
                )
            });
            if view.is_some() {
                uploaded += PALETTE_BYTES;
            }
            if fresh {
                self.rw.cache.palettes.push(view);
                self.rw.cache.palette_revisions.push(revision);
            } else {
                self.rw.cache.palettes[i] = view;
                self.rw.cache.palette_revisions[i] = revision;
            }
        }
        Ok(uploaded)
    }

    /// GPU bytes of the scene's environment maps, texture arrays, palettes
    /// and colour LUTs (removed ones are freed and count nothing).
    pub(crate) fn asset_bytes(&self) -> u64 {
        let maps: u64 = self
            .rw
            .cache
            .environment_maps
            .iter()
            .flatten()
            .map(|m| m.bytes)
            .sum();
        let arrays: u64 = self
            .rw
            .cache
            .texture_arrays
            .iter()
            .flatten()
            .map(|a| a.info.bytes)
            .sum();
        let palettes = self.rw.cache.palettes.iter().flatten().count() as u64 * PALETTE_BYTES;
        let luts: u64 = self.rw.cache.luts.iter().flatten().map(|l| l.1).sum();
        maps + arrays + palettes + luts
    }

    /// The array sprite pipelines and the bind group of `array` (made on
    /// first use; again when the array's slot or filter changed).
    pub(crate) fn sprite_array_group(&mut self, scene: &RenderScene, array: TextureArrayHandle) {
        if self.sprite.sprite_arrays.is_none() {
            self.sprite.sprite_arrays = Some(sprite_array::SpriteArrayPipelines::new(
                &self.device,
                &self.shared.frame_layout,
                &self.sprite.sprite_fx_layout,
                self.samples,
                self.info.without.features(),
            ));
        }
        self.sprite
            .sprite_arrays
            .as_ref()
            .unwrap()
            .set_filter(self.frame_features.filter_index());
        let i = array.index();
        let filter = scene.texture_array_filter(array);
        if self.rw.cache.sprite_array_groups[i]
            .as_ref()
            .is_some_and(|(_, f)| *f == filter)
        {
            return;
        }
        let Some(gpu) = self.rw.cache.texture_arrays[i].as_ref() else {
            return;
        };
        let sampler = if filter.is_nearest() {
            &self.sprite.sprite_sampler_nearest
        } else {
            &self.sprite.sprite_sampler
        };
        let group = self
            .sprite
            .sprite_arrays
            .as_ref()
            .expect("made above")
            .bind_group(&self.device, &gpu.texture, sampler);
        self.rw.cache.sprite_array_groups[i] = Some((group, filter));
    }

    /// Uploads whatever the scene added (or changed) since the last frame.
    pub(crate) fn sync(&mut self, scene: &RenderScene) -> Result<(), RenderError> {
        if self.rw.cache.scene_id != scene.id() {
            self.rw.reset_scene(scene.id());
            self.reset_history();
            self.post.forget_exposure();
            if let Some(c) = &self.sky.sky_capture {
                c.cancel_slice();
            }
            self.temporal.history.previous_time = None;
            self.temporal.history.previous_wind = None;
            self.temporal.history.cloud_drift = None;
            self.shadows.shadow_cache = Default::default();
            self.shadows.shadow_hashes = Default::default();
            self.probes.forget_layers();
            if let Some(gi) = &mut self.gi_probes {
                gi.reset_scene();
            }
            self.particles.gpu.reset_scene();
            self.strips.clear_hooked();
            self.oit.clear_hooked();
            if let Some(s) = self.world.scatter.get_mut() {
                s.clear_hooked();
            }
            if let Some(bt) = &mut self.lit.bindless {
                bt.reset_scene();
            }
            MESHES_DEFERRED.store(0, std::sync::atomic::Ordering::Relaxed);
            TEXTURES_DEFERRED.store(0, std::sync::atomic::Ordering::Relaxed);
        }
        for index in self.rw.cache.shaders.len()..scene.shaders().len() {
            let (lit, shadow) = custom::module_sources(&scene.shaders()[index], self.planar_slot());
            // Without the features the renderer is made without
            // (pipeline_features.rs), in every pipeline made from it.
            let lit = self
                .info
                .without
                .features()
                .compose_lit(lit, self.info.tier == Tier::Full);
            self.rw
                .cache
                .shader_features
                .push(crate::pipeline_features::Features::declared(&lit));
            let module = self.shared.shader_modules.get_or_create(
                &self.device,
                "pbr (material shader)",
                lit,
            );
            self.rw.cache.shaders.push(module);
            let module = self.shared.shader_modules.get_or_create(
                &self.device,
                "shadow (material shader)",
                shadow,
            );
            self.rw.cache.shadow_shaders.push(module);
        }
        // Only a display frame defers: a capture, a scripted or recorded
        // frame (`SceneFrame::display` false) uploads every mesh and texture it
        // draws, so its bytes never depend on how earlier frames were paced.
        // Nor does a native first frame, which waits for its pipelines too: a
        // browser's page keeps its first until nothing is deferred. After a
        // lost device it does: what that held comes back a slice a frame, and
        // none is drawn before all of it is there. So it does behind a loading
        // screen ([`Renderer::retry_first`]), whose window answers the player
        // between the slices.
        let restoring = self.restoring_slots != 0 || self.restoring_mesh_slots != 0;
        let first = cfg!(not(target_arch = "wasm32"))
            && self.temporal.frame_index == 0
            && !restoring
            && !self.awaiting_display;
        let whole = self.uploads_whole || self.capturing || first;
        // The first picture of a camera cut has nothing before it to stand in
        // for what it lacks.
        let shows_cut = scene.frame.camera_cut && !scene.frame.unseen;
        let upload_budget = if whole || !scene.frame.display || shows_cut {
            0
        } else {
            let budget = UPLOAD_BUDGET.load(std::sync::atomic::Ordering::Relaxed);
            budget
                * if scene.frame.unseen {
                    UNSEEN_UPLOADS
                } else {
                    1
                }
        };
        let mut budget = crate::gpu::upload_budget::UploadBudget::new(upload_budget);

        // Validate skins and blendshapes before mutating the cache: a bad mesh
        // or skin fails again next frame without shifting its neighbours' slots.
        let mesh_count = scene.meshes().len();
        let old_len = self.rw.cache.meshes.len();
        let revisions = scene.mesh_revisions();
        for i in 0..mesh_count {
            if i >= old_len || self.rw.cache.meshes[i].revision != revisions[i] {
                let _ = skin_source(scene, i)?;
            }
        }
        if old_len < mesh_count {
            let device = &self.device;
            let alloc = self
                .rw
                .cache
                .mesh_allocator
                .get_or_insert_with(|| crate::MeshAllocator::new(device));
            for _ in old_len..mesh_count {
                self.rw
                    .cache
                    .meshes
                    .push(alloc.empty_mesh(DEFERRED_REVISION));
                self.rw.cache.surfaces.push(None);
                self.rw.cache.strands.push(None);
                self.rw.cache.skins.push(None);
                self.rw.cache.joint_boxes.push(Vec::new());
                self.rw.cache.morph_reaches.push(Vec::new());
            }
        }

        // A slot whose mesh gave way to another is as a new one, until that
        // is uploaded: nothing draws the former's vertices, skin or clusters
        // as the new mesh's. One revised in place draws its old form on.
        let mut any_freed = false;
        let mut emptied = Vec::new();
        for i in 0..old_len.min(mesh_count) {
            if scene.mesh_held_another(i, self.rw.cache.meshes[i].revision) {
                any_freed |= self.empty_mesh_slot(i);
                emptied.push(i);
            }
        }

        let level = surface::subdivisions(scene.objects.cloth_subdivisions);
        let mut pending_meshes = Vec::new();
        for (i, &rev) in revisions.iter().enumerate() {
            let gpu = &self.rw.cache.meshes[i];
            let rev_changed = gpu.revision != rev;
            let surface_changed = match (scene.mesh_surfaces[i], &scene.mesh_strands[i]) {
                (_, Some(draw)) => !self.rw.cache.strands[i]
                    .as_ref()
                    .is_some_and(|s| s.of(draw)),
                (Some(_), None) => !self.rw.cache.surfaces[i]
                    .as_ref()
                    .is_some_and(|s| s.matches(&scene.meshes()[i], level)),
                (None, None) => gpu.simulated,
            };
            if rev_changed || surface_changed {
                pending_meshes.push(i);
            }
        }

        let mut morphs_moved = false;
        let mut estimated_meshlet_bytes = 0u64;
        let mut deferred_meshes = 0;
        if !pending_meshes.is_empty() {
            let mut scattered = vec![false; mesh_count];
            for mesh in scene.world.scatters.iter().flat_map(|s| s.meshes()) {
                scattered[mesh.index()] = true;
            }
            let mut remaining = Vec::with_capacity(pending_meshes.len());
            for i in pending_meshes {
                let mesh = &scene.meshes()[i];
                if mesh.vertices.is_empty() && mesh.indices.is_empty() && !scene.mesh_simulated(i) {
                    let prev_rev = self.rw.cache.meshes[i].revision;
                    let rev = revisions[i];
                    any_freed |= self.upload_mesh_slot(scene, i, rev, false);
                    if prev_rev != rev {
                        let source = skin_source(scene, i)?;
                        morphs_moved |= self.set_skin(scene, i, source.as_deref());
                    }
                    if prev_rev == DEFERRED_REVISION {
                        self.rw.cache.meshes_ready = self.rw.cache.meshes_ready.wrapping_add(1);
                    }
                } else {
                    remaining.push(i);
                }
            }
            if budget.is_limited() && remaining.len() > 1 {
                if self.restoring_mesh_slots != 0 {
                    remaining.sort_by_key(|&i| {
                        (
                            i >= self.restoring_mesh_slots,
                            self.rw.cache.meshes[i].revision != DEFERRED_REVISION,
                            i,
                        )
                    });
                } else {
                    let prio = mesh_priority_dist_sq(scene);
                    // Only the first upload may exceed the budget. A near mesh
                    // revised every tick must not starve a missing large mesh.
                    let resident = |i: usize| self.rw.cache.meshes[i].revision != DEFERRED_REVISION;
                    remaining.sort_by(|&a, &b| {
                        resident(a)
                            .cmp(&resident(b))
                            .then_with(|| prio[a].total_cmp(&prio[b]))
                            .then_with(|| a.cmp(&b))
                    });
                }
            }
            let remaining_len = remaining.len();
            let mut to_upload = Vec::with_capacity(remaining_len);
            let mut reserve_verts = 0u64;
            let mut reserve_indices = 0u64;
            let mut restoring_deferred = false;
            for i in remaining {
                let pooled = self.pools_vertices(scene, i);
                let (estimate, meshlet_est, slab_verts, slab_indices) = estimate_mesh_upload_bytes(
                    scene,
                    i,
                    (pooled, scattered[i]),
                    self.rw.cache.surfaces[i].as_ref(),
                    self.rw.cache.strands[i].as_ref(),
                    level,
                );
                if self.restoring_mesh_slots != 0
                    && restoring_deferred
                    && i >= self.restoring_mesh_slots
                    && budget.is_limited()
                    && estimate > 0
                {
                    continue;
                }
                if budget.allow_mesh(estimate) {
                    budget.take_mesh(estimate);
                    estimated_meshlet_bytes = estimated_meshlet_bytes.saturating_add(meshlet_est);
                    // Replacements first try to overwrite or recycle their live
                    // ranges. Reserving their full size again can double the slab.
                    if self.rw.cache.meshes[i].revision == DEFERRED_REVISION
                        && emptied.binary_search(&i).is_err()
                    {
                        reserve_verts = reserve_verts.saturating_add(slab_verts);
                        reserve_indices = reserve_indices.saturating_add(slab_indices);
                    }
                    to_upload.push(i);
                } else if self.restoring_mesh_slots != 0 && i < self.restoring_mesh_slots {
                    restoring_deferred = true;
                }
            }
            if reserve_verts > 0 || reserve_indices > 0 {
                let cache = &mut self.rw.cache;
                let alloc = cache
                    .mesh_allocator
                    .get_or_insert_with(|| crate::MeshAllocator::new(&self.device));
                alloc.reserve(
                    &self.device,
                    &self.queue,
                    &mut cache.meshes,
                    reserve_verts,
                    reserve_indices,
                );
            }
            let mut any_mesh_written = any_freed || !to_upload.is_empty();
            for &i in &to_upload {
                let prev_rev = self.rw.cache.meshes[i].revision;
                let rev = revisions[i];
                any_freed |= self.upload_mesh_slot(scene, i, rev, scattered[i]);
                if prev_rev != rev {
                    let source = skin_source(scene, i)?;
                    morphs_moved |= self.set_skin(scene, i, source.as_deref());
                }
                if prev_rev == DEFERRED_REVISION {
                    self.rw.cache.meshes_ready = self.rw.cache.meshes_ready.wrapping_add(1);
                }
            }
            if any_freed {
                any_mesh_written = true;
                let cache = &mut self.rw.cache;
                if let Some(alloc) = cache.mesh_allocator.as_mut() {
                    let _ =
                        alloc.compact_if_fragmented(&self.device, &self.queue, &mut cache.meshes);
                }
            }
            if any_mesh_written {
                self.rw.cache.asset_rev = self.rw.cache.asset_rev.wrapping_add(1);
                self.rw.cache.mesh_bounds_rev = self.rw.cache.mesh_bounds_rev.wrapping_add(1);
            }
            deferred_meshes = remaining_len - to_upload.len();
        }
        MESHES_DEFERRED.store(deferred_meshes as u32, std::sync::atomic::Ordering::Relaxed);
        let cache = &mut self.rw.cache;
        if morphs_moved {
            cache.morph_ranges.fill((0, 0));
            cache.morph_end = 0;
        }
        let first = cache.morph_end;
        let packed = sync_morphs(scene, &mut cache.morph_ranges, first, |i| {
            cache.skins[i].is_some()
        });
        cache.morph_end += packed.len();
        // Keep rejecting an oversized upload on retries until the scene changes.
        if cache.morph_end != 0 {
            let limit = crate::gpu::data_texture::DataTexture::max_texels(&self.device)
                .min(f32::INFINITY.to_bits() - 1.0f32.to_bits() - 1);
            if cache.morph_end > limit as usize {
                return Err(RenderError::InvalidData(format!(
                    "morph targets need {} texels, device supports {limit}",
                    cache.morph_end
                )));
            }
            if !packed.is_empty() {
                self.rw
                    .instances
                    .palette
                    .write_morphs(&self.device, &self.queue, first, &packed);
            }
        }
        let synced_meshlet = self.sync_meshlet_pool(scene);
        budget.record(synced_meshlet.saturating_sub(estimated_meshlet_bytes));
        // Every simulation surface is uploaded, new ones too.
        self.refresh_visual(scene);
        self.refresh_strands(scene);
        budget.record(self.sync_assets(scene)?);
        let revisions = scene.lut_revisions();
        for (i, &revision) in revisions.iter().enumerate() {
            let fresh = i >= self.rw.cache.luts.len();
            if !fresh && self.rw.cache.lut_revisions[i] == revision {
                continue;
            }
            let gpu = if scene.lut_live(i) {
                let lut = &scene.luts()[i];
                lut.validate()
                    .map_err(|e| RenderError::InvalidData(format!("lut {i}: {e}")))?;
                let bytes = u64::from(lut.size).pow(3) * 4;
                budget.record(bytes);
                Some((post::lut_texture(&self.device, &self.queue, lut), bytes))
            } else {
                None
            };
            if fresh {
                self.rw.cache.luts.push(gpu);
                self.rw.cache.lut_revisions.push(revision);
            } else {
                self.rw.cache.luts[i] = gpu;
                self.rw.cache.lut_revisions[i] = revision;
            }
        }
        let start = self.rw.cache.textures.len();
        if start < scene.texture_count() {
            // Every texture is checked before any is recorded: an error
            // never drops an encoder holding earlier textures' mip passes.
            let mut new_total_bytes = 0u64;
            for index in start..scene.texture_count() {
                if scene.texture_live(index) {
                    let source = scene.texture_source(index)?;
                    self.check_texture(index, source)?;
                    new_total_bytes = new_total_bytes.saturating_add(source_upload_bytes(source));
                }
            }
            let defer_to_priority = self.restoring_slots == 0
                && budget.is_limited()
                && scene.texture_count() - start > 1
                && budget.overflows(new_total_bytes);
            let mut batch = crate::gpu::upload_budget::UploadBatch::new("texture upload", 32);
            for index in start..scene.texture_count() {
                // past the frame's budget, a stand-in now and the
                // texture later.
                let source = scene.texture_source(index)?;
                let bytes = if scene.texture_live(index) {
                    source_upload_bytes(source)
                } else {
                    0
                };
                // Let the replacement loop service inherited slots first.
                // A stream of new uploads must not starve device recovery.
                let streaming = self.restoring_slots != 0 && index >= self.restoring_slots;
                let (gpu, revision) = if bytes > 0
                    && (defer_to_priority
                        || !budget.allow_texture(bytes)
                        || (streaming && budget.is_limited()))
                {
                    (self.stand_in(source), DEFERRED_REVISION)
                } else {
                    budget.take_texture(bytes);
                    (
                        self.texture_for(scene, index, &mut batch)?,
                        scene.texture_revisions()[index],
                    )
                };
                self.rw.cache.textures.push(gpu);
                self.rw.cache.texture_revisions.push(revision);
                self.rw.cache.sprite_groups.push(None);
                self.rw.cache.ribbon_groups.push(None);
            }
            batch.flush(&self.queue);
            self.rw.cache.asset_rev = self.rw.cache.asset_rev.wrapping_add(1);
            if let Some(bt) = &mut self.lit.bindless {
                bt.mark_dirty();
            }
        }
        // Replaced textures: uploaded again, and everything bound to the old
        // view (materials, sprite and trail groups, fonts, the effect
        // groups' decal atlas) made again; a terrain packs its layers again by
        // their revisions.
        let mut replaced: Vec<usize> = (0..self.rw.cache.textures.len())
            .filter(|&i| self.rw.cache.texture_revisions[i] != scene.texture_revisions()[i])
            .collect();
        if budget.is_limited() && replaced.len() > 1 {
            if self.restoring_slots != 0 {
                replaced.sort_by_key(|&i| {
                    (
                        i >= self.restoring_slots,
                        self.rw.cache.texture_revisions[i] != DEFERRED_REVISION,
                        i,
                    )
                });
            } else {
                let prio = texture_priority(scene);
                replaced.sort_by(|&a, &b| prio[a].total_cmp(&prio[b]).then_with(|| a.cmp(&b)));
            }
        }
        // Those whose texels changed in place.
        let mut patched: Vec<usize> = Vec::new();
        replaced.retain(|&i| {
            if self.restoring_slots != 0 && budget.is_limited() {
                return true;
            }
            let Some([x, y, w, h]) =
                scene.texture_updated_region(i, self.rw.cache.texture_revisions[i])
            else {
                return true;
            };
            let Ok(TextureSource::Rgba(data)) = scene.texture_source(i) else {
                return true;
            };
            let bytes = u64::from(w) * u64::from(h) * 4;
            if !budget.allow_texture(bytes) {
                return false;
            }
            let gpu = &mut self.rw.cache.textures[i];
            crate::traffic::write_texture(
                &self.queue,
                wgpu::TexelCopyTextureInfo {
                    texture: gpu.view.texture(),
                    mip_level: 0,
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &data.rgba[((y * data.width + x) * 4) as usize..],
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(data.width * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            budget.take_texture(bytes);
            // Conservative bounds remain correct after either clearing or
            // filling texels, without a full-image CPU alpha scan.
            gpu.alpha_bounds = [0.0, 0.0, 1.0, 1.0];
            self.rw.cache.texture_revisions[i] = scene.texture_revisions()[i];
            patched.push(i);
            false
        });
        // the deferred textures (and replaced ones) within what is
        // left of the budget.
        if budget.is_limited() {
            let mut kept = Vec::with_capacity(replaced.len());
            for i in replaced {
                let bytes = if scene.texture_live(i) {
                    source_upload_bytes(scene.texture_source(i)?)
                } else {
                    0
                };
                if budget.allow_texture(bytes) {
                    budget.take_texture(bytes);
                    kept.push(i);
                }
            }
            replaced = kept;
        }
        let replaced_set: std::collections::HashSet<usize> = replaced.iter().copied().collect();
        TEXTURES_DEFERRED.store(
            self.rw
                .cache
                .texture_revisions
                .iter()
                .enumerate()
                .filter(|&(i, &r)| r == DEFERRED_REVISION && !replaced_set.contains(&i))
                .count() as u32,
            std::sync::atomic::Ordering::Relaxed,
        );
        if !replaced.is_empty() {
            for &index in &replaced {
                if scene.texture_live(index) {
                    self.check_texture(index, scene.texture_source(index)?)?;
                }
            }
            let mut batch = crate::gpu::upload_budget::UploadBatch::new("texture replace", 32);
            for &index in &replaced {
                let gpu = self.texture_for(scene, index, &mut batch)?;
                self.rw.cache.textures[index] = gpu;
                self.rw.cache.texture_revisions[index] = scene.texture_revisions()[index];
                self.rw.cache.sprite_groups[index] = None;
                self.rw.cache.ribbon_groups[index] = None;
            }
            batch.flush(&self.queue);
            self.rw.cache.asset_rev = self.rw.cache.asset_rev.wrapping_add(1);
            self.lights.fx_groups = None;
            if let Some(bt) = &mut self.lit.bindless {
                bt.mark_dirty();
            }
        }
        // Stream textures' new pictures, converted in place (no rebinding).
        // A texture uploaded again (its slot replaced) takes its picture
        // again.
        for &index in &replaced {
            self.rw.cache.stream_serials.remove(&index);
            self.rw.cache.stream_planes.remove(&index);
            #[cfg(target_arch = "wasm32")]
            self.rw.cache.stream_staging.remove(&index);
        }
        self.convert_stream_planes(scene);
        #[cfg(target_arch = "wasm32")]
        self.copy_stream_frames(scene);
        // A pack holding a replaced texture is made again with its materials.
        if !replaced_set.is_empty() {
            let replaced_slot = |slot: &u32| {
                TextureHandle::from_slot(*slot).is_some_and(|h| replaced_set.contains(&h.index()))
            };
            self.rw
                .cache
                .packs
                .retain(|key, _| !key.iter().any(replaced_slot));
        }
        let samples_replaced = |m: &StandardMaterial| {
            !replaced_set.is_empty()
                && m.textures()
                    .iter()
                    .chain(m.physical_textures().iter())
                    .chain(m.relief_textures().iter())
                    .flatten()
                    .any(|h| replaced_set.contains(&h.index()))
        };
        // The scene's material style: every lit material takes it where it
        // leaves a field at its default, so a change restyles them all.
        let restyle = self.rw.cache.material_style != scene.look.stylise.material;
        self.rw.cache.material_style = scene.look.stylise.material;
        // The quality's anisotropy: a new materials' sampler, which the
        // bindless group binds, and every material's in its turn (below).
        let anisotropy = scene.frame.quality.anisotropy(self.info.sprite_anisotropy);
        if anisotropy != self.shared.material_anisotropy {
            self.shared.material_anisotropy = anisotropy;
            self.shared.material_sampler =
                crate::renderer::init::material_sampler(&self.device, anisotropy);
            if let Some(bt) = &mut self.lit.bindless {
                bt.mark_dirty();
            }
            self.rw.cache.resampling = true;
        }
        // Every material as it was and its uniform up to date: nothing to do
        // (a pass over thousands of materials costs most of a millisecond
        // on the web, engine s96).
        let serial = scene.material_serial();
        let unchanged =
            self.rw.cache.material_serial == Some(serial) && !restyle && replaced.is_empty();
        // The materials whose parameters this frame stamps (their motion
        // this frame): the frame draws each with its own uniform, apart from
        // its aliases (SortedInstances::set_params_moved).
        let mut params_moved = Vec::new();
        let mut bindless_dirty = false;
        let mut pack_batch = crate::gpu::upload_budget::UploadBatch::new("material pack", 32);
        for (i, (material, revision)) in scene.materials().enumerate() {
            if unchanged {
                break;
            }
            if let Some(m) = self.rw.cache.materials.get_mut(i)
                && m.revision == revision
                && !samples_replaced(material)
                && !restyle
            {
                // Only the shader's parameters changed: into the uniform as
                // they are (MaterialUniform::custom), the group kept.
                let params = scene
                    .material_shader(MaterialHandle::from_index(i))
                    .map(|h| h.1);
                // With the ones the frames before drew and this frame's
                // number, in one write (engine s98, s100; the three are the
                // uniform's tail, asserted beside MaterialUniform):
                // `previous_shader_params()` reads them in this frame only,
                // so the parameters' motion stops on the next frame, a paused
                // wind's too, with nothing written then. Parameters a game
                // moves every few ticks (wind, sun) change on thousands of
                // materials, and on the web a call costs the Worker and the
                // GPU process more than its bytes.
                if let Some(p) = params.filter(|_| m.params != params) {
                    let change = material::ParamsChange {
                        custom: p,
                        previous_custom: m.params.unwrap_or(p),
                        stamp: [self.temporal.frame_index as u32, 0, 0, 0],
                    };
                    crate::traffic::write_buffer(
                        &self.queue,
                        &m.factors,
                        std::mem::offset_of!(material::MaterialUniform, custom) as u64,
                        bytemuck::bytes_of(&change),
                    );
                    m.params = params;
                    params_moved.push(i as u32);
                }
                continue;
            }
            let styled = material::styled(material, &scene.look.stylise.material);
            let material = &styled;
            let hooked = scene.material_shader(MaterialHandle::from_index(i));
            if material.draws_array_maps() && hooked.is_none() && self.lit.array_maps.is_none() {
                self.lit.array_maps = Some(material::ArrayMaps::new(
                    &self.device,
                    &self.queue,
                    [
                        &self.shared.frame_layout,
                        &self.shared.fx_layout,
                        &self.shared.palette_layout,
                        &self.shared.shadow_bind_layout,
                    ],
                    material::array_lit_source(
                        &lit_source_with(&hooks::default_hooks(), self.planar_slot()),
                        self.info.tier == Tier::Full,
                        self.info.without.features(),
                    ),
                    material::array_shadow_source(&shadow_source(&hooks::default_hooks())),
                ));
            }
            // A colour/texture edit rebuilds the group, not the vertex's
            // history: the parameters the frames before drew go into the new
            // uniform with this frame's number (engine s100). A different
            // shader has no comparable previous state.
            let previous_params = self
                .rw
                .cache
                .materials
                .get(i)
                .filter(|m| m.shader == hooked.map(|h| h.0.index()))
                .and_then(|m| m.params);
            // (A material shader reads the dissolve map's slot itself.)
            let relief = if hooked.is_none() && material.relief() != [0.0; 2] {
                Some(self.relief_pack(i, material, &mut pack_batch)?)
            } else {
                None
            };
            let uploads::MaterialBindOutput {
                bind_group,
                array,
                factors,
                stochastic,
                bindless_fits,
                bindless_record,
            } = self.material_bind_group(
                i,
                material,
                hooked.map(|h| h.1),
                previous_params,
                relief.as_ref(),
                (material.textures().into_iter().flatten()).any(|h| scene.texture_drawn_on_gpu(h)),
            )?;
            if previous_params.is_some_and(|p| Some(p) != hooked.map(|h| h.1)) {
                params_moved.push(i as u32);
            }
            // A full shader (custom.rs) draws a physical material with its
            // own entries: no physical pipelines.
            let full = hooked.is_some_and(|(sh, _)| {
                scene.shaders()[sh.index()].mode != hooks::ShaderMode::Hooks
            });
            // A surface drawn in the mesh's box is opaque and standard,
            // whatever else its material asks for.
            let shape = hooked.is_some_and(|(sh, _)| scene.shaders()[sh.index()].draws_shape());
            let physical = if material.is_physical() && !full && !shape {
                if let Some((sh, _)) = hooked
                    && !self.rw.cache.physical_shaders.contains_key(&sh.index())
                {
                    let hooks = scene.shaders()[sh.index()].hooks_wgsl();
                    let source = self
                        .info
                        .without
                        .features()
                        .compose_lit(physical_source(&hooks), self.info.tier == Tier::Full);
                    let module = self.shared.shader_modules.get_or_create(
                        &self.device,
                        "physical (material shader)",
                        source,
                    );
                    self.rw.cache.physical_shaders.insert(sh.index(), module);
                }
                Some(self.physical_bind_group(
                    i,
                    material,
                    &factors,
                    &stochastic,
                    relief.as_ref(),
                    &mut pack_batch,
                )?)
            } else {
                None
            };
            let transmissive = physical.is_some() && material.is_transmissive();
            let bindless_ok = bindless_fits
                && !material.is_transparent()
                && !transmissive
                && physical.is_none()
                && array.is_none()
                && hooked.is_none()
                && !material.dissolves()
                && material.alphaTest <= 0.0
                && material.stochastic <= 0.0
                && relief.is_none();
            let solid = !material.is_transparent()
                && !transmissive
                && !material.dissolves()
                && material.alphaTest <= 0.0;
            let gpu = GpuMaterial {
                revision,
                cut: self.rw.cache.materials.get(i).map_or(0, |m| m.cut),
                params: hooked.map(|h| h.1),
                factors,
                bind_group,
                physical,
                array,
                anisotropy,
                side: if shape { Side::Back } else { material.side() },
                shape,
                transparent: (material.is_transparent() && !shape) || transmissive,
                blend: material.is_transparent() && !shape,
                transmissive,
                volumetric: transmissive && material.thickness > 0.0,
                hair: material.hair > 0.0,
                only_hair: material.is_only_hair(),
                eye: material.irisRadius > 0.0,
                layers: material.layers(),
                scatter: if material.subsurface > 0.0
                    && material.hair <= 0.0
                    && !material.is_transparent()
                    && !transmissive
                {
                    material.subsurfaceRadius.max_element().max(0.0)
                } else {
                    0.0
                },
                // Also alpha-tested materials: they cast through the shadow
                // pass that reads the material (fs_dissolve), cut by alpha.
                dissolve: material.dissolves() || material.alphaTest > 0.0,
                coverage: material.alphaToCoverage != 0 && material.alphaTest > 0.0,
                effects: material.toon != 0
                    || material.rimIntensity > 0.0
                    || material.flash > 0.0
                    || material.dissolves(),
                features: crate::pipeline_features::Features::of_material(material),
                outline: material.outlineWidth > 0.0,
                outline_width: material.outlineWidth.clamp(0.0, 31.0),
                outline_color: material.outlineColor.to_array(),
                shader: hooked.map(|h| h.0.index()),
                // An array-map instance's transform carries its layer: the
                // occluder depth pass reads transforms as they are.
                occluder: solid && hooked.is_none() && !material.draws_array_maps(),
                solid,
                lean: false,
                wire_only: material.wireframe == 1,
                wireframe: (material.wireframe != 0).then(|| crate::lines::Wire {
                    color: (material.wireframeColor != glam::Vec3::ZERO).then(|| {
                        let c = material.wireframeColor;
                        [c.x, c.y, c.z, material.opacity]
                    }),
                    angle: material.wireframeAngle.clamp(0.0, 180.0),
                }),
                bindless_ok,
                bindless_record,
            };
            let gpu = GpuMaterial {
                // The material style's surface reads the mesh's own
                // position, which the lean stages do not hand on.
                lean: gpu.occluder
                    && gpu.physical.is_none()
                    && !gpu.effects
                    && !gpu.outline
                    && !((material.grime > 0.0 || material.scuffs > 0.0)
                        && material.grimeHeight > 0.0)
                    && !(scene.look.stylise.material.surface_on()
                        && material.unlit == 0
                        && material.styled != 0)
                    && relief.is_none()
                    && material.textures().iter().all(Option::is_none),
                ..gpu
            };
            if i < self.rw.cache.materials.len() {
                if bytemuck::bytes_of(&self.rw.cache.materials[i].bindless_record)
                    != bytemuck::bytes_of(&gpu.bindless_record)
                {
                    bindless_dirty = true;
                }
                self.rw.cache.materials[i] = gpu;
            } else {
                bindless_dirty = true;
                self.rw.cache.materials.push(gpu);
            }
        }
        pack_batch.flush(&self.queue);
        // A new sampler reaches the materials a few to a frame: a street's
        // two thousand written at once took 0.13 s on DX12. Until its turn a
        // material draws with the sampler it has, and only its groups are
        // made again, so nothing kept by `asset_rev` goes. A frame that
        // waits (a capture) has them all.
        if self.rw.cache.resampling {
            let most = if crate::deferred::waits() {
                usize::MAX
            } else {
                RESAMPLED_PER_FRAME
            };
            let stale = |m: &&mut GpuMaterial| m.anisotropy != anisotropy;
            let mut behind = self.rw.cache.materials.iter_mut().filter(stale);
            for m in behind.by_ref().take(most) {
                m.resample(&self.device, &self.shared.material_sampler, anisotropy);
            }
            self.rw.cache.resampling = behind.next().is_some();
        }
        if !replaced.is_empty() || !patched.is_empty() {
            let came = |h: &TextureHandle| {
                replaced_set.contains(&h.index()) || patched.contains(&h.index())
            };
            for (gpu, (m, _)) in self.rw.cache.materials.iter_mut().zip(scene.materials()) {
                if gpu.cast_textures(m).iter().flatten().any(came) {
                    gpu.cut += 1;
                }
            }
        }
        if !unchanged {
            self.rw.cache.asset_rev = self.rw.cache.asset_rev.wrapping_add(1);
            self.rw.cache.material_serial = Some(serial);
            let mut features = crate::pipeline_features::Features::NONE;
            let mut any_effects = false;
            let mut any_wire = false;
            for m in &self.rw.cache.materials {
                features = features | m.features;
                any_effects |= m.effects;
                any_wire |= m.wireframe.is_some();
            }
            self.rw.cache.material_features = features;
            self.rw.cache.any_effects = any_effects;
            self.rw.cache.any_wire = any_wire;
            self.post.line_colors.update(
                &self.device,
                &self.queue,
                self.rw.cache.material_style.outline_color,
                self.rw.cache.materials.iter().map(|m| m.outline_color),
            );
            if self
                .info
                .caps
                .contains(Caps::BINDLESS_TEXTURES | Caps::VERTEX_STORAGE)
                && !self.rw.cache.materials.is_empty()
            {
                let created = self.lit.bindless.is_none();
                let planar = self.planar_slot();
                let bt = self.lit.bindless.get_or_insert_with(|| {
                    crate::bindless::BindlessTable::new(
                        &self.device,
                        &self.shared.frame_layout,
                        &self.shared.fx_layout,
                        crate::bindless::bindless_lit_source(
                            &lit_source_with(&hooks::default_hooks(), planar),
                            self.info.tier == Tier::Full,
                            self.info.without.features(),
                        ),
                    )
                });
                if created || bindless_dirty {
                    bt.sync_materials_from(&self.device, &self.queue, &self.rw.cache.materials);
                }
            }
        }
        // Also when the pass was skipped: nothing is stamped in that frame.
        self.rw.instances.sorted.set_params_moved(params_moved);
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
impl Renderer {
    /// The web's decoded VideoFrames into their stream textures, on the GPU
    /// (the browser converts YUV to sRGB RGBA as it copies), each closed
    /// once its copy is issued.
    fn copy_stream_frames(&mut self, scene: &RenderScene) {
        let frames = std::mem::take(&mut *scene.stream_external_cell().borrow_mut());
        let mut to_fold: Vec<(usize, wgpu::TextureView)> = Vec::new();
        for (index, frame) in frames {
            let Ok(TextureSource::Target(t)) = scene.texture_source(index) else {
                frame.close();
                continue;
            };
            let Some(gpu) = self.rw.cache.textures.get(index) else {
                frame.close();
                continue;
            };
            let packed = scene.stream_packed.contains(&index);
            let tall = if packed { t.height * 2 } else { t.height };
            let (w, h) = (
                frame.display_width().min(t.width),
                frame.display_height().min(tall),
            );
            let target = gpu.view.clone();
            // A packed-alpha frame lands in its staging copy, then is folded.
            let dest = if packed {
                self.stream_staging(index, t.width, tall).0.clone()
            } else {
                target.texture().clone()
            };
            let source = wgpu::CopyExternalImageSourceInfo {
                source: wgpu::ExternalImageSource::VideoFrame(frame),
                origin: wgpu::Origin2d::ZERO,
                flip_y: false,
            };
            self.queue.copy_external_image_to_texture(
                &source,
                wgpu::CopyExternalImageDestInfo {
                    texture: &dest,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                    color_space: wgpu::PredefinedColorSpace::Srgb,
                    premultiplied_alpha: false,
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
            if let wgpu::ExternalImageSource::VideoFrame(f) = &source.source {
                f.close();
            }
            if packed {
                to_fold.push((index, target));
            }
        }
        if !to_fold.is_empty() {
            self.fold_streams(&to_fold);
        }
    }

    /// The packed stream texture `index`'s staging copy (`width` x `tall`,
    /// 8-bit, the browser's sRGB values as stored) and its fold group.
    fn stream_staging(
        &mut self,
        index: usize,
        width: u32,
        tall: u32,
    ) -> &(wgpu::Texture, wgpu::BindGroup) {
        if self.rw.cache.stream_fold.is_none() {
            let module = crate::gpu::shader_module(
                &self.device,
                wgpu::ShaderModuleDescriptor {
                    label: Some("video fold"),
                    source: wgpu::ShaderSource::Wgsl(crate::gpu::video::fold_source().into()),
                },
            );
            let layout = self
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("video fold"),
                    entries: &[wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    }],
                });
            let pl = self
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("video fold"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                });
            let pipeline = crate::traffic::create_render_pipeline(
                &self.device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("video fold"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: wgpu::TextureFormat::Rgba8UnormSrgb,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(&self.device).as_ref(),
                },
            );
            self.rw.cache.stream_fold = Some((pipeline, layout));
        }
        let (_, layout) = self.rw.cache.stream_fold.as_ref().expect("made above");
        let device = &self.device;
        self.rw
            .cache
            .stream_staging
            .entry(index)
            .or_insert_with(|| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("video fold staging"),
                    size: wgpu::Extent3d {
                        width,
                        height: tall,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    // copyExternalImageToTexture needs the attachment usage.
                    usage: wgpu::TextureUsages::COPY_DST
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                let view = texture.create_view(&Default::default());
                let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("video fold"),
                    layout,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    }],
                });
                (texture, group)
            })
    }

    /// Draws all queued packed stream textures' staging copies, folded (colour
    /// above, matte below as alpha), into their targets in a single submission.
    fn fold_streams(&mut self, streams: &[(usize, wgpu::TextureView)]) {
        let Some((pipeline, _)) = self.rw.cache.stream_fold.as_ref() else {
            return;
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("video fold"),
            });
        let mut encoded = false;
        for (index, target) in streams {
            let Some((_, group)) = self.rw.cache.stream_staging.get(index) else {
                continue;
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("video fold"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
            encoded = true;
        }
        if encoded {
            self.queue.submit(Some(encoder.finish()));
        }
    }
}

/// A stream texture's planes on the GPU ([`RenderScene::write_stream_planes`]):
/// Y, U and V as R8 textures of its picture's size, the conversion's
/// uniform (matrix and packed alpha) and their bind group.
pub(crate) struct YuvPlanes {
    size: (u32, u32),
    planes: [wgpu::Texture; 3],
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl Renderer {
    /// Each stream texture's new picture: its three planes written to
    /// their R8 textures (1.5 bytes a pixel), then converted into the
    /// stream texture by one full-screen draw (`video_yuv.wgsl`), every
    /// stream's in one submission before the frame draws.
    fn convert_stream_planes(&mut self, scene: &RenderScene) {
        let mut encoder: Option<wgpu::CommandEncoder> = None;
        for (&index, (serial, picture)) in scene.stream_frames() {
            if self.rw.cache.stream_serials.get(&index) == Some(serial) {
                continue;
            }
            let (Some(planes), Some(gpu)) = (picture.planes(), self.rw.cache.textures.get(index))
            else {
                continue;
            };
            let target = gpu.view.clone();
            let (w, h) = (picture.width, picture.height);
            let sizes = [
                (w, h),
                (w.div_ceil(2), h.div_ceil(2)),
                (w.div_ceil(2), h.div_ceil(2)),
            ];
            self.yuv_planes(index, (w, h));
            let (Some((pipeline, _)), Some(staged)) = (
                self.rw.cache.stream_yuv.as_ref(),
                self.rw.cache.stream_planes.get(&index),
            ) else {
                continue;
            };
            for ((texture, bytes), (pw, ph)) in staged.planes.iter().zip(planes).zip(sizes) {
                crate::traffic::write_texture(
                    &self.queue,
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(pw),
                        rows_per_image: Some(ph),
                    },
                    wgpu::Extent3d {
                        width: pw,
                        height: ph,
                        depth_or_array_layers: 1,
                    },
                );
            }
            let mode = [
                u32::from(picture.bt601),
                u32::from(picture.packed_alpha),
                0,
                0,
            ];
            crate::traffic::write_buffer(
                &self.queue,
                &staged.uniform,
                0,
                bytemuck::cast_slice(&mode),
            );
            let encoder = encoder.get_or_insert_with(|| {
                self.device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("video yuv"),
                    })
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("video yuv"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &staged.group, &[]);
            pass.draw(0..3, 0..1);
            drop(pass);
            self.rw.cache.stream_serials.insert(index, *serial);
        }
        if let Some(encoder) = encoder {
            self.queue.submit(Some(encoder.finish()));
        }
    }

    /// Stream texture `index`'s planes for a picture of `size`, made (with
    /// the conversion's pipeline, on the first) or made again for a new
    /// size.
    fn yuv_planes(&mut self, index: usize, size: (u32, u32)) {
        if self.rw.cache.stream_yuv.is_none() {
            let module = crate::gpu::shader_module(
                &self.device,
                wgpu::ShaderModuleDescriptor {
                    label: Some("video yuv"),
                    source: wgpu::ShaderSource::Wgsl(crate::gpu::video::yuv_source().into()),
                },
            );
            let plane = |binding: u32| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            };
            let layout = self
                .device
                .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("video yuv"),
                    entries: &[
                        plane(0),
                        plane(1),
                        plane(2),
                        wgpu::BindGroupLayoutEntry {
                            binding: 3,
                            visibility: wgpu::ShaderStages::FRAGMENT,
                            ty: wgpu::BindingType::Buffer {
                                ty: wgpu::BufferBindingType::Uniform,
                                has_dynamic_offset: false,
                                min_binding_size: None,
                            },
                            count: None,
                        },
                    ],
                });
            let pl = self
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("video yuv"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                });
            let pipeline = crate::traffic::create_render_pipeline(
                &self.device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("video yuv"),
                    layout: Some(&pl),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: wgpu::TextureFormat::Rgba8UnormSrgb,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(&self.device).as_ref(),
                },
            );
            self.rw.cache.stream_yuv = Some((pipeline, layout));
        }
        if self
            .rw
            .cache
            .stream_planes
            .get(&index)
            .is_some_and(|p| p.size != size)
        {
            self.rw.cache.stream_planes.remove(&index);
        }
        let (_, layout) = self.rw.cache.stream_yuv.as_ref().expect("made above");
        let device = &self.device;
        self.rw.cache.stream_planes.entry(index).or_insert_with(|| {
            let (w, h) = size;
            let plane = |width: u32, height: u32| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("video plane"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::R8Unorm,
                    usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                })
            };
            let planes = [
                plane(w, h),
                plane(w.div_ceil(2), h.div_ceil(2)),
                plane(w.div_ceil(2), h.div_ceil(2)),
            ];
            let uniform = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("video yuv"),
                    size: 16,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            let views = planes
                .each_ref()
                .map(|t| t.create_view(&Default::default()));
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("video yuv"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&views[0]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&views[1]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(&views[2]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: uniform.as_entire_binding(),
                    },
                ],
            });
            YuvPlanes {
                size,
                planes,
                uniform,
                group,
            }
        });
    }
}

/// Estimates the bytes `sync_meshlet_pool` will upload for mesh `i`.
fn meshlet_pool_estimate(scene: &RenderScene, i: usize, pooled: bool) -> u64 {
    if !pooled {
        return 0;
    }
    let vert_bytes = scene.meshes()[i].vertices.len() as u64 * std::mem::size_of::<Vertex>() as u64;
    let cluster_bytes = scene.mesh_clusters_all()[i].as_ref().map_or(0, |c| {
        c.indices.len() as u64 * 4
            + c.clusters.len() as u64 * std::mem::size_of::<crate::meshlet::Cluster>() as u64
    });
    let foliage_bytes = scene.mesh_foliage_all()[i].as_ref().map_or(0, |f| {
        f.vertices.len().div_ceil(4) as u64 * std::mem::size_of::<Vertex>() as u64
    });
    vert_bytes + cluster_bytes + foliage_bytes
}

/// Estimates `(total_bytes, meshlet_bytes, slab_verts, slab_indices)` for
/// uploading mesh slot `i`.
fn estimate_mesh_upload_bytes(
    scene: &RenderScene,
    i: usize,
    (pooled, scattered): (bool, bool),
    existing_surface: Option<&surface::SurfaceMesh>,
    existing_strands: Option<&strands::StrandMesh>,
    level: u32,
) -> (u64, u64, u64, u64) {
    let mesh = &scene.meshes()[i];
    let v = mesh.vertices.len() as u64;
    let idx = mesh.indices.len() as u64;
    let skin_bytes = if scene.skins()[i].is_some() || scene.morphs()[i].is_some() {
        v * std::mem::size_of::<skin::SkinVertex>() as u64
    } else {
        0
    };
    if let Some(draw) = &scene.mesh_strands[i] {
        // The points go up every change, the strands' buffers once.
        let coat = if existing_strands.is_some_and(|s| s.of(draw)) {
            0
        } else {
            draw.coat.vertices() * std::mem::size_of::<Vertex>() as u64
        };
        return (v * 16 + coat, 0, 0, 0);
    }
    if scene.mesh_surfaces[i].is_some() {
        if existing_surface.is_some_and(|s| s.matches(mesh, level)) {
            let bytes = if scene.mesh_visual[i].is_none() {
                v * 12
            } else {
                0
            };
            return (bytes, 0, 0, 0);
        }
        let est = v * (std::mem::size_of::<Vertex>() as u64 + 12) + idx * 4 + skin_bytes;
        return (est, 0, 0, 0);
    }
    // Its copies' vertices, and no others until something else draws it.
    let copies = match scattered {
        true => v * std::mem::size_of::<crate::ScatterVertex>() as u64,
        false => 0,
    };
    let compact = scene.mesh_encodings()[i] == VertexEncoding::Compact
        && scene.skins()[i].is_none()
        && scene.morphs()[i].is_none();
    if compact {
        let bytes = v * std::mem::size_of::<crate::mesh::compact::CompactVertex>() as u64 + idx * 4;
        return (bytes + copies, 0, 0, 0);
    }
    if scattered {
        return (copies + idx * 4 + skin_bytes, 0, 0, 0);
    }
    if pooled {
        let meshlet = meshlet_pool_estimate(scene, i, true);
        return (meshlet + idx * 4 + skin_bytes, meshlet, 0, idx);
    }
    let full = v * (std::mem::size_of::<Vertex>() as u64 + std::mem::size_of::<[f32; 3]>() as u64)
        + idx * 4
        + skin_bytes;
    (full, 0, v, idx)
}

fn crowd_distance(crowd: &crate::Crowd, camera: Vec3) -> f32 {
    crowd
        .members
        .iter()
        .map(|m| m.transform.w_axis.truncate().distance_squared(camera))
        .fold(f32::INFINITY, f32::min)
}

/// Minimum squared distance from the camera to any user of each mesh slot
/// (smaller uploads first; `0.0` for scatter, lake meshes, and surfaces).
fn mesh_priority_dist_sq(scene: &RenderScene) -> Vec<f32> {
    let n = scene.meshes().len();
    let mut dist = vec![f32::INFINITY; n];
    let cam = scene.frame.camera.position;
    for inst in &scene.objects.instances {
        let i = inst.mesh.index();
        if i < n {
            let d = inst.transform.w_axis.truncate().distance_squared(cam);
            if d.is_finite() {
                dist[i] = dist[i].min(d);
            }
        }
    }
    for inst in &scene.objects.skinned_instances {
        let i = inst.mesh.index();
        if i < n {
            let d = inst.transform.w_axis.truncate().distance_squared(cam);
            if d.is_finite() {
                dist[i] = dist[i].min(d);
            }
        }
    }
    for crowd in &scene.objects.crowds {
        let d = crowd_distance(crowd, cam);
        for mesh in crowd.parts.iter().flat_map(|p| &p.levels) {
            if let Some(slot) = dist.get_mut(mesh.index()) {
                *slot = slot.min(d);
            }
        }
    }
    for s in &scene.world.scatters {
        let i = s.mesh.index();
        if i < n {
            dist[i] = 0.0;
        }
    }
    for w in &scene.world.water {
        if let crate::water::WaterForm::Lake(lake) = &w.form
            && let crate::water::LakeOutline::Mesh { mesh, .. } = &lake.outline
        {
            let i = mesh.index();
            if i < n {
                dist[i] = 0.0;
            }
        }
    }
    for (i, d) in dist.iter_mut().enumerate() {
        if scene.mesh_simulated(i) {
            *d = 0.0;
        }
    }
    dist
}

/// Minimum squared distance from the camera to any user of each texture slot
/// (smaller uploads first; `0.0` for terrain, sprites, ribbons, and beams).
fn texture_priority(scene: &RenderScene) -> Vec<f32> {
    let n = scene.texture_count();
    let mut dist = vec![f32::INFINITY; n];
    let mut mat_dist = vec![f32::INFINITY; scene.material_count()];
    let cam = scene.frame.camera.position;
    for inst in &scene.objects.instances {
        let mi = inst.material.index();
        if mi < mat_dist.len() {
            let d = inst.transform.w_axis.truncate().distance_squared(cam);
            if d.is_finite() {
                mat_dist[mi] = mat_dist[mi].min(d);
            }
        }
    }
    for inst in &scene.objects.skinned_instances {
        let mi = inst.material.index();
        if mi < mat_dist.len() {
            let d = inst.transform.w_axis.truncate().distance_squared(cam);
            if d.is_finite() {
                mat_dist[mi] = mat_dist[mi].min(d);
            }
        }
    }
    for crowd in &scene.objects.crowds {
        let d = crowd_distance(crowd, cam);
        for part in &crowd.parts {
            for material in std::iter::once(&part.material).chain(&part.level_materials) {
                if let Some(slot) = mat_dist.get_mut(material.index()) {
                    *slot = slot.min(d);
                }
            }
        }
    }
    for s in &scene.world.scatters {
        let mi = s.material.index();
        if mi < mat_dist.len() {
            mat_dist[mi] = 0.0;
        }
    }
    for (mi, (mat, _)) in scene.materials().enumerate() {
        let d = mat_dist[mi];
        if d < f32::INFINITY {
            for h in mat
                .textures()
                .iter()
                .chain(mat.physical_textures().iter())
                .chain(mat.relief_textures().iter())
                .flatten()
            {
                let ti = h.index();
                if ti < n {
                    dist[ti] = dist[ti].min(d);
                }
            }
        }
    }
    for t in &scene.world.terrains {
        for layer in &t.layers {
            for h in [layer.albedo, layer.normal].into_iter().flatten() {
                let ti = h.index();
                if ti < n {
                    dist[ti] = 0.0;
                }
            }
        }
    }
    for s in &scene.sprite.sprites {
        if let Some(h) = s.texture {
            let ti = h.index();
            if ti < n {
                dist[ti] = 0.0;
            }
        }
    }
    for r in &scene.effects.ribbons {
        if let Some(h) = r.texture {
            let ti = h.index();
            if ti < n {
                dist[ti] = 0.0;
            }
        }
    }
    for b in &scene.effects.beams {
        if let Some(h) = b.texture {
            let ti = h.index();
            if ti < n {
                dist[ti] = 0.0;
            }
        }
    }
    for d in &scene.effects.decals {
        let dist_sq = d.transform.w_axis.truncate().distance_squared(cam);
        let d_val = if dist_sq.is_finite() { dist_sq } else { 0.0 };
        for h in [d.texture, d.normal_map].into_iter().flatten() {
            let ti = h.index();
            if ti < n {
                dist[ti] = dist[ti].min(d_val);
            }
        }
    }
    dist
}

/// The skin a mesh draws with: its own, all-zero weights for a morphed
/// mesh without one (its bind pose), none for a plain mesh. An error for a
/// skin or morph targets that do not fit its vertices.
fn skin_source(
    scene: &RenderScene,
    index: usize,
) -> Result<Option<std::borrow::Cow<'_, SkinData>>, RenderError> {
    let n = scene.meshes()[index].vertices.len();
    let morph = scene.morphs()[index].as_ref();
    if let Some(m) = morph {
        let targets = m.positions.len();
        let bad = targets == 0
            || targets > MAX_MORPH_TARGETS
            || m.positions.iter().any(|t| t.len() != n)
            || m.normals
                .as_ref()
                .is_some_and(|ns| ns.len() != targets || ns.iter().any(|t| t.len() != n));
        if bad {
            return Err(RenderError::InvalidData(format!(
                "mesh {index}: {targets} morph targets (1 to {MAX_MORPH_TARGETS}, one delta per vertex each, {n} vertices)"
            )));
        }
    }
    let source = match &scene.skins()[index] {
        None if morph.is_some() => Some(std::borrow::Cow::Owned(SkinData {
            joints: vec![[0; 4]; n],
            weights: vec![[0.0; 4]; n],
        })),
        other => other.as_ref().map(std::borrow::Cow::Borrowed),
    };
    if let Some(skin) = &source
        && (skin.joints.len() != n || skin.weights.len() != n)
    {
        return Err(RenderError::InvalidData(format!(
            "mesh {index}: a skin of {} joints and {} weights for {n} vertices",
            skin.joints.len(),
            skin.weights.len()
        )));
    }
    Ok(source)
}

impl Renderer {
    /// Uploads mesh `index`'s joints and weights ([`skin_source`]; its old
    /// buffer is dropped), its joint boxes and its morphs' reaches. Whether the
    /// morph storage's layout moved: only edits to a resident range invalidate it.
    fn set_skin(&mut self, scene: &RenderScene, index: usize, source: Option<&SkinData>) -> bool {
        self.rw.cache.skins[index] = source.map(|skin| {
            let data: Vec<skin::SkinVertex> = skin
                .joints
                .iter()
                .zip(&skin.weights)
                .map(|(&joints, &weights)| skin::SkinVertex { joints, weights })
                .collect();
            let mut bytes = bytemuck::cast_slice(&data).to_vec();
            if bytes.is_empty() {
                bytes = vec![0u8; 24];
            }
            crate::buffer_init(
                &self.device,
                &self.queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("skin"),
                    contents: &bytes,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE,
                },
            )
        });
        self.rw.cache.joint_boxes[index] = scene.skins()[index]
            .as_ref()
            .map(|k| {
                let positions: Vec<[f32; 3]> = scene.meshes()[index]
                    .vertices
                    .iter()
                    .map(|v| v.position)
                    .collect();
                skin::joint_boxes(&positions, k)
            })
            .unwrap_or_default();
        self.rw.cache.morph_reaches[index] = scene.morphs()[index]
            .as_ref()
            .map(skin::morph_reaches)
            .unwrap_or_default();
        self.rw
            .cache
            .morph_ranges
            .get(index)
            .is_some_and(|&(_, targets)| targets > 0)
    }
}

/// Baked clips and crowds never read morphs. Append only the new live
/// meshes, including poses prepared before their first visible frame.
fn sync_morphs(
    scene: &RenderScene,
    ranges: &mut Vec<(u32, u32)>,
    first: usize,
    ready: impl Fn(usize) -> bool,
) -> Vec<[f32; 4]> {
    ranges.resize(scene.meshes().len(), (0, 0));
    let mut out = Vec::new();
    let live = scene
        .objects
        .skinned_instances
        .iter()
        .filter(|s| s.baked.is_none())
        .map(|s| s.mesh);
    for mesh in live.chain(scene.objects.prepare_morphs.iter().copied()) {
        let i = mesh.index();
        if scene.contains_mesh(mesh)
            && ranges[i].1 == 0
            && ready(i)
            && let Some(m) = &scene.morphs()[i]
            && !m.positions.is_empty()
        {
            ranges[i] = ((first + out.len()) as u32, m.positions.len() as u32);
            pack_morphs(m, scene.meshes()[i].vertices.len(), first, &mut out);
        }
    }
    out
}

/// How many headers each vertex of `m` has.
fn morph_headers(m: &MorphTargets) -> usize {
    1 + usize::from(m.positions.len() > skin::NARROW_TARGETS)
}

/// Appends a mesh's morph targets to the morph deltas in their sparse form
/// (`skin.rs`, the palette buffer's layout): each vertex's headers (its first
/// entry and the targets that move it), then its entries for those targets,
/// the position delta and the normal delta.
fn pack_morphs(m: &MorphTargets, vertices: usize, offset: usize, out: &mut Vec<[f32; 4]>) {
    let base = out.len();
    let headers = morph_headers(m);
    out.resize(base + vertices * headers, [0.0; 4]);
    // Split vertices keep independent masks but can address the same list
    // of deltas. Check the entire list on a hash hit, never just the hash.
    use std::hash::Hasher;
    let mut lists = rustc_hash::FxHashMap::<u64, std::ops::Range<usize>>::default();
    let mut moving = Vec::new();
    for v in 0..vertices {
        let mut first = out.len();
        moving.clear();
        for (t, positions) in m.positions.iter().enumerate() {
            let dp = positions[v];
            let dn = m.normals.as_ref().map_or(Vec3::ZERO, |ns| ns[t][v]);
            if dp != Vec3::ZERO || dn != Vec3::ZERO {
                moving.push(t);
                out.push(dp.extend(0.0).to_array());
                out.push(dn.extend(0.0).to_array());
            }
        }
        if first < out.len() {
            let mut hash = rustc_hash::FxHasher::default();
            hash.write(bytemuck::cast_slice(&out[first..]));
            let prior = lists.entry(hash.finish()).or_insert(first..out.len());
            if prior.start != first && out[prior.clone()] == out[first..] {
                out.truncate(first);
                first = prior.start;
            }
        }
        let [a, b, c, d, e, f] = skin::target_words(moving.iter().copied());
        out[base + v * headers] = [skin::morph_address((offset + first) as u32), a, b, c];
        if headers == 2 {
            out[base + v * headers + 1] = [d, e, f, 0.0];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Decode as the vertex and pre-skin shaders do.
    fn morph_index(address: f32) -> usize {
        assert!(address.is_normal());
        (address.to_bits() - 1.0f32.to_bits()) as usize
    }

    #[test]
    fn last_mesh_keeps_its_pose_beyond_float_precision() {
        let m = MorphTargets {
            positions: vec![vec![Vec3::Y, Vec3::X]],
            normals: Some(vec![vec![Vec3::Z, Vec3::NEG_Y]]),
        };
        let pose = |base: usize| {
            let mut packed = vec![[0.0; 4]; base];
            pack_morphs(&m, 2, 0, &mut packed);
            let palette_z = skin::morph_address(base as u32);
            let header = packed[morph_index(palette_z) + 1];
            let delta = Vec3::from_slice(&packed[morph_index(header[0])]);
            Vec3::Z + 0.75 * delta
        };
        assert_eq!(pose(0), Vec3::new(0.75, 0.0, 1.0));
        assert_eq!(pose((1 << 24) + 1), pose(0));
    }

    /// A released morphed mesh leaves the packed storage, and the meshes
    /// after it are found where their deltas now are.
    #[test]
    fn morph_layout_follows_released_meshes() {
        let mut scene = RenderScene::new();
        let morphed = |scene: &mut RenderScene, lift: f32| {
            let mesh = crate::shapes::plane(1.0, 1.0);
            let n = mesh.vertices.len();
            let h = scene.add_mesh(mesh);
            let targets = MorphTargets {
                positions: vec![vec![Vec3::Y * lift; n]],
                normals: None,
            };
            assert!(scene.set_morph_targets(h, targets));
            h
        };
        let first = morphed(&mut scene, 1.0);
        let second = morphed(&mut scene, 2.0);
        assert!(scene.remove_mesh(first));
        let third = morphed(&mut scene, 3.0);
        assert_eq!(third.index(), first.index(), "the released slot is reused");
        let mut ranges = Vec::new();
        let material = scene.add_material(crate::Material::default());
        let mut actor = skin::SkinnedInstance::new(second, material, Mat4::IDENTITY, 0);
        actor.baked = Some(skin::BakedPose {
            clip: 0,
            frame: 0.,
            previous_clip: 0,
            previous_frame: 0.,
            previous_transform: Mat4::IDENTITY,
        });
        scene.objects.skinned_instances.push(actor);
        assert!(sync_morphs(&scene, &mut ranges, 0, |_| true).is_empty());
        scene.objects.prepare_morphs.push(second);
        let mut packed = sync_morphs(&scene, &mut ranges, 0, |_| true);
        assert!(!packed.is_empty());
        scene.objects.prepare_morphs.clear();
        for mesh in [second, third] {
            scene
                .objects
                .skinned_instances
                .push(skin::SkinnedInstance::new(
                    mesh,
                    material,
                    Mat4::IDENTITY,
                    0,
                ));
        }
        let tail = sync_morphs(&scene, &mut ranges, packed.len(), |_| true);
        assert_eq!(tail.len(), packed.len());
        packed.extend(tail);
        assert!(sync_morphs(&scene, &mut ranges, packed.len(), |_| true).is_empty());
        assert_eq!(
            packed.len(),
            scene
                .meshes()
                .iter()
                .map(|m| m.vertices.len() + 2)
                .sum::<usize>()
        );
        for (h, lift) in [(second, 2.0), (third, 3.0)] {
            let (first_delta, targets) = ranges[h.index()];
            assert_eq!(targets, 1);
            let [entry, moving, ..] = packed[first_delta as usize];
            assert_eq!(moving, 1.0, "its first target alone");
            assert_eq!(packed[morph_index(entry)][1], lift);
        }
        let empty = scene.add_mesh(crate::shapes::plane(1., 1.));
        scene.set_morph_targets(
            empty,
            MorphTargets {
                positions: vec![],
                normals: None,
            },
        );
        scene.objects.prepare_morphs.push(empty);
        assert!(skin_source(&scene, empty.index()).is_err());
        assert!(sync_morphs(&scene, &mut ranges, packed.len(), |_| true).is_empty());
    }

    /// A step of quality in a scene of many materials: no display frame gives
    /// more than a few of them the new sampler, all come to it, and what a
    /// changed material has made again (the lists, the probes' scene) is not.
    /// A capture has it on all at once.
    #[test]
    #[ignore = "requires GPU"]
    fn a_new_sampler_reaches_many_materials_a_few_a_frame() {
        let mut renderer = Renderer::new_blocking(&crate::RenderDesc {
            width: 32,
            height: 32,
            ..Default::default()
        })
        .unwrap();
        // A software adapter's is 1, which no quality changes.
        renderer.info.sprite_anisotropy = 16;
        let mut scene = RenderScene::new();
        let mesh = scene.add_mesh(crate::shapes::cuboid(Vec3::ONE));
        let count = 2 * RESAMPLED_PER_FRAME + 5;
        for i in 0..count {
            let material = scene.add_standard_material(StandardMaterial {
                roughness: i as f32 / count as f32,
                ..Default::default()
            });
            scene.add_instance(mesh, material, glam::Mat4::IDENTITY);
        }
        // How many materials filter with `n` after the next frame.
        let mut frame = |scene: &mut RenderScene, display: bool, n: u16| {
            scene.frame.display = display;
            scene.frame.tick += 1;
            scene.frame.quality.max_anisotropy = u32::from(n);
            renderer.render(scene, &RenderTarget::Offscreen).unwrap();
            let materials = &renderer.rw.cache.materials;
            let on = materials.iter().filter(|m| m.anisotropy == n).count();
            (on, renderer.rw.cache.asset_rev)
        };
        assert_eq!(frame(&mut scene, false, 16).0, count);
        let (on, rev) = frame(&mut scene, true, 16);
        assert_eq!(on, count);
        let steps = [1, 2, 3, 4].map(|_| frame(&mut scene, true, 8));
        let few = RESAMPLED_PER_FRAME;
        assert_eq!(steps, [few, 2 * few, count, count].map(|on| (on, rev)));
        // Another step before all have come to the last one.
        frame(&mut scene, true, 4);
        let steps = [1, 2, 3].map(|_| frame(&mut scene, true, 2).0);
        assert_eq!(steps, [few, 2 * few, count]);
        assert_eq!(frame(&mut scene, false, 16).0, count);
    }
}
