//! Lean and full pipeline variant cells, per-shadow-filter buckets, and LRU eviction.

use super::Features;
use crate::deferred::{Deferred, Priority, Sampled};
use std::cell::{Cell as Shared, OnceCell};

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

/// Frames that something one of them drew counts as lacking for
/// ([`weather_lacks`]): a room's capture draws one of its faces a frame.
const LACKS_FOR: u64 = 8;

#[cfg(not(target_arch = "wasm32"))]
mod clock {
    use crate::deferred::Priority;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    static CLOCK: AtomicU64 = AtomicU64::new(0);
    static IDLE: AtomicBool = AtomicBool::new(false);
    static AHEAD: AtomicBool = AtomicBool::new(false);
    static WEATHERS: AtomicBool = AtomicBool::new(false);
    static WEATHERS_NOW: AtomicBool = AtomicBool::new(false);
    static LACKS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];

    pub(super) fn begin(idle: bool, ahead: bool, weathers: Option<Priority>) {
        CLOCK.fetch_add(1, Ordering::Relaxed);
        WEATHERS.store(weathers.is_some(), Ordering::Relaxed);
        WEATHERS_NOW.store(weathers == Some(Priority::Frame), Ordering::Relaxed);
        IDLE.store(idle, Ordering::Relaxed);
        AHEAD.store(idle && ahead, Ordering::Relaxed);
    }

    pub(super) fn now() -> u64 {
        CLOCK.load(Ordering::Relaxed)
    }

    pub(super) fn is_idle() -> bool {
        IDLE.load(Ordering::Relaxed)
    }

    pub(super) fn weathers() -> Option<Priority> {
        let now = WEATHERS_NOW.load(Ordering::Relaxed);
        (WEATHERS.load(Ordering::Relaxed)).then_some(match now {
            true => Priority::Frame,
            false => Priority::Background,
        })
    }

    pub(super) fn lack(wet: bool) {
        let until = now() + super::LACKS_FOR;
        if wet {
            LACKS[0].store(until, Ordering::Relaxed);
        }
        LACKS[1].store(until, Ordering::Relaxed);
    }

    pub(super) fn lacks() -> [bool; 2] {
        LACKS.each_ref().map(|l| now() < l.load(Ordering::Relaxed))
    }

    /// Whether this frame may still ask for a full variant; asks once.
    pub(super) fn take_ahead() -> bool {
        AHEAD.swap(false, Ordering::Relaxed)
    }
}

#[cfg(target_arch = "wasm32")]
mod clock {
    use super::Shared;
    use crate::deferred::Priority;

    thread_local! {
        static CLOCK: Shared<u64> = const { Shared::new(0) };
        static IDLE: Shared<bool> = const { Shared::new(false) };
        static AHEAD: Shared<bool> = const { Shared::new(false) };
        static WEATHERS: Shared<Option<Priority>> = const { Shared::new(None) };
        static LACKS: Shared<[u64; 2]> = const { Shared::new([0; 2]) };
    }

    pub(super) fn begin(idle: bool, ahead: bool, weathers: Option<Priority>) {
        WEATHERS.set(weathers);
        CLOCK.with(|c| c.set(c.get() + 1));
        IDLE.set(idle);
        AHEAD.set(idle && ahead);
    }

    pub(super) fn now() -> u64 {
        CLOCK.with(Shared::get)
    }

    pub(super) fn is_idle() -> bool {
        IDLE.get()
    }

    pub(super) fn weathers() -> Option<Priority> {
        WEATHERS.get()
    }

    pub(super) fn lack(wet: bool) {
        let until = now() + super::LACKS_FOR;
        LACKS.set([if wet { until } else { LACKS.get()[0] }, until]);
    }

    pub(super) fn lacks() -> [bool; 2] {
        LACKS.get().map(|until| now() < until)
    }

    /// Whether this frame may still ask for a full variant; asks once.
    pub(super) fn take_ahead() -> bool {
        AHEAD.replace(false)
    }
}

/// Counts a frame begun (`Renderer::render`): whether it is an idle display
/// frame, whether such a frame asks for a full variant ahead of its use, and
/// at what priority for what draws rain and snow where they lie, if they may
/// (`Variants::ask_weathered`).
pub(crate) fn begin_frame(idle: bool, ahead: bool, weathers: Option<Priority>) {
    clock::begin(idle, ahead, weathers);
}

/// Whether something the last frames drew cannot yet be drawn wet, and snowed
/// on.
pub(crate) fn weather_lacks() -> [bool; 2] {
    clock::lacks()
}

fn now() -> u64 {
    clock::now()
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

    /// Whether a frame waits for the variant made for exactly `wanted`. In a
    /// browser a wait compiles on the GPU process's main task, which holds up
    /// every other compile: there a ready variant that covers `wanted` draws.
    fn waits_for_own(&self, wanted: Features) -> bool {
        crate::deferred::waits() && !(cfg!(target_arch = "wasm32") && self.cover(wanted).is_some())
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
            // One no pass is about to draw with is not [`Variants::drawn`].
            used: Shared::new(match priority {
                Priority::Frame => now(),
                Priority::Background | Priority::Spare => now().saturating_sub(2),
            }),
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
        self.start_at(features, Priority::Frame);
    }

    /// [`Variants::start`] at `priority`.
    pub(crate) fn start_at(&self, features: Features, priority: Priority) {
        let wanted = self.wanted(features & Features::ALL);
        if wanted | Features::FILTERS == Features::ALL {
            self.full_for(wanted).start_at(priority);
        } else if let Some(lean) = self.exact(wanted) {
            lean.cell.start_at(priority);
        } else if !self.waits_for_own(wanted) && self.cover(wanted).is_some() {
            // Already covered by a ready variant (e.g. warmed full variant from
            // `og.render.compile`); a display frame's `get()` draws with it
            // without hitching. A native frame that waits waits for its own.
        } else if self.insert_lean(wanted, priority).is_none() {
            self.full_for(wanted).start_at(priority);
        }
    }

    /// [`Variants::start`] for a pipeline a frame drew with last frame (a
    /// lean variant of it was drawn), before a pass asks for it: when a
    /// feature turns on, the variants of every pipeline drawn then compile
    /// side by side on the compile workers, where the passes asking one at
    /// a time made a frame that waits compile them one after another.
    /// What batches added of their own ([`Features::OWN`]) stays with the
    /// ones drawn with it.
    pub(crate) fn start_drawn(&self, features: Features) {
        let told = self.declared & (Features::DISSOLVE | Features::WORN | Features::GI_OWN);
        for drawn in [features, features.without(Features::GI_OWN)] {
            for own in Features::OWN {
                if self.drawn_with(|l| l.features & told == (drawn | own) & told) {
                    self.start(drawn | own);
                }
            }
        }
    }

    /// Asks for what draws `wanted` under rain and snow, where a scene's
    /// weather may bring them ([`crate::WeatherAhead`]), and notes that the
    /// frame lacks it until it is made. One variant has all that the frames
    /// draw with now, and both: it takes as long to compile as the narrowest.
    /// It has the effects too, which a pipeline's next batch may draw with
    /// where this one does not.
    fn ask_weathered(&self, wanted: Features) {
        let weather = Features::WEATHER | Features::DEPOSITS;
        let Some(priority) = clock::weathers().filter(|_| !wanted.contains(weather)) else {
            return;
        };
        if self.cover(wanted | weather).is_some() {
            return;
        }
        clock::lack(!wanted.contains(Features::WEATHER));
        let since = now().saturating_sub(1);
        let (mut all, mut free) = (wanted | weather | Features::EFFECTS, false);
        for slot in &self.bucket(wanted).lean {
            match slot.get() {
                Some(l) if l.features.contains(wanted | weather) => {
                    return l.cell.start_at(priority);
                }
                Some(l) if l.used.get() >= since => all = all | l.features,
                Some(_) => {}
                None => free = true,
            }
        }
        // (Asked for behind first: raising it from there puts it before all
        // that waits, where a new request would queue after.)
        let full = self.full_for(wanted);
        let cell = match free && all | Features::FILTERS != Features::ALL {
            true => (self.insert_lean(all, Priority::Background)).map_or(full, |l| &l.cell),
            false => full,
        };
        cell.start_at(Priority::Background);
        cell.start_at(priority);
    }

    /// Whether a frame drew with a lean variant of it last frame or this one.
    pub(crate) fn drawn(&self) -> bool {
        self.drawn_with(|_| true)
    }

    fn drawn_with(&self, of: impl Fn(&Lean<C>) -> bool) -> bool {
        let since = now().saturating_sub(1);
        (self.buckets.iter().flat_map(FilterBucket::leans)).any(|l| l.used.get() >= since && of(l))
    }

    /// Asks for the lean variant for exactly `features`, whatever covers them:
    /// what a frame that waits would wait for. False when it was asked for, or
    /// no slot is free.
    pub(crate) fn warm_exact(&self, features: Features) -> bool {
        let wanted = self.wanted(features & Features::ALL);
        wanted | Features::FILTERS != Features::ALL
            && self.exact(wanted).is_none()
            && self.insert_lean(wanted, Priority::Frame).is_some()
    }

    /// Share another pass's equivalent pipeline until an idle display frame
    /// can compile this faster one. Calling `get` on a pending optimisation
    /// would count a skipped draw even when the shared one can draw it.
    pub(crate) fn or_shared<'a>(&'a self, features: Features, shared: &'a Self) -> &'a Self {
        let wanted = self.wanted(features & Features::ALL);
        if self.cover(wanted).is_some() {
            return self;
        }
        if shared.cover(wanted).is_some() {
            if clock::is_idle() && crate::deferred::compiler_idle() {
                self.start(features);
            }
            return shared;
        }
        if shared.compiling(features) {
            shared
        } else {
            self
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
        self.ask_weathered(wanted);
        let now = now();
        let exact = self.exact(wanted);
        if let Some(lean) = exact {
            lean.used.set(now);
            if let Some(v) = lean.cell.poll() {
                // Warm at most one fallback per idle display frame, only for
                // pipelines actually drawn with the deposit-free variant.
                if !wanted.contains(Features::DEPOSITS)
                    && !full.asked()
                    && crate::deferred::compiler_idle()
                    && clock::take_ahead()
                {
                    full.start_at(Priority::Background);
                }
                return Some(v);
            }
        }
        if self.waits_for_own(wanted) {
            // A display frame draws with any ready one meanwhile (below), so
            // in every pass this wait is a scripted frame's alone.
            let _script =
                (self.each().any(|c| c.poll().is_some())).then(crate::deferred::Skipping::open);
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
        // Nothing made covers it: draw without what the nearest one lacks.
        if let Some(v) = self.stand_in(wanted) {
            return Some(v);
        }
        asked.unwrap_or(full).get()
    }

    /// Strictly non-blocking poll returning the best already-ready variant for
    /// `features` without waiting or incrementing `frame.skipped`. Used by
    /// optional fast paths (e.g. bindless) that fall back cleanly when still
    /// compiling.
    pub(crate) fn poll(&self, features: Features) -> Option<&C::Value> {
        let wanted = self.wanted(features & Features::ALL);
        let full = self.full_for(wanted);
        if wanted | Features::FILTERS == Features::ALL {
            return full.poll();
        }
        self.ask_weathered(wanted);
        let now = now();
        if let Some(lean) = self.exact(wanted) {
            lean.used.set(now);
            if let Some(v) = lean.cell.poll() {
                return Some(v);
            }
        }
        if let Some((cell, lean)) = self.cover(wanted) {
            if let Some(lean) = lean {
                lean.used.set(now);
            }
            return cell.poll();
        }
        self.stand_in(wanted)
    }

    /// What draws while nothing made covers `wanted`: the ready lean variant
    /// with the most of its features (the last drawn of equals), so a
    /// feature that turns on takes none already shown off the picture.
    /// Another filter bucket's when the active one has none, so switching
    /// `shadow_filter` never hitches or drops draws. None without
    /// [`Features::GI_OWN`] for a pass that needs it: it would light a room's
    /// capture, kept for good, by the open sky.
    fn stand_in(&self, wanted: Features) -> Option<&C::Value> {
        let nearest = |bucket: usize| {
            (self.buckets[bucket].leans())
                .filter(|l| l.cell.poll().is_some())
                .filter(|l| l.features.contains(wanted & Features::GI_OWN))
                .max_by_key(|l| ((l.features & wanted).0.count_ones(), l.used.get()))
        };
        let active = self.bucket_index(wanted);
        if let Some(lean) = nearest(active) {
            lean.used.set(now());
            return lean.cell.poll();
        }
        (0..self.buckets.len())
            .filter(|&b| b != active)
            .find_map(|b| match nearest(b) {
                Some(lean) => lean.cell.poll(),
                None => self.full[b].poll(),
            })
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
        if !crate::deferred::waits()
            && (full.poll().is_some() || self.leans_in(wanted).any(|l| l.cell.poll().is_some()))
        {
            return false;
        }
        // The frame's, and those of batches that add their own to it.
        // Each with a gather of its own and without (`Features::GI_OWN`).
        let camera = self.wanted(features.without(Features::GI_OWN));
        let mut own = (Features::OWN.iter())
            .flat_map(|&own| [wanted | own, camera | own])
            .filter_map(|f| self.exact(f))
            .peekable();
        match own.peek().is_none() {
            true => pending(full),
            false => own.any(|l| pending(&l.cell)),
        }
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

    /// Only warm layouts already requested in this shadow filter bucket.
    pub(crate) fn warm_used(&self, features: Features) -> bool {
        let full = self.full_for(features);
        if full.asked() || !self.leans_in(features).any(|l| l.cell.asked()) {
            return false;
        }
        full.start_at(Priority::Background);
        true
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
    fn sharing_waits_for_the_requested_pass_then_switches_only_when_ready() {
        let _display = crate::deferred::FramePolicy::open(false);
        begin_frame(false, false, None);
        let make = || {
            Variants::new(Features::ALL, |id| StubCell {
                id,
                ready: Shared::new(false),
                asked: Shared::new(false),
            })
        };
        let shared = make();
        let fast = make();
        let features = Features::WEATHER.with_filter(crate::ShadowFilter::Hard);
        let choose = || fast.or_shared(features, &shared);
        assert!(std::ptr::eq(choose(), &fast));
        shared.start(features);
        assert!(std::ptr::eq(choose(), &shared));
        shared.exact(features).unwrap().cell.ready.set(true);
        assert_eq!(choose().get(features), Some(&features));
        assert!(!fast.compiling(features));
        fast.start(features);
        assert!(std::ptr::eq(choose(), &shared));
        fast.exact(features).unwrap().cell.ready.set(true);
        assert!(std::ptr::eq(choose(), &fast));
    }

    #[test]
    fn a_feature_that_turns_on_draws_meanwhile_with_every_one_already_shown() {
        let _display = crate::deferred::FramePolicy::open(false);
        begin_frame(false, false, None);
        let variants = Variants::new(Features::ALL, |id| StubCell {
            id,
            ready: Shared::new(!id.contains(Features::LOCAL_LIGHTS)),
            asked: Shared::new(false),
        });
        let bare = Features::NONE.with_filter(crate::ShadowFilter::Hard);
        let rain = bare | Features::WEATHER;
        assert_eq!(variants.get(bare), Some(&bare));
        assert_eq!(variants.get(rain), Some(&rain));
        let lamp = rain | Features::LOCAL_LIGHTS;
        assert_eq!(variants.get(lamp), Some(&rain));
        assert_eq!(variants.poll(lamp), Some(&rain));
        assert!(variants.exact(lamp).unwrap().cell.asked());
    }

    #[test]
    fn warm_only_used_layouts_in_the_requested_shadow_filter() {
        let _scripted = crate::deferred::FramePolicy::open(true);
        let variants = Variants::new(Features::ALL, |id| StubCell {
            id,
            ready: Shared::new(false),
            asked: Shared::new(false),
        });
        let hard = Features::WEATHER.with_filter(crate::ShadowFilter::Hard);
        let soft = Features::WEATHER.with_filter(crate::ShadowFilter::Soft);
        assert!(!variants.warm_used(hard));
        variants.start(hard);
        assert!(!variants.warm_used(soft));
        assert!(variants.warm_used(hard));
        assert!(!variants.warm_used(hard));
        assert!(variants.full_for(hard).asked());
        assert!(!variants.full_for(soft).asked());
    }

    #[test]
    fn prepass_reuses_depth_across_lighting_changes_but_not_dissolve() {
        let _scripted = crate::deferred::FramePolicy::open(true);
        let variants = Variants::new(Features::ALL.prepass(), |id| StubCell {
            id,
            ready: Shared::new(true),
            asked: Shared::new(false),
        });
        let outside = Features::NONE.with_filter(crate::ShadowFilter::Hard);
        let inside =
            (Features::AREA | Features::LOCAL_LIGHTS).with_filter(crate::ShadowFilter::Soft);
        variants.start(outside);
        variants.start(inside);
        variants.start(inside | Features::DISSOLVE);
        assert_eq!(variants.each().count(), 3); // full, solid and dissolving
        assert_eq!(variants.get(outside), variants.get(inside));
        assert_ne!(
            variants.get(inside),
            variants.get(inside | Features::DISSOLVE)
        );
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
