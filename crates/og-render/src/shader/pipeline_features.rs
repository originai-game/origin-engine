//! Lit pipelines specialised to the features a frame uses.
//!
//! The lit shaders carry every feature a scene can turn on: the weather on
//! surfaces, the local lights, rect lights, decals, the probe GI's gather
//! and the water's caustics. Each is behind a pipeline-overridable constant
//! (`OG_WEATHER`, `OG_LOCAL_LIGHTS`, `OG_AREA`, `OG_DECALS`, `OG_GI`,
//! `OG_CAUSTICS`, the terrain's diagnostic views' `OG_DEBUG`, the cover field on
//! the ground's `OG_COVER`, MaterialStyle's made surfaces' `OG_SURFACE` and the
//! shadow filter's `OG_SHADOW_FILTER`, cel shading's `OG_TOON`, the dissolve's
//! `OG_DISSOLVE` and the effect shader's `EFFECTS`, true by default) as well
//! as its own runtime test (no rain, no light, no decal, no toon material,
//! no screen AO: the code is skipped). A pipeline made with a feature's
//! constant false has that code folded away before the backend sees it
//! (naga's `process_overrides`), so it compiles in a fraction of the time:
//! on DX12 DXC inlines every call, and the full lit fragment stages took
//! 1.6 to 2 s each.
//!
//! A pipeline made without a feature draws exactly what the full one draws
//! while the frame does not use that feature (its runtime test would have
//! skipped the code). So a [`Variants`] keeps, per pipeline, a few lean
//! variants, each made for one mask of features, and the full variant:
//!
//! - A display frame draws with the lean variant made for exactly its
//!   features once that is ready, whatever order the features turned on
//!   and off in: the steady state's GPU cost is that of the narrowest
//!   variant for the frame, never of the full one.
//! - Until it is ready the frame draws with the narrowest ready variant
//!   that has every feature it uses (another lean one, or the full one),
//!   and failing that with any ready lean variant, without the features it
//!   lacks: a feature that turns on never stalls a display frame or leaves
//!   a draw out while some variant of its pipeline is made.
//! - A mask that a ready variant already covers (a feature turned off) has
//!   its own variant made only once it has been the frame's for
//!   [`NARROW_AFTER`] frames in a row, and at [`Priority::Background`]: a
//!   feature flickering on and off compiles nothing more. A mask no ready
//!   variant covers has its variant made at once, at [`Priority::Frame`].
//! - At most [`MAX_LEAN_VARIANTS`] lean variants are kept. When a mask
//!   finds none free, the least recently drawn ready one unused for
//!   [`EVICT_AFTER`] frames is dropped at the next [`Variants::settle`]
//!   (the renderer's lit, prepass and OIT pipelines settle once a frame;
//!   the world systems' keep their slots); until a slot frees the mask
//!   draws as above, the full variant made for it if nothing covers it.
//!
//! The full variant is made ahead when the renderer warms
//! ([`Renderer::warm`](crate::Renderer::warm)), as the variant a feature
//! that turns on draws with meanwhile. Scripted frames wait for the
//! variant made for exactly their features, as they wait for every other
//! pipeline they draw with. Diagnostic views wait for the full variant: a
//! beauty-only variant must never silently replace the requested
//! diagnostic or omit its inputs. A capture (`Renderer::render_capture`)
//! draws with the full variants, waiting for them: its bytes are a function
//! of the world and the presentation state (docs/design.md §2.4), never of
//! which variants have compiled, and the variants' binaries differ in their
//! last bit. The web takes the same path, its compiler the browser's
//! asynchronous calls: a cold driver compiles each full lit variant for
//! seconds there, and a large scene's first frame waited for dozens of
//! them.
//!
//! A renderer made without some of them ([`LitFeatures`],
//! `RenderDesc::without`) has their overrides false in the text of every
//! module it makes ([`Features::leave_out`]): every pipeline made from it,
//! on every host, the full variant included, is made without their code,
//! and no pipeline switches them back on. It also stops feeding them (a
//! rect light is not kept, the probe GI does not run, decals are not
//! recorded, the shelter layer is not fitted), so a module that carries the
//! code still skips it at its runtime test.

// On the web the variants are made at their first use: starting them
// ahead is native.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use crate::deferred::Priority;
use crate::deferred::{Deferred, Sampled};
use std::cell::{Cell as Shared, OnceCell};

/// A set of the lit shaders' optional features.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub(crate) struct Features(u32);

/// Each feature's bit and its override's name.
const NAMES: [(Features, &str); 14] = [
    (Features::WEATHER, "OG_WEATHER"),
    (Features::LOCAL_LIGHTS, "OG_LOCAL_LIGHTS"),
    (Features::DECALS, "OG_DECALS"),
    (Features::GI, "OG_GI"),
    (Features::CAUSTICS, "OG_CAUSTICS"),
    (Features::DEBUG, "OG_DEBUG"),
    (Features::COVER, "OG_COVER"),
    (Features::SURFACE, "OG_SURFACE"),
    (Features::AREA, "OG_AREA"),
    (Features::TOON, "OG_TOON"),
    (Features::DISSOLVE, "OG_DISSOLVE"),
    (Features::MATERIAL_WEAR, "OG_MATERIAL_WEAR"),
    (Features::STOCHASTIC, "OG_STOCHASTIC"),
    (Features::EFFECTS, "EFFECTS"),
];

impl Features {
    pub(crate) const NONE: Features = Features(0);
    pub(crate) const WEATHER: Features = Features(1);
    pub(crate) const LOCAL_LIGHTS: Features = Features(2);
    pub(crate) const DECALS: Features = Features(4);
    pub(crate) const GI: Features = Features(8);
    pub(crate) const CAUSTICS: Features = Features(16);
    /// The diagnostic views (`RenderScene::debug`).
    pub(crate) const DEBUG: Features = Features(32);
    /// The cover field on the ground (cover/field.rs, terrain_cover.wgsl).
    pub(crate) const COVER: Features = Features(64);
    /// MaterialStyle's made surfaces (`Stylise::material`).
    pub(crate) const SURFACE: Features = Features(128);
    // One bit per mutually exclusive choice: another filter cannot cover this mask.
    pub(crate) const FILTERS: Features = Features(256 | 512 | 1024);

    pub(crate) fn with_filter(self, filter: crate::ShadowFilter) -> Features {
        (self & !Self::FILTERS) | Features(256 << filter as u32)
    }

    pub(crate) fn filter_constant(self) -> (&'static str, f64) {
        ("OG_SHADOW_FILTER", self.filter_index() as f64)
    }

    pub(crate) fn filter_index(self) -> usize {
        let mask = (self & Self::FILTERS).0 >> 8;
        if mask.is_power_of_two() {
            mask.trailing_zeros() as usize
        } else {
            crate::ShadowFilter::default() as usize
        }
    }
    /// Rect lights (`LightKind::Rect`; area.wgsl's linearly transformed
    /// cosines and their shadows).
    pub(crate) const AREA: Features = Features(4096);
    /// Cel shading: a material's `toon`, or the material style's
    /// (`material::styled`). Toon is most of the effect shader's code (its
    /// ramp, a metal's bands, the flat ambient): with it, a lit variant
    /// compiled in twice the time.
    pub(crate) const TOON: Features = Features(8192);
    /// A material's dissolve (`StandardMaterial::dissolve`).
    pub(crate) const DISSOLVE: Features = Features(16384);
    /// The full variant's: every feature.
    pub(crate) const ALL: Features = Features(32767 | 65536 | 131072 | 262144);
    pub(crate) const MATERIAL_WEAR: Features = Features(65536);
    pub(crate) const STOCHASTIC: Features = Features(131072);
    /// The effect shader (pbr.wgsl `EFFECTS`): the screen's AO and bent
    /// normal, decals, and a material's toon, rim, flash and dissolve. A
    /// frame has it when it binds screen AO or draws decals, or one of its
    /// materials has one of those (`GpuMaterial::effects`).
    pub(crate) const EFFECTS: Features = Features(262144);

    pub(crate) fn contains(self, other: Features) -> bool {
        self.0 & other.0 == other.0
    }

    pub(crate) fn with(self, other: Features, on: bool) -> Features {
        if on { Features(self.0 | other.0) } else { self }
    }

    /// The features whose override `source` (a WGSL module) declares true:
    /// those a pipeline made from it can leave out. One that
    /// [`Self::leave_out`] set false is not among them: it is out of every
    /// pipeline already.
    pub(crate) fn declared(source: &str) -> Features {
        let filter_on = og_gpu::shader_composer::has_override(source, "OG_SHADOW_FILTER");
        let name_list: [&str; 14] = NAMES.map(|(_, name)| name);
        let mask = og_gpu::shader_composer::scan_bool_overrides(source, &name_list);
        let mut features = Features::NONE.with(Self::FILTERS, filter_on);
        for (idx, &(bit, _)) in NAMES.iter().enumerate() {
            if (mask & (1u32 << idx)) != 0 {
                features = features | bit;
            }
        }
        features
    }

    /// `source` (a WGSL module) with the overrides of the features in
    /// `self` false: every pipeline made from it, natively and on the web,
    /// then has their code folded away. A renderer made without them
    /// (`RenderDesc::without`) makes each module that carries them so.
    /// The weather on surfaces also leaves the text via `WEATHER_EXCLUDED`:
    /// a false override's code still reaches the browser's shader compilers,
    /// and the weather's (its noise, masks, ripples and snow) is the largest,
    /// so [`crate::WEATHER_SURFACE_STUB`] takes its place via `ShaderComposer`.
    pub(crate) fn leave_out(self, source: String) -> String {
        let mut disabled = Vec::with_capacity(NAMES.len());
        for &(bit, name) in &NAMES {
            if self.contains(bit) {
                disabled.push(name);
            }
        }
        let defines = if self.contains(Features::WEATHER) {
            og_gpu::shader_composer::ShaderDefines::WEATHER_EXCLUDED
        } else {
            og_gpu::shader_composer::ShaderDefines::NONE
        };
        if disabled.is_empty() && defines == og_gpu::shader_composer::ShaderDefines::NONE {
            return source;
        }
        og_gpu::shader_composer::compose(&og_gpu::shader_composer::ShaderComposeRequest {
            source: &source,
            defines,
            disabled_overrides: &disabled,
            hooks: &[("weather_surface_stub", crate::WEATHER_SURFACE_STUB)],
            ..og_gpu::shader_composer::ShaderComposeRequest::new(&source)
        })
        .expect("valid pipeline_features WGSL composition")
    }

    /// The features `scene` draws with that no world system decides (each
    /// system adds its own: `systems::features`) and its materials do not
    /// (the renderer's material pass: [`Self::of_material`]): every one whose runtime
    /// test could pass this frame (a superset is always safe; a missing
    /// one would leave it undrawn).
    pub(crate) fn of(scene: &crate::RenderScene) -> Features {
        Features::NONE
            .with(
                Features::WEATHER,
                scene.atmosphere.surface_weather.is_some(),
            )
            .with(Features::LOCAL_LIGHTS, !scene.lighting.lights.is_empty())
            .with(Features::DECALS, !scene.effects.decals.is_empty())
            .with(
                Features::GI,
                scene.look.post.gi.is_some()
                    || !scene.lighting.live_regions.is_empty()
                    || !scene.lighting.baked.volumes.is_empty(),
            )
            .with(Features::DEBUG, scene.frame.debug.lit_code() != 0.0)
            .with(
                Features::SURFACE,
                scene.look.stylise.material.surface_uniform()[0] > 0.5,
            )
            .with(
                Features::AREA,
                scene
                    .lighting
                    .lights
                    .iter()
                    .any(|l| matches!(l.kind, crate::LightKind::Rect { .. })),
            )
    }

    /// The features a material draws with (`m` styled, as uploaded): toon
    /// and the dissolve. A frame has those of every material of its scene.
    pub(crate) fn of_material(m: &crate::StandardMaterial) -> Features {
        Features::NONE
            .with(Features::TOON, m.toon != 0)
            .with(Features::DISSOLVE, m.dissolves())
            .with(
                Features::STOCHASTIC,
                m.stochastic > 0.0 && !m.draws_array_maps(),
            )
            .with(
                Features::MATERIAL_WEAR,
                (m.grime > 0.0 && m.grimeHeight > 0.0) || m.stains > 0.0,
            )
    }

    /// The pipeline constants that leave out what `self` lacks, for a
    /// module declaring `declared` (a constant the module does not declare
    /// is an error).
    pub(crate) fn constants(self, declared: Features) -> Vec<(&'static str, f64)> {
        let mut constants: Vec<_> = NAMES
            .iter()
            .filter(|(bit, _)| declared.contains(*bit) && !self.contains(*bit))
            .map(|(_, name)| (*name, 0.0))
            .collect();
        if declared.contains(Self::FILTERS) {
            constants.push(self.filter_constant());
        }
        constants
    }
}

impl std::ops::BitOr for Features {
    type Output = Features;
    fn bitor(self, o: Features) -> Features {
        Features(self.0 | o.0)
    }
}

impl std::ops::BitAnd for Features {
    type Output = Features;
    fn bitand(self, o: Features) -> Features {
        Features(self.0 & o.0)
    }
}

impl std::ops::Not for Features {
    type Output = Features;
    fn not(self) -> Features {
        Features(!self.0 & Features::ALL.0)
    }
}

/// Optional lit features a renderer can be made without
/// ([`RenderDesc::without`](crate::RenderDesc::without), the IDL's
/// RenderOptions.without). Every lit module carries each of them, reachable
/// behind its runtime test; one left out is in no pipeline the renderer
/// makes (its override false, see the module's documentation) and is not
/// drawn: a scene that uses it draws as if it did not, and the log says so
/// once. Empty (the default): every one, as before the option.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct LitFeatures(Features);

impl LitFeatures {
    pub const NONE: LitFeatures = LitFeatures(Features::NONE);
    /// The weather on lit surfaces (`RenderScene::surface_weather`: wet
    /// ground, streaks, puddles, snow, dust) and the shore a sea's surf
    /// wets: weather_surface.wgsl, `OG_WEATHER`.
    pub const SURFACE_WEATHER: LitFeatures = LitFeatures(Features::WEATHER);
    /// The probe GI's gather (`PostEffects::gi_probes`): `OG_GI`.
    pub const GI: LitFeatures = LitFeatures(Features::GI);
    /// Rect lights (`LightKind::Rect`) and their shadows: `OG_AREA`.
    pub const AREA_LIGHTS: LitFeatures = LitFeatures(Features::AREA);
    /// Decals (`RenderScene::decals`): `OG_DECALS`.
    pub const DECALS: LitFeatures = LitFeatures(Features::DECALS);
    /// A body of water's caustics on what lies below it (`WaterBody::caustics`):
    /// `OG_CAUSTICS`.
    pub const CAUSTICS: LitFeatures = LitFeatures(Features::CAUSTICS);
    /// Each one by its IDL name (LitFeature), in the IDL's order.
    pub const NAMED: [(LitFeatures, &'static str); 5] = [
        (LitFeatures::SURFACE_WEATHER, "surfaceWeather"),
        (LitFeatures::GI, "gi"),
        (LitFeatures::AREA_LIGHTS, "areaLights"),
        (LitFeatures::DECALS, "decals"),
        (LitFeatures::CAUSTICS, "caustics"),
    ];

    pub fn contains(self, other: LitFeatures) -> bool {
        self.0.contains(other.0)
    }

    pub fn is_empty(self) -> bool {
        self.0 == Features::NONE
    }

    /// The one named `name` (LitFeature), if there is one.
    pub fn named(name: &str) -> Option<LitFeatures> {
        LitFeatures::NAMED
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(f, _)| *f)
    }

    /// The IDL names of those in `self`, in the IDL's order.
    pub fn names(self) -> Vec<&'static str> {
        LitFeatures::NAMED
            .iter()
            .filter(|(f, _)| self.contains(*f))
            .map(|(_, n)| *n)
            .collect()
    }

    /// Their shaders' features.
    pub(crate) fn features(self) -> Features {
        self.0
    }
}

impl std::ops::BitOr for LitFeatures {
    type Output = LitFeatures;
    fn bitor(self, o: LitFeatures) -> LitFeatures {
        LitFeatures(self.0 | o.0)
    }
}

/// What a variant is held in: a [`Deferred`] or a [`Sampled`] pipeline.
pub(crate) trait Cell {
    type Value;
    /// Asks for it at `priority`.
    fn start_at(&self, priority: Priority);
    /// Its value once it is ready, without waiting or asking.
    fn poll(&self) -> Option<&Self::Value>;
    /// Its value for a draw, by the frame's policy (gpu/deferred.rs).
    fn get(&self) -> Option<&Self::Value>;
    /// Whether it has been asked for (or made).
    fn asked(&self) -> bool;
    /// Takes what the full variant `full` draws at (its sample count).
    fn follow(&self, _full: &Self) {}
}

impl<T: crate::deferred::AnywhereOnce + 'static> Cell for Deferred<T> {
    type Value = T;
    fn start_at(&self, priority: Priority) {
        Deferred::start_at(self, priority);
    }
    fn poll(&self) -> Option<&T> {
        Deferred::poll(self)
    }
    fn get(&self) -> Option<&T> {
        Deferred::get(self)
    }
    fn asked(&self) -> bool {
        Deferred::asked(self)
    }
}

impl<T: crate::deferred::AnywhereOnce + 'static> Cell for Sampled<T> {
    type Value = T;
    fn start_at(&self, priority: Priority) {
        Sampled::start_at(self, priority);
    }
    fn poll(&self) -> Option<&T> {
        Sampled::poll(self)
    }
    fn get(&self) -> Option<&T> {
        Sampled::get(self)
    }
    fn asked(&self) -> bool {
        self.cell().asked()
    }
    fn follow(&self, full: &Self) {
        self.set_samples(full.samples());
    }
}

#[cfg(not(target_arch = "wasm32"))]
type MakeCell<C> = std::sync::Arc<dyn Fn(Features) -> C + Send + Sync>;
#[cfg(target_arch = "wasm32")]
type MakeCell<C> = std::rc::Rc<dyn Fn(Features) -> C>;

/// The lean variants a [`Variants`] keeps (see the module's documentation).
const MAX_LEAN_VARIANTS: usize = 16;

/// Frames in a row a mask that a ready variant covers is drawn before its
/// own, narrower variant is made.
const NARROW_AFTER: u64 = 60;

/// Frames a lean variant goes undrawn before its slot can be given to
/// another mask.
const EVICT_AFTER: u64 = 600;

thread_local! {
    /// The frames the renderers of this thread have begun
    /// ([`begin_frame`]): what a variant's last use and a mask's run are
    /// counted in.
    static CLOCK: Shared<u64> = const { Shared::new(0) };
}

/// Counts a frame begun (`Renderer::render`).
pub(crate) fn begin_frame() {
    CLOCK.with(|c| c.set(c.get() + 1));
}

fn now() -> u64 {
    CLOCK.with(Shared::get)
}

/// A lean variant: the mask it was made for, its cell and the frame that
/// last drew with it.
struct Lean<C> {
    features: Features,
    cell: C,
    used: Shared<u64>,
}

/// Per-`OG_SHADOW_FILTER` lean variant bucket: switching shadow filters keeps
/// each bucket's compiled variants intact instead of evicting or clearing.
struct FilterBucket<C> {
    lean: [OnceCell<Lean<C>>; MAX_LEAN_VARIANTS],
    /// The mask drawn lately that a ready variant covers and none is made
    /// for: (mask, the first and the last frame of its run).
    narrowing: Shared<Option<(Features, u64, u64)>>,
    /// A mask found every slot taken: [`Variants::settle`] frees one.
    crowded: Shared<bool>,
}

impl<C> FilterBucket<C> {
    fn new() -> Self {
        Self {
            lean: std::array::from_fn(|_| OnceCell::new()),
            narrowing: Shared::new(None),
            crowded: Shared::new(false),
        }
    }

    fn leans(&self) -> impl Iterator<Item = &Lean<C>> {
        self.lean.iter().filter_map(OnceCell::get)
    }

    fn settle(&mut self, now: u64)
    where
        C: Cell,
    {
        if !self.crowded.replace(false) {
            return;
        }
        let stale = self
            .lean
            .iter_mut()
            .filter(|s| {
                s.get()
                    .is_some_and(|l| now - l.used.get() >= EVICT_AFTER && l.cell.poll().is_some())
            })
            .min_by_key(|s| s.get().map_or(0, |l| l.used.get()));
        if let Some(slot) = stale {
            slot.take();
        }
    }
}

/// A lit pipeline as lean variants for the masks frames use plus the
/// deterministic full variant (see the module's documentation).
///
/// Shaders declaring `OG_SHADOW_FILTER` keep three independent buckets
/// (Hard / Soft / Layered) so changing `shadow_filter` never clears or evicts
/// compiled pipelines.
pub(crate) struct Variants<C> {
    declared: Features,
    make: MakeCell<C>,
    full: Vec<C>,
    buckets: Vec<FilterBucket<C>>,
}

impl<C: Cell> Variants<C> {
    /// `make` builds the (unstarted) cell of the variant with these
    /// features, of a module declaring `declared`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn new(
        declared: Features,
        make: impl Fn(Features) -> C + Send + Sync + 'static,
    ) -> Variants<C> {
        Variants::with(declared, std::sync::Arc::new(make))
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn new(declared: Features, make: impl Fn(Features) -> C + 'static) -> Variants<C> {
        Variants::with(declared, std::rc::Rc::new(make))
    }

    fn with(declared: Features, make: MakeCell<C>) -> Variants<C> {
        let has_filters = declared.contains(Features::FILTERS);
        let full = if has_filters {
            [
                crate::ShadowFilter::Hard,
                crate::ShadowFilter::Soft,
                crate::ShadowFilter::Layered,
            ]
            .map(|f| make(Features::ALL.with_filter(f)))
            .into()
        } else {
            vec![make(Features::ALL)]
        };
        let bucket_count = if has_filters { 3 } else { 1 };
        let buckets = (0..bucket_count).map(|_| FilterBucket::new()).collect();
        Variants {
            declared,
            full,
            make,
            buckets,
        }
    }

    /// `features` with what the module does not declare: their code is
    /// always in it. Diagnostics require the full shading path immediately.
    fn wanted(&self, features: Features) -> Features {
        if features.contains(Features::DEBUG) {
            (Features::ALL & !Features::FILTERS) | (features & Features::FILTERS) | !self.declared
        } else {
            features | !self.declared
        }
    }

    fn bucket_index(&self, features: Features) -> usize {
        if self.buckets.len() == 1 {
            0
        } else {
            features.filter_index()
        }
    }

    fn bucket(&self, features: Features) -> &FilterBucket<C> {
        &self.buckets[self.bucket_index(features)]
    }

    fn leans_in(&self, features: Features) -> impl Iterator<Item = &Lean<C>> {
        self.bucket(features).leans()
    }

    /// The lean variant made for exactly `wanted`.
    fn exact(&self, wanted: Features) -> Option<&Lean<C>> {
        self.leans_in(wanted).find(|l| l.features == wanted)
    }

    /// The narrowest ready variant with every feature of `wanted`: a lean
    /// one in the active filter bucket, else that filter's full one.
    fn cover(&self, wanted: Features) -> Option<(&C, Option<&Lean<C>>)> {
        self.leans_in(wanted)
            .filter(|l| l.features.contains(wanted) && l.cell.poll().is_some())
            .min_by_key(|l| l.features.0.count_ones())
            .map(|l| (&l.cell, Some(l)))
            .or_else(|| {
                let full = self.full_for(wanted);
                full.poll().map(|_| (full, None))
            })
    }

    /// Makes a lean variant for `wanted` in a free slot of its filter bucket,
    /// asked for at `priority`; with none free, notes it for [`Variants::settle`].
    fn insert_lean(&self, wanted: Features, priority: Priority) -> Option<&Lean<C>> {
        let bucket = self.bucket(wanted);
        let Some(slot) = bucket.lean.iter().find(|s| s.get().is_none()) else {
            bucket.crowded.set(true);
            return None;
        };
        let cell = (self.make)(wanted);
        cell.follow(self.full_for(wanted));
        cell.start_at(priority);
        let _ = slot.set(Lean {
            features: wanted,
            cell,
            used: Shared::new(now()),
        });
        slot.get()
    }

    /// Whether `wanted`, covered by a ready variant, has been drawn for
    /// [`NARROW_AFTER`] frames in a row (counting this one).
    fn settled_on(&self, wanted: Features) -> bool {
        let bucket = self.bucket(wanted);
        let now = now();
        let first = match bucket.narrowing.get() {
            Some((mask, first, last)) if mask == wanted && last + 1 >= now => first,
            _ => now,
        };
        bucket.narrowing.set(Some((wanted, first, now)));
        now - first >= NARROW_AFTER
    }

    /// Asks for what a frame with `features` will draw with: the full
    /// variant if that is what it needs, else the lean variant for
    /// `features` (the full one when every slot is taken).
    pub(crate) fn start(&self, features: Features) {
        let wanted = self.wanted(features & Features::ALL);
        if wanted | Features::FILTERS == Features::ALL {
            self.full_for(wanted).start_at(Priority::Frame);
        } else if let Some(lean) = self.exact(wanted) {
            lean.cell.start_at(Priority::Frame);
        } else if self.insert_lean(wanted, Priority::Frame).is_none() {
            self.full_for(wanted).start_at(Priority::Frame);
        }
    }

    /// What a frame with `features` draws with (see the module's
    /// documentation): the lean variant for exactly them once it is ready;
    /// meanwhile, in a display frame, the narrowest ready variant covering
    /// them, else any ready lean one (falling back across filter buckets so
    /// switching `shadow_filter` never hitches or drops draws). Captures and
    /// diagnostics draw with the full variant, and a frame that waits waits
    /// for the variant it asks for.
    pub(crate) fn get(&self, features: Features) -> Option<&C::Value> {
        let wanted = self.wanted(features & Features::ALL);
        let full = self.full_for(wanted);
        if wanted | Features::FILTERS == Features::ALL {
            return full.get();
        }
        let now = now();
        let exact = self.exact(wanted);
        if let Some(lean) = exact {
            lean.used.set(now);
            if let Some(v) = lean.cell.poll() {
                return Some(v);
            }
        }
        if crate::deferred::waits() {
            return match exact.or_else(|| self.insert_lean(wanted, Priority::Frame)) {
                Some(lean) => lean.cell.get(),
                None => full.get(),
            };
        }
        let cover = self.cover(wanted);
        // What this frame asks to be made: the exact variant, at once when
        // nothing covers the mask, else once the mask has settled.
        let asked = match (exact, cover.is_some()) {
            (Some(lean), false) => {
                lean.cell.start_at(Priority::Frame);
                Some(&lean.cell)
            }
            (Some(lean), true) => Some(&lean.cell),
            (None, false) => Some(
                self.insert_lean(wanted, Priority::Frame)
                    .map_or(full, |l| &l.cell),
            ),
            (None, true) => {
                if self.settled_on(wanted) {
                    self.insert_lean(wanted, Priority::Background);
                }
                None
            }
        };
        if let Some((cell, lean)) = cover {
            if let Some(lean) = lean {
                lean.used.set(now);
            }
            return cell.poll();
        }
        // Nothing made covers it in the active filter bucket: draw without
        // what the variant lacks in this bucket first, then any ready variant
        // from another filter bucket while the new filter compiles.
        if let Some(lean) = self.leans_in(wanted).find(|l| l.cell.poll().is_some()) {
            lean.used.set(now);
            return lean.cell.poll();
        }
        let active = self.bucket_index(wanted);
        for (idx, bucket) in self.buckets.iter().enumerate() {
            if idx == active {
                continue;
            }
            if let Some(lean) = bucket.leans().find(|l| l.cell.poll().is_some()) {
                return lean.cell.poll();
            }
            if let Some(v) = self.full[idx].poll() {
                return Some(v);
            }
        }
        asked.unwrap_or(full).get()
    }

    /// Whether what a frame with `features` asked for is still compiling,
    /// without waiting for it ([`Variants::get`] would not wait either). A
    /// variant nothing asked for compiles nothing: one for other features
    /// (frames before them, or the last run of a renderer kept between
    /// runs, og-host-node's resident.rs) is never waited for.
    pub(crate) fn compiling(&self, features: Features) -> bool {
        let wanted = self.wanted(features & Features::ALL);
        let pending = |c: &C| c.asked() && c.poll().is_none();
        let full = self.full_for(wanted);
        if wanted | Features::FILTERS == Features::ALL {
            return pending(full);
        }
        if self.exact(wanted).is_some_and(|l| l.cell.poll().is_some())
            || (!crate::deferred::waits()
                && (full.poll().is_some()
                    || self.leans_in(wanted).any(|l| l.cell.poll().is_some())))
        {
            return false;
        }
        self.exact(wanted)
            .map_or_else(|| pending(full), |l| pending(&l.cell))
    }

    /// Once a frame, between frames: when a mask found every slot taken in any
    /// filter bucket, drops the least recently drawn ready lean variant that
    /// no frame has drawn with for [`EVICT_AFTER`] frames, freeing its slot.
    pub(crate) fn settle(&mut self) {
        let now = now();
        for bucket in &mut self.buckets {
            bucket.settle(now);
        }
    }

    /// The full variant (what [`Renderer::warm`](crate::Renderer::warm)
    /// and the cells' sample counts reach).
    pub(crate) fn full(&self) -> &C {
        self.full_for(Features::ALL)
    }

    pub(crate) fn full_for(&self, features: Features) -> &C {
        &self.full[if self.full.len() == 1 {
            0
        } else {
            features.filter_index()
        }]
    }

    /// Every variant made so far across all filter buckets.
    pub(crate) fn each(&self) -> impl Iterator<Item = &C> {
        self.full
            .iter()
            .chain(self.buckets.iter().flat_map(|b| b.leans().map(|l| &l.cell)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    struct StubCell {
        id: Features,
        ready: Shared<bool>,
        asked: Shared<bool>,
    }

    impl Cell for StubCell {
        type Value = Features;

        fn start_at(&self, _priority: Priority) {
            self.asked.set(true);
        }

        fn poll(&self) -> Option<&Features> {
            self.ready.get().then_some(&self.id)
        }

        fn get(&self) -> Option<&Features> {
            self.asked.set(true);
            self.poll()
        }

        fn asked(&self) -> bool {
            self.asked.get()
        }
    }

    #[test]
    fn three_bucket_shadow_filter_variants_retain_and_fallback_without_eviction() {
        let builds = Arc::new(AtomicUsize::new(0));
        let builds_c = builds.clone();
        let declared = Features::WEATHER | Features::LOCAL_LIGHTS | Features::FILTERS;
        let variants = Variants::new(declared, move |f| {
            builds_c.fetch_add(1, Ordering::Relaxed);
            StubCell {
                id: f,
                // Make Hard lean variants ready immediately; full & other filters pending.
                ready: Shared::new(
                    f.filter_index() == crate::ShadowFilter::Hard as usize
                        && (f | Features::FILTERS) != Features::ALL,
                ),
                asked: Shared::new(false),
            }
        });
        let _display = crate::deferred::FramePolicy::open(false);
        let hard = Features::WEATHER.with_filter(crate::ShadowFilter::Hard);
        let soft = Features::WEATHER.with_filter(crate::ShadowFilter::Soft);
        let layered = Features::WEATHER.with_filter(crate::ShadowFilter::Layered);

        // Initial 3 full variants created in `with()`.
        assert_eq!(builds.load(Ordering::Relaxed), 3);

        // Request Hard lean variant -> ready immediately.
        let v_hard = variants.get(hard).copied();
        assert_eq!(v_hard, Some(variants.wanted(hard)));
        assert_eq!(builds.load(Ordering::Relaxed), 4);

        // Switch to Soft (pending): starts Soft lean compile and falls back to
        // ready Hard variant with zero draw drop / stall.
        let v_soft_fallback = variants.get(soft).copied();
        assert_eq!(v_soft_fallback, Some(variants.wanted(hard)));
        assert_eq!(builds.load(Ordering::Relaxed), 5);
        assert!(variants.compiling(soft));

        // Switch to Layered (pending): starts Layered lean compile, retains Hard & Soft.
        let v_layered_fallback = variants.get(layered).copied();
        assert_eq!(v_layered_fallback, Some(variants.wanted(hard)));
        assert_eq!(builds.load(Ordering::Relaxed), 6);

        // Switch back to Hard: zero new builds, exact bucket hit!
        let v_hard_again = variants.get(hard).copied();
        assert_eq!(v_hard_again, Some(variants.wanted(hard)));
        assert_eq!(builds.load(Ordering::Relaxed), 6);
    }
}
