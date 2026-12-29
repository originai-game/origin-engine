//! Which pipeline a batch draws with in each pass, and making the ones a frame needs.

use super::*;
use crate::deferred::Priority;

impl Renderer {
    /// The lightmapped pipeline family a batch draws with (lightmap.rs):
    /// every batch of a lightmapped mesh, its kind's (`physical`: drawn
    /// with the physical pipelines in this pass, as `lit_pipeline_of`).
    pub(crate) fn lightmap_family(
        lightmaps: &lightmap::Lightmaps,
        b: &Batch,
        physical: bool,
    ) -> Option<lightmap::Family> {
        use lightmap::Family;
        lightmaps.uvs(b.mesh).filter(|_| !b.worn)?;
        Some(match (physical, b.shader) {
            (true, None) => Family::Physical,
            (true, Some(sh)) => Family::PhysicalShader(sh),
            (false, _) if b.array => Family::Array,
            (false, Some(sh)) => Family::Shader(sh),
            (false, None) if b.compact => Family::Compact,
            (false, None) => Family::Standard,
        })
    }

    /// Whether the main pass draws a rigid batch over the depth the prepass
    /// wrote for it ([`Cut::Over`]), in a frame whose main pass goes on in
    /// that depth (`shared`: `post::shares_prepass_depth`): one whose lit
    /// pipeline may cut ([`Batch::may_cut`]). A transparent batch is in no
    /// prepass, and alpha to coverage keeps a rim of pixels the prepass cut;
    /// a surface its shader describes finds its depth as it is shaded, and
    /// the lean pipelines always write.
    pub(crate) fn over_prepass(&self, b: &Batch, shared: bool) -> bool {
        shared
            && b.may_cut(self.samples)
            && !b.faces.shape
            && !b.transparent
            && !b.lean
            && !self.rw.cache.materials[b.material].coverage
    }

    /// The lit pipeline of a batch (made by [`Renderer::ensure_pipelines`]):
    /// its material shader's or the built-in one, physical or standard.
    /// `over`: drawn over its own depth in the prepass's
    /// ([`Renderer::over_prepass`], the prepass having drawn it).
    /// `diffused`: leaving its light to be spread (`Renderer::diffuses`).
    /// `camera`: in the main camera's opaque pass ([`Batch::camera_features`]).
    pub(crate) fn lit_pipeline_of(
        &self,
        b: &Batch,
        skinned: bool,
        physical: bool,
        over: bool,
        diffused: bool,
        camera: bool,
    ) -> Option<&wgpu::RenderPipeline> {
        crate::traffic::drawn_with([b.mesh, b.material], || {
            let features = match camera {
                true => b.camera_features(skinned, self.camera_features()),
                false => b.features(skinned, self.frame_features),
            };
            if b.lean && !skinned {
                return self.lit.lean_pipelines[&(b.faces, b.lit_discard(self.samples), b.compact)]
                    .get(features);
            }
            let key = (b.faces, b.blend, skinned, b.lit_cut(self.samples, over));
            let filter_idx = self.frame_features.filter_index();
            let own = b.own_weather(skinned);
            if b.array && !physical {
                return self.lit.array_maps.as_ref().expect("an array batch").lit
                    [&(key, filter_idx, own)]
                    .get();
            }
            match (physical, b.shader) {
                (true, None) => self
                    .lit
                    .physical
                    .as_ref()
                    .expect("a physical batch")
                    .pipelines[&(key, b.coat, diffused)]
                    .get(features),
                (true, Some(sh)) => self.rw.cache.physical_hook_pipelines
                    [&(sh, key, filter_idx, b.coat, own, diffused)]
                    .get(),
                (false, Some(sh)) => {
                    self.rw.cache.hook_pipelines[&(sh, key, filter_idx, own)].get()
                }
                (false, None) => self.lit.pbr_pipelines[&key].get(features),
            }
        })
    }

    /// The depth prepass pipeline of a batch (made by `ensure_pipelines`
    /// with its prepass): a material shader's, the lean or array-map
    /// variant, or the standard one; `None` before it is made.
    pub(crate) fn prepass_pipeline_of(
        &self,
        b: &Batch,
        skinned: bool,
    ) -> Option<&wgpu::RenderPipeline> {
        crate::traffic::drawn_with([b.mesh, b.material], || {
            let own = b.own_weather(skinned);
            if !skinned && b.simulated && self.rw.cache.meshes[b.mesh].simulated {
                return self
                    .rw
                    .cache
                    .surface_prepass_pipelines
                    .get(&(b.shader, b.faces, b.array, own))
                    .and_then(|p| p.get(self.frame_features));
            }
            if let Some(sh) = b.shader {
                return self
                    .rw
                    .cache
                    .hook_prepass_pipelines
                    .get(&(sh, b.faces, skinned, b.lit_discard(1), own))
                    .and_then(|p| p.get(self.frame_features));
            }
            self.built_in_prepass(b, skinned)
                .and_then(|p| p.get(b.prepass_features(skinned, self.frame_features)))
        })
    }

    /// The variants of a batch's built-in prepass pipeline: the lean, the
    /// array-map or the standard one.
    fn built_in_prepass(
        &self,
        b: &Batch,
        skinned: bool,
    ) -> Option<&Variants<Deferred<wgpu::RenderPipeline>>> {
        let discard = b.lit_discard(1);
        if b.lean && !skinned {
            return (self.prepass.lean_prepass_pipelines).get(&(b.faces, discard, b.compact));
        }
        if b.array {
            let a = self.lit.array_maps.as_ref()?;
            return (a.prepass).get(&(b.faces, skinned, discard, b.own_weather(skinned)));
        }
        (self.prepass.prepass_pipelines).get(&(b.faces, skinned, discard))
    }

    /// The cascade shadow pipeline of a rigid batch that casts (made by
    /// `ensure_pipelines`).
    pub(crate) fn shadow_pipeline_of(&self, b: &Batch) -> Option<&wgpu::RenderPipeline> {
        let surface = b.simulated && self.rw.cache.meshes[b.mesh].simulated;
        let coat = b.coat.is_some();
        match b.shader {
            Some(sh) => &self.rw.cache.hook_shadow_pipelines[&(sh, b.faces, false, coat)],
            None if b.array => {
                &self.lit.array_maps.as_ref().expect("an array batch").shadow
                    [&(b.faces, b.shadow_cut())]
            }
            None if b.compact => &self.shadows.compact_shadow_pipelines[&b.faces],
            None => {
                &self.shadows.shadow_pipelines[&(b.faces, false, b.shadow_cut() || surface, coat)]
            }
        }
        .get()
    }

    /// Whether a frame may leave out of the picture, or draw as before, what
    /// it has no pipelines for: one on display. A frame that waits makes
    /// them, and a display's first is shown once it has them all.
    pub(crate) fn withholds(&self) -> bool {
        !crate::deferred::waits() && !self.awaiting_display
    }

    /// Whether every pass can draw what draws with `draws` now, by its
    /// clusters or without. A blended batch's own pipelines are the
    /// order-independent pass's, made as it is drawn: it is not waited for.
    pub(crate) fn draws_made(&self, scene: &RenderScene, draws: &instances::Draws) -> bool {
        if !self.withholds() {
            return true;
        }
        if !self.mesh_on_gpu(draws.what.mesh) {
            return false;
        }
        let b = self.draws_batch(scene, draws);
        if (b.transparent && b.blend) || self.rw.cache.materials[b.material].wire_only {
            return true;
        }
        // As the last frame's: this one's passes are not planned yet.
        let prepass = (self.rw.phases.pipelines_key).is_some_and(|k| k.need_prepass);
        let clusters = self.rw.visibility.clusters_drawn;
        clusters.is_some_and(|p| self.clusters_ahead(scene, &b) && self.clusters_made(&b, p))
            || self.plain_made(&b, prepass)
    }

    /// Whether the meshlet path is to draw `b`, were it in the frame.
    pub(crate) fn clusters_ahead(&self, scene: &RenderScene, b: &Batch) -> bool {
        let v = &self.rw.visibility;
        v.clusters_drawn.is_some()
            && !self.rw.cache.materials[b.material].wire_only
            && v.meshlet.as_ref().is_some_and(|m| {
                let lightmapped = self.lights.lightmaps.group(b.mesh).is_some();
                meshlet_gpu::takes(scene, b, m.clustered(b.mesh), lightmapped)
            })
    }

    /// Whether the meshlet path has every pipeline it draws `b` with.
    pub(crate) fn clusters_made(&self, b: &Batch, prepass: bool) -> bool {
        let camera = self.camera_features();
        let made = |m: &meshlet_gpu::MeshletGpu| m.made(b, prepass, self.samples, camera);
        self.rw.visibility.meshlet.as_ref().is_some_and(made)
    }

    /// The features of the camera's opaque pass: the frame's, without a
    /// fragment's own gather where the prepass gathered the probes' light.
    /// Before a frame is planned, the last one's: what is made ahead of it
    /// is what its passes will ask for.
    pub(crate) fn camera_features(&self) -> Features {
        match self.lit.screened {
            true => self.frame_features.without(Features::GI_OWN),
            false => self.frame_features,
        }
    }

    /// Whether a frame can draw `b` with the ordinary pipelines in every
    /// pass. Those made for it are asked for, none is made
    /// ([`Renderer::ensure_pipelines`]).
    pub(crate) fn plain_made(&self, b: &Batch, prepass: bool) -> bool {
        if !(self.pipeline_jobs(std::slice::from_ref(b), &[], prepass, false)).is_empty() {
            return false;
        }
        let _asks = crate::deferred::Skipping::staged();
        let physical = b.physical && self.lit.physical.is_some();
        let shared = crate::post::shares_prepass_depth(prepass, self.samples);
        let over = self.over_prepass(b, shared);
        let lit = self.lit_pipeline_of(b, false, physical, over, false, true);
        // A mirror, a view and a probe draw a material shader's with the one
        // that writes, which is made behind the main pass's.
        let elsewhere = !(over && b.shader.is_some() && self.rw.instances.secondary)
            || (self.lit_pipeline_of(b, false, false, false, false, false)).is_some();
        let depth = !prepass || b.transparent || self.prepass_pipeline_of(b, false).is_some();
        let shadow = !b.cast || self.shadow_pipeline_of(b).is_some();
        lit.is_some() && elsewhere && depth && shadow
    }

    /// Whether the main pass can draw a skinned batch of the frame now: its
    /// pipeline is asked for. Not of a blended one ([`Self::draws_made`]).
    pub(crate) fn skinned_made(&self, b: &Batch) -> bool {
        let _asks = crate::deferred::Skipping::staged();
        let physical = b.physical && self.lit.physical.is_some();
        (b.transparent && b.blend)
            || (self.lit_pipeline_of(b, true, physical, false, false, true)).is_some()
    }

    /// The shadow pipeline of a skinned batch that casts (made by
    /// `ensure_pipelines`).
    pub(crate) fn skinned_shadow_pipeline_of(&self, b: &Batch) -> Option<&wgpu::RenderPipeline> {
        match b.shader {
            Some(sh) => &self.rw.cache.hook_shadow_pipelines[&(sh, b.faces, true, false)],
            None => &self.shadows.shadow_pipelines[&(b.faces, true, b.shadow_cut(), false)],
        }
        .get()
    }

    /// Whether every pass can draw a skinned part of a model that is new to
    /// the picture ([`Self::draws_made`] for a rigid one). Those of a mesh or
    /// a material the scene has not are, for the frame to refuse them.
    pub(crate) fn skinned_part_made(&self, s: &SkinnedInstance) -> bool {
        let (mesh, material) = (s.mesh.index(), s.material.index());
        let cache = &self.rw.cache;
        if !self.withholds() || mesh >= cache.meshes.len() || material >= cache.materials.len() {
            return true;
        }
        if !self.mesh_on_gpu(mesh) {
            return false;
        }
        let reveal = s.fx.hidden_steps() != 0 || s.fx.sightlines != 0;
        let mirrored = instances::mirrors(&s.transform);
        let b = Batch {
            simulated: s.deformed.is_some(),
            worn: s.fx.worn != 0,
            ..self.skinned_batch_of(mesh, material, s.cast_shadows, reveal, 1, mirrored)
        };
        if b.transparent && b.blend {
            return true;
        }
        let prepass = (self.rw.phases.pipelines_key).is_some_and(|k| k.need_prepass);
        if !(self.pipeline_jobs(&[], std::slice::from_ref(&b), prepass, false)).is_empty() {
            return false;
        }
        let _asks = crate::deferred::Skipping::staged();
        let depth = !prepass || b.transparent || self.prepass_pipeline_of(&b, true).is_some();
        let shadow = !b.cast || self.skinned_shadow_pipeline_of(&b).is_some();
        self.skinned_made(&b) && depth && shadow
    }

    /// Whether a mesh was uploaded, in any revision: it draws nothing before.
    pub(crate) fn mesh_on_gpu(&self, mesh: usize) -> bool {
        self.rw.cache.meshes[mesh].revision != crate::DEFERRED_REVISION
    }

    /// Makes the lit, shadow and prepass pipelines this frame's batches
    /// need. A caster's shadow set is made whole: its cascade pipeline and,
    /// where the renderer draws local lights' shadows
    /// ([`RenderInfo::shadowed_lights`]), its local layers', since any light
    /// may start casting on a later frame (shadow_target.rs).
    /// `secondary`: [`Renderer::pipeline_jobs`].
    pub(crate) fn ensure_pipelines(
        &mut self,
        batches: &[Batch],
        skinned: &[Batch],
        prepass: bool,
        secondary: bool,
    ) {
        // Meshlet cameras often never use the ordinary lit and depth slots.
        // On the web, let the actual pass request those via Variants::get:
        // even an unused async request holds the first-frame gate open.
        let eager = !cfg!(target_arch = "wasm32")
            || self.rw.visibility.meshlet.is_none()
            || crate::deferred::waits();
        self.ensure_pipelines_now(
            batches,
            skinned,
            (prepass, secondary),
            eager,
            Priority::Frame,
        );
    }

    /// Starts the pipelines of `ahead` (the batches of instances not drawn
    /// yet, [`Renderer::ahead_batches`]) behind those of the frame's own, and
    /// waits for none: natively they compile on the compile workers while
    /// the frames go on, and [`Renderer::pipelines_compiling`] says when
    /// they are made, on every host. `secondary`: [`Renderer::pipeline_jobs`].
    ///
    /// A browser compiles few at a time, so there a batch the meshlet path is
    /// to draw gets its clusters' alone (`encode_gpu_cull`).
    pub(crate) fn ensure_ahead(
        &mut self,
        scene: &RenderScene,
        ahead: &[Batch],
        prepass: bool,
        secondary: bool,
    ) {
        self.rw.instances.ahead = !ahead.is_empty();
        self.rw.instances.secondary = secondary;
        let plain: Vec<Batch> = (ahead.iter())
            .filter(|b| !(cfg!(target_arch = "wasm32") && self.clusters_ahead(scene, b)))
            .cloned()
            .collect();
        if !plain.is_empty() {
            let passes = (prepass, secondary);
            self.ensure_pipelines_now(&plain, &[], passes, true, Priority::Background);
        }
    }

    /// Whether a batch pipeline started for this frame's features is not
    /// made yet, without waiting for any. A pass waits for the pipeline of
    /// a batch it draws, so at the end of a frame only those made ahead
    /// ([`Renderer::ensure_ahead`]) can still compile. A material shader's
    /// pipeline is long to make, and where the main pass draws over the
    /// prepass the one that writes is a mirror's, a view's or a probe's: with
    /// none of them drawn, nothing waits for it.
    pub(crate) fn pipelines_compiling(&self) -> bool {
        let f = self.frame_features;
        let secondary = self.rw.instances.secondary;
        let hooks = &self.rw.cache.hook_pipelines;
        let physical_hooks = &self.rw.cache.physical_hook_pipelines;
        let over = |(faces, blend, skinned, _): PbrKey| (faces, blend, skinned, Cut::Over);
        let hooked = (hooks.iter())
            .filter(|&(&(sh, key, filter, own), _)| {
                secondary
                    || key.3 == Cut::Over
                    || !hooks.contains_key(&(sh, over(key), filter, own))
            })
            .map(|(_, p)| p);
        let physical_hooked = (physical_hooks.iter())
            .filter(|&(&(sh, key, filter, coat, own, diffused), _)| {
                secondary
                    || key.3 == Cut::Over
                    || !physical_hooks.contains_key(&(sh, over(key), filter, coat, own, diffused))
            })
            .map(|(_, p)| p);
        let varying = self
            .lit
            .lean_pipelines
            .values()
            .chain(self.lit.pbr_pipelines.values())
            .chain(self.lit.physical.iter().flat_map(|p| p.pipelines.values()))
            .chain(self.prepass.lean_prepass_pipelines.values())
            .chain(self.prepass.prepass_pipelines.values())
            .chain(self.rw.cache.surface_prepass_pipelines.values())
            .chain(self.rw.cache.hook_prepass_pipelines.values())
            .chain(self.lit.array_maps.iter().flat_map(|a| a.prepass.values()))
            .any(|v| v.compiling(f));
        let array = self.lit.array_maps.iter();
        let once = hooked
            .chain(physical_hooked)
            .chain(array.clone().flat_map(|a| a.lit.values()))
            .any(|p| p.asked() && p.poll().is_none());
        let shadows = (self.shadows.shadow_pipelines.values())
            .chain(self.shadows.compact_shadow_pipelines.values())
            .chain(self.rw.cache.hook_shadow_pipelines.values())
            .chain(array.flat_map(|a| a.shadow.values()))
            .any(|s| s.asked() && s.poll().is_none());
        let async_paths = self.lit.bindless.as_ref().is_some_and(|b| b.compiling(f))
            || self.lights.lightmaps.compiling(f)
            || self
                .rw
                .visibility
                .meshlet
                .as_ref()
                .is_some_and(|m| m.compiling(f));
        varying || once || shadows || async_paths
    }

    /// Makes the pipelines of one loaded material's batch
    /// ([`Renderer::loaded_batches`]) that no frame has made: its lit,
    /// prepass and shadow ones, plain and skinned, and, blended, its
    /// order-independent one in the mode a frame of this size runs. The
    /// prepass ones whether or not the last frame had a depth prepass: a
    /// still menu has none, and the first frame of play, where something
    /// moves, does. The plain ones of a fade only with `fades`. False when
    /// none is left ([`Renderer::warm`]): something
    /// spawned with a material the game loaded at start then draws its
    /// first frame without compiling.
    pub(crate) fn warm_loaded_materials(&mut self, fades: bool) -> bool {
        let (read, loaded, skinned) = std::mem::take(&mut self.rw.loaded);
        let samples = self.samples;
        let oit = self.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND);
        let mode = loaded
            .iter()
            .any(|b| b.transparent && b.blend)
            .then(|| {
                oit.then(|| {
                    self.oit.frame_mode(
                        &self.device,
                        &self.queue,
                        self.width,
                        self.height,
                        samples,
                        false,
                    )
                })
            })
            .flatten();
        let mut made = false;
        for b in loaded.iter().filter(|b| fades || !b.reveal) {
            let lit = !self
                .pipeline_jobs(std::slice::from_ref(b), &[], true, true)
                .is_empty();
            let physical = b.physical && self.lit.physical.is_some();
            let source = Self::oit_lit_source(b, false, physical);
            let blended = mode.filter(|_| b.transparent && b.blend).filter(|&m| {
                let modes: &[oit::Oit] = if m == oit::Oit::Front {
                    &[oit::Oit::Front, oit::Oit::Mark]
                } else {
                    &[m]
                };
                (modes.iter()).any(|&m| !self.oit.pipelines.contains_key(&(source, m, samples)))
            });
            if lit {
                self.ensure_pipelines_now(
                    std::slice::from_ref(b),
                    &[],
                    (true, true),
                    true,
                    Priority::Frame,
                );
            }
            if let Some(m) = blended {
                self.ensure_oit_pipelines(m, std::slice::from_ref(b), &[], &[], &[], &[], &[]);
            }
            if lit || blended.is_some() {
                made = true;
                break;
            }
        }
        if !made {
            for b in &skinned {
                if !self
                    .pipeline_jobs(&[], std::slice::from_ref(b), true, true)
                    .is_empty()
                {
                    self.ensure_pipelines_now(
                        &[],
                        std::slice::from_ref(b),
                        (true, true),
                        true,
                        Priority::Frame,
                    );
                    made = true;
                    break;
                }
            }
        }
        if !made && self.reach.waits {
            made = (loaded.iter().map(|b| (b, false)))
                .chain(skinned.iter().map(|b| (b, true)))
                .any(|(b, skinned)| self.warm_variants(b, skinned));
        }
        self.rw.loaded = (read, loaded, skinned);
        made
    }

    /// The variants of a batch's built-in lit pipeline in the main pass, once
    /// it is made; none of one that is lit by a material shader or an array.
    fn built_in_lit(
        &self,
        b: &Batch,
        skinned: bool,
    ) -> Option<&crate::pipeline_features::RenderVariants> {
        if b.shader.is_some() || b.array {
            return None;
        }
        let over =
            !skinned && self.over_prepass(b, crate::post::shares_prepass_depth(true, self.samples));
        let key = (b.faces, b.blend, skinned, b.lit_cut(self.samples, over));
        match self.lit.physical.as_ref().filter(|_| b.physical) {
            Some(p) => p.pipelines.get(&(key, b.coat, self.diffuses(b))),
            None => self.lit.pbr_pipelines.get(&key),
        }
    }

    /// The variants a loaded material's batch draws with that share their
    /// pipeline with others': where it adds its own ([`Batch::own`]), where
    /// it carries weather among those that do not, and where it stands still.
    /// A script's frames wait for them; a player's draw with the full ones.
    fn warm_variants(&self, b: &Batch, skinned: bool) -> bool {
        if b.shader.is_some() || b.array {
            return false;
        }
        let features = self.frame_features;
        let worn = skinned && self.reach.worn;
        let kinds = [
            Some(b.clone()),
            worn.then(|| Batch {
                worn: true,
                ..b.clone()
            }),
        ];
        kinds.into_iter().flatten().any(|b| {
            let still = Batch {
                moves: false,
                ..b.clone()
            };
            let prepass = (self.built_in_prepass(&b, skinned))
                .filter(|_| !b.transparent)
                .is_some_and(|v| {
                    [&b, &still].map(|b| v.warm_exact(b.prepass_features(skinned, features)))
                        != [false; 2]
                });
            prepass
                || ((worn || b.own(skinned) != Features::NONE)
                    && (self.built_in_lit(&b, skinned)).is_some_and(|v| {
                        v.warm_exact(b.camera_features(skinned, self.camera_features()))
                            || self.lit.gathers && v.warm_exact(b.features(skinned, features))
                    }))
        })
    }

    fn ensure_pipelines_now(
        &mut self,
        batches: &[Batch],
        skinned: &[Batch],
        (prepass, secondary): (bool, bool),
        eager: bool,
        urgent: Priority,
    ) {
        let (features, declared) = (self.camera_features(), self.lit.pbr_shader.declared);
        for (slot, work, later, owns) in self.pipeline_jobs(batches, skinned, prepass, secondary) {
            // A rigid prepass draws what stood still without the last
            // frame's place: asked for below, ahead of the one for motion.
            let rigid = matches!(
                slot,
                Slot::LeanPrepass(_)
                    | Slot::Prepass((_, false, _))
                    | Slot::ArrayPrepass((_, false, ..))
            );
            let priority = match later || rigid {
                true => Priority::Background,
                false => urgent,
            };
            let job = match work {
                Work::Once(job) => job,
                Work::Variants(job) => {
                    let start = eager || matches!(slot, Slot::Lean(_) | Slot::LeanPrepass(_));
                    let declared = match slot {
                        Slot::LeanPrepass(_) | Slot::Prepass(_) => declared.prepass(),
                        Slot::SurfacePrepass((Some(sh), ..)) | Slot::HookPrepass((sh, ..)) => {
                            self.rw.cache.shader_features[sh] & Features::PREPASS
                        }
                        Slot::SurfacePrepass(_) | Slot::ArrayPrepass(_) => Features::PREPASS,
                        Slot::Physical(_) => {
                            (self.lit.physical.as_ref().expect("physical material"))
                                .declared
                                .lit()
                        }
                        _ => declared.lit(),
                    };
                    let v = variants(
                        &self.device,
                        declared,
                        start.then_some((features | owns[0], priority)),
                        job,
                    );
                    for own in owns[1..].iter().filter(|_| start) {
                        v.start_at(features | *own, priority);
                    }
                    match slot {
                        Slot::Lean(k) => self.lit.lean_pipelines.insert(k, v),
                        Slot::LeanPrepass(k) => self.prepass.lean_prepass_pipelines.insert(k, v),
                        Slot::Pbr(k) => self.lit.pbr_pipelines.insert(k, v),
                        Slot::Physical(k) => {
                            let p = self.lit.physical.as_mut().expect("physical material");
                            p.pipelines.insert(k, v)
                        }
                        Slot::Prepass(k) => self.prepass.prepass_pipelines.insert(k, v),
                        Slot::SurfacePrepass(k) => {
                            self.rw.cache.surface_prepass_pipelines.insert(k, v)
                        }
                        Slot::HookPrepass(k) => self.rw.cache.hook_prepass_pipelines.insert(k, v),
                        Slot::ArrayPrepass(k) => {
                            let a = self.lit.array_maps.as_mut().expect("array material");
                            a.prepass.insert(k, v)
                        }
                        _ => unreachable!("only the built-in lit and prepass slots vary"),
                    };
                    continue;
                }
            };
            // Each is asked for here, ahead of the pass that first sets it
            // (gpu/deferred.rs).
            let p = deferred(&self.device, priority, move || match job() {
                Made::Desc(desc) => desc,
            });
            match slot {
                Slot::ArrayShadow(k) => {
                    self.lit
                        .array_maps
                        .as_mut()
                        .expect("array material")
                        .shadow
                        .insert(k, p);
                }
                Slot::HookShadow(k) => {
                    self.rw.cache.hook_shadow_pipelines.insert(k, p);
                }
                Slot::CompactShadow(k) => {
                    self.shadows.compact_shadow_pipelines.insert(k, p);
                }
                Slot::Shadow(k) => {
                    self.shadows.shadow_pipelines.insert(k, p);
                }
                Slot::ArrayLit(k) => {
                    self.lit
                        .array_maps
                        .as_mut()
                        .expect("array material")
                        .lit
                        .insert(k, p);
                }
                Slot::PhysicalHook(k) => {
                    self.rw.cache.physical_hook_pipelines.insert(k, p);
                }
                Slot::Hook(k) => {
                    self.rw.cache.hook_pipelines.insert(k, p);
                }
                _ => unreachable!("the shadow and varying slots are matched above"),
            }
        }
        for b in batches.iter().filter(|b| prepass && !b.transparent) {
            if b.shader.is_none()
                && (eager || b.lean)
                && let Some(v) = self.built_in_prepass(b, false)
            {
                v.start_at(b.prepass_features(false, features), urgent);
            }
        }
    }
}
