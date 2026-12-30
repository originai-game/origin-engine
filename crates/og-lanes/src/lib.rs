//! Lanes: data-parallel work inside one system or one frame step, with the
//! same results as running it on one thread.
//!
//! v2 upgrades:
//! - Instance-scoped [`LaneContext`] (`context.rs`) isolates per-engine site
//!   counters, traces, panics, and faults via [`with_context`].
//! - Pre-allocated [`RelayMailbox`] (`mailbox.rs`) removes per-call `Arc`/`Box`/`mpsc`
//!   heap churn on WASM lanes while preserving panic-abort wake safety.
//! - Explicit [`PoolState`] (`pool_state.rs`) surfaces clear diagnostics when
//!   `og_lanes_ready` sees premature serial rayon binding or single-core pools.

#[cfg(feature = "frame-bench")]
pub mod bench;
mod context;
mod mailbox;
mod pool_state;

pub use context::{LaneContext, with_context};
pub use mailbox::RelayMailbox;
pub use pool_state::{PoolState, PoolStateCell};

use std::sync::atomic::{AtomicUsize, Ordering};

/// Where a helper call comes from: each caller names its site, so the
/// report says which systems split, not only that something did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// og-anim: clip and graph evaluation, the joint palettes.
    Anim,
    /// og-runtime's extraction: decoding a component's rows.
    Extract,
    /// og-render's CPU frustum cull.
    Cull,
    /// og-physics: the step (rapier's `parallel` build, [`install`]) and
    /// the contact pairs it reads back.
    Physics,
    /// og-worldgen: erosion's blocks and per-sample passes.
    Worldgen,
    /// og-render-data: the corners a clustered mesh's clusters share.
    Mesh,
    /// og-render: the guides of a coat of hair.
    Groom,
    /// The rivers: their water's step and the ribbons they are drawn on.
    Water,
    /// og-render: finish native command encoders before submission.
    Encode,
}

impl Site {
    /// The number of sites.
    pub const COUNT: usize = 9;
    /// Every site, in report order.
    pub const ALL: [Site; Site::COUNT] = [
        Site::Anim,
        Site::Extract,
        Site::Cull,
        Site::Physics,
        Site::Worldgen,
        Site::Mesh,
        Site::Groom,
        Site::Water,
        Site::Encode,
    ];

    pub(crate) fn from_index(i: usize) -> Option<Site> {
        Site::ALL.get(i).copied()
    }

    /// The site of a report name (see [`Site::name`]).
    pub fn from_name(name: &str) -> Option<Site> {
        Site::ALL.into_iter().find(|s| s.name() == name)
    }

    /// The site's name in the report.
    pub fn name(self) -> &'static str {
        match self {
            Site::Anim => "anim",
            Site::Extract => "extract",
            Site::Cull => "cull",
            Site::Physics => "physics",
            Site::Worldgen => "worldgen",
            Site::Mesh => "mesh",
            Site::Groom => "groom",
            Site::Water => "water",
            Site::Encode => "encode",
        }
    }
}

/// The parallel calls of one [`Site`] since the start and the items they ran.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SiteCount {
    pub calls: u64,
    pub items: u64,
}

fn count(site: Site, items: usize) {
    context::current().count(site, items);
    let _ = HERE.try_with(|n| n.set(n.get() + 1));
}

/// The helper calls that went parallel and were started on the calling thread.
pub fn calls_here() -> u64 {
    HERE.try_with(|n| n.get()).unwrap_or(0)
}

/// What the engine got: whether lanes run, on how many threads, and why they
/// do not when they do not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub on: bool,
    pub threads: u32,
    pub pool: &'static str,
    pub why: &'static str,
    pub parallel_calls: u64,
    pub parallel_items: u64,
    pub sites: [SiteCount; Site::COUNT],
}

/// Explicit [`PoolState`] of the current lanes backend.
pub fn pool_state() -> PoolState {
    imp::state()
}

// ── panics & thread-local scope ──────────────────────────────────────────────

thread_local! {
    static IN_LANE: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static HERE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static OFF: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

fn switched_on() -> bool {
    OFF.try_with(|d| d.get() == 0).unwrap_or(true)
}

/// A Rust panic the engine recorded ([`record_panic`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PanicReport {
    pub message: String,
    pub location: String,
    pub tick: u64,
    pub lane: Option<Site>,
}

impl PanicReport {
    /// One line: `panic at tick N in a lane (site): message (location)`.
    pub fn describe(&self) -> String {
        let lane = self
            .lane
            .map_or(String::new(), |s| format!(" in a lane ({})", s.name()));
        let at = if self.location.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.location)
        };
        format!("panic at tick {}{lane}: {}{at}", self.tick, self.message)
    }
}

/// Test hook: panics once on the next item executed at `site`.
pub fn inject_fault(site: Site) {
    context::current().inject_fault(site);
}

#[inline]
fn fault(site: Site) {
    context::current().check_fault(site);
}

/// Records a panic (first wins) and wakes any waiting caller/relay mailbox.
pub fn record_panic(message: &str, location: &str, tick: u64) {
    let in_lane = IN_LANE.try_with(|d| d.get() > 0).unwrap_or(false);
    context::current().record_panic(message, location, tick, in_lane);
    imp::wake_on_panic();
}

/// [`record_panic`] from a panic hook's info.
pub fn record_panic_info(info: &std::panic::PanicHookInfo<'_>, tick: u64) {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a message".to_string());
    let location = info.location().map_or(String::new(), |l| {
        format!("{}:{}:{}", l.file(), l.line(), l.column())
    });
    record_panic(&message, &location, tick);
}

/// The first panic recorded in the active [`LaneContext`], if any; else the
/// first recorded on a thread bound to none (a host call, a thread of the
/// pool running no lane's job), which is the process's and every context's.
pub fn panic_report() -> Option<PanicReport> {
    context::current()
        .panic_report()
        .or_else(|| context::unbound().panic_report())
}

/// Forgets the recorded panic in the active [`LaneContext`].
pub fn clear_panic() {
    context::current().clear_panic();
}

#[cfg(any(not(target_arch = "wasm32"), target_feature = "atomics"))]
fn lane<R>(f: impl FnOnce() -> R) -> R {
    struct Leave;
    impl Drop for Leave {
        fn drop(&mut self) {
            let _ = IN_LANE.try_with(|d| d.set(d.get().saturating_sub(1)));
        }
    }
    let _ = IN_LANE.try_with(|d| d.set(d.get() + 1));
    let _leave = Leave;
    f()
}

#[cfg(any(not(target_arch = "wasm32"), target_feature = "atomics"))]
fn job<R>(items: usize, f: impl FnOnce() -> R) -> R {
    let ctx = context::current();
    if !ctx.tracing.load(Ordering::Relaxed) {
        return lane(f);
    }
    let clock = trace_clock();
    let start = clock();
    let r = lane(f);
    let ms = (clock() - start).max(0.0);
    let thread = rayon::current_thread_index().map_or(u32::MAX, |i| i as u32);
    ctx.push_job(Job {
        thread,
        site: ctx.active_site(),
        items: items as u32,
        start,
        ms,
    });
    r
}

/// Runs `f` with lanes switched off on the calling thread when `on` is false.
pub fn with_enabled<R>(on: bool, f: impl FnOnce() -> R) -> R {
    if on {
        return f();
    }
    struct Leave;
    impl Drop for Leave {
        fn drop(&mut self) {
            let _ = OFF.try_with(|d| d.set(d.get().saturating_sub(1)));
        }
    }
    let _ = OFF.try_with(|d| d.set(d.get() + 1));
    let _leave = Leave;
    f()
}

// ── trace ────────────────────────────────────────────────────────────────────

static CLOCK: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Job {
    pub thread: u32,
    pub site: Option<Site>,
    pub items: u32,
    pub start: f64,
    pub ms: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    pub now: f64,
    pub jobs: Vec<Job>,
    pub dropped: u64,
}

pub fn set_trace_clock(clock: fn() -> f64) {
    CLOCK.store(clock as usize, Ordering::Relaxed);
}

fn trace_clock() -> fn() -> f64 {
    match CLOCK.load(Ordering::Relaxed) {
        0 => builtin_clock,
        // SAFETY: only `set_trace_clock` writes `CLOCK` with a `fn() -> f64`.
        p => unsafe { std::mem::transmute::<usize, fn() -> f64>(p) },
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::disallowed_methods)]
fn builtin_clock() -> f64 {
    static ORIGIN: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    ORIGIN
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
        * 1000.0
}

#[cfg(target_arch = "wasm32")]
fn builtin_clock() -> f64 {
    0.0
}

pub fn set_trace(on: bool) {
    context::current().set_trace(on);
}

pub fn take_trace() -> Trace {
    context::current().take_trace(trace_clock()())
}

/// What the engine got (the probe's `dump_lanes`).
pub fn report() -> Report {
    let (threads, pool, why) = imp::state().as_tuple();
    let switched = switched_on();
    let on = threads > 1 && switched && why.is_empty();
    let sites = context::current().site_counts();
    Report {
        on,
        threads,
        pool,
        why: if !why.is_empty() {
            why
        } else if threads <= 1 {
            "one thread: the pool has no second thread"
        } else if !switched {
            "switched off (the probe's lanes:off)"
        } else {
            ""
        },
        parallel_calls: sites.iter().map(|s| s.calls).sum(),
        parallel_items: sites.iter().map(|s| s.items).sum(),
        sites,
    }
}

// ── data-parallel helpers ────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum Least {
    Grains(usize, usize),
    GrainEach(usize),
    Items(usize),
}

fn parallel(site: Site, len: usize, from: Least) -> bool {
    if !switched_on() {
        return false;
    }
    let state = imp::state();
    if !state.is_ready() {
        return false;
    }
    let threads = state.threads();
    let least = match from {
        Least::Grains(grain, tasks) => grain.max(1).saturating_mul(tasks.max(2)),
        Least::GrainEach(grain) => grain.max(1).saturating_mul(threads.max(2) as usize),
        Least::Items(n) => n.max(2),
    };
    if len < least {
        return false;
    }
    count(site, len);
    context::current().set_active_site(site);
    true
}

pub fn map<T, R, F>(site: Site, items: &[T], grain: usize, f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync + Send,
{
    if items.is_empty() {
        return Vec::new();
    }
    if parallel(site, items.len(), Least::Grains(grain, 2)) {
        par_map_site(site, items, grain, f)
    } else {
        fault(site);
        items.iter().map(f).collect()
    }
}

pub fn for_each_mut<T, F>(site: Site, items: &mut [T], grain: usize, f: F)
where
    T: Send,
    F: Fn(&mut T) + Sync + Send,
{
    if items.is_empty() {
        return;
    }
    if parallel(site, items.len(), Least::Grains(grain, 2)) {
        let base = Shared(items.as_mut_ptr());
        imp::ranges(items.len(), grain, &|a, b| {
            fault(site);
            for i in a..b {
                // SAFETY: disjoint ranges of 0..len; T: Send.
                f(unsafe { &mut *base.at(i) })
            }
        })
    } else {
        fault(site);
        items.iter_mut().for_each(f)
    }
}

pub fn for_each_indexed<T, F>(site: Site, items: &mut [T], grain: usize, f: F)
where
    T: Send,
    F: Fn(usize, &mut T) + Sync + Send,
{
    if items.is_empty() {
        return;
    }
    if parallel(site, items.len(), Least::Grains(grain, 2)) {
        let base = Shared(items.as_mut_ptr());
        imp::ranges(items.len(), grain, &|a, b| {
            fault(site);
            for i in a..b {
                // SAFETY: disjoint ranges of 0..len; T: Send.
                f(i, unsafe { &mut *base.at(i) })
            }
        })
    } else {
        fault(site);
        items.iter_mut().enumerate().for_each(|(i, t)| f(i, t))
    }
}

pub fn for_each_chunk_indexed<T, F>(site: Site, items: &mut [T], grain: usize, f: F)
where
    T: Send,
    F: Fn(usize, &mut [T]) + Sync + Send,
{
    if items.is_empty() {
        return;
    }
    if parallel(site, items.len(), Least::Grains(grain, 2)) {
        let base = Shared(items.as_mut_ptr());
        imp::ranges(items.len(), grain, &|a, b| {
            fault(site);
            // SAFETY: disjoint ranges cover 0..items.len().
            let slice = unsafe { std::slice::from_raw_parts_mut(base.at(a), b - a) };
            f(a, slice);
        })
    } else {
        fault(site);
        f(0, items);
    }
}

struct Shared<T>(*mut T);
// SAFETY: Each parallel lane writes exclusively to its own disjoint index range inside `par_map`.
unsafe impl<T: Send> Sync for Shared<T> {}

impl<T> Shared<T> {
    fn at(&self, i: usize) -> *mut T {
        self.0.wrapping_add(i)
    }
}

fn par_map_site<T, R, F>(site: Site, items: &[T], grain: usize, f: F) -> Vec<R>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync + Send,
{
    let n = items.len();
    let mut out: Vec<R> = Vec::with_capacity(n);
    let slots = Shared(out.as_mut_ptr());
    imp::ranges(n, grain, &|a, b| {
        fault(site);
        for (i, t) in items[a..b].iter().enumerate() {
            // SAFETY: slot a + i < n written once across disjoint ranges.
            unsafe { slots.at(a + i).write(f(t)) }
        }
    });
    // SAFETY: all slots 0..n were initialized.
    unsafe { out.set_len(n) };
    out
}

pub fn sort<T>(site: Site, items: &mut [T], grain: usize)
where
    T: Ord + Copy + Send + Sync,
{
    if !parallel(site, items.len(), Least::Grains(grain, 2)) {
        if !items.is_empty() {
            fault(site);
            items.sort_unstable();
        }
        return;
    }
    let n = items.len();
    let threads = imp::state().threads().max(2) as usize;
    let grain = grain.max(1);
    let buckets = (n / grain).clamp(2, 2 * threads);
    let samples = 16 * buckets;
    let mut sample: Vec<T> = (0..samples).map(|k| items[k * n / samples]).collect();
    sample.sort_unstable();
    let splitters: Vec<T> = (1..buckets)
        .map(|k| sample[k * samples / buckets])
        .collect();
    let step = grain.max(n.div_ceil(2 * threads));
    let num_chunks = n.div_ceil(step);
    let shared: &[T] = items;

    // Pass 1: count items per (chunk, bucket) into one flat matrix.
    let mut counts = vec![0usize; num_chunks * buckets];
    let counts_ptr = Shared(counts.as_mut_ptr());
    imp::ranges(num_chunks, 1, &|ca, cb| {
        fault(site);
        for c in ca..cb {
            let a = c * step;
            let b = (a + step).min(n);
            // SAFETY: chunk `c` owns its disjoint row `c * buckets .. (c + 1) * buckets`.
            let row =
                unsafe { std::slice::from_raw_parts_mut(counts_ptr.at(c * buckets), buckets) };
            for t in &shared[a..b] {
                row[splitters.partition_point(|s| s <= t)] += 1;
            }
        }
    });

    // Prefix sum: bucket_starts[b]..bucket_starts[b+1], and per-(chunk, bucket) write offsets.
    let mut bucket_starts = vec![0usize; buckets + 1];
    let mut offsets = vec![0usize; num_chunks * buckets];
    let mut total = 0usize;
    for b in 0..buckets {
        bucket_starts[b] = total;
        for c in 0..num_chunks {
            offsets[c * buckets + b] = total;
            total += counts[c * buckets + b];
        }
    }
    bucket_starts[buckets] = total;
    debug_assert_eq!(total, n);

    // Pass 2: scatter into one flat buffer with disjoint per-(chunk, bucket) cursors.
    let mut scratch: Vec<std::mem::MaybeUninit<T>> = Vec::with_capacity(n);
    // SAFETY: MaybeUninit<T> requires no initialization; every slot 0..n is written once below.
    unsafe { scratch.set_len(n) };
    let scratch_ptr = Shared(scratch.as_mut_ptr());
    let offsets_ref: &[usize] = &offsets;
    imp::ranges(num_chunks, 1, &|ca, cb| {
        fault(site);
        let mut cursor = vec![0usize; buckets];
        for c in ca..cb {
            cursor.copy_from_slice(&offsets_ref[c * buckets..(c + 1) * buckets]);
            let a = c * step;
            let b = (a + step).min(n);
            for t in &shared[a..b] {
                let bk = splitters.partition_point(|s| s <= t);
                let dst = cursor[bk];
                cursor[bk] = dst + 1;
                // SAFETY: each (chunk, bucket) range in scratch is disjoint and within 0..n.
                unsafe { (*scratch_ptr.at(dst)).write(*t) };
            }
        }
    });

    // Pass 3: sort each disjoint bucket slice in place.
    let starts_ref: &[usize] = &bucket_starts;
    let items_ptr = Shared(scratch.as_mut_ptr().cast::<T>());
    imp::ranges(buckets, 1, &|ba, bb| {
        fault(site);
        for b in ba..bb {
            let start = starts_ref[b];
            let len = starts_ref[b + 1] - start;
            if len > 1 {
                // SAFETY: bucket slices are disjoint and initialized in Pass 2.
                let slice = unsafe { std::slice::from_raw_parts_mut(items_ptr.at(start), len) };
                slice.sort_unstable();
            }
        }
    });

    // SAFETY: every element 0..n of scratch was initialized in Pass 2.
    let sorted = unsafe { std::slice::from_raw_parts(scratch.as_ptr().cast::<T>(), n) };
    items.copy_from_slice(sorted);
}

pub fn install<R: Send>(
    site: Site,
    items: usize,
    grain: usize,
    f: impl FnOnce(bool) -> R + Send,
) -> R {
    install_if(site, items, Least::GrainEach(grain), f)
}

pub fn install_from<R: Send>(
    site: Site,
    items: usize,
    from: usize,
    f: impl FnOnce(bool) -> R + Send,
) -> R {
    install_if(site, items, Least::Items(from), f)
}

fn install_if<R: Send>(
    site: Site,
    items: usize,
    from: Least,
    f: impl FnOnce(bool) -> R + Send,
) -> R {
    if parallel(site, items, from) {
        imp::install(move || {
            fault(site);
            f(true)
        })
    } else {
        imp::serial(move || {
            fault(site);
            f(false)
        })
    }
}

pub fn serial<R: Send>(site: Site, f: impl FnOnce() -> R + Send) -> R {
    imp::serial(move || {
        fault(site);
        f()
    })
}

/// Runs `f` with its parallel work on a pool beside the lanes', a quarter
/// of the cores (4 at most): work that takes seconds and that no tick or
/// frame needs yet, so theirs never queues behind it. The caller is the
/// thread that waits for it. Native: the web has one pool.
#[cfg(not(target_arch = "wasm32"))]
pub fn background<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    imp::background(f)
}

pub fn threads() -> u32 {
    if !switched_on() {
        return 1;
    }
    imp::state().threads()
}

#[cfg(all(target_arch = "wasm32", target_feature = "atomics"))]
fn in_lane() -> bool {
    IN_LANE.try_with(|d| d.get() > 0).unwrap_or(false)
}

#[cfg(any(not(target_arch = "wasm32"), target_feature = "atomics"))]
mod one {
    thread_local! {
        static SERIAL: Option<rayon::ThreadPool> = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .use_current_thread()
            .build()
            .ok();
    }

    pub fn serial<R: Send>(f: impl FnOnce() -> R + Send) -> R {
        SERIAL.with(|serial| match serial {
            Some(p) => p.install(f),
            None => f(),
        })
    }
}

#[cfg(any(not(target_arch = "wasm32"), target_feature = "atomics"))]
mod par {
    use rayon::prelude::*;

    /// `body` over `0..len` in `grain`-sized ranges, each run in `ctx` (the
    /// caller's context) on whichever thread of the pool takes it.
    pub fn ranges(
        ctx: &crate::LaneContext,
        len: usize,
        grain: usize,
        body: &(dyn Fn(usize, usize) + Sync),
    ) {
        let grain = grain.max(1);
        (0..len.div_ceil(grain)).into_par_iter().for_each(|c| {
            let start = c * grain;
            let end = (start + grain).min(len);
            crate::with_context(ctx, || super::job(end - start, || body(start, end)))
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use crate::pool_state::PoolState;
    use std::sync::OnceLock;

    static POOL: OnceLock<(Option<rayon::ThreadPool>, PoolState)> = OnceLock::new();

    fn pool_of() -> &'static (Option<rayon::ThreadPool>, PoolState) {
        #[cfg(feature = "frame-bench")]
        if let Some(pool) = crate::bench::render_pool() {
            return pool;
        }
        POOL.get_or_init(|| {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            let threads = match std::env::var("OG_LANES").as_deref().map(str::trim) {
                Ok("off") | Ok("0") | Ok("1") => {
                    return (
                        None,
                        PoolState::Disabled {
                            reason: "off by OG_LANES",
                        },
                    );
                }
                Ok(n) if !n.is_empty() => match n.parse::<usize>() {
                    Ok(n) => n.min(64),
                    Err(_) => {
                        return (
                            None,
                            PoolState::Disabled {
                                reason: "OG_LANES is not off or a number of threads",
                            },
                        );
                    }
                },
                _ => cores.min(8),
            };
            if threads <= 1 {
                return (None, PoolState::Disabled { reason: "one core" });
            }
            match rayon::ThreadPoolBuilder::new()
                .num_threads(threads)
                .thread_name(|i| format!("og-lane-{i}"))
                .build()
            {
                Ok(p) => {
                    let count = p.current_num_threads() as u32;
                    (
                        Some(p),
                        PoolState::Ready {
                            threads: count,
                            pool: "native",
                        },
                    )
                }
                Err(_) => (
                    None,
                    PoolState::Disabled {
                        reason: "the thread pool could not start",
                    },
                ),
            }
        })
    }

    pub fn state() -> PoolState {
        pool_of().1
    }

    pub fn wake_on_panic() {}

    pub use super::one::serial;

    pub fn install<R: Send>(f: impl FnOnce() -> R + Send) -> R {
        match &pool_of().0 {
            Some(p) => {
                let ctx = crate::context::current();
                #[cfg(feature = "frame-bench")]
                return crate::bench::install(p, || crate::with_context(ctx, || super::job(0, f)));
                #[cfg(not(feature = "frame-bench"))]
                p.install(|| crate::with_context(ctx, || super::job(0, f)))
            }
            None => serial(f),
        }
    }

    thread_local! {
        static BACKGROUND: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }

    pub fn background<R: Send>(f: impl FnOnce() -> R + Send) -> R {
        static POOL: OnceLock<Option<rayon::ThreadPool>> = OnceLock::new();
        let pool = POOL.get_or_init(|| {
            let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
            rayon::ThreadPoolBuilder::new()
                .num_threads((cores / 4).clamp(1, 4))
                .thread_name(|i| format!("og-back-{i}"))
                .start_handler(|_| BACKGROUND.with(|b| b.set(true)))
                .build()
                .ok()
        });
        match pool {
            Some(p) => p.install(f),
            None => f(),
        }
    }

    fn pooled<R: Send>(f: impl FnOnce() -> R + Send) -> R {
        // Work begun in the background stays on its pool.
        if BACKGROUND.with(std::cell::Cell::get) {
            return f();
        }
        match &pool_of().0 {
            #[cfg(feature = "frame-bench")]
            Some(p) => crate::bench::install(p, f),
            #[cfg(not(feature = "frame-bench"))]
            Some(p) => p.install(f),
            None => f(),
        }
    }

    pub fn ranges(len: usize, grain: usize, body: &(dyn Fn(usize, usize) + Sync)) {
        let ctx = crate::context::current();
        pooled(|| super::par::ranges(ctx, len, grain, body))
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "atomics"))]
mod imp {
    use crate::mailbox::RelayMailbox;
    use crate::pool_state::{PoolState, PoolStateCell};
    use std::sync::OnceLock;
    use wasm_bindgen::prelude::*;

    static STATE: PoolStateCell = PoolStateCell::new(PoolState::Uninitialized);
    static MAILBOX: OnceLock<RelayMailbox> = OnceLock::new();

    pub use wasm_bindgen_rayon::init_thread_pool;

    /// Called by the engine Worker once `initThreadPool(threads)` resolves.
    /// Transitions [`PoolState`] explicitly (never silently leaving `Uninitialized`
    /// if the engine thread joined a serial pool beforehand).
    #[wasm_bindgen]
    pub fn og_lanes_ready(threads: u32) {
        let already_in_rayon = rayon::current_thread_index().is_some();
        let next = STATE.resolve_ready(threads, "web-workers", already_in_rayon);
        if !next.is_ready() {
            return;
        }
        MAILBOX.get_or_init(|| RelayMailbox::start(rayon::spawn));
        // Bind the engine thread to its one-thread serial pool AFTER the relay
        // has spawned on the Worker pool, so any stray rayon call runs inline.
        super::one::serial(|| ());
    }

    pub fn state() -> PoolState {
        STATE.get()
    }

    /// Runs `f` serially without prematurely binding the engine thread to a
    /// rayon serial pool while `STATE` is still [`PoolState::Uninitialized`].
    pub fn serial<R: Send>(f: impl FnOnce() -> R + Send) -> R {
        if matches!(STATE.get(), PoolState::Uninitialized) {
            return f();
        }
        super::one::serial(f)
    }

    pub fn wake_on_panic() {
        if let Some(mb) = MAILBOX.get() {
            mb.wake_caller();
        }
    }

    fn guarded<R: Send>(f: impl FnOnce() -> R + Send) -> R {
        if super::in_lane() {
            return f();
        }
        let mailbox = MAILBOX
            .get()
            .expect("lanes split only once RelayMailbox is running");
        // SAFETY: WASM builds with panic = "abort", so on Err the thread traps.
        match unsafe { mailbox.dispatch(f, super::panic_report) } {
            Ok(v) => v,
            Err(report) => panic!("{}", report.describe()),
        }
    }

    pub fn ranges(len: usize, grain: usize, body: &(dyn Fn(usize, usize) + Sync)) {
        let ctx = crate::context::current();
        guarded(|| super::par::ranges(ctx, len, grain, body))
    }

    pub fn install<R: Send>(f: impl FnOnce() -> R + Send) -> R {
        let ctx = crate::context::current();
        guarded(|| crate::with_context(ctx, || super::job(0, f)))
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "atomics"))]
pub use imp::{init_thread_pool, og_lanes_ready};

#[cfg(all(target_arch = "wasm32", not(target_feature = "atomics")))]
mod imp {
    use crate::pool_state::PoolState;

    pub fn state() -> PoolState {
        PoolState::Disabled {
            reason: "the single-threaded wasm: the page is not cross-origin isolated or the build has no lanes variant",
        }
    }

    pub fn wake_on_panic() {}

    pub fn ranges(len: usize, _grain: usize, body: &dyn Fn(usize, usize)) {
        body(0, len)
    }

    pub fn install<R>(f: impl FnOnce() -> R) -> R {
        f()
    }

    pub fn serial<R>(f: impl FnOnce() -> R) -> R {
        f()
    }
}
