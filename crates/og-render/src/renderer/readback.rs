//! Frame readback, pipeline warming and temporal state.

use super::*;
use crate::probes::RoomLight;

/// The minimum frames [`Renderer::render_capture`] draws where screen GI or
/// reflections accumulate: SSGI's noise repeats every 64 frames and the SSR
/// denoiser keeps up to 64 samples (`ssr.wgsl` temporal). Probe GI has its
/// own cascade-dependent startup budget before those frames.
pub const CAPTURE_WARMUP: u64 = 64;

/// The systems a scene has, as [`Renderer::warm`] reads them: it makes the
/// pipelines of these only. Set by each [`Renderer::render`].
#[derive(Clone, Copy, Default)]
pub(crate) struct Reach {
    /// Meshes, skinned meshes or crowds: the lit and shadow pipelines, the
    /// sky and the environment's light.
    pub world: bool,
    pub sprites: bool,
    pub lights_2d: bool,
    pub ribbons: bool,
    pub trails: bool,
    pub debris: bool,
    pub particles: bool,
    pub water: bool,
    pub terrain: bool,
    pub scatter: bool,
    pub metaballs: bool,
    pub fluids: bool,
    pub lines: bool,
    /// Screen-space sprites or text over the frame: the overlay's
    /// pipelines.
    pub overlay: bool,
    pub lightning: bool,
    /// Its frames wait for the exact pipelines of their picture (a script's).
    pub waits: bool,
    /// Something carries its own weather.
    pub worn: bool,
}

impl Reach {
    pub(crate) fn of(scene: &RenderScene) -> Reach {
        let (o, w, s, e) = (&scene.objects, &scene.world, &scene.sprite, &scene.effects);
        Reach {
            world: !o.instances.is_empty()
                || !o.skinned_instances.is_empty()
                || !o.crowds.is_empty()
                || !w.terrains.is_empty(),
            sprites: !s.sprites.is_empty()
                || !s.texts.is_empty()
                || !s.tile_layers.is_empty()
                || !s.sprite_arrays.is_empty()
                || !s.sprite_meshes.is_empty(),
            lights_2d: !s.lights_2d.is_empty() || s.lighting_2d.is_some(),
            ribbons: !e.ribbons.is_empty() || !e.trails.is_empty() || !e.beams.is_empty(),
            trails: e.prepare_trails || !e.trails.is_empty(),
            debris: o.prepare_debris || !o.debris.is_empty(),
            particles: !e.particles.is_empty() || !e.hosted_particles.is_empty(),
            water: !w.water.is_empty(),
            terrain: !w.terrains.is_empty(),
            scatter: !w.scatters.is_empty() || !w.grass.is_empty(),
            metaballs: !s.metaballs.is_empty(),
            fluids: !w.fluids_3d.is_empty(),
            lines: !e.lines.is_empty() || !e.points.is_empty(),
            overlay: scene.ui.overlay.is_some(),
            lightning: scene.atmosphere.lightning,
            waits: !scene.frame.display,
            worn: !scene.objects.worn.is_empty(),
        }
    }
}

impl Renderer {
    /// Reads the next frame's GPU counts back: the culling's (`culled`,
    /// `occluded`, `triangles`, `shadow_casters` and the triangle counts
    /// in and out of view; see [`FrameStats::counts_lag`]) and the
    /// scatter's ([`Renderer::scatter_counts`]), for one frame. A frame
    /// rendered without a request reads none back, so the counts stay on
    /// the GPU until someone asks. Natively [`Renderer::finish_stats`]
    /// needs no request: it reads the last frame's at once.
    pub fn request_culling_counts(&mut self) {
        self.rw.visibility.culling_counts = true;
    }

    /// What the main camera's cull made of each drawable of the last frame
    /// drawn (`visibility/cull_record.rs`), written by the culls that
    /// decided: the GPU cull's camera pass (with occlusion), the CPU cull
    /// on the GL tier, the transparent sort, the skinned cull and the
    /// sprites' build. Natively it waits for the GPU's part; on the web it
    /// asks for the next frame's and answers the newest whole record.
    /// `None` in a publish build, or before a frame was drawn.
    pub fn cull_record(&mut self) -> Option<&crate::CullRecord> {
        let pending = self.rw.visibility.records.as_ref()?.pending();
        if let (Some(frame), Some(gc)) = (pending, self.rw.visibility.gpu_cull.as_mut()) {
            #[cfg(not(target_arch = "wasm32"))]
            gc.finish(&self.device, &self.queue, frame);
            #[cfg(target_arch = "wasm32")]
            {
                let _ = frame;
                self.rw.visibility.culling_counts = true;
                gc.poll_counts();
            }
            if let Some((f, words)) = gc.take_seen()
                && let Some(records) = self.rw.visibility.records.as_mut()
            {
                records.landed(f, &words);
            }
        }
        self.rw.visibility.records.as_ref()?.newest()
    }

    /// The last frame drawn, when its cull record's GPU words were copied
    /// for a later [`Self::cull_record`] (the web's): the caller keeps
    /// what it needs of that frame (which entity each drawable is) until
    /// the record answers it.
    pub fn cull_asked(&self) -> Option<u64> {
        self.rw.visibility.records.as_ref()?.asked()
    }

    /// Makes one pipeline that the last scene rendered can reach and no
    /// frame has drawn with yet: of the systems that scene has
    /// ([`Reach`]), the variants a frame did not draw (the full lit
    /// variants a feature turned on later draws with, the plain lit and
    /// shadow pipelines, the sky's cloud passes, the water's and the
    /// terrain's full variants, particles' simulation), the UI's, the
    /// overlay's and the post passes' (TAA's after a cut, the flare) first. False when none is left. A system the scene does not
    /// have gets none: a pipeline a frame draws is made by that frame
    /// (deferred.rs), so this is only what a later frame may reach. A host
    /// with idle time (the web page behind its play gate, og.render.compile)
    /// calls it until it answers false. The frames are the same either way.
    /// Without `full`, the lit variants with every feature are left out: the
    /// ones frames draw with get theirs in idle frames
    /// (pipeline_features/variants.rs `Variants::get`). So is what a still
    /// object fades or dissolves with, made before them once `full`: until
    /// then a frame leaves such an object out, not only a feature of it.
    pub fn warm(&mut self, full: bool) -> bool {
        let r = self.reach;
        let world = r.world;
        let marked = self.plays_marked();
        (r.trails
            && self
                .strips
                .gpu_trails
                .as_ref()
                .is_some_and(|g| deferred::warm_one(&[&g.pipeline])))
            || (r.debris && self.rw.instances.debris.warm(&self.device))
            || self.warm_loaded_materials(full)
            || (full && self.warm_cluster_fades())
            || (full && self.warm_full_lit())
            || (r.terrain && self.world.terrain.get().is_some_and(|t| t.warm(full)))
            || (full && r.scatter && self.world.scatter.get().is_some_and(|s| s.warm()))
            || (r.terrain && r.scatter && self.warm_cover_field())
            || (world && self.warm_plain_lit())
            || self.warm_loaded_oit()
            || (r.sprites
                && deferred::warm_one(&[
                    &self.sprite.sprite_pipeline,
                    &self.sprite.msdf_pipeline,
                    &self.sprite.sprite_cover_pipeline,
                    &self.sprite.plate_pipeline,
                    &self.sprite.plate_over_pipeline,
                    &self.sprite.sprite_untonemapped_pipeline,
                    &self.sprite.sprite_additive_pipeline,
                    &self.sprite.sprite_glow_pipeline,
                ]))
            || (r.overlay && self.overlay.warm())
            || self.glass.warm()
            || self.post.warm()
            || (world
                && deferred::warm_one(&[
                    &self.sky.sky_pipeline,
                    &self.sky.sky_look_pipeline,
                    &self.sky.clouds_low.sky,
                    &self.sky.clouds_low.over_opaque,
                    &self.sky.clouds_low.march,
                    &self.sky.clouds_low.march_depth,
                    &self.sky.clouds_low.resolve,
                ]))
            || (world && self.lights.ibl.warm())
            || (r.ribbons
                && deferred::warm_one(&self.strips.ribbon_pipelines.each_ref().map(|p| p as _)))
            || (r.ribbons
                && self
                    .strips
                    .gpu_trails
                    .as_ref()
                    .is_some_and(|g| deferred::warm_one(&g.pipelines.each_ref().map(|p| p as _))))
            || (r.particles && self.particles.gpu.warm())
            || (r.water && self.particles.gpu.warm_half(&self.device))
            || self.warm_loaded_effects()
            || (r.lights_2d
                && self
                    .lights_2d
                    .warm(self.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND)))
            || (r.water
                && self
                    .world
                    .water
                    .get()
                    .is_some_and(|w| w.warm(self.frame_features, marked)))
            || (r.metaballs && self.world.metaballs.warm())
            || (r.fluids && self.world.fluid3d.get().is_some_and(|f| f.warm(marked)))
            || (r.lines && self.lines.warm())
    }

    /// [`crate::meshlet_gpu::MeshletGpu::warm_fades`].
    fn warm_cluster_fades(&mut self) -> bool {
        let camera = self.camera_features();
        (self.rw.visibility.meshlet.as_mut()).is_some_and(|m| {
            m.warm_fades(
                &self.device,
                [
                    &self.shared.frame_layout,
                    &self.shared.material_layout,
                    &self.shared.fx_layout,
                ],
                self.samples,
                (camera, self.lit.gathers),
            )
        })
    }

    /// The cover field's pipelines: a frame draws without the field until
    /// they are made. True when this call asked for them.
    fn warm_cover_field(&mut self) -> bool {
        use crate::ground::GroundGpu;
        (self.world.terrain.get())
            .and_then(GroundGpu::group_layout)
            .is_some_and(|layout| self.world.cover_field.start(&self.device, layout))
    }

    /// Whether a played frame's main pass carries the reactive target (TAA
    /// on a device that blends two targets each its own way): the frame a
    /// warm is called from may be a loading screen's, whose opaque plate
    /// leaves TAA off.
    fn plays_marked(&self) -> bool {
        self.temporal() == TemporalResolve::Taa
            && self.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND)
    }

    /// A draw pipeline of a loaded emitter or effect material, at the
    /// frame's samples and, where a played frame draws with it
    /// ([`Self::plays_marked`]), at its twin's.
    fn warm_loaded_effects(&mut self) -> bool {
        let samples = self.played_samples();
        self.particles.gpu.warm_loaded(&self.device, &samples)
    }

    fn played_samples(&self) -> Vec<u32> {
        use crate::post::reactive::Marking;
        let marked = Marking::Attached.samples(self.samples);
        let marked = self.plays_marked().then_some(marked);
        std::iter::once(self.samples).chain(marked).collect()
    }

    /// Asks for what rain and snow fall with where the scene's weather may
    /// bring them ([`crate::WeatherAhead`]): readied behind a loading screen
    /// (`waits`), and compiled from the first frame after it, or before that
    /// in a host's idle time. True when this call asked for them.
    pub fn ask_rain(&mut self, scene: &RenderScene, waits: bool) -> bool {
        // (A software GPU compiles on the CPU that draws, for many seconds: what
        // may never fall is not worth that there.)
        if scene.atmosphere.weather_ahead.is_none() || self.info.software() {
            return false;
        }
        let samples = self.played_samples();
        let asked = (samples.clone(), !waits);
        // (Once they compile, a frame behind the screen has nothing to ready.)
        if [Some(&asked), Some(&(samples.clone(), true))].contains(&self.rain_asked.as_ref()) {
            return false;
        }
        self.rain_asked = Some(asked);
        let blends = self.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND);
        let lens = self.info.tier == Tier::Full
            && self.info.caps.contains(Caps::COMPUTE)
            && (scene.look.post.lens_rain).is_some_and(|l| l.amount > 0.0);
        let mut ask = || {
            self.particles.gpu.ask_rain(&self.device, &samples);
            if blends {
                use crate::oit::{ParticleOit, Source};
                self.warm_oit(vec![Source::Particles(ParticleOit::Billboard, false, None)]);
            }
            self.volumetric.ask_fog(
                (&self.device, &self.queue),
                &self.shared.frame_layout,
                &samples,
                (self.width, self.height),
                &scene.frame.quality,
            );
            if lens {
                for pipeline in self.post.lens_rain.warm() {
                    pipeline.warm();
                }
            }
        };
        match waits {
            true => deferred::unstarted(ask),
            false => ask(),
        }
        !waits
    }

    /// The OIT pipelines of what the loaded emitters and effect materials
    /// draw there
    /// ([`crate::particles::particles_gpu::ParticleRenderer::loaded_oit`])
    /// and of the bolts of a storm that has not struck yet,
    /// in the mode a frame of this size runs: their first frame then
    /// draws without compiling them. True when this call asked for some.
    fn warm_loaded_oit(&mut self) -> bool {
        let mut sources = self.particles.gpu.loaded_oit();
        if self.reach.lightning {
            let look = crate::ribbons::StripLook::of(crate::FxLook::EMISSIVE);
            sources.push(if self.strips.gpu_trails.is_some() {
                crate::oit::Source::Strip(look)
            } else {
                crate::oit::Source::Ribbon(look)
            });
        }
        if sources.is_empty() || !self.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND) {
            return false;
        }
        self.warm_oit(sources)
    }

    /// The OIT pipelines of `sources`, in the mode a frame of this size
    /// runs. True when this call asked for some.
    fn warm_oit(&mut self, sources: Vec<crate::oit::Source>) -> bool {
        let mode = self.oit.frame_mode(
            &self.device,
            &self.queue,
            self.width,
            self.height,
            self.samples,
            false,
        );
        let modes: &[crate::oit::Oit] = if mode == crate::oit::Oit::Front {
            &[crate::oit::Oit::Front, crate::oit::Oit::Mark]
        } else {
            &[mode]
        };
        let samples = self.samples;
        let keys = |s| modes.iter().map(move |&m| (s, m, samples));
        let made = |s: &_| keys(*s).all(|k| self.oit.pipelines.contains_key(&k));
        let missing: Vec<_> = sources.iter().copied().filter(|s| !made(s)).collect();
        if !missing.is_empty() {
            self.ensure_oit_pipelines(mode, &[], &[], &[], &missing, &[], &[]);
        }
        self.ensure_oit_resolve(mode, &self.played_samples(), false);
        for key in sources.into_iter().flat_map(keys) {
            self.oit.pipelines[&key].start(self.frame_features);
        }
        !missing.is_empty()
    }

    /// The full variants of the lit, depth and OIT pipelines that a frame
    /// has drawn with a specialization only (pipeline_features.rs): made
    /// here, a feature that turns on later draws with them while the
    /// variant for its features compiles.
    fn warm_full_lit(&mut self) -> bool {
        use crate::deferred::Warm;
        let lit = &self.lit;
        lit.pbr_pipelines
            .values()
            .chain(lit.lean_pipelines.values())
            .chain(lit.physical.iter().flat_map(|p| p.pipelines.values()))
            .chain(self.prepass.prepass_pipelines.values())
            .chain(self.prepass.lean_prepass_pipelines.values())
            .chain(self.oit.pipelines.values())
            .any(|v| v.full_for(self.frame_features).warm())
            || lit
                .bindless
                .as_ref()
                .is_some_and(|b| b.warm_full(self.frame_features))
            || self.lights.lightmaps.warm_full(self.frame_features)
            || self
                .rw
                .visibility
                .meshlet
                .as_ref()
                .is_some_and(|m| m.warm_full(self.frame_features))
    }

    /// The plain material's lit and shadow pipelines (front faces, opaque),
    /// which batches otherwise make when one first draws; true when this
    /// call asked for one.
    fn warm_plain_lit(&mut self) -> bool {
        let key = (
            Side::Front.into(),
            false,
            false,
            Cut::of(Batch::shared_discard(self.samples)),
        );
        if !self.lit.pbr_pipelines.contains_key(&key) {
            let variants = batches::variants(
                &self.device,
                self.lit.pbr_shader.declared.lit(),
                Some((self.camera_features(), crate::deferred::Priority::Frame)),
                self.standard_job(key),
            );
            self.lit.pbr_pipelines.insert(key, variants);
            return true;
        }
        let key = (Side::Front.into(), false, false, false);
        if !self.shadows.shadow_pipelines.contains_key(&key) {
            let (d, layouts, module) = (
                self.device.clone(),
                self.shadows.shadow_layouts.clone(),
                self.shadows.shadow_shader.clone(),
            );
            let p = Deferred::from_render_desc_lazy(&self.device, move || {
                shadow_pipeline_desc(&d, &layouts, &module, key, false, false)
            });
            crate::deferred::Start::start(&p);
            self.shadows.shadow_pipelines.insert(key, p);
            return true;
        }
        false
    }

    /// Natively: waits for the GPU culling counts of the frame `stats` came
    /// from and puts them in place of the older ones it was given
    /// ([`FrameStats::counts_lag`] becomes 0); for the last frame rendered
    /// they are copied now when it copied none. Whether it could: false on
    /// the CPU path, or for a frame that found no readback free and was
    /// not the last one rendered.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn finish_stats(&mut self, stats: &mut FrameStats) -> bool {
        if let Some(s) = self.world.scatter.get_mut() {
            s.finish_counts(&self.device, &self.queue);
        }
        if !stats.gpu_culling {
            return false;
        }
        // Already the frame's own (a second read of the same frame).
        if stats.counts_lag == 0 {
            return true;
        }
        let Some((exact, given)) = self
            .rw
            .visibility
            .gpu_cull
            .as_mut()
            .and_then(|gc| gc.finish(&self.device, &self.queue, stats.frame))
        else {
            return false;
        };
        stats.culled = stats.culled - given.culled + exact.culled;
        stats.occluded = exact.occluded;
        stats.occluded_triangles = exact.occluded_triangles;
        stats.in_view_triangles = exact.triangles + exact.occluded_triangles;
        stats.triangles = stats.triangles - given.triangles + exact.triangles;
        stats.shadow_casters = stats.shadow_casters - given.shadow_casters + exact.shadow_casters;
        stats.counts_lag = 0;
        true
    }

    /// A copy of a particle system's slots after the last frame (the GPU
    /// path reads its buffer back): for tests and tools (native only).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_particles(&self, id: u64) -> Option<Vec<ParticleState>> {
        self.particles.gpu.read(&self.device, &self.queue, id)
    }

    /// Whether `target`, not sRGB itself, has an sRGB view the overlay
    /// blends in ([`linear_view_format`]).
    pub(crate) fn has_linear_view(&self, target: &RenderTarget) -> bool {
        match target {
            RenderTarget::Offscreen => self.temporal.persistent.offscreen_linear.is_some(),
            RenderTarget::Surface => self
                .surface
                .as_ref()
                .is_some_and(|(_, config)| config.view_formats.iter().any(|f| f.has_srgb_suffix())),
            RenderTarget::View(_) => false,
        }
    }

    /// Whether the paint pass draws a layer of its own for `target`: the
    /// output holds no encoded values, and `target` or the glass source,
    /// which a frame may go through, has no plain view
    /// ([`encoded_view_format`]).
    pub(crate) fn paint_layered(&self, target: &RenderTarget) -> bool {
        let plain = self.offscreen_encoded.is_some()
            && match target {
                RenderTarget::Offscreen => true,
                RenderTarget::Surface => self
                    .surface
                    .as_ref()
                    .is_some_and(|(_, config)| !config.view_formats.is_empty()),
                RenderTarget::View(_) => false,
            };
        ui::paint::encoded_format(self.output_format) != self.output_format && !plain
    }

    /// Completed GPU room images need no pixel readback to open the play gate.
    pub fn room_ready(&self, p: &crate::ReflectionProbe, scene: &RenderScene) -> bool {
        (self.probes.ready(p, scene, self.room_lit(p, scene))).is_some()
    }

    /// Whether `p`'s capture is one to keep for as long as its room stands:
    /// drawn with all of it in the irradiance field's settled light, or where
    /// there is none.
    pub fn room_keeps(&self, p: &crate::ReflectionProbe, scene: &RenderScene) -> bool {
        (self.probes.ready(p, scene, self.room_lit(p, scene)))
            .is_some_and(|c| c.lit == Some(RoomLight::WholeSettled) || !self.traces_field(scene))
    }

    /// Whether `p`'s capture shows its room while that and the sky stand: it is
    /// in the irradiance field's light, or the field does not reach the room.
    /// A later frame still draws a hall again of which more comes to be lit.
    pub fn room_settled(&self, p: &crate::ReflectionProbe, scene: &RenderScene) -> bool {
        let lit = self.room_lit(p, scene);
        (self.probes.ready(p, scene, lit))
            .is_some_and(|c| c.lit > Some(RoomLight::Dark) || lit.is_none())
    }

    /// Whether the view shows `p`'s room large: the camera is in its reach, or
    /// sees it from no farther than it is long.
    pub fn room_near(&self, p: &crate::ReflectionProbe, scene: &RenderScene) -> bool {
        let ((lo, hi), camera) = (p.reach(), &scene.frame.camera);
        let away = camera
            .position
            .clamp(lo, hi)
            .distance_squared(camera.position);
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let seen = || {
            let view = crate::frame::camera_frame(camera, aspect, glam::Vec2::ZERO);
            Frustum::from_view_proj(view.view_proj).intersects_box(lo, hi)
        };
        away == 0.0 || (away <= p.size.max_element().powi(2) && seen())
    }

    /// Whether the bounced light around the camera shows, given the frames
    /// drawn since the scene was whole: a light that flickers never lets it
    /// settle, so that many frames do as well.
    pub fn field_shown(&self, frames: u64) -> bool {
        (self.gi_probes.as_ref()).is_none_or(|g| g.shown(frames))
    }

    /// How much of `p`'s room the irradiance field lights (`None`: it does not reach it).
    fn room_lit(&self, p: &crate::ReflectionProbe, scene: &RenderScene) -> Option<RoomLight> {
        (self.gi_probes.as_ref())
            .filter(|_| self.traces_field(scene))
            .and_then(|g| g.lights(p, scene.frame.camera.position))
    }

    pub fn room_captures(&self) -> u64 {
        self.probes.captures
    }

    /// Reads back the capture of reflection probe `id` (blocking): `None`
    /// before its first capture (or for a probe sampling a baked map),
    /// else its capture prefiltered as a cooked map: its face size and
    /// [`ENVIRONMENT_MAP_LEVELS`] prefiltered levels, each six faces of
    /// linear RGB floats (`og bake probes`).
    pub fn read_reflection_probe(&self, id: u64) -> Option<Result<ProbeCapture, String>> {
        let read = self.start_probe_read(id)?;
        if let Err(e) = crate::traffic::poll(&self.device, wgpu::PollType::wait_indefinitely()) {
            return Some(Err(format!("reading the probe back: {e}")));
        }
        read.finish()
    }

    /// Whether [`Self::start_probe_read`] would wait for no pipeline; asks for
    /// it to be made when it would.
    pub fn reads_probes(&self) -> bool {
        self.lights.ibl.reads()
    }

    /// Starts what [`Self::read_reflection_probe`] waits for: the read is
    /// finished some frames later.
    pub fn start_probe_read(&self, id: u64) -> Option<crate::ProbeRead> {
        let slot = (self.probes.slots.iter()).find(|s| s.id == id && s.captured.is_some())?;
        Some(probes::ProbeRead::start(
            &self.device,
            &self.queue,
            &self.lights.ibl,
            slot,
        ))
    }

    /// The linked lists' fragment counts of the last frame (blocking;
    /// tests): `None` when the frame drew no linked lists
    /// ([`RenderInfo::transparency`], [`FrameStats::transparency_layers`]).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_transparency_counts(&self) -> Option<Result<crate::TransparencyCounts, String>> {
        let arena = self
            .oit
            .arena
            .as_ref()
            .filter(|a| a.size.nodes_per_pixel > 0)?;
        Some(arena.read_counts(&self.device, &self.queue))
    }

    /// The last frame's particle systems: each one's slots, the particles
    /// its schedule spawned, how it simulated and drew, and its live
    /// particles ([`crate::particles::ParticleCount`]). Compute's live
    /// counts come back without waiting, a frame or more later, in
    /// development builds only; `None` until they do.
    pub fn particle_counts(&self) -> Vec<crate::particles::ParticleCount> {
        self.particles.gpu.counts()
    }

    /// The main camera's scattered copies, by the scene's scatter, as the
    /// GPU cull counted them a frame or two ago ([`crate::ScatterCounts`]):
    /// `None` without the GPU cull (no compute), or before its first
    /// counts land.
    pub fn scatter_counts(&self) -> Option<&crate::ScatterCounts> {
        self.world.scatter.get()?.counts()
    }

    /// Forgets the TAA history: the next frame starts from its own samples
    /// (call it on a camera cut).
    pub fn reset_history(&mut self) {
        self.temporal.history.taa_history = None;
        self.temporal.gi_history = None;
        self.post.gi_denoise.reset();
        self.ssr.reset();
        self.sky.clouds_low.temporal.reset();
        self.volumetric.reset();
    }

    /// Draws the capture of `scene` into `target`: a pure function of the
    /// scene (presentation), whatever frames were drawn
    /// before it, so a capture is the same after every frame from tick 0,
    /// after ticks stepped without frames and after a restore. The frame
    /// history starts afresh (TAA's and the upscaler's history, the GI and
    /// reflections' accumulation, the previous frame's camera, time, wind
    /// and sway, the phase that turns the jitter, the shadow filters'
    /// spiral and the screen noise: [`Renderer::phase`]), auto exposure meters each of
    /// its frames at once, and frames of the same scene are drawn, the last kept:
    /// complete jitter cycles until TAA's initial weight falls below 1%
    /// (also accumulating AO, which has no separate temporal history),
    /// [`CAPTURE_WARMUP`] for screen GI/SSR, and before these screen
    /// histories probe GI's cascade-dependent startup, of which only the
    /// first jitter cycle is drawn as frames ([`Renderer::relight_probes`]);
    /// one frame without temporal features.
    /// Afterwards the display's frame history is put back
    /// (`history.rs`), so the frames the display draws next go on from the
    /// frame before the capture, as if it had not been taken.
    pub fn render_capture(
        &mut self,
        scene: &RenderScene,
        target: &RenderTarget,
    ) -> Result<FrameStats, RenderError> {
        let kept = self.take_frames();
        self.forget_frames();
        self.temporal.phase_base = self.temporal.frame_index;
        self.post.forget_exposure();
        // A reference may jump backwards in cloud time. Light it from its
        // own sky on the first frame, not a previous shot's sliced bake.
        self.sky.cloud_shadow.settle();
        if let Some(sky) = &mut self.sky.sky_capture {
            sky.restart();
        }
        let (jitter, screen, probes) = if self.info.software() {
            // Software captures draw a single frame without multi-frame
            // temporal/probe warmup loops (which would multiply CPU cost 48x).
            (1, 1, 0)
        } else {
            let jitter = if self.info.antialias.temporal() {
                frame::jitter_phases((self.width, self.height), self.history_size())
            } else {
                1
            };
            let mut screen = if self.info.antialias.temporal() {
                // Exponential TAA at weight 0.1 needs 44 updates for <1%
                // startup influence, not just its eight jitter positions.
                1 + (0.01_f32.ln() / (1.0 - post::taa_weight(true)).ln()).ceil() as u64
            } else {
                1
            };
            if self.frame_ssr(scene).is_some()
                || (scene.frame.quality.global_illumination
                    && scene.frame.quality.ssgi
                    && scene.look.post.gi.is_some_and(|g| g.intensity > 0.0))
            {
                screen = screen.max(CAPTURE_WARMUP);
            }
            let probes = self
                .frame_gi_probes(scene)
                .map_or(0, |(_, r)| gi_probes::capture_frames(r));
            let screen = screen.div_ceil(jitter) * jitter;
            (jitter, screen, probes)
        };
        if let Some(t) = self.world.terrain.get_mut() {
            t.settled = true;
        }
        self.capturing = true;
        let mut stats = self.render(scene, target);
        if probes > 0 {
            // The probes' startup: one jitter cycle of frames draws what
            // they read, the rest of it relights them alone (a frame of a
            // large scene costs a hundred times its relighting), and the
            // screen's frames below start from their settled light.
            for _ in 1..jitter {
                // As every frame before the last: only the last one's outcome is the capture's.
                let _ = self.render(scene, target);
            }
            for _ in jitter..probes {
                self.relight_probes(scene);
            }
            stats = self.render(scene, target);
        }
        for _ in 1..screen {
            stats = self.render(scene, target);
        }
        self.capturing = false;
        if let Some(t) = self.world.terrain.get_mut() {
            t.settled = false;
        }
        self.put_frames(&kept);
        stats
    }

    /// The probe's capture of `scene` at `width`×`height` (0×0: the
    /// output's size), drawn offscreen and its readback started: as the
    /// next frame after the display's, with its history and at the render
    /// scale the frames draw at, or as a reference
    /// ([`crate::SceneFrame::reference`]: [`Renderer::render_capture`] at
    /// scale 1). The output's size and the render scale are put back
    /// before it returns. Every texture it draws is uploaded, past the
    /// per-frame budget ([`crate::set_upload_budget`]): a renderer made
    /// again after a lost device would otherwise capture its first frames'
    /// stand-ins. The one capture every host takes: natively the
    /// host waits for the request ([`crate::CaptureRequest::wait`]), the
    /// web polls it on later calls ([`crate::CaptureRequest::try_finish`]).
    pub fn capture_frame(
        &mut self,
        scene: &RenderScene,
        width: u32,
        height: u32,
    ) -> Result<(FrameStats, crate::CaptureRequest), RenderError> {
        let target = (self.out_width, self.out_height);
        let size = if width == 0 || height == 0 {
            target
        } else {
            (width, height)
        };
        if size != target {
            self.resize(size.0, size.1);
        }
        let scale = self.render_scale;
        self.uploads_whole = true;
        let drawn = if scene.frame.reference {
            self.render_scale = 1.0;
            self.render_capture(scene, &RenderTarget::Offscreen)
        } else {
            self.render(scene, &RenderTarget::Offscreen)
        };
        self.render_scale = scale;
        self.uploads_whole = false;
        let captured = drawn.and_then(|stats| {
            self.wait_frames()?;
            Ok((stats, self.begin_capture()?))
        });
        if size != target {
            self.resize(target.0, target.1);
        }
        captured
    }

    /// The frames drawn since the last capture: what turns the TAA jitter,
    /// the shadow filters' spiral and the screen-space effects' noise from
    /// frame to frame. `frame_index` itself only grows (readbacks are
    /// stamped with it).
    pub(crate) fn phase(&self) -> u64 {
        self.temporal.frame_index - self.temporal.phase_base
    }

    /// Requests a one-shot 1,044-byte `GpuTelemetryHeader` + 256-bin luminance
    /// histogram readback on the next rendered frame (`Seam 5`).
    #[cfg(not(feature = "publish"))]
    pub fn request_frame_telemetry(&mut self) {
        self.post.exposure_hist.request_telemetry();
    }

    /// Reads the most recent [`crate::FrameTelemetry`] snapshot combining the GPU
    /// exposure histogram header/bins with [`FrameStats`] and optional per-pass timings.
    #[cfg(not(feature = "publish"))]
    pub fn frame_telemetry(
        &mut self,
        tick: u64,
        stats: &FrameStats,
        exposure_ev100: f32,
        include_passes: bool,
    ) -> Option<crate::FrameTelemetry> {
        #[cfg(not(target_arch = "wasm32"))]
        let mut telemetry = self
            .post
            .exposure_hist
            .finish_telemetry(&self.device, exposure_ev100)
            .unwrap_or_else(|| crate::FrameTelemetry {
                width: self.width,
                height: self.height,
                exposure_ev100,
                ..Default::default()
            });
        #[cfg(target_arch = "wasm32")]
        let mut telemetry = self
            .post
            .exposure_hist
            .poll_telemetry(exposure_ev100)
            .unwrap_or_else(|| crate::FrameTelemetry {
                width: self.width,
                height: self.height,
                exposure_ev100,
                ..Default::default()
            });

        telemetry.tick = tick;
        telemetry.draw_calls = stats.draw_calls;
        telemetry.triangles = stats.triangles;
        telemetry.main_pass_splits = stats.main_pass_splits;
        telemetry.bindless_draws = stats.bindless_draws;
        telemetry.bindless_fallback_draws = stats.bindless_fallback_draws;
        telemetry.oit_overflow_pixels = stats.transparency_fallback_pixels;
        telemetry.upload_truncations = stats.upload_truncations;
        telemetry.pipelines_pending = u32::from(stats.compiling_ahead);

        let gpu_frames = self.gpu_timings(false);
        let latest_gpu = gpu_frames.last();
        telemetry.gpu_time_ms = latest_gpu.map(|g| {
            g.passes
                .iter()
                .filter_map(|p| p.ms().map(|ms| ms as f32))
                .sum()
        });
        if include_passes {
            let gpu_map: std::collections::BTreeMap<&str, f32> = latest_gpu
                .map(|g| {
                    g.passes
                        .iter()
                        .filter_map(|p| p.ms().map(|ms| (p.name.as_str(), ms as f32)))
                        .collect()
                })
                .unwrap_or_default();
            telemetry.passes = Some(
                self.timing
                    .pass_ms
                    .iter()
                    .map(|p| crate::PassTimingFact {
                        name: p.name.clone(),
                        cpu_ms: p.ms as f32,
                        gpu_ms: gpu_map.get(p.name.as_str()).copied(),
                    })
                    .collect(),
            );
        }
        Some(telemetry)
    }

    /// Everything a frame carries from the frame before it, forgotten.
    pub fn forget_frames(&mut self) {
        self.reset_history();
        self.shadows.sun_grids = Default::default();
        if let Some(g) = &mut self.gi_probes {
            g.restart();
        }
        self.temporal.history.prev_view_proj = None;
        self.temporal.history.previous_time = None;
        self.rw.instances.previous_sway.clear();
        self.rw.instances.sway_serial = None;
        self.rw.instances.sway_rev = None;
        self.rw.instances.sway_structure_rev = None;
        self.rw.instances.prev_dirty_slots.clear();
        self.rw.instances.prev_synced_key = None;
        self.rw.instances.prev_synced_serial = None;
        self.rw.instances.meshlet_levels_key = None;
        self.rw.instances.last_changed_valid = false;
        self.rw.phases.foliage_sway_key = None;
        self.temporal.history.previous_wind = None;
        self.temporal.history.cloud_drift = None;
    }
}
