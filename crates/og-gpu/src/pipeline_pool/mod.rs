//! Unified asynchronous pipeline compilation pool ([`PipelinePool`]) with
//! explicit [`ShutdownGuard`] lifecycle management.
//!
//! - **Native**: bounded worker thread pool (`min(cores - 1, 4)` by default)
//!   with `Frame` / `Background` / `Held` queues, priority promotion on
//!   [`PipelineTicket::wait`], zero duplicate compiles, and clean worker thread
//!   join via [`ShutdownGuard`] (no `Box::leak` or double `atexit`).
//! - **Web (`wasm32`)**: submits [`OwnedRenderPipelineDesc`] and
//!   [`OwnedComputePipelineDesc`] directly once to `createRenderPipelineAsync`
//!   / `createComputePipelineAsync` with zero `StandIns` dummy pipelines and
//!   zero double-closure execution.

pub mod cache;
pub mod desc;
pub mod ticket;

pub use cache::{DiskCache, dir as cache_dir, of as cache_of, set_pipeline_cache_dir};
pub use desc::{
    OwnedComputePipelineDesc, OwnedFragmentState, OwnedRenderPipelineDesc, OwnedVertexBufferLayout,
};
pub use ticket::{CompileState, OnceTicket, PipelineTicket};

#[cfg(not(target_arch = "wasm32"))]
use std::collections::VecDeque;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Condvar, Mutex, OnceLock};
#[cfg(not(target_arch = "wasm32"))]
use std::thread::JoinHandle;
use ticket::{OnceSlot, TicketSlot};

/// Scheduling priority for a compilation job.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Priority {
    /// Needed for the current or upcoming frame; preempts background work.
    Frame,
    /// Speculative pre-compilation held until the second frame submits
    /// ([`PipelinePool::release_background`]).
    Background,
}

#[cfg(not(target_arch = "wasm32"))]
static WAITED_US: AtomicU64 = AtomicU64::new(0);
#[cfg(not(target_arch = "wasm32"))]
static CONFIGURED_WORKERS: AtomicUsize = AtomicUsize::new(0);
#[cfg(not(target_arch = "wasm32"))]
static GLOBAL_STARTED: AtomicU32 = AtomicU32::new(0);
#[cfg(not(target_arch = "wasm32"))]
static GLOBAL_FINISHED: AtomicU32 = AtomicU32::new(0);

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn record_waited_us(us: u64) {
    WAITED_US.fetch_add(us, Ordering::Relaxed);
}

/// Microseconds spent waiting on worker compiles since the previous call.
pub fn take_waited_us() -> u64 {
    #[cfg(not(target_arch = "wasm32"))]
    return WAITED_US.swap(0, Ordering::Relaxed);
    #[cfg(target_arch = "wasm32")]
    0
}

/// Overrides the worker thread count used when the global pool starts
/// (`0` = `min(available_parallelism - 1, 4).max(1)`).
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

#[cfg(not(target_arch = "wasm32"))]
type Job = Box<dyn FnOnce() + Send>;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Default)]
struct Queues {
    frame: VecDeque<(u64, Job)>,
    background: VecDeque<(u64, Job)>,
    held: Vec<(u64, Job)>,
    next_id: u64,
    running: usize,
    shutting_down: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl Queues {
    fn idle(&self) -> bool {
        self.frame.is_empty()
            && self.background.is_empty()
            && self.held.is_empty()
            && self.running == 0
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct PoolInner {
    queues: Mutex<Queues>,
    work_cv: Condvar,
    idle_cv: Condvar,
    count_global: bool,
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
        let handles = {
            let mut h = self.handles.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *h)
        };
        if handles.is_empty() {
            return;
        }
        let dropped_jobs: Vec<(u64, Job)> = {
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            q.shutting_down = true;
            let mut cancelled = Vec::new();
            cancelled.extend(q.frame.drain(..));
            cancelled.extend(q.background.drain(..));
            cancelled.append(&mut q.held);
            self.inner.work_cv.notify_all();
            cancelled
        };
        if self.inner.count_global && !dropped_jobs.is_empty() {
            GLOBAL_FINISHED.fetch_add(dropped_jobs.len() as u32, Ordering::Relaxed);
        }
        drop(dropped_jobs);
        for handle in handles {
            let _ = handle.join();
        }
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
                .map_or(2, |n| n.get().saturating_sub(1).clamp(1, 4))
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
        let count_global = self.inner.count_global;
        if count_global {
            GLOBAL_STARTED.fetch_add(1, Ordering::Relaxed);
        }
        let job: Job = Box::new(move || {
            slot_run.mark_compiling();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make));
            slot_run.resolve(result);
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
            match priority {
                Priority::Frame => {
                    q.frame.push_back((id, job));
                    self.inner.work_cv.notify_one();
                }
                Priority::Background => q.held.push((id, job)),
            }
            id
        };
        let inner_promote = Arc::clone(&self.inner);
        let promote = Arc::new(move |waited: bool| promote_job(&inner_promote, id, waited));
        let inner_cancel = Arc::clone(&self.inner);
        let cancel = Arc::new(move || cancel_job(&inner_cancel, id));
        PipelineTicket {
            slot,
            promote: Some(promote),
            cancel: Some(cancel),
            owned: true,
        }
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
        let count_global = self.inner.count_global;
        if count_global {
            GLOBAL_STARTED.fetch_add(1, Ordering::Relaxed);
        }
        let job: Job = Box::new(move || {
            slot_run.mark_compiling();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(make));
            slot_run.resolve(result);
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
            match priority {
                Priority::Frame => {
                    q.frame.push_back((id, job));
                    self.inner.work_cv.notify_one();
                }
                Priority::Background => q.held.push((id, job)),
            }
            id
        };
        let inner_promote = Arc::clone(&self.inner);
        let promote = Arc::new(move |waited: bool| promote_job(&inner_promote, id, waited));
        let inner_cancel = Arc::clone(&self.inner);
        let cancel = Arc::new(move || cancel_job(&inner_cancel, id));
        OnceTicket::new(slot, Some(promote), Some(cancel))
    }

    /// Submits an [`OwnedRenderPipelineDesc`] for direct async compilation.
    pub fn submit_render(
        &self,
        device: &wgpu::Device,
        desc: OwnedRenderPipelineDesc,
        priority: Priority,
    ) -> PipelineTicket<wgpu::RenderPipeline> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let device = device.clone();
            self.submit_fn(priority, move || desc.compile_sync(&device))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = priority;
            web::submit_render(device, desc)
        }
    }

    /// Submits an [`OwnedComputePipelineDesc`] for direct async compilation.
    pub fn submit_compute(
        &self,
        device: &wgpu::Device,
        desc: OwnedComputePipelineDesc,
        priority: Priority,
    ) -> PipelineTicket<wgpu::ComputePipeline> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let device = device.clone();
            self.submit_fn(priority, move || desc.compile_sync(&device))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = priority;
            web::submit_compute(device, desc)
        }
    }

    /// Releases held `Priority::Background` jobs into the background queue.
    pub fn release_background(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let mut q = self.inner.queues.lock().unwrap_or_else(|e| e.into_inner());
            if q.held.is_empty() {
                return;
            }
            let held = std::mem::take(&mut q.held);
            q.background.extend(held);
            self.inner.work_cv.notify_all();
        }
    }

    /// Blocks until every queued and running job in this pool completes.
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
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn worker_loop(pool: Arc<PoolInner>) {
    loop {
        let job = {
            let mut q = pool.queues.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some((_, job)) = q.frame.pop_front().or_else(|| q.background.pop_front()) {
                    q.running += 1;
                    break job;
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

/// Cleanly joins all worker threads of [`global_pool`] (e.g. host teardown).
pub fn shutdown_global_pool() {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some((_, guard)) = GLOBAL_POOL.get() {
        guard.shutdown();
    }
}

/// Web direct-async pipeline compilation (zero `StandIns`, zero `probe`/`take`
/// double execution, zero WGSL re-parsing on sync fallback).
#[cfg(target_arch = "wasm32")]
pub mod web {
    use super::desc::{OwnedComputePipelineDesc, OwnedRenderPipelineDesc};
    use super::ticket::{CompileState, PipelineTicket, TicketSlot};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum PipelineMode {
        Sync,
        Async,
        Prewarm,
    }

    #[derive(Clone, Copy, Debug, Default)]
    pub struct PipelineStats {
        pub requested: u32,
        pub settled: u32,
        pub sync: u32,
        pub waited: u32,
        pub asks: u32,
    }

    #[derive(Clone, Debug)]
    pub struct PipelineCompile {
        pub label: String,
        pub asked: f64,
        pub made: Option<f64>,
        pub how: Option<&'static str>,
    }

    thread_local! {
        static MODE: Cell<PipelineMode> = const { Cell::new(PipelineMode::Sync) };
        static WARMING: Cell<u32> = const { Cell::new(0) };
        static STATS: Cell<PipelineStats> = const {
            Cell::new(PipelineStats { requested: 0, settled: 0, sync: 0, waited: 0, asks: 0 })
        };
        static COMPILES: RefCell<Vec<PipelineCompile>> = const { RefCell::new(Vec::new()) };
    }

    pub fn set_pipeline_mode(mode: PipelineMode) {
        MODE.with(|m| m.set(mode));
    }

    pub fn warming<R>(f: impl FnOnce() -> R) -> R {
        WARMING.with(|w| w.set(w.get() + 1));
        let r = f();
        WARMING.with(|w| w.set(w.get() - 1));
        r
    }

    pub fn pipeline_stats() -> PipelineStats {
        STATS.with(|s| s.get())
    }

    pub fn pipeline_compiles() -> Vec<PipelineCompile> {
        COMPILES.with(|c| c.borrow().clone())
    }

    fn stat(f: impl FnOnce(&mut PipelineStats)) {
        STATS.with(|s| {
            let mut v = s.get();
            f(&mut v);
            s.set(v);
        });
    }

    fn now() -> f64 {
        js_sys::Reflect::get(&js_sys::global(), &"performance".into())
            .ok()
            .and_then(|p| js_sys::Reflect::get(&p, &"now".into()).ok())
            .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
            .and_then(|f| {
                let perf = js_sys::Reflect::get(&js_sys::global(), &"performance".into()).ok()?;
                f.call0(&perf).ok()?.as_f64()
            })
            .unwrap_or(0.0)
    }

    use wasm_bindgen::JsCast;

    pub(crate) fn asks_async() -> bool {
        match MODE.with(|m| m.get()) {
            PipelineMode::Sync => false,
            PipelineMode::Async => true,
            PipelineMode::Prewarm => WARMING.with(|w| w.get()) > 0,
        }
    }

    pub(crate) fn submit_render(
        device: &wgpu::Device,
        desc: OwnedRenderPipelineDesc,
    ) -> PipelineTicket<wgpu::RenderPipeline> {
        if !asks_async() {
            stat(|s| s.sync += 1);
            return PipelineTicket::ready(desc.compile_sync(device));
        }
        stat(|s| {
            s.asks += 1;
            s.requested += 1;
        });
        let idx = COMPILES.with(|c| {
            let mut v = c.borrow_mut();
            v.push(PipelineCompile {
                label: desc.label.to_string(),
                asked: now(),
                made: None,
                how: None,
            });
            v.len() - 1
        });
        let slot = TicketSlot::new(CompileState::Compiling);
        let slot_async = std::sync::Arc::clone(&slot);
        let fut = desc.start_async(device);
        wasm_bindgen_futures::spawn_local(async move {
            let res = fut.await;
            stat(|s| s.settled += 1);
            let how = if res.is_ok() { "async" } else { "refused" };
            COMPILES.with(|c| {
                if let Some(entry) = c.borrow_mut().get_mut(idx)
                    && entry.how.is_none()
                {
                    entry.made = Some(now());
                    entry.how = Some(how);
                }
            });
            if let Ok(pipeline) = res {
                slot_async.resolve(Ok(pipeline));
            }
        });
        let dev_fb = device.clone();
        PipelineTicket {
            slot,
            web_fallback: Some(Rc::new(move || {
                stat(|s| s.waited += 1);
                COMPILES.with(|c| {
                    if let Some(entry) = c.borrow_mut().get_mut(idx)
                        && entry.how.is_none()
                    {
                        entry.made = Some(now());
                        entry.how = Some("waited");
                    }
                });
                // Uses the already-parsed `desc.vertex_module` / `desc.fragment.module` — zero WGSL re-parse!
                desc.compile_sync(&dev_fb)
            })),
        }
    }

    pub(crate) fn submit_compute(
        device: &wgpu::Device,
        desc: OwnedComputePipelineDesc,
    ) -> PipelineTicket<wgpu::ComputePipeline> {
        if !asks_async() {
            stat(|s| s.sync += 1);
            return PipelineTicket::ready(desc.compile_sync(device));
        }
        stat(|s| {
            s.asks += 1;
            s.requested += 1;
        });
        let idx = COMPILES.with(|c| {
            let mut v = c.borrow_mut();
            v.push(PipelineCompile {
                label: desc.label.to_string(),
                asked: now(),
                made: None,
                how: None,
            });
            v.len() - 1
        });
        let slot = TicketSlot::new(CompileState::Compiling);
        let slot_async = std::sync::Arc::clone(&slot);
        let fut = desc.start_async(device);
        wasm_bindgen_futures::spawn_local(async move {
            let res = fut.await;
            stat(|s| s.settled += 1);
            let how = if res.is_ok() { "async" } else { "refused" };
            COMPILES.with(|c| {
                if let Some(entry) = c.borrow_mut().get_mut(idx)
                    && entry.how.is_none()
                {
                    entry.made = Some(now());
                    entry.how = Some(how);
                }
            });
            if let Ok(pipeline) = res {
                slot_async.resolve(Ok(pipeline));
            }
        });
        let dev_fb = device.clone();
        PipelineTicket {
            slot,
            web_fallback: Some(Rc::new(move || {
                stat(|s| s.waited += 1);
                COMPILES.with(|c| {
                    if let Some(entry) = c.borrow_mut().get_mut(idx)
                        && entry.how.is_none()
                    {
                        entry.made = Some(now());
                        entry.how = Some("waited");
                    }
                });
                desc.compile_sync(&dev_fb)
            })),
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::sync::Barrier;

    #[test]
    fn concurrent_waits_on_in_flight_ticket_compile_exactly_once() {
        let (pool, guard) = PipelinePool::new(2);
        let compiles = Arc::new(AtomicU32::new(0));
        let started = Arc::new(Barrier::new(2));
        let release = Arc::new(Barrier::new(2));

        let c = Arc::clone(&compiles);
        let s = Arc::clone(&started);
        let r = Arc::clone(&release);
        let ticket = pool.submit_fn(Priority::Frame, move || {
            c.fetch_add(1, Ordering::SeqCst);
            s.wait();
            r.wait();
            42u32
        });

        // Wait until worker is actively inside the compile closure.
        started.wait();
        assert_eq!(ticket.state(), CompileState::Compiling);

        let t1 = ticket.clone();
        let t2 = ticket.clone();
        let w1 = std::thread::spawn(move || *t1.wait());
        let w2 = std::thread::spawn(move || *t2.wait());

        release.wait();
        assert_eq!(w1.join().unwrap(), 42);
        assert_eq!(w2.join().unwrap(), 42);
        assert_eq!(*ticket.wait(), 42);
        // Zero duplicate compiles under concurrent wait()!
        assert_eq!(compiles.load(Ordering::SeqCst), 1);

        guard.shutdown();
    }

    #[test]
    fn shutdown_guard_cancels_queued_jobs_and_joins_workers_cleanly() {
        let (pool, guard) = PipelinePool::new(2);
        let ran = Arc::new(AtomicU32::new(0));
        let mut tickets = Vec::new();
        for _ in 0..8 {
            let r = Arc::clone(&ran);
            // Held background jobs should be cancelled without running on shutdown.
            tickets.push(pool.submit_fn(Priority::Background, move || {
                r.fetch_add(1, Ordering::SeqCst);
            }));
        }
        // Explicitly drop tickets before shutdown, then shut down pool cleanly.
        drop(tickets);
        guard.shutdown();
        assert_eq!(ran.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn waiting_on_held_background_job_promotes_and_completes_once() {
        let (pool, guard) = PipelinePool::new(1);
        let ran = Arc::new(AtomicU32::new(0));
        let r = Arc::clone(&ran);
        let ticket = pool.submit_fn(Priority::Background, move || {
            r.fetch_add(1, Ordering::SeqCst);
            99u32
        });
        assert_eq!(ticket.state(), CompileState::Queued);
        assert_eq!(*ticket.wait(), 99);
        assert_eq!(ticket.state(), CompileState::Ready);
        assert_eq!(ran.load(Ordering::SeqCst), 1);
        guard.shutdown();
    }
}
