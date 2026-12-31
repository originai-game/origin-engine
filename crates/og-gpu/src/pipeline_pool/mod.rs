//! Unified asynchronous pipeline compilation pool ([`PipelinePool`]) with
//! explicit [`ShutdownGuard`] lifecycle management.
//!
//! - **Native**: bounded worker thread pool (`min(cores - 1, 6)` by default)
//!   with `Frame` / `Background` / `Held` queues, priority promotion on
//!   [`PipelineTicket::wait`], in-flight descriptor deduplication, and clean
//!   worker thread join via [`ShutdownGuard`].
//! - **Web (`wasm32`)**: bounded `Frame` / `Background` / `Held` priority queue
//!   with in-flight descriptor deduplication, promotion, cancellation, and
//!   asynchronous browser compilation.

pub mod cache;
pub mod desc;
#[cfg(any(target_arch = "wasm32", test))]
pub(crate) mod queue;
pub mod ticket;

#[cfg(not(target_arch = "wasm32"))]
pub use cache::user_cache_dir;
pub use cache::{DiskCache, dir as cache_dir, of as cache_of, set_pipeline_cache_dir};
pub use desc::{
    OwnedComputePipelineDesc, OwnedFragmentState, OwnedRenderPipelineDesc, OwnedVertexBufferLayout,
};
pub use ticket::{CompileState, OnceTicket, PipelineTicket};

#[cfg(not(target_arch = "wasm32"))]
use desc::{ComputePipelineKey, RenderPipelineKey};
#[cfg(not(target_arch = "wasm32"))]
use std::collections::{HashMap, VecDeque};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};
#[cfg(not(target_arch = "wasm32"))]
use std::thread::JoinHandle;
#[cfg(not(target_arch = "wasm32"))]
use ticket::{OnceSlot, TicketSlot};

/// Scheduling priority for a compilation job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Priority {
    /// Needed for the current or upcoming frame; preempts background work.
    Frame,
    /// Speculative pre-compilation held until the second frame submits
    /// ([`PipelinePool::release_background`]).
    Background,
    /// What nothing drawn asks for, held as long: compiled when no
    /// `Background` job is left, and never waited for
    /// ([`Deferred::spare`](crate::deferred::Deferred::spare)).
    Spare,
}

#[cfg(not(target_arch = "wasm32"))]
static WAITED_US: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static SKIPPABLE_US: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static CONFIGURED_WORKERS: AtomicUsize = AtomicUsize::new(0);
#[cfg(not(target_arch = "wasm32"))]
static GLOBAL_STARTED: AtomicU32 = AtomicU32::new(0);
#[cfg(not(target_arch = "wasm32"))]
static GLOBAL_FINISHED: AtomicU32 = AtomicU32::new(0);

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn record_waited_us(us: u64) {
    WAITED_US.fetch_add(us, Ordering::Relaxed);
    if crate::deferred::skippable() {
        SKIPPABLE_US.fetch_add(us, Ordering::Relaxed);
    }
}

/// Microseconds spent waiting on compiles since [`take_waited_us`].
pub(crate) fn waited_us() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    return WAITED_US.load(Ordering::Relaxed);
    #[cfg(target_arch = "wasm32")]
    0
}

/// Microseconds spent waiting on compiles since the previous call: in all,
/// and in passes where a frame that does not wait draws on without.
pub fn take_waited_us() -> (u64, u64) {
    #[cfg(not(target_arch = "wasm32"))]
    return (
        WAITED_US.swap(0, Ordering::Relaxed),
        SKIPPABLE_US.swap(0, Ordering::Relaxed),
    );
    #[cfg(target_arch = "wasm32")]
    (0, 0)
}

/// Overrides the worker thread count used when the global pool starts
/// (`0` = `min(available_parallelism - 1, 12).max(1)`).
pub fn set_compile_workers(workers: usize) {
    #[cfg(not(target_arch = "wasm32"))]
    CONFIGURED_WORKERS.store(workers, Ordering::Relaxed);
    #[cfg(target_arch = "wasm32")]
    let _ = workers;
}

/// `(started, finished)` compile job counts for the global pool.
pub fn global_counts() -> (u32, u32) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let finished = GLOBAL_FINISHED.load(Ordering::Relaxed);
        (
            GLOBAL_STARTED.load(Ordering::Relaxed).max(finished),
            finished,
        )
    }
    #[cfg(target_arch = "wasm32")]
    {
        let stats = web::pipeline_stats();
        (stats.requested, stats.settled)
    }
}

/// Resets per-device pipeline scheduler state after WebGPU device recovery.
#[cfg(target_arch = "wasm32")]
pub fn reset_device_state() {
    web::reset_device_state();
}

/// Count of queued and in-flight `Frame`-priority pipelines (excludes
/// `Background` and `Held` work so startup does not wait on speculative jobs).
pub fn frame_pipelines_pending() -> u32 {
    #[cfg(target_arch = "wasm32")]
    {
        web::frame_pipelines_pending()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        GLOBAL_POOL.get().map_or(0, |(pool, _)| {
            let q = pool.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            q.frame.len() as u32
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
type Job = Box<dyn FnOnce() + Send>;

/// Runs a cleanup closure if a queued `Job` is dropped without executing (e.g.
/// on `ShutdownGuard::shutdown` or `cancel_job`), waking any live waiter.
#[cfg(not(target_arch = "wasm32"))]
struct CancelOnDrop<F: FnOnce()>(Option<F>);

#[cfg(not(target_arch = "wasm32"))]
impl<F: FnOnce()> CancelOnDrop<F> {
    fn new(f: F) -> Self {
        Self(Some(f))
    }

    fn disarm(&mut self) {
        self.0 = None;
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<F: FnOnce()> Drop for CancelOnDrop<F> {
    fn drop(&mut self) {
        if let Some(f) = self.0.take() {
            f();
        }
    }
}

/// Background jobs run at once: they compile while frames are drawn, so they
/// leave cores to the game that a waiting first frame has no use for.
#[cfg(not(target_arch = "wasm32"))]
const MAX_BACKGROUND: usize = 6;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Queues {
    frame: VecDeque<(u64, Job)>,
    background: VecDeque<(u64, Job)>,
    spare: VecDeque<(u64, Job)>,
    held: Vec<(u64, Job)>,
    next_id: u64,
    running: usize,
    running_background: usize,
    background_released: bool,
    shutting_down: bool,
    in_flight_render: HashMap<RenderPipelineKey, (u64, Weak<TicketSlot<wgpu::RenderPipeline>>)>,
    in_flight_compute: HashMap<ComputePipelineKey, (u64, Weak<TicketSlot<wgpu::ComputePipeline>>)>,
}

#[cfg(not(target_arch = "wasm32"))]
impl Queues {
    fn idle(&self) -> bool {
        self.frame.is_empty()
            && self.background.is_empty()
            && self.spare.is_empty()
            && self.held.is_empty()
            && self.running == 0
    }

    /// The next job a frame does not wait for.
    fn next_background(&mut self) -> Option<(u64, Job)> {
        let job = self.background.pop_front();
        match self.background_released {
            true => job.or_else(|| self.spare.pop_front()),
            false => job,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct PoolInner {
    queues: Mutex<Queues>,
    work_cv: Condvar,
    idle_cv: Condvar,
    count_global: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl PoolInner {
    fn ticket_for<P>(self: &Arc<Self>, slot: Arc<TicketSlot<P>>, id: u64) -> PipelineTicket<P> {
        let inner_promote = Arc::clone(self);
        let promote = Arc::new(move |waited: bool| promote_job(&inner_promote, id, waited));
        let inner_cancel = Arc::clone(self);
        let cancel = Arc::new(move || cancel_job(&inner_cancel, id));
        PipelineTicket {
            slot,
            promote: Some(promote),
            cancel: Some(cancel),
            owned: true,
        }
    }

    fn remove_render_dedup(
        &self,
        key: &RenderPipelineKey,
        slot: &Weak<TicketSlot<wgpu::RenderPipeline>>,
    ) {
        let mut q = self.queues.lock().unwrap_or_else(|e| e.into_inner());
        if q.in_flight_render
            .get(key)
            .is_some_and(|(_, existing)| Weak::ptr_eq(existing, slot))
        {
            q.in_flight_render.remove(key);
        }
    }

    fn remove_compute_dedup(
        &self,
        key: &ComputePipelineKey,
        slot: &Weak<TicketSlot<wgpu::ComputePipeline>>,
    ) {
        let mut q = self.queues.lock().unwrap_or_else(|e| e.into_inner());
        if q.in_flight_compute
            .get(key)
            .is_some_and(|(_, existing)| Weak::ptr_eq(existing, slot))
        {
            q.in_flight_compute.remove(key);
        }
    }
}

/// RAII guard that shuts down a [`PipelinePool`]'s worker threads cleanly on
/// drop: cancels unstarted jobs, wakes idle workers, and joins every thread.
#[cfg(not(target_arch = "wasm32"))]
pub struct ShutdownGuard {
    inner: Arc<PoolInner>,
    handles: Mutex<Vec<JoinHandle<()>>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl ShutdownGuard {
    /// Joins every worker thread immediately (idempotent on subsequent Drop).
    pub fn shutdown(&self) {
        self.cancel();
        let handles = {
            let mut h = self.handles.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *h)
        };
        for handle in handles {
            let _ = handle.join();
        }
    }

    /// Cancels what has not begun and waits up to `limit` for what has, which
    /// nothing stops. False when some of it still runs: its device and the
    /// pool are then to be left as they are until the process ends.
    fn shutdown_within(&self, limit: std::time::Duration) -> bool {
        self.cancel();
        let q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
        let (q, _) = (self.inner.idle_cv)
            .wait_timeout_while(q, limit, |q| q.running > 0)
            .unwrap_or_else(|e| e.into_inner());
        let idle = q.running == 0;
        drop(q);
        if idle {
            self.shutdown();
        }
        idle
    }

    /// No job begins any more.
    fn cancel(&self) {
        let dropped_jobs: Vec<(u64, Job)> = {
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            q.shutting_down = true;
            q.in_flight_render.clear();
            q.in_flight_compute.clear();
            let mut cancelled = Vec::new();
            cancelled.extend(q.frame.drain(..));
            cancelled.extend(q.background.drain(..));
            cancelled.extend(q.spare.drain(..));
            cancelled.append(&mut q.held);
            self.inner.work_cv.notify_all();
            cancelled
        };
        if self.inner.count_global && !dropped_jobs.is_empty() {
            GLOBAL_FINISHED.fetch_add(dropped_jobs.len() as u32, Ordering::Relaxed);
        }
        // Dropping outside lock fires each job's `CancelOnDrop` guard, waking
        // any live waiter instead of hanging forever.
        drop(dropped_jobs);
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for ShutdownGuard {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// No-op shutdown guard on `wasm32` (no worker threads to join).
#[cfg(target_arch = "wasm32")]
pub struct ShutdownGuard;

#[cfg(target_arch = "wasm32")]
impl ShutdownGuard {
    pub fn shutdown(&self) {}
}

/// Bounded asynchronous pipeline compilation pool.
#[derive(Clone)]
pub struct PipelinePool {
    #[cfg(not(target_arch = "wasm32"))]
    inner: Arc<PoolInner>,
}

impl PipelinePool {
    /// Creates an isolated pool with `workers` background threads and returns
    /// `(pool, shutdown_guard)`. Dropping `ShutdownGuard` joins every thread.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new(workers: usize) -> (Self, ShutdownGuard) {
        Self::new_inner(workers, false)
    }

    #[cfg(target_arch = "wasm32")]
    pub fn new(_workers: usize) -> (Self, ShutdownGuard) {
        (Self {}, ShutdownGuard)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn new_inner(workers: usize, count_global: bool) -> (Self, ShutdownGuard) {
        let count = if workers == 0 {
            std::thread::available_parallelism()
                .map_or(2, |n| n.get().saturating_sub(1).clamp(1, 12))
        } else {
            workers.max(1)
        };
        let inner = Arc::new(PoolInner {
            queues: Mutex::new(Queues::default()),
            work_cv: Condvar::new(),
            idle_cv: Condvar::new(),
            count_global,
        });
        let mut handles = Vec::with_capacity(count);
        for i in 0..count {
            let pool = Arc::clone(&inner);
            let h = std::thread::Builder::new()
                .name(format!("og-render compile {i}"))
                .spawn(move || worker_loop(pool))
                .expect("spawn pipeline compile worker");
            handles.push(h);
        }
        (
            Self {
                inner: Arc::clone(&inner),
            },
            ShutdownGuard {
                inner,
                handles: Mutex::new(handles),
            },
        )
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn enqueue_with_id(&self, q: &mut Queues, priority: Priority, id: u64, job: Job) {
        match priority {
            Priority::Frame => {
                q.frame.push_back((id, job));
                self.inner.work_cv.notify_one();
            }
            Priority::Background => {
                if q.background_released {
                    q.background.push_back((id, job));
                    self.inner.work_cv.notify_one();
                } else {
                    q.held.push((id, job));
                }
            }
            Priority::Spare => {
                q.spare.push_back((id, job));
                self.inner.work_cv.notify_one();
            }
        }
    }

    /// Submits a generic compilation closure to the pool (returns a cloneable
    /// [`PipelineTicket`] supporting deduplicated concurrent `wait()`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn submit_fn<T: Send + Sync + 'static>(
        &self,
        priority: Priority,
        make: impl FnOnce() -> T + Send + 'static,
    ) -> PipelineTicket<T> {
        let slot = TicketSlot::new(CompileState::Queued);
        let slot_run = Arc::clone(&slot);
        let slot_cancel = Arc::clone(&slot);
        let count_global = self.inner.count_global;
        if count_global {
            GLOBAL_STARTED.fetch_add(1, Ordering::Relaxed);
        }
        let mut on_drop = CancelOnDrop::new(move || {
            slot_cancel.resolve_cancelled("pipeline job cancelled");
        });
        let job: Job = Box::new(move || {
            slot_run.mark_compiling();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make));
            slot_run.resolve(result);
            on_drop.disarm();
            if count_global {
                GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
            }
        });
        let id = {
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            if q.shutting_down {
                drop(q);
                job();
                return PipelineTicket {
                    slot,
                    promote: None,
                    cancel: None,
                    owned: false,
                };
            }
            let id = q.next_id;
            q.next_id += 1;
            self.enqueue_with_id(&mut q, priority, id, job);
            id
        };
        self.inner.ticket_for(slot, id)
    }

    /// Submits a move-once compilation closure for any `T: Send + 'static`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn submit_once<T: Send + 'static>(
        &self,
        priority: Priority,
        make: impl FnOnce() -> T + Send + 'static,
    ) -> OnceTicket<T> {
        let slot = OnceSlot::new();
        let slot_run = Arc::clone(&slot);
        let slot_cancel = Arc::clone(&slot);
        let count_global = self.inner.count_global;
        if count_global {
            GLOBAL_STARTED.fetch_add(1, Ordering::Relaxed);
        }
        let mut on_drop = CancelOnDrop::new(move || {
            slot_cancel.resolve_cancelled("pipeline job cancelled");
        });
        let job: Job = Box::new(move || {
            slot_run.mark_compiling();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make));
            slot_run.resolve(result);
            on_drop.disarm();
            if count_global {
                GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
            }
        });
        let id = {
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            if q.shutting_down {
                drop(q);
                job();
                return OnceTicket::new(slot, None, None);
            }
            let id = q.next_id;
            q.next_id += 1;
            self.enqueue_with_id(&mut q, priority, id, job);
            id
        };
        let inner_promote = Arc::clone(&self.inner);
        let promote = Arc::new(move |waited: bool| promote_job(&inner_promote, id, waited));
        let inner_cancel = Arc::clone(&self.inner);
        let cancel = Arc::new(move || cancel_job(&inner_cancel, id));
        OnceTicket::new(slot, Some(promote), Some(cancel))
    }

    /// Submits an [`OwnedRenderPipelineDesc`] for direct async compilation with
    /// in-flight content deduplication.
    pub fn submit_render(
        &self,
        device: &wgpu::Device,
        desc: OwnedRenderPipelineDesc,
        priority: Priority,
    ) -> PipelineTicket<wgpu::RenderPipeline> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let key = RenderPipelineKey {
                device: device.clone(),
                desc,
            };
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            if !q.shutting_down
                && let Some(&(existing_id, ref weak)) = q.in_flight_render.get(&key)
                && let Some(existing_slot) = weak.upgrade()
                && existing_slot.try_acquire_owner()
            {
                let ticket = self.inner.ticket_for(existing_slot, existing_id);
                drop(q);
                if priority == Priority::Frame {
                    promote_job(&self.inner, existing_id, false);
                }
                return ticket;
            }
            let slot = TicketSlot::new(CompileState::Queued);
            let weak = Arc::downgrade(&slot);
            if q.shutting_down {
                drop(q);
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    key.desc.compile_sync(&key.device)
                }));
                slot.resolve(result);
                return PipelineTicket {
                    slot,
                    promote: None,
                    cancel: None,
                    owned: false,
                };
            }
            let id = q.next_id;
            q.next_id += 1;
            q.in_flight_render.insert(key.clone(), (id, weak.clone()));
            let count_global = self.inner.count_global;
            if count_global {
                GLOBAL_STARTED.fetch_add(1, Ordering::Relaxed);
            }
            let pool_drop = Arc::clone(&self.inner);
            let key_drop = key.clone();
            let weak_drop = weak.clone();
            let slot_cancel = Arc::clone(&slot);
            let mut on_drop = CancelOnDrop::new(move || {
                pool_drop.remove_render_dedup(&key_drop, &weak_drop);
                slot_cancel.resolve_cancelled("pipeline job cancelled");
            });
            let pool_run = Arc::clone(&self.inner);
            let slot_run = Arc::clone(&slot);
            let job: Job = Box::new(move || {
                slot_run.mark_compiling();
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    key.desc.compile_sync(&key.device)
                }));
                pool_run.remove_render_dedup(&key, &weak);
                slot_run.resolve(result);
                on_drop.disarm();
                if count_global {
                    GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
                }
            });
            self.enqueue_with_id(&mut q, priority, id, job);
            drop(q);
            self.inner.ticket_for(slot, id)
        }
        #[cfg(target_arch = "wasm32")]
        {
            web::submit_render(device, desc, priority)
        }
    }

    /// Submits an [`OwnedComputePipelineDesc`] for direct async compilation
    /// with in-flight content deduplication.
    pub fn submit_compute(
        &self,
        device: &wgpu::Device,
        desc: OwnedComputePipelineDesc,
        priority: Priority,
    ) -> PipelineTicket<wgpu::ComputePipeline> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let key = ComputePipelineKey {
                device: device.clone(),
                desc,
            };
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            if !q.shutting_down
                && let Some(&(existing_id, ref weak)) = q.in_flight_compute.get(&key)
                && let Some(existing_slot) = weak.upgrade()
                && existing_slot.try_acquire_owner()
            {
                let ticket = self.inner.ticket_for(existing_slot, existing_id);
                drop(q);
                if priority == Priority::Frame {
                    promote_job(&self.inner, existing_id, false);
                }
                return ticket;
            }
            let slot = TicketSlot::new(CompileState::Queued);
            let weak = Arc::downgrade(&slot);
            if q.shutting_down {
                drop(q);
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    key.desc.compile_sync(&key.device)
                }));
                slot.resolve(result);
                return PipelineTicket {
                    slot,
                    promote: None,
                    cancel: None,
                    owned: false,
                };
            }
            let id = q.next_id;
            q.next_id += 1;
            q.in_flight_compute.insert(key.clone(), (id, weak.clone()));
            let count_global = self.inner.count_global;
            if count_global {
                GLOBAL_STARTED.fetch_add(1, Ordering::Relaxed);
            }
            let pool_drop = Arc::clone(&self.inner);
            let key_drop = key.clone();
            let weak_drop = weak.clone();
            let slot_cancel = Arc::clone(&slot);
            let mut on_drop = CancelOnDrop::new(move || {
                pool_drop.remove_compute_dedup(&key_drop, &weak_drop);
                slot_cancel.resolve_cancelled("pipeline job cancelled");
            });
            let pool_run = Arc::clone(&self.inner);
            let slot_run = Arc::clone(&slot);
            let job: Job = Box::new(move || {
                slot_run.mark_compiling();
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    key.desc.compile_sync(&key.device)
                }));
                pool_run.remove_compute_dedup(&key, &weak);
                slot_run.resolve(result);
                on_drop.disarm();
                if count_global {
                    GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
                }
            });
            self.enqueue_with_id(&mut q, priority, id, job);
            drop(q);
            self.inner.ticket_for(slot, id)
        }
        #[cfg(target_arch = "wasm32")]
        {
            web::submit_compute(device, desc, priority)
        }
    }

    /// Runs `make()` off-thread to keep lazy WGSL parsing off the render
    /// thread, then deduplicates against in-flight render compiles without
    /// blocking the worker thread.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn submit_render_lazy(
        &self,
        device: &wgpu::Device,
        priority: Priority,
        make: impl FnOnce() -> OwnedRenderPipelineDesc + Send + 'static,
    ) -> PipelineTicket<wgpu::RenderPipeline> {
        let slot = TicketSlot::new(CompileState::Queued);
        let slot_run = Arc::clone(&slot);
        let slot_cancel = Arc::clone(&slot);
        let pool_run = Arc::clone(&self.inner);
        let device = device.clone();
        let count_global = self.inner.count_global;
        if count_global {
            GLOBAL_STARTED.fetch_add(1, Ordering::Relaxed);
        }
        let mut on_drop = CancelOnDrop::new(move || {
            slot_cancel.resolve_cancelled("pipeline job cancelled");
        });
        let id = {
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            let id = q.next_id;
            q.next_id += 1;
            let job: Job = Box::new(move || {
                slot_run.mark_compiling();
                let desc = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(make)) {
                    Ok(d) => d,
                    Err(p) => {
                        slot_run.resolve(Err(p));
                        on_drop.disarm();
                        if count_global {
                            GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
                        }
                        return;
                    }
                };
                let key = RenderPipelineKey { device, desc };
                let weak = Arc::downgrade(&slot_run);
                let existing = {
                    let mut q = pool_run.queues.lock().unwrap_or_else(|e| e.into_inner());
                    if !q.shutting_down
                        && let Some(&(existing_id, ref eweak)) = q.in_flight_render.get(&key)
                        && let Some(existing_slot) = eweak.upgrade()
                        && existing_slot.try_acquire_owner()
                    {
                        Some((existing_id, pool_run.ticket_for(existing_slot, existing_id)))
                    } else {
                        if !q.shutting_down {
                            q.in_flight_render.insert(key.clone(), (id, weak.clone()));
                        }
                        None
                    }
                };
                if let Some((existing_id, upstream)) = existing {
                    if priority == Priority::Frame {
                        promote_job(&pool_run, existing_id, false);
                    }
                    TicketSlot::attach_upstream(&slot_run, upstream);
                    on_drop.disarm();
                    if count_global {
                        GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
                    }
                    return;
                }
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    key.desc.compile_sync(&key.device)
                }));
                pool_run.remove_render_dedup(&key, &weak);
                slot_run.resolve(result);
                on_drop.disarm();
                if count_global {
                    GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
                }
            });
            if q.shutting_down {
                drop(q);
                job();
                return PipelineTicket {
                    slot,
                    promote: None,
                    cancel: None,
                    owned: false,
                };
            }
            self.enqueue_with_id(&mut q, priority, id, job);
            id
        };
        self.inner.ticket_for(slot, id)
    }

    /// Runs `make()` off-thread to keep lazy WGSL parsing off the render
    /// thread, then deduplicates against in-flight compute compiles without
    /// blocking the worker thread.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn submit_compute_lazy(
        &self,
        device: &wgpu::Device,
        priority: Priority,
        make: impl FnOnce() -> OwnedComputePipelineDesc + Send + 'static,
    ) -> PipelineTicket<wgpu::ComputePipeline> {
        let slot = TicketSlot::new(CompileState::Queued);
        let slot_run = Arc::clone(&slot);
        let slot_cancel = Arc::clone(&slot);
        let pool_run = Arc::clone(&self.inner);
        let device = device.clone();
        let count_global = self.inner.count_global;
        if count_global {
            GLOBAL_STARTED.fetch_add(1, Ordering::Relaxed);
        }
        let mut on_drop = CancelOnDrop::new(move || {
            slot_cancel.resolve_cancelled("pipeline job cancelled");
        });
        let id = {
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            let id = q.next_id;
            q.next_id += 1;
            let job: Job = Box::new(move || {
                slot_run.mark_compiling();
                let desc = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(make)) {
                    Ok(d) => d,
                    Err(p) => {
                        slot_run.resolve(Err(p));
                        on_drop.disarm();
                        if count_global {
                            GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
                        }
                        return;
                    }
                };
                let key = ComputePipelineKey { device, desc };
                let weak = Arc::downgrade(&slot_run);
                let existing = {
                    let mut q = pool_run.queues.lock().unwrap_or_else(|e| e.into_inner());
                    if !q.shutting_down
                        && let Some(&(existing_id, ref eweak)) = q.in_flight_compute.get(&key)
                        && let Some(existing_slot) = eweak.upgrade()
                        && existing_slot.try_acquire_owner()
                    {
                        Some((existing_id, pool_run.ticket_for(existing_slot, existing_id)))
                    } else {
                        if !q.shutting_down {
                            q.in_flight_compute.insert(key.clone(), (id, weak.clone()));
                        }
                        None
                    }
                };
                if let Some((existing_id, upstream)) = existing {
                    if priority == Priority::Frame {
                        promote_job(&pool_run, existing_id, false);
                    }
                    TicketSlot::attach_upstream(&slot_run, upstream);
                    on_drop.disarm();
                    if count_global {
                        GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
                    }
                    return;
                }
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    key.desc.compile_sync(&key.device)
                }));
                pool_run.remove_compute_dedup(&key, &weak);
                slot_run.resolve(result);
                on_drop.disarm();
                if count_global {
                    GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
                }
            });
            if q.shutting_down {
                drop(q);
                job();
                return PipelineTicket {
                    slot,
                    promote: None,
                    cancel: None,
                    owned: false,
                };
            }
            self.enqueue_with_id(&mut q, priority, id, job);
            id
        };
        self.inner.ticket_for(slot, id)
    }

    /// Releases held `Priority::Background` jobs into the background queue,
    /// and the `Priority::Spare` ones behind them.
    pub fn release_background(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            let first = !std::mem::replace(&mut q.background_released, true);
            if q.held.is_empty() && !(first && !q.spare.is_empty()) {
                return;
            }
            let held = std::mem::take(&mut q.held);
            q.background.extend(held);
            self.inner.work_cv.notify_all();
        }
        #[cfg(target_arch = "wasm32")]
        {
            web::release_background();
        }
    }

    /// Blocks until every queued and running job in this pool completes
    /// (on `wasm32`, releases held background jobs without blocking the event loop).
    pub fn settle(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.release_background();
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            while !q.idle() {
                q = self
                    .inner
                    .idle_cv
                    .wait(q)
                    .unwrap_or_else(|e| e.into_inner());
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            web::release_background();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn worker_loop(pool: Arc<PoolInner>) {
    loop {
        let (job, background) = {
            let mut q = pool.queues.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some((_, job)) = q.frame.pop_front() {
                    q.running += 1;
                    break (job, 0);
                }
                if q.running_background < MAX_BACKGROUND
                    && let Some((_, job)) = q.next_background()
                {
                    q.running += 1;
                    q.running_background += 1;
                    break (job, 1);
                }
                if q.shutting_down {
                    return;
                }
                q = pool.work_cv.wait(q).unwrap_or_else(|e| e.into_inner());
            }
        };
        job();
        let mut q = pool.queues.lock().unwrap_or_else(|e| e.into_inner());
        q.running -= 1;
        q.running_background -= background;
        if q.running == 0 && q.idle() {
            pool.idle_cv.notify_all();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn promote_job(pool: &PoolInner, id: u64, waited: bool) {
    let mut q = pool.queues.lock().unwrap_or_else(|e| e.into_inner());
    let job = if let Some(i) = q.held.iter().position(|(j, _)| *j == id) {
        Some(q.held.remove(i).1)
    } else if let Some(i) = q.background.iter().position(|(j, _)| *j == id) {
        q.background.remove(i).map(|(_, job)| job)
    } else if let Some(i) = q.spare.iter().position(|(j, _)| *j == id) {
        q.spare.remove(i).map(|(_, job)| job)
    } else if waited {
        q.frame
            .iter()
            .position(|(j, _)| *j == id)
            .and_then(|i| q.frame.remove(i))
            .map(|(_, job)| job)
    } else {
        None
    };
    if let Some(job) = job {
        q.frame.push_front((id, job));
        pool.work_cv.notify_one();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn cancel_job(pool: &PoolInner, id: u64) -> bool {
    let job = {
        let mut q = pool.queues.lock().unwrap_or_else(|e| e.into_inner());
        let removed = if let Some(i) = q.held.iter().position(|(j, _)| *j == id) {
            Some(q.held.remove(i).1)
        } else if let Some(i) = q.background.iter().position(|(j, _)| *j == id) {
            q.background.remove(i).map(|(_, job)| job)
        } else if let Some(i) = q.spare.iter().position(|(j, _)| *j == id) {
            q.spare.remove(i).map(|(_, job)| job)
        } else {
            q.frame
                .iter()
                .position(|(j, _)| *j == id)
                .and_then(|i| q.frame.remove(i))
                .map(|(_, job)| job)
        };
        if removed.is_some() {
            if pool.count_global {
                GLOBAL_FINISHED.fetch_add(1, Ordering::Relaxed);
            }
            if q.idle() {
                pool.idle_cv.notify_all();
            }
        }
        removed
    };
    let cancelled = job.is_some();
    drop(job);
    cancelled
}

#[cfg(not(target_arch = "wasm32"))]
static GLOBAL_POOL: OnceLock<(PipelinePool, ShutdownGuard)> = OnceLock::new();

/// Process-wide compilation pool shared by `og-render` and `og-ui-paint`.
pub fn global_pool() -> &'static PipelinePool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        &GLOBAL_POOL
            .get_or_init(|| {
                let workers = CONFIGURED_WORKERS.load(Ordering::Relaxed);
                PipelinePool::new_inner(workers, true)
            })
            .0
    }
    #[cfg(target_arch = "wasm32")]
    {
        static WEB_POOL: PipelinePool = PipelinePool {};
        &WEB_POOL
    }
}

/// Ends [`global_pool`] as a host closes ([`ShutdownGuard::shutdown_within`]).
#[cfg(not(target_arch = "wasm32"))]
pub fn shutdown_global_pool(limit: std::time::Duration) -> bool {
    (GLOBAL_POOL.get()).is_none_or(|(_, guard)| guard.shutdown_within(limit))
}

/// Web direct-async pipeline compilation with bounded priority scheduling and
/// in-flight descriptor deduplication.
#[cfg(target_arch = "wasm32")]
pub mod web;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
