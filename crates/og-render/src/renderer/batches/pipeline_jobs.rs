//! The pipeline jobs of a frame's batches: one per slot wanted and not yet made.

use super::*;
use crate::deferred::Priority;

/// Queues a slot's pipeline job in `jobs` when the slot is wanted, neither
/// `held` nor queued, and only then evaluates `work`: making a job clones the
/// device, its layouts and module and boxes its builder, which a frame whose
/// pipelines are all made did for every batch and pass, to drop
/// ([`Renderer::pipeline_jobs`]; engine s109). `later`: this frame's passes
/// are not expected to draw with it, so it compiles behind what they do.
macro_rules! add_job {
    (($jobs:expr, $own:expr), $slot:expr, $held:expr, $work:expr $(,)?) => {
        add_job!(($jobs, $own), $slot, $held, $work, later: false)
    };
    (($jobs:expr, $own:expr), $slot:expr, $held:expr, $work:expr, later: $later:expr $(,)?) => {{
        let slot = $slot;
        if !$held {
            match $jobs.iter_mut().find(|(s, ..)| *s == slot) {
                Some((_, _, later, owns)) => {
                    *later &= $later;
                    if !owns.contains(&$own) {
                        owns.push($own);
                    }
                }
                None => $jobs.push((slot, $work, $later, vec![$own])),
            }
        }
    }};
}

/// Asks for a slot queued in `jobs` with `own` too.
macro_rules! want_too {
    (($jobs:expr, $own:expr), $slot:expr) => {{
        let slot = $slot;
        if let Some((.., owns)) = $jobs.iter_mut().find(|(s, ..)| *s == slot)
            && !owns.contains(&$own)
        {
            owns.push($own);
        }
    }};
}

impl Renderer {
    /// The pipelines this frame's batches need and no map holds yet, each
    /// with the slot it goes in, once each; each job owns what it makes its
    /// pipeline from, so it can run on another thread, whether this frame can
    /// do without, and what the batches it is for add ([`Batch::own`]).
    /// `secondary`: a mirror, a view or a probe is
    /// drawn, whose passes light every batch with the standard pipelines.
    pub(super) fn pipeline_jobs(
        &self,
        batches: &[Batch],
        skinned: &[Batch],
        prepass: bool,
        secondary: bool,
    ) -> Vec<(Slot, Work, bool, Vec<Features>)> {
        let device = &self.device;
        let samples = self.samples;
        let filter_idx = self.frame_features.filter_index();
        let pbr = &(
            self.lit.pbr_layout.clone(),
            self.lit.pbr_skinned_layout.clone(),
        );
        let pbr_shader = &self.lit.pbr_shader;
        let shadow_shader = &self.shadows.shadow_shader;
        let shadow_layouts = &self.shadows.shadow_layouts;
        let mut jobs: Vec<(Slot, Work, bool, Vec<Features>)> = Vec::new();
        let all = batches
            .iter()
            .map(|b| (b, false))
            .chain(skinned.iter().map(|b| (b, true)));
        for (b, is_skinned) in all {
            // With a gather of its own where the camera's pass needs one, and for
            // the passes that are not the camera's.
            let own_features = b.own(is_skinned).with(Features::GI_OWN, b.gathers());
            let secondary_features = b.own(is_skinned) | Features::GI_OWN;
            // The cuts its lit pipelines are made with: the main pass's over
            // the prepass's depth past the one every pass without it draws.
            let over = !is_skinned
                && self.over_prepass(b, crate::post::shares_prepass_depth(prepass, samples));
            let cuts = [Some(b.lit_cut(samples, false)), over.then_some(Cut::Over)];
            // Whether the camera's passes draw it with its lit pipelines at
            // all: the cluster path and the order-independent pass have their
            // own.
            let clustered = !is_skinned
                && (self.rw.visibility.meshlet.as_ref()).is_some_and(|m| m.clustered(b.mesh));
            let ordered = b.transparent
                && b.blend
                && self.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND)
                && !self.frame_features.contains(Features::DEBUG);
            // Of its cuts, the main pass draws with one.
            let spare = |cut| Some(cut) != cuts[1].or(cuts[0]);
            let main = |cut| !clustered && !ordered && !spare(cut);
            let prepass_discard = b.lit_discard(1);
            let own = b.own_weather(is_skinned);
            let key = (b.shader, b.faces, b.array, own);
            if prepass && !is_skinned && !b.transparent && self.rw.cache.meshes[b.mesh].simulated {
                add_job!(
                    (jobs, own_features),
                    Slot::SurfacePrepass(key),
                    self.rw.cache.surface_prepass_pipelines.contains_key(&key),
                    {
                        let (layouts, module) = if b.array {
                            let a = self.lit.array_maps.as_ref().expect("array material");
                            (a.layouts.clone(), Shader::Made(a.module.clone()))
                        } else {
                            (
                                pbr.clone(),
                                b.shader.map_or(Shader::Lazy(pbr_shader.clone()), |sh| {
                                    Shader::Made(self.rw.cache.shaders[sh].clone())
                                }),
                            )
                        };
                        let (faces, array) = (b.faces, b.array);
                        Work::Variants(variant_job(move |off| {
                            Made::Desc(surface_prepass_pipeline_desc(
                                (&layouts.0, &layouts.1),
                                &module,
                                faces,
                                array,
                                &Features::prepass_constants(off, own),
                            ))
                        }))
                    }
                );
            }
            if b.array {
                // The array-map variant: the standard builders over its
                // module and layouts (`material::ArrayMaps`).
                let a = self
                    .lit
                    .array_maps
                    .as_ref()
                    .expect("made with the material");
                for cut in cuts.into_iter().flatten() {
                    let key = (b.faces, b.blend, is_skinned, cut);
                    let map_key = (key, filter_idx, own);
                    add_job!(
                        (jobs, own_features),
                        Slot::ArrayLit(map_key),
                        a.lit.contains_key(&map_key),
                        {
                            let (layouts, module) = (a.layouts.clone(), a.module.clone());
                            let mut constants = self.frame_features.constants(Features::FILTERS);
                            constants.extend(Features::worn_constants(own));
                            Work::Once(Box::new(move || {
                                Made::Desc(lit_pipeline_desc(
                                    (&layouts.0, &layouts.1),
                                    &module,
                                    key,
                                    samples,
                                    false,
                                    &constants,
                                ))
                            }))
                        }
                    );
                }
                let key = (b.faces, is_skinned, prepass_discard, own);
                if prepass && !b.transparent {
                    add_job!(
                        (jobs, own_features),
                        Slot::ArrayPrepass(key),
                        a.prepass.contains_key(&key),
                        {
                            let (layouts, module, side, discard) = (
                                a.layouts.clone(),
                                a.module.clone(),
                                b.faces,
                                prepass_discard,
                            );
                            Work::Variants(variant_job(move |off| {
                                Made::Desc(prepass_pipeline_desc(
                                    (&layouts.0, &layouts.1),
                                    &module,
                                    side,
                                    is_skinned,
                                    discard,
                                    None,
                                    None,
                                    &Features::prepass_constants(off, own),
                                ))
                            }))
                        }
                    );
                }
                let key = (b.faces, b.shadow_cut());
                if b.cast && !is_skinned {
                    add_job!(
                        (jobs, own_features),
                        Slot::ArrayShadow(key),
                        a.shadow.contains_key(&key),
                        {
                            let (d, layouts, module) = (
                                device.clone(),
                                a.shadow_layouts.clone(),
                                a.shadow_module.clone(),
                            );
                            let (side, dissolve) = key;
                            Work::Once(Box::new(move || {
                                Made::Desc(shadow_pipeline_desc(
                                    &d,
                                    &layouts,
                                    &module,
                                    (side, false, dissolve, false),
                                    false,
                                    false,
                                ))
                            }))
                        }
                    );
                }
            }
            if b.physical {
                // The physical lit pipeline (the standard ones below draw the
                // material's reflection).
                let physical = self.lit.physical.as_ref().expect("made with the material");
                let mut coat = Vec::new();
                if b.coat.is_some() {
                    coat.push(("OG_COAT", 1.0));
                }
                if b.coat == Coat::Hair {
                    coat.push(("OG_ONLY_HAIR", 1.0));
                }
                if matches!(b.coat, Coat::Eye(_)) {
                    coat.push(("OG_EYE", 1.0));
                }
                if let Coat::Eye(layers) | Coat::No(layers) = b.coat {
                    coat.push(("OG_LAYERS", f64::from(layers)));
                }
                // Where the camera spreads the light under it, the pipeline that
                // leaves it that light besides the one that does not.
                let spreads = prepass && self.diffuses(b);
                for diffused in [false, true].into_iter().take(1 + usize::from(spreads)) {
                    let leave = move |d| match diffused {
                        true => crate::diffusion::diffused(d),
                        false => d,
                    };
                    match b.shader {
                        None => {
                            for cut in cuts.into_iter().flatten() {
                                let key = (b.faces, b.blend, is_skinned, cut);
                                let map_key = (key, b.coat, diffused);
                                add_job!(
                                    (jobs, own_features),
                                    Slot::Physical(map_key),
                                    physical.pipelines.contains_key(&map_key),
                                    {
                                        let layouts = physical.layouts.clone();
                                        let module = physical.module.clone();
                                        let coat = coat.clone();
                                        Work::Variants(variant_job(move |off| {
                                            Made::Desc(leave(lit_pipeline_desc(
                                                (&layouts.0, &layouts.1),
                                                &module,
                                                key,
                                                samples,
                                                true,
                                                &[off, &coat].concat(),
                                            )))
                                        }))
                                    },
                                    later: !main(cut) || diffused != spreads
                                );
                            }
                        }
                        Some(sh) => {
                            for cut in cuts.into_iter().flatten() {
                                let key = (b.faces, b.blend, is_skinned, cut);
                                let map_key = (sh, key, filter_idx, b.coat, own, diffused);
                                add_job!(
                                    (jobs, own_features),
                                    Slot::PhysicalHook(map_key),
                                    self.rw.cache.physical_hook_pipelines.contains_key(&map_key),
                                    {
                                        let layouts = physical.layouts.clone();
                                        let module = self.rw.cache.physical_shaders[&sh].clone();
                                        let mut constants =
                                            self.frame_features.constants(Features::FILTERS);
                                        constants.extend_from_slice(&coat);
                                        constants.extend(Features::worn_constants(own));
                                        Work::Once(Box::new(move || {
                                            Made::Desc(leave(lit_pipeline_desc(
                                                (&layouts.0, &layouts.1),
                                                &module,
                                                key,
                                                samples,
                                                true,
                                                &constants,
                                            )))
                                        }))
                                    },
                                    later: ordered || spare(cut) || diffused != spreads
                                );
                            }
                        }
                    }
                }
            }
            if let Some(sh) = b.shader {
                // A physical one's are a mirror's, a view's and a probe's,
                // which draw it standard and over no prepass.
                let cuts = if b.physical { [cuts[0], None] } else { cuts };
                for cut in cuts.into_iter().flatten() {
                    let lit = (b.faces, b.blend, is_skinned, cut);
                    let key = (sh, lit, filter_idx, own);
                    add_job!(
                        (jobs, own_features),
                        Slot::Hook(key),
                        self.rw.cache.hook_pipelines.contains_key(&key),
                        {
                            let (layouts, module) =
                                (pbr.clone(), self.rw.cache.shaders[sh].clone());
                            let mut constants = self.frame_features.constants(Features::FILTERS);
                            constants.extend(Features::worn_constants(own));
                            Work::Once(Box::new(move || {
                                Made::Desc(lit_pipeline_desc(
                                    (&layouts.0, &layouts.1),
                                    &module,
                                    lit,
                                    samples,
                                    false,
                                    &constants,
                                ))
                            }))
                        },
                        later: (b.physical || spare(cut)) && !secondary
                    );
                }
                // Shadows and the prepass see the material shader's offset.
                let key = (sh, b.faces, is_skinned, prepass_discard, own);
                let shadow = (b.faces, is_skinned, b.dissolve, b.coat.is_some());
                let cast = (sh, b.faces, is_skinned, b.coat.is_some());
                add_job!(
                    (jobs, own_features),
                    Slot::HookShadow(cast),
                    !b.cast || self.rw.cache.hook_shadow_pipelines.contains_key(&cast),
                    {
                        let (d, layouts, module) = (
                            device.clone(),
                            shadow_layouts.clone(),
                            self.rw.cache.shadow_shaders[sh].clone(),
                        );
                        Work::Once(Box::new(move || {
                            Made::Desc(shadow_pipeline_desc(
                                &d, &layouts, &module, shadow, true, false,
                            ))
                        }))
                    }
                );
                if prepass && !b.transparent {
                    add_job!(
                        (jobs, own_features),
                        Slot::HookPrepass(key),
                        self.rw.cache.hook_prepass_pipelines.contains_key(&key),
                        {
                            let (layouts, module, side) =
                                (pbr.clone(), self.rw.cache.shaders[sh].clone(), b.faces);
                            Work::Variants(variant_job(move |off| {
                                Made::Desc(prepass_pipeline_desc(
                                    (&layouts.0, &layouts.1),
                                    &module,
                                    side,
                                    is_skinned,
                                    prepass_discard,
                                    None,
                                    None,
                                    &Features::prepass_constants(off, own),
                                ))
                            }))
                        }
                    );
                }
            }
            if b.lean && !is_skinned {
                // A plain material: the lean lit and prepass pipelines (its
                // shadows take the shadow pipeline below, lean as well).
                let discard = b.lit_discard(samples);
                let key = (b.faces, discard, b.compact);
                add_job!(
                    (jobs, own_features),
                    Slot::Lean(key),
                    self.lit.lean_pipelines.contains_key(&key),
                    {
                        let (layout, module) = (self.lit.pbr_layout.clone(), pbr_shader.clone());
                        Work::Variants(variant_job(move |off: &[(&'static str, f64)]| {
                            Made::Desc(lean_pipeline_desc(&layout, &module, key, samples, off))
                        }))
                    }
                );
                if self.lit.gathers {
                    want_too!((jobs, secondary_features), Slot::Lean(key));
                }
                let key = (b.faces, prepass_discard, b.compact);
                if prepass {
                    add_job!(
                        (jobs, own_features),
                        Slot::LeanPrepass(key),
                        self.prepass.lean_prepass_pipelines.contains_key(&key),
                        {
                            let (layouts, module) = (pbr.clone(), pbr_shader.clone());
                            let (side, discard, compact) = key;
                            Work::Variants(variant_job(move |off: &[(&'static str, f64)]| {
                                Made::Desc(prepass_pipeline_desc(
                                    (&layouts.0, &layouts.1),
                                    &module,
                                    side,
                                    false,
                                    discard,
                                    Some(compact),
                                    None,
                                    off,
                                ))
                            }))
                        }
                    );
                }
                if b.cast && b.compact {
                    add_job!(
                        (jobs, own_features),
                        Slot::CompactShadow(b.faces),
                        self.shadows.compact_shadow_pipelines.contains_key(&b.faces),
                        {
                            let (d, layouts, module, side) = (
                                device.clone(),
                                shadow_layouts.clone(),
                                shadow_shader.clone(),
                                b.faces,
                            );
                            Work::Once(Box::new(move || {
                                Made::Desc(shadow_pipeline_desc(
                                    &d,
                                    &layouts,
                                    &module,
                                    (side, false, false, false),
                                    false,
                                    true,
                                ))
                            }))
                        }
                    );
                }
            }
            let uses_standard_lit =
                !(b.lean && !is_skinned) && !(b.array && !b.physical) && b.shader.is_none();
            if uses_standard_lit {
                for cut in cuts.into_iter().flatten() {
                    let key = (b.faces, b.blend, is_skinned, cut);
                    add_job!(
                        (jobs, own_features),
                        Slot::Pbr(key),
                        self.lit.pbr_pipelines.contains_key(&key),
                        Work::Variants(self.standard_job(key)),
                        later: !(!b.physical && main(cut) || secondary && Some(cut) == cuts[0])
                    );
                    if self.lit.gathers && Some(cut) == cuts[0] {
                        want_too!((jobs, secondary_features), Slot::Pbr(key));
                    }
                }
            }
            let uses_standard_shadow = b.cast
                && b.shader.is_none()
                && !(b.array && !is_skinned)
                && !(b.lean && !is_skinned && b.compact);
            if uses_standard_shadow {
                let surface_shadow =
                    !is_skinned && b.simulated && self.rw.cache.meshes[b.mesh].simulated;
                let key = (
                    b.faces,
                    is_skinned,
                    b.shadow_cut() || surface_shadow,
                    b.coat.is_some(),
                );
                add_job!(
                    (jobs, own_features),
                    Slot::Shadow(key),
                    self.shadows.shadow_pipelines.contains_key(&key),
                    {
                        let (d, layouts, module) = (
                            device.clone(),
                            shadow_layouts.clone(),
                            shadow_shader.clone(),
                        );
                        Work::Once(Box::new(move || {
                            Made::Desc(shadow_pipeline_desc(
                                &d, &layouts, &module, key, false, false,
                            ))
                        }))
                    }
                );
            }
            let uses_standard_prepass = prepass
                && !b.transparent
                && b.shader.is_none()
                && !b.array
                && !(b.lean && !is_skinned)
                && !(!is_skinned && b.simulated && self.rw.cache.meshes[b.mesh].simulated);
            if uses_standard_prepass {
                let key = (b.faces, is_skinned, prepass_discard);
                add_job!(
                    (jobs, own_features),
                    Slot::Prepass(key),
                    self.prepass.prepass_pipelines.contains_key(&key),
                    {
                        let (layouts, module) = (pbr.clone(), pbr_shader.clone());
                        Work::Variants(variant_job(move |off: &[(&'static str, f64)]| {
                            Made::Desc(prepass_pipeline_desc(
                                (&layouts.0, &layouts.1),
                                &module,
                                key.0,
                                key.1,
                                key.2,
                                None,
                                None,
                                off,
                            ))
                        }))
                    }
                );
            }
        }
        // The slowest to compile first, so that none is left to start last.
        jobs.sort_by_key(|(slot, ..)| match slot {
            Slot::Physical(_) | Slot::PhysicalHook(_) => 0,
            Slot::Pbr(_) | Slot::Lean(_) | Slot::Hook(_) | Slot::ArrayLit(_) => 1,
            _ => 2,
        });
        jobs
    }
}

/// Where a batch pipeline [`Renderer::ensure_pipelines`] made goes: the map
/// and its key.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Slot {
    SurfacePrepass((Option<usize>, Faces, bool, bool)),
    ArrayLit((PbrKey, usize, bool)),
    ArrayPrepass((Faces, bool, bool, bool)),
    ArrayShadow((Faces, bool)),
    Physical((PbrKey, Coat, bool)),
    PhysicalHook(PhysicalHookKey),
    Hook(HookKey),
    HookShadow((usize, Faces, bool, bool)),
    HookPrepass((usize, Faces, bool, bool, bool)),
    Lean(LeanKey),
    LeanPrepass((Faces, bool, bool)),
    CompactShadow(Faces),
    Pbr(PbrKey),
    Shadow(ShadowKey),
    Prepass((Faces, bool, bool)),
}

/// What a batch pipeline's job makes.
pub(crate) enum Made {
    Desc(crate::deferred::OwnedRenderPipelineDesc),
}

/// A batch pipeline's making, which owns what it reads: run on the
/// compile workers natively (deferred.rs).
#[cfg(not(target_arch = "wasm32"))]
pub(super) type Job = Box<dyn Fn() -> Made + Send>;

#[cfg(target_arch = "wasm32")]
pub(super) type Job = Box<dyn Fn() -> Made>;

/// A built-in lit or prepass pipeline's making with the constants that
/// leave features out (pipeline_features.rs).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type VariantJob = Arc<dyn Fn(&[(&'static str, f64)]) -> Made + Send + Sync>;

#[cfg(target_arch = "wasm32")]
pub(crate) type VariantJob = std::rc::Rc<dyn Fn(&[(&'static str, f64)]) -> Made>;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn variant_job(
    job: impl Fn(&[(&'static str, f64)]) -> Made + Send + Sync + 'static,
) -> VariantJob {
    Arc::new(job)
}

#[cfg(target_arch = "wasm32")]
pub(crate) fn variant_job(job: impl Fn(&[(&'static str, f64)]) -> Made + 'static) -> VariantJob {
    std::rc::Rc::new(job)
}

/// What [`Renderer::ensure_pipelines`] makes for a slot.
pub(super) enum Work {
    Once(Job),
    Variants(VariantJob),
}

/// A material shader's module, or the built-in one parsed on first use.
pub(super) enum Shader {
    Made(wgpu::ShaderModule),
    Lazy(crate::deferred::Module),
}

impl std::ops::Deref for Shader {
    type Target = wgpu::ShaderModule;
    fn deref(&self) -> &wgpu::ShaderModule {
        match self {
            Shader::Made(m) => m,
            Shader::Lazy(m) => m.get(),
        }
    }
}

/// A built-in lit or prepass pipeline, optionally started ahead of its draw.
pub(crate) fn variants(
    device: &wgpu::Device,
    declared: Features,
    start: Option<(Features, Priority)>,
    job: VariantJob,
) -> Variants<Deferred<wgpu::RenderPipeline>> {
    let device = device.clone();
    let v = Variants::new(declared, move |f: Features| {
        let job = job.clone();
        Deferred::from_render_desc_lazy(&device, move || match job(&f.constants(declared)) {
            Made::Desc(desc) => desc,
        })
    });
    if let Some((features, priority)) = start {
        v.start_at(features, priority);
    }
    v
}

impl Renderer {
    pub(in crate::renderer) fn standard_job(&self, key: PbrKey) -> VariantJob {
        let layouts = (
            self.lit.pbr_layout.clone(),
            self.lit.pbr_skinned_layout.clone(),
        );
        let module = self.lit.pbr_shader.clone();
        let samples = self.samples;
        variant_job(move |constants| {
            Made::Desc(lit_pipeline_desc(
                (&layouts.0, &layouts.1),
                &module,
                key,
                samples,
                false,
                constants,
            ))
        })
    }
}

/// A batch pipeline made by `make`: an entry of the pipeline cache, asked
/// for by the host's compiler (gpu/deferred.rs) at `priority`.
pub(super) fn deferred(
    device: &wgpu::Device,
    priority: Priority,
    make: impl Fn() -> crate::deferred::OwnedRenderPipelineDesc
    + crate::deferred::AnywhereOnce
    + 'static,
) -> Deferred<wgpu::RenderPipeline> {
    let d = Deferred::from_render_desc_lazy(device, make);
    d.start_at(priority);
    d
}
