//! High-level frame orchestrator (<180 LOC), delegating each rendering phase
//! to cohesive node modules under `crates/og-render/src/graph/nodes/`.

use super::*;

impl Renderer {
    /// Draws one frame of `scene` into `target`.
    pub fn render(
        &mut self,
        scene: &RenderScene,
        target: &RenderTarget,
    ) -> Result<FrameStats, RenderError> {
        if scene.frame.unseen && !matches!(target, RenderTarget::View(_)) {
            let hidden = self.temporal.persistent.beside(&self.device);
            return self.render(scene, &RenderTarget::View(&hidden));
        }
        if let Some(reason) = self.lost() {
            return Err(RenderError::DeviceLost(reason));
        }
        // Drawn to be shown, not behind a loading screen.
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        if matches!(target, RenderTarget::Surface)
            || (self.surface.is_none() && self.loading_link.is_none())
        {
            self.loading_shown = None;
        }
        let kept = scene.objects.kept;
        let rem = scene.removal_serial();
        let inst_len = scene.objects.instances.len();
        let (vouched, dirty) = if self.rw.cache.scene_id == scene.id()
            && kept.list != 0
            && let Some((prev_list, prev_rem, prev_n)) = self.rw.cache.stale_checked
            && prev_rem == rem
        {
            if kept.list == prev_list && inst_len == prev_n {
                (inst_len, &[][..])
            } else if kept.from != 0 && kept.from == prev_list {
                (
                    kept.count.min(inst_len).min(prev_n),
                    scene.objects.dirty_instances.as_slice(),
                )
            } else {
                (0, &[][..])
            }
        } else {
            (0, &[][..])
        };
        if let Some(stale) = scene.stale_handle(vouched, dirty) {
            self.rw.cache.stale_checked = None;
            return Err(RenderError::InvalidHandle(stale));
        }
        if self.rw.cache.scene_id == scene.id() && kept.list != 0 {
            self.rw.cache.stale_checked = Some((kept.list, rem, inst_len));
        }
        // Early COVERED bailout before CPU sync & GPU uploads.
        if matches!(target, RenderTarget::Surface)
            && COVERED.load(std::sync::atomic::Ordering::Relaxed)
        {
            if let Some(gc) = self.rw.visibility.gpu_cull.as_mut() {
                gc.dropped();
            }
            return Ok(FrameStats {
                covered_skipped: true,
                ..Default::default()
            });
        }

        // A native first frame waits for every pipeline it draws with. It is
        // planned once beforehand, as a browser's is, so that all of them
        // are asked for together and the wait is as long as the slowest,
        // not as long as each pass's in turn. Behind a window's loading
        // screen it is retried as a browser's instead, and waits for none.
        let first = cfg!(not(target_arch = "wasm32")) && self.temporal.frame_index == 0;
        let planning = first && self.awaiting_display;
        if first && !planning && !self.planned_display {
            // It plans for all of the scene, so all of it is uploaded first,
            // but for what a lost device held: that comes back in slices.
            self.awaiting_display = true;
            let restoring = self.restoring_slots != 0 || self.restoring_mesh_slots != 0;
            let whole = self.uploads_whole;
            self.uploads_whole |= !restoring;
            let planned = self.render(scene, target);
            self.awaiting_display = false;
            self.uploads_whole = whole;
            planned?;
        }
        let _policy = crate::deferred::FramePolicy::open(
            !planning && (!scene.frame.display || self.capturing || self.uploads_whole || first),
        );
        let visible = matches!(target, RenderTarget::Surface) && !self.awaiting_display;
        crate::pipeline_features::begin_frame(
            visible && crate::deferred::compiler_idle(),
            !scene.frame.awaited,
            (scene.atmosphere.weather_ahead)
                .filter(|w| w.lies && !crate::deferred::waits())
                .map(|w| match w.due {
                    true => crate::deferred::Priority::Frame,
                    false => crate::deferred::Priority::Background,
                }),
        );
        let mut stages = Stages::start(self.timing.clock);
        crate::deferred::take_waited_us();
        self.timing.surface_wait_ms.set(0.0);

        // Browser-driven frames and their readbacks share a single binary.
        // Interactive frames still specialise to the active scene.
        let features = if self.capturing
            || (cfg!(target_arch = "wasm32")
                && (!scene.frame.display || scene.frame.prepare_scripted))
        {
            crate::pipeline_features::Features::ALL
        } else {
            super::setup::scene_features(scene)
        }
        .with_filter(self.shadow_filter(scene));
        self.sync_shadow_filter_variants(features);
        let aurora = usize::from(scene.atmosphere.aurora.is_some());
        self.sky.clouds_low.sky.set_variant(aurora);
        self.sky
            .sky_look_pipeline
            .set_variant(usize::from(scene.atmosphere.clouds.is_some()) + 2 * aurora);
        if let Some(c) = &mut self.sky.sky_capture
            && c.partial()
            && self.sky.sky_look_pipeline.single().poll().is_some()
        {
            c.restart();
        }
        // The live environment always captures single-sampled faces. Start
        // its sky before the first upload, alongside the compute passes.
        let capture_sky = self.sky.sky_capture.is_none()
            && scene.lighting.environment_map.is_none()
            && scene.lighting.background() == crate::Background::Procedural;
        if capture_sky {
            crate::deferred::Start::start(self.sky.sky_look_pipeline.single());
            if self.awaiting_display {
                self.lights.ibl.live_ready();
            }
        }
        // Both constructors start their compute stages. Leave the wait to
        // the culling plan, after uploads, instead of serialising them here.
        if self.rw.visibility.meshlet.is_none()
            && self.meshlets(scene)
            && scene.mesh_clusters_all().iter().any(Option::is_some)
        {
            self.rw
                .visibility
                .culling(&self.device, &self.queue, self.info.indirect_per_draw);
            self.rw
                .visibility
                .clusters(&self.device, &self.world.wind_field.lean_view);
        }
        // (The effects as the last frame had them: what is new to the picture
        // waits for what will draw it before this one's passes are planned.)
        self.frame_features = features.with(
            crate::pipeline_features::Features::EFFECTS,
            self.lit.plain_effects || self.rw.cache.any_effects,
        );
        self.ask_rain(scene);
        if let Some(t) = self.world.terrain.get_mut() {
            t.features = self.frame_features;
        }
        if let Some(s) = self.world.scatter.get_mut() {
            s.features = self.frame_features;
        }
        self.reach = super::readback::Reach::of(scene);
        self.particles.gpu.note_loaded(scene);
        // On the web a frame that would wait compiles on the GPU process's
        // main task, where a cold driver cache outlasted Chrome's watchdog.
        // These passes' pipelines are drawn with outside a pass that can skip
        // a draw, so a display frame asks for them ahead, on the browser's
        // asynchronous constructors, and draws nothing until they are made:
        // it counts as skipped, so the play gate (or the harness's prepare
        // frames) draws it again. A frame that waits still makes them at once.
        #[cfg(target_arch = "wasm32")]
        let blocked = !crate::deferred::waits()
            && (!self.pass_pipelines_ahead(scene)
                || (self.awaiting_display && self.temporal.frame_index > 0 && {
                    // Autoplay can re-enter before the first frame's Frame-priority
                    // promises resolve. Don't wait on Background/Held compiles.
                    crate::frame_pipelines_pending() != 0
                })
                || (capture_sky && self.sky.sky_look_pipeline.single().poll().is_none()));
        #[cfg(not(target_arch = "wasm32"))]
        let blocked = planning
            && (!self.pass_pipelines_ahead(scene)
                || !self.planned_display
                || crate::frame_pipelines_pending() != 0);
        #[cfg(target_arch = "wasm32")]
        if blocked
            && (!self.awaiting_display
                || !self.reach.world
                || self
                    .upload_slices
                    .load(std::sync::atomic::Ordering::Relaxed)
                    >= 2)
        {
            if let Some(gc) = self.rw.visibility.gpu_cull.as_mut() {
                gc.dropped();
            }
            crate::deferred::skip();
            return Ok(FrameStats::default());
        }

        // Match surface two-frame latency for offscreen submissions.
        #[cfg(not(target_arch = "wasm32"))]
        if matches!(target, RenderTarget::Offscreen) && self.offscreen_submissions.len() == 2 {
            crate::traffic::poll(
                &self.device,
                wgpu::PollType::Wait {
                    submission_index: self.offscreen_submissions.front().cloned(),
                    timeout: Some(crate::capture::BACKLOG_TIMEOUT),
                },
            )
            .map_err(|e| RenderError::Readback(format!("waiting for an offscreen frame: {e}")))?;
            self.offscreen_submissions.pop_front();
        }
        stages.end("wait for frame N-2");
        self.keep_loading();
        // Queue writes live until the next submit. Acquire before even the
        // first sync. Vulkan cannot discard an acquired image, so reuse it
        // across planning and recovery slices until a draw presents it.
        if cfg!(not(target_arch = "wasm32"))
            && matches!(target, RenderTarget::Surface)
            && self.pending_surface.is_none()
        {
            self.pending_surface = self.acquire_surface_frame(target, false).inspect_err(|_| {
                self.forget_frames();
            })?;
            stages.end("acquire surface");
        }
        #[cfg(target_arch = "wasm32")]
        if blocked && !self.planned_display {
            // The browser cannot run the scheduler microtask until sync and
            // the first batch plan return control to the Worker.
            crate::deferred::dispatch_pending();
        }
        let pending = crate::meshes_deferred() != 0;
        self.sync(scene)?;
        stages.end("sync");
        self.keep_loading();
        // With its materials' (toon, the dissolve), as the material pass
        // left them (a capture's are all of them already).
        self.frame_features = self.frame_features | self.rw.cache.material_features;
        if let Some(s) = self.world.scatter.get_mut() {
            s.features = self.frame_features;
        }

        // Bound upload-only turns just like submitted frames. No callbacks
        // on ordinary display frames or once the last slice is resident.
        #[cfg(target_arch = "wasm32")]
        if blocked && (crate::meshes_deferred() != 0 || crate::textures_deferred() != 0) {
            use std::sync::atomic::Ordering;
            let slices = self.upload_slices.clone();
            slices.fetch_add(1, Ordering::Relaxed);
            self.queue.on_submitted_work_done(move || {
                slices.fetch_sub(1, Ordering::Relaxed);
            });
        }

        // The first plan could not see batches whose meshes were deferred.
        // Rebuild once when the last upload lands, not on every slice.
        if blocked && self.planned_display && (!pending || crate::meshes_deferred() != 0) {
            if let Some(gc) = self.rw.visibility.gpu_cull.as_mut() {
                gc.dropped();
            }
            crate::deferred::skip();
            return Ok(FrameStats::default());
        }

        // Keep the per-frame upload budget, but don't draw the recovered
        // world into the surface or its temporal histories with stand-ins.
        let mut recovery_waiting = false;
        if self.restoring_slots != 0 {
            let slots = self
                .restoring_slots
                .min(self.rw.cache.texture_revisions.len());
            if self.rw.cache.texture_revisions[..slots].contains(&DEFERRED_REVISION) {
                recovery_waiting = true;
            } else {
                self.restoring_slots = 0;
            }
        }
        if self.restoring_mesh_slots != 0 {
            let slots = self.restoring_mesh_slots.min(self.rw.cache.meshes.len());
            if self.rw.cache.meshes[..slots]
                .iter()
                .any(|m| m.revision == DEFERRED_REVISION)
            {
                recovery_waiting = true;
            } else {
                self.restoring_mesh_slots = 0;
            }
        }
        if recovery_waiting {
            if let Some(gc) = self.rw.visibility.gpu_cull.as_mut() {
                gc.dropped();
            }
            crate::deferred::skip();
            return Ok(FrameStats::default());
        }

        let mut frames = PassFrames::default();
        let mut plans = FramePlans::default();

        // 1. Scene prep: batches, crowds, skinned culling, camera & reflections.
        let (mut prep, _samples_changed) = self.node_prepare_scene(scene, &mut stages)?;
        self.keep_loading();
        // 2. Effects, particles, pipeline warming, overlay, lines & sprite arenas.
        let mut fx =
            self.node_prepare_effects(scene, &mut prep, &mut frames, &mut plans, &mut stages)?;
        self.keep_loading();
        // 3. Shadow inputs, GPU/CPU culling plans, world, lights & shadow planning.
        let mut cw = self.node_prepare_cull_world(
            scene,
            &mut prep,
            &fx,
            &mut frames,
            &mut plans,
            &mut stages,
        )?;
        self.keep_loading();
        // The draw keys depend on actual batches, not on completed compute
        // pipelines. Plan once while those compile, without encoding a pass.
        if blocked {
            self.planned_display = true;
            // What the frame's later stages would ask for only once these
            // are made: a second wait as long as its slowest pipeline.
            self.upload_paint(scene, target);
            PuffDepthPass::plan(
                self,
                PuffDepthInputs {
                    scene,
                    particles: &fx.particle_frame,
                    to_light: cw.to_light,
                    shadows: !frames.cascade.cascades.is_empty(),
                },
            );
            self.leave_planned(prep, fx, cw);
            crate::deferred::skip();
            return Ok(FrameStats::default());
        }
        // 4. Uploads, uniforms, data-driven pass list, RenderGraph v2 & surface acquire.
        let ug = self.node_upload_and_graph(
            scene,
            target,
            &mut prep,
            &mut fx,
            &mut cw,
            &mut frames,
            &mut plans,
            &mut stages,
        )?;
        // 5. Pre-graph compute, bindings, graph execution & frame submission.
        let mut stats =
            self.node_bind_and_encode(scene, target, prep, fx, cw, ug, frames, plans, &mut stages)?;
        // The frame is whole as drawn, so what it metered and cached holds,
        // but not yet the scene's.
        if self.rw.instances.sorted.withholds() || self.rw.instances.withholds_skinned {
            crate::deferred::skip();
        }
        // A device lost while the frame was made drew none of it.
        if let Some(reason) = self.lost() {
            return Err(RenderError::DeviceLost(reason));
        }
        if scene.frame.display && crate::deferred::skipped_now() == 0 {
            self.awaiting_display = false;
            self.ask_mesh_snow(scene);
            if visible && aurora == 0 && !scene.frame.awaited && crate::deferred::compiler_idle() {
                let sky = &self.sky.sky_look_pipeline;
                let clouds = &self.sky.clouds_low.sky;
                let full = sky.variant_cell(2 + usize::from(scene.atmosphere.clouds.is_some()));
                if self.reach.trails
                    && let Some(g) = &self.strips.gpu_trails
                    && !g.pipeline.asked()
                {
                    g.pipeline.start_at(crate::deferred::Priority::Background);
                } else if sky.cell().asked() && !full.asked() {
                    full.start_at(crate::deferred::Priority::Background);
                } else if clouds.cell().asked() && !clouds.variant_cell(1).asked() {
                    clouds
                        .variant_cell(1)
                        .start_at(crate::deferred::Priority::Background);
                }
            }
        }
        self.timing.stage_ms = stages.done;
        stats.weather_lacks = crate::pipeline_features::weather_lacks();
        Ok(stats)
    }

    /// Leaves a frame whose passes are planned and will not be encoded.
    fn leave_planned(
        &mut self,
        mut prep: ScenePrepBoard,
        mut fx: EffectsBoard,
        cw: CullWorldBoard,
    ) {
        // Normally upload_instances returns these to the sort cache.
        for &(s, old) in &prep.debris_saved_spheres {
            prep.spheres[s as usize] = old;
        }
        self.rw
            .instances
            .sorted
            .restore(cw.frame_cull.transforms, prep.spheres, prep.submission);
        self.sprite.scratch.instances = std::mem::take(&mut fx.arenas.sprite_instances);
        if let Some(gc) = self.rw.visibility.gpu_cull.as_mut() {
            gc.dropped();
        }
    }

    /// Asks for the pipelines of the passes drawn outside a skipping pass
    /// (see `draw_frame`); whether all are made.
    fn pass_pipelines_ahead(&mut self, scene: &RenderScene) -> bool {
        if self.awaiting_display && self.temporal.frame_index == 0 {
            self.world.wind_field.start(&self.device, scene);
        }
        // Don't advance the probe history while either stage is compiling.
        let probes = self.frame_gi_probes(scene).is_none()
            || self
                .gi_probes
                .get_or_insert_with(|| crate::gi_probes::GiProbes::new(&self.device))
                .ahead();
        let orthographic = matches!(
            scene.frame.camera.projection,
            crate::Projection::Orthographic { .. }
        );
        let camera = &scene.frame.camera;
        let forward = (camera.target - camera.position).normalize_or_zero();
        // A perspective aerial volume requires a linear-depth prepass,
        // so the incident meter will sample linear rather than hardware depth.
        let air = crate::aerial::wanted(scene)
            && self.runs(FramePass::Aerial)
            && self.runs(FramePass::Prepass)
            && !orthographic
            && !self.has_opaque_plate_over(scene);
        let auto = matches!(scene.frame.camera.exposure, Exposure::Auto { .. });
        let post = &scene.look.post;
        let quality = &scene.frame.quality;
        let depth_mips = (quality.ambient_occlusion && post.ao.is_some())
            || (quality.global_illumination && quality.ssgi && post.gi.is_some());
        let prepass_likely = self.runs(FramePass::Prepass)
            && (air
                || depth_mips
                || self.frame_ssr(scene).is_some()
                || self.info.antialias.temporal()
                || post.motion_blur.is_some());
        let ssgi = quality.global_illumination
            && quality.ssgi
            && post.gi.is_some_and(|g| g.intensity > 0.0)
            && self.runs(FramePass::GiDenoise);
        let mirrored = self.info.caps.contains(Caps::COMPUTE)
            && self.runs(FramePass::WaterPrepass)
            && !orthographic
            && water::may_mirror(
                &scene.world.water,
                self.info.tier == Tier::Full
                    && water::WaterQuality::preset(quality.water).planar_auto,
            );
        let incident_hardware = !prepass_likely;
        let incident_msaa = incident_hardware && self.samples > 1;
        let made = [
            scene.effects.trails.is_empty()
                || self.strips.gpu_trails.as_ref().is_none_or(|g| g.ahead()),
            !auto
                || self
                    .post
                    .exposure
                    .incident
                    .pipeline(
                        &self.device,
                        &self.shared.frame_layout,
                        incident_hardware,
                        incident_msaa,
                    )
                    .ahead(),
            !air || self.aerial.fill_pipeline(&self.device).ahead(),
            !(auto || crate::aerial::wanted(scene)) || self.aerial.roof.pipeline.ahead(),
            !quality.bloom || post.bloom.is_none() || self.post.bloom_spd.ahead(),
            !auto || self.post.exposure_hist.ahead(),
            !auto || self.post.glare_ahead(),
            !quality.contact_shadows || !self.reach.world || self.post.contact.ahead(),
            !depth_mips || self.post.depth_mips.ahead(),
            !quality.global_illumination || post.gi.is_none() || self.post.probe_light.ahead(),
            !quality.global_illumination
                || post.gi.is_none()
                || scene.world.water.is_empty()
                || self.post.water_light.ahead(),
            self.frame_ssr(scene).is_none() || self.ssr.ahead(),
            !mirrored
                || (self.reflections.tiles)
                    .get_or_init(|| water::MirrorTiles::new(&self.device))
                    .ahead(self.samples),
            // In play the particles and the wet glass sit frames out alone.
            !self.awaiting_display || self.particles.gpu.ahead(scene),
            self.post.exposure.pre.pipeline.ahead(),
            !auto || self.post.exposure.incident.cells(&self.device).0.ahead(),
            !ssgi || (self.post.color_mips.ahead() & self.post.gi_denoise.ahead()),
            !self.awaiting_display
                || self.frame_lens_rain(scene, orthographic, forward).is_none()
                || self.post.lens_rain.ahead(),
            // (In play TAA resolves until it is made: `settle_fsr`.)
            !self.awaiting_display
                || !self.asks_fsr(scene, self.info.antialias.temporal())
                || self.post.fsr.ahead(),
            scene.objects.skinned_instances.is_empty()
                || self.world.pre_skin.as_ref().is_none_or(|p| p.ahead()),
        ];
        // Ground kernels only need the terrain layout. Queue them behind
        // the required passes, without waiting for the first resident tile.
        if self.awaiting_display
            && self.temporal.frame_index == 0
            && !scene.world.terrains.is_empty()
        {
            self.keep_loading();
            self.make_world(scene, false);
            self.keep_loading();
            self.world.cover_field.resize(&self.device, scene);
            self.start_cover(scene, prepass_likely);
        }
        probes && made.iter().all(|&m| m)
    }

    /// The sky's draw under the cloud target's clouds. In play, until it is
    /// made, the sky that marches its own or has none.
    pub(super) fn sky_under_clouds(&self) -> Option<&wgpu::RenderPipeline> {
        let low = &self.sky.clouds_low.sky;
        if self.awaiting_display || crate::deferred::waits() {
            return low.get();
        }
        low.made()
            .or_else(|| self.sky.sky_look_pipeline.made())
            .or_else(|| low.get())
    }

    /// Updates shadow filter variant selectors on filter change without
    /// evicting any pipeline cache (3-bucket `Variants`).
    fn sync_shadow_filter_variants(&mut self, features: crate::pipeline_features::Features) {
        let filters = crate::pipeline_features::Features::FILTERS;
        if features & filters == self.frame_features & filters {
            return;
        }
        for p in [
            &self.sky.ground.pipeline,
            &self.sprite.sprite_pipeline,
            &self.sprite.sprite_additive_pipeline,
        ]
        .into_iter()
        .chain(&self.strips.ribbon_pipelines)
        .chain(self.strips.gpu_trails.iter().flat_map(|g| &g.pipelines))
        {
            p.set_variant(features.filter_index());
        }
        self.particles.gpu.set_shadow_filter(features);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline_features::Features;
    use crate::{RenderDesc, RenderScene, RenderTarget, Renderer, StandardMaterial};

    /// An ordinary frame's pipelines keep the code its materials need, and
    /// no more: a capture's have all of it, so its pictures cannot tell.
    #[test]
    #[ignore = "requires GPU"]
    fn a_frame_has_the_features_of_its_materials() {
        let mut renderer = Renderer::new_blocking(&RenderDesc {
            width: 64,
            height: 64,
            ..Default::default()
        })
        .unwrap();
        let mut scene = RenderScene::new();
        let mesh = scene.add_mesh(crate::shapes::cuboid(glam::Vec3::ONE));
        let material = scene.add_standard_material(StandardMaterial::default());
        scene.add_instance(mesh, material, glam::Mat4::IDENTITY);
        for (dissolve, grain) in [(0.0, 0.0), (0.5, 0.0), (0.0, 0.0), (0.0, 0.1)] {
            scene.objects.instances[0].fx = crate::InstanceFx {
                reveal: 0.5,
                grain,
                ..Default::default()
            };
            scene.set_standard_material(
                material,
                StandardMaterial {
                    dissolve,
                    ..Default::default()
                },
            );
            scene.frame.tick += 1;
            renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
            assert_eq!(
                renderer.frame_features.contains(Features::DISSOLVE),
                dissolve > 0.0,
                "a body burning away is its batch's, not the frame's"
            );
        }
    }

    /// A browser plans a frame while its pipelines compile, and leaves it:
    /// the ground, its cover field, its grass and its scattered copies are
    /// then as empty as before, and the wind, the tracks and the cloth are
    /// still to run.
    #[test]
    #[ignore = "requires GPU"]
    fn what_a_frame_planned_and_left_was_to_write_the_next_one_does() {
        let mut heights = crate::TerrainData::flat(glam::Vec2::splat(64.0), 65, 65);
        for (i, h) in std::sync::Arc::make_mut(&mut heights.heights)
            .iter_mut()
            .enumerate()
        {
            *h = 3.0 * og_core::math::sin((i % 65) as f32 * 0.4);
        }
        let mut scene = RenderScene::new();
        let ground = scene.add_terrain(heights);
        scene.world.terrains.push(crate::Terrain {
            layers: vec![crate::TerrainLayer::default()],
            ..crate::Terrain::new(ground)
        });
        scene.world.grass.push(crate::GrassDraw {
            terrain: 0,
            grass: crate::Grass {
                density: 60.0,
                noise_threshold: 0.0,
                ..Default::default()
            },
        });
        let mesh = scene.add_mesh(crate::shapes::cuboid(glam::Vec3::splat(0.2)));
        let material = scene.add_standard_material(StandardMaterial::default());
        // More of them than a frame places of what comes into reach.
        scene.world.scatters.push(crate::ScatterDraw {
            id: 0,
            terrain: 0,
            mesh,
            material,
            scatter: crate::TerrainScatter {
                density: 40.0,
                ..Default::default()
            },
            impostor: None,
            with: None,
            lods: Default::default(),
            lod_materials: Default::default(),
            instances: None,
        });
        scene.atmosphere.wind = Some(crate::Wind {
            strength: 1.0,
            ..Default::default()
        });
        scene.atmosphere.grass_pushers.push(crate::GrassPusher {
            entity: 1,
            position: glam::Vec3::new(-14.0, 0.0, 0.0),
            radius: 3.0,
            height: 8.0,
            strength: 1.0,
        });
        // A sheet held along one side, which hangs once it has run.
        let (columns, rows) = (12, 12);
        let mut sheet = crate::MeshData::default();
        for i in 0..columns * rows {
            let (x, z) = ((i % columns) as f32, (i / columns) as f32);
            sheet.vertices.push(crate::Vertex {
                position: [x * 0.5 - 14.0, 6.0, z * 0.5 - 3.0],
                normal: [0.0, 1.0, 0.0],
                ..Default::default()
            });
        }
        for i in 0..(columns - 1) * (rows - 1) {
            let a = i / (columns - 1) * columns + i % (columns - 1);
            let (b, c, d) = (a + 1, a + columns, a + columns + 1);
            sheet.indices.extend([a, c, b, b, c, d]);
        }
        let cloth = scene.add_mesh(sheet.clone());
        assert!(scene.set_simulation_surface(
            cloth,
            sheet,
            crate::SimulationSurface::Cloth { columns, rows }
        ));
        assert!(scene.set_visual_body(
            cloth,
            Some(std::sync::Arc::new(crate::VisualBody {
                pinned: (0..columns).collect(),
                ..Default::default()
            }))
        ));
        scene.add_instance(cloth, material, glam::Mat4::IDENTITY);
        scene.frame.tick = 100;
        scene.frame.camera = crate::Camera {
            position: glam::Vec3::new(-20.0, 6.0, 0.0),
            target: glam::Vec3::new(10.0, 0.0, 4.0),
            ..Default::default()
        };
        scene.frame.reference = true;
        let picture = |left: bool| {
            let mut renderer = Renderer::new_blocking(&RenderDesc {
                width: 320,
                height: 180,
                ..Default::default()
            })
            .unwrap();
            // Past the first frame, which is planned and left by itself.
            renderer.temporal.frame_index = 1;
            if left {
                renderer.plan_and_leave(&scene);
            }
            for _ in 0..4 {
                renderer.render(&scene, &RenderTarget::Offscreen).unwrap();
                // A capture places them all: ask of the frames before it.
                let scatter = renderer.world.scatter.get().unwrap();
                assert!(!scatter.placement_pending, "left: {left}");
            }
            let shot = renderer.capture_frame(&scene, 0, 0).unwrap().1;
            let wait = std::time::Duration::from_secs(60);
            shot.wait(&renderer, wait).unwrap().pixels
        };
        let whole = picture(false);
        let differ = (picture(true).iter().zip(&whole))
            .filter(|(a, b)| a.abs_diff(**b) > 1)
            .count();
        assert_eq!(differ, 0, "of {} channels", whole.len());
    }

    impl Renderer {
        /// `draw_frame` as far as a browser takes it while pipelines compile,
        /// with those of the ground ready.
        fn plan_and_leave(&mut self, scene: &RenderScene) {
            let _policy = crate::deferred::FramePolicy::open(true);
            let mut stages = Stages::start(None);
            let (mut frames, mut plans) = (PassFrames::default(), FramePlans::default());
            self.frame_features = super::super::setup::scene_features(scene);
            self.sync(scene).unwrap();
            let (mut prep, _) = self.node_prepare_scene(scene, &mut stages).unwrap();
            let fx = self
                .node_prepare_effects(scene, &mut prep, &mut frames, &mut plans, &mut stages)
                .unwrap();
            let cw = self
                .node_prepare_cull_world(
                    scene,
                    &mut prep,
                    &fx,
                    &mut frames,
                    &mut plans,
                    &mut stages,
                )
                .unwrap();
            assert!(!cw.world_frame.terrain_draws.is_empty());
            assert!(cw.world_frame.cover_frame.has_work());
            self.leave_planned(prep, fx, cw);
        }
    }
}
