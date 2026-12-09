//! Instance-scoped [`LaneContext`] isolating per-engine site counters,
//! tracing buffers, panic reports, injected faults, and [`PoolState`].
//!
//! Top-level `og_lanes::*` functions operate on the active TLS context (falling
//! back to a shared default context), while multi-engine callers and parallel
//! tests can run inside [`with_context`] with zero cross-instance static leakage.

use crate::pool_state::{PoolState, PoolStateCell};
use crate::{Job, PanicReport, Site, SiteCount, Trace};
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Condvar, LazyLock, Mutex};

/// Maximum timed trace jobs buffered between [`LaneContext::take_trace`] calls.
pub(crate) const MAX_JOBS: usize = 1 << 20;

/// Self-contained per-engine lanes telemetry, panic, and pool-state context.
pub struct LaneContext {
    pub(crate) calls: [AtomicU64; Site::COUNT],
    pub(crate) items: [AtomicU64; Site::COUNT],
    pub(crate) site: AtomicUsize,
    pub(crate) panicked: AtomicBool,
    pub(crate) panic: Mutex<Option<PanicReport>>,
    pub(crate) fault: AtomicUsize,
    pub(crate) tracing: AtomicBool,
    pub(crate) jobs: Mutex<Vec<Job>>,
    pub(crate) dropped: AtomicU64,
    pub(crate) gate: Mutex<()>,
    pub(crate) bell: Condvar,
    pub(crate) pool_state: PoolStateCell,
}

impl Default for LaneContext {
    fn default() -> Self {
        Self::new()
    }
}

impl LaneContext {
    /// Creates an isolated [`LaneContext`] with zeroed counters and `PoolState::Uninitialized`.
    pub const fn new() -> Self {
        Self {
            calls: [const { AtomicU64::new(0) }; Site::COUNT],
            items: [const { AtomicU64::new(0) }; Site::COUNT],
            site: AtomicUsize::new(0),
            panicked: AtomicBool::new(false),
            panic: Mutex::new(None),
            fault: AtomicUsize::new(0),
            tracing: AtomicBool::new(false),
            jobs: Mutex::new(Vec::new()),
            dropped: AtomicU64::new(0),
            gate: Mutex::new(()),
            bell: Condvar::new(),
            pool_state: PoolStateCell::new(PoolState::Uninitialized),
        }
    }

    pub fn count(&self, site: Site, items: usize) {
        self.calls[site as usize].fetch_add(1, Ordering::Relaxed);
        self.items[site as usize].fetch_add(items as u64, Ordering::Relaxed);
    }

    pub fn site_counts(&self) -> [SiteCount; Site::COUNT] {
        Site::ALL.map(|s| SiteCount {
            calls: self.calls[s as usize].load(Ordering::Relaxed),
            items: self.items[s as usize].load(Ordering::Relaxed),
        })
    }

    pub fn set_active_site(&self, site: Site) {
        self.site.store(site as usize + 1, Ordering::Relaxed);
    }

    pub fn active_site(&self) -> Option<Site> {
        self.site
            .load(Ordering::Relaxed)
            .checked_sub(1)
            .and_then(Site::from_index)
    }

    pub fn inject_fault(&self, site: Site) {
        self.fault.store(site as usize + 1, Ordering::Relaxed);
    }

    #[inline]
    pub fn check_fault(&self, site: Site) {
        let armed = site as usize + 1;
        if self.fault.load(Ordering::Relaxed) == armed
            && self
                .fault
                .compare_exchange(armed, 0, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
        {
            panic!(
                "a fault injected at the {} site (og_lanes::inject_fault)",
                site.name()
            );
        }
    }

    pub fn record_panic(&self, message: &str, location: &str, tick: u64, in_lane: bool) {
        let lane = in_lane.then(|| self.active_site()).flatten();
        if let Ok(mut slot) = self.panic.lock()
            && slot.is_none()
        {
            *slot = Some(PanicReport {
                message: message.to_string(),
                location: location.replace('\\', "/"),
                tick,
                lane,
            });
        }
        self.panicked.store(true, Ordering::Release);
        self.wake();
    }

    pub fn panic_report(&self) -> Option<PanicReport> {
        if !self.panicked.load(Ordering::Acquire) {
            return None;
        }
        self.panic.lock().ok().and_then(|p| p.clone())
    }

    pub fn clear_panic(&self) {
        if let Ok(mut p) = self.panic.lock() {
            *p = None;
        }
        self.panicked.store(false, Ordering::Release);
    }

    pub fn wake(&self) {
        let _held = self.gate.lock().unwrap_or_else(|e| e.into_inner());
        self.bell.notify_all();
    }

    pub fn set_trace(&self, on: bool) {
        self.tracing.store(on, Ordering::Relaxed);
        if !on {
            self.jobs.lock().unwrap_or_else(|e| e.into_inner()).clear();
            self.dropped.store(0, Ordering::Relaxed);
        }
    }

    pub fn push_job(&self, job: Job) {
        let mut jobs = self.jobs.lock().unwrap_or_else(|e| e.into_inner());
        if jobs.len() < MAX_JOBS {
            jobs.push(job);
        } else {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }

    pub fn take_trace(&self, now: f64) -> Trace {
        let jobs = std::mem::take(&mut *self.jobs.lock().unwrap_or_else(|e| e.into_inner()));
        Trace {
            now,
            jobs,
            dropped: self.dropped.swap(0, Ordering::Relaxed),
        }
    }

    pub fn pool_state(&self) -> PoolState {
        self.pool_state.get()
    }
}

static DEFAULT_CONTEXT: LazyLock<LaneContext> = LazyLock::new(LaneContext::new);

thread_local! {
    /// Active instance-scoped [`LaneContext`] pointer on this thread (null = default).
    static CURRENT_CTX: Cell<*const LaneContext> = const { Cell::new(std::ptr::null()) };
}

/// Returns the active [`LaneContext`] for this thread (or the default context).
#[inline]
pub fn current() -> &'static LaneContext {
    let ptr = CURRENT_CTX.try_with(Cell::get).unwrap_or(std::ptr::null());
    if ptr.is_null() {
        &DEFAULT_CONTEXT
    } else {
        // SAFETY: `with_context` keeps `ctx` alive for the entire dynamic scope
        // and restores the previous pointer via RAII `Drop`.
        unsafe { &*ptr }
    }
}

/// The context of a thread bound to none: the process's.
pub(crate) fn unbound() -> &'static LaneContext {
    &DEFAULT_CONTEXT
}

/// Runs `f` with `ctx` bound as the active [`LaneContext`] on the calling thread,
/// isolating counters, traces, panics, and faults from other engine instances.
pub fn with_context<R>(ctx: &LaneContext, f: impl FnOnce() -> R) -> R {
    struct Restore(*const LaneContext);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = CURRENT_CTX.try_with(|c| c.set(self.0));
        }
    }
    let prev = CURRENT_CTX
        .try_with(|c| {
            let old = c.get();
            c.set(ctx as *const LaneContext);
            old
        })
        .unwrap_or(std::ptr::null());
    let _guard = Restore(prev);
    f()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_scoped_contexts_do_not_bleed_stats_or_panics() {
        let a = LaneContext::new();
        let b = LaneContext::new();

        with_context(&a, || {
            current().count(Site::Physics, 120);
            current().set_active_site(Site::Physics);
            current().record_panic("boom-a", "a.rs:1:1", 10, true);
        });
        with_context(&b, || {
            current().count(Site::Anim, 32);
        });

        assert_eq!(a.site_counts()[Site::Physics as usize].items, 120);
        assert_eq!(a.site_counts()[Site::Anim as usize].items, 0);
        assert_eq!(a.panic_report().unwrap().message, "boom-a");

        assert_eq!(b.site_counts()[Site::Physics as usize].items, 0);
        assert_eq!(b.site_counts()[Site::Anim as usize].items, 32);
        assert!(b.panic_report().is_none());
    }

    #[test]
    fn parallel_map_and_sort_match_serial_and_respect_context() {
        let ctx = LaneContext::new();
        let input: Vec<u32> = (0..512u32).map(|i| i.wrapping_mul(2654435761)).collect();
        let serial_map = crate::with_enabled(false, || {
            crate::map(Site::Extract, &input, 16, |x| x.rotate_left(7) ^ 0x55aa)
        });
        let parallel_map = with_context(&ctx, || {
            crate::map(Site::Extract, &input, 16, |x| x.rotate_left(7) ^ 0x55aa)
        });
        assert_eq!(serial_map, parallel_map);

        let mut serial_sorted = input.clone();
        crate::with_enabled(false, || crate::sort(Site::Cull, &mut serial_sorted, 16));
        let mut parallel_sorted = input;
        with_context(&ctx, || {
            crate::sort(Site::Cull, &mut parallel_sorted, 16);
        });
        assert_eq!(serial_sorted, parallel_sorted);
        assert_eq!(ctx.pool_state(), PoolState::Uninitialized);
    }

    /// Ways this could fail: a thread of the pool running a call's items in
    /// the process's context, so the caller's fault never fires there and a
    /// panic there is recorded where the caller never looks.
    #[test]
    fn the_pool_runs_a_call_in_the_callers_context() {
        let ctx = LaneContext::new();
        let mut here = vec![false; 4096];
        with_context(&ctx, || {
            crate::for_each_mut(Site::Extract, &mut here, 16, |h| {
                *h = std::ptr::eq(current(), &ctx)
            });
        });
        assert!(here.iter().all(|&h| h));
        assert!(std::ptr::eq(current(), unbound()));
    }
}
