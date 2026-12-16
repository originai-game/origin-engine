//! Deferred pipelines compiled by the browser's asynchronous constructors with
//! bounded `Frame` > `Background` > `Held` priority scheduling, promotion,
//! per-job cancellation, and in-flight descriptor deduplication.

use super::Priority;
use super::desc::{
    ComputePipelineKey, OwnedComputePipelineDesc, OwnedRenderPipelineDesc, RenderPipelineKey,
};
use super::queue::PriorityQueue;
use super::ticket::{CompileState, PipelineTicket, TicketSlot, WebFallbackSlot};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Weak};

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

struct WebJob {
    run: Box<dyn FnOnce(Priority)>,
    on_cancel: Box<dyn FnOnce(bool, &'static str)>,
}

struct WebDedupEntry<P> {
    id: u64,
    slot: Weak<TicketSlot<P>>,
    fallback: WebFallbackSlot<P>,
    remove_dedup: Rc<dyn Fn()>,
    settled: Rc<Cell<bool>>,
    idx: Option<usize>,
}

struct WebScheduler {
    queue: PriorityQueue<WebJob>,
    drain_scheduled: bool,
    in_flight_render: HashMap<RenderPipelineKey, WebDedupEntry<wgpu::RenderPipeline>>,
    in_flight_compute: HashMap<ComputePipelineKey, WebDedupEntry<wgpu::ComputePipeline>>,
}

impl Default for WebScheduler {
    fn default() -> Self {
        Self {
            queue: PriorityQueue::new(DEFAULT_MAX_IN_FLIGHT),
            drain_scheduled: false,
            in_flight_render: HashMap::new(),
            in_flight_compute: HashMap::new(),
        }
    }
}

const DEFAULT_MAX_IN_FLIGHT: usize = 3;
const CONCURRENCY: &str = "__ogPipelineConcurrency";

thread_local! {
    static MODE: Cell<PipelineMode> = const { Cell::new(PipelineMode::Sync) };
    static WARMING: Cell<u32> = const { Cell::new(0) };
    static STATS: Cell<PipelineStats> = const {
        Cell::new(PipelineStats { requested: 0, settled: 0, sync: 0, waited: 0, asks: 0 })
    };
    static COMPILES: RefCell<Vec<PipelineCompile>> = const { RefCell::new(Vec::new()) };
    static SCHEDULER: RefCell<WebScheduler> = RefCell::new(WebScheduler::default());
    static PERFORMANCE: Option<(wasm_bindgen::JsValue, js_sys::Function)> = {
        let perf = js_sys::Reflect::get(&js_sys::global(), &"performance".into()).ok()?;
        let now = js_sys::Reflect::get(&perf, &"now".into())
            .ok()?
            .dyn_into::<js_sys::Function>()
            .ok()?;
        Some((perf, now))
    };
}

/// Resets per-device web pipeline scheduler state on device recovery.
pub fn reset_device_state() {
    COMPILES.with(|c| c.borrow_mut().clear());
    SCHEDULER.with(|s| {
        let mut sched = s.borrow_mut();
        sched.queue.reset_device();
        sched.in_flight_render.clear();
        sched.in_flight_compute.clear();
    });
}

pub fn set_pipeline_mode(mode: PipelineMode) {
    MODE.with(|m| m.set(mode));
}

pub fn warming<R>(f: impl FnOnce() -> R) -> R {
    WARMING.with(|w| w.set(w.get() + 1));
    release_background();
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

pub(crate) fn frame_pipelines_pending() -> u32 {
    SCHEDULER.with(|s| s.borrow().queue.frame_pending() as u32)
}

fn stat(f: impl FnOnce(&mut PipelineStats)) {
    STATS.with(|s| {
        let mut v = s.get();
        f(&mut v);
        s.set(v);
    });
}

fn read_concurrency() -> usize {
    js_sys::Reflect::get(&js_sys::global(), &CONCURRENCY.into())
        .ok()
        .and_then(|v| v.as_f64())
        .map(|n| (n as usize).clamp(1, 32))
        .unwrap_or(DEFAULT_MAX_IN_FLIGHT)
}

fn now() -> f64 {
    PERFORMANCE.with(|p| match p {
        Some((perf, now)) => now.call0(perf).ok().and_then(|v| v.as_f64()).unwrap_or(0.0),
        None => 0.0,
    })
}

use wasm_bindgen::JsCast;

pub(crate) fn asks_async() -> bool {
    match MODE.with(|m| m.get()) {
        PipelineMode::Sync => false,
        PipelineMode::Async => true,
        PipelineMode::Prewarm => WARMING.with(|w| w.get()) > 0,
    }
}

pub(crate) fn compile_render_sync(
    device: &wgpu::Device,
    desc: OwnedRenderPipelineDesc,
) -> wgpu::RenderPipeline {
    stat(|s| s.sync += 1);
    desc.compile_sync(device)
}

pub(crate) fn compile_compute_sync(
    device: &wgpu::Device,
    desc: OwnedComputePipelineDesc,
) -> wgpu::ComputePipeline {
    stat(|s| s.sync += 1);
    desc.compile_sync(device)
}

/// The Worker's hook on `GPUDevice.prototype` (packages/engine/src/web/worker/device.ts).
/// While [`DIVERT`] is true, `createRenderPipeline` and `createComputePipeline`
/// start their asynchronous twin, push its promise to the array in [`STARTED`]
/// and return the promise in place of a pipeline. While [`READY`] holds
/// resolved pipelines, a call whose label and kind match the first returns it
/// instead of compiling.
const DIVERT: &str = "__ogPipelineAsync";
const STARTED: &str = "__ogPipelineStarted";
const READY: &str = "__ogPipelineReady";

/// Sets a hook global, and puts it back when dropped, a panic included.
struct Hook(&'static str, wasm_bindgen::JsValue);

impl Hook {
    fn set(
        name: &'static str,
        value: &wasm_bindgen::JsValue,
        after: wasm_bindgen::JsValue,
    ) -> Hook {
        let _ = js_sys::Reflect::set(&js_sys::global(), &name.into(), value);
        Hook(name, after)
    }
}

impl Drop for Hook {
    fn drop(&mut self) {
        let _ = js_sys::Reflect::set(&js_sys::global(), &self.0.into(), &self.1);
    }
}

fn hooked() -> bool {
    js_sys::Reflect::has(&js_sys::global(), &DIVERT.into()).unwrap_or(false)
}

/// Runs `make` with every pipeline it makes started asynchronously; its
/// value holds no usable pipeline unless the array of promises is empty.
fn record<P>(make: &dyn Fn() -> P) -> (P, js_sys::Array) {
    let started = js_sys::Array::new();
    let _started = Hook::set(STARTED, &started, wasm_bindgen::JsValue::UNDEFINED);
    let _divert = Hook::set(DIVERT, &true.into(), false.into());
    (make(), started)
}

/// Runs `make` with the hook answering its pipeline calls with `compiled`.
fn replay<P>(compiled: &wasm_bindgen::JsValue, make: &dyn Fn() -> P) -> P {
    let _ready = Hook::set(READY, compiled, wasm_bindgen::JsValue::UNDEFINED);
    make()
}

const MAX_COMPILES_LOG: usize = 4096;

fn record_log(idx: Option<usize>, how: &'static str) {
    if let Some(idx) = idx {
        COMPILES.with(|c| {
            let mut c = c.borrow_mut();
            if let Some(entry) = c.get_mut(idx) {
                entry.made = Some(now());
                entry.how = Some(how);
            }
        });
    }
}

fn finish(settled: &Cell<bool>, idx: Option<usize>, how: &'static str) {
    // A frame may have taken the value before its promises settled.
    if settled.replace(true) {
        return;
    }
    stat(|s| s.settled += 1);
    record_log(idx, how);
}

fn schedule_drain() {
    let should_spawn = SCHEDULER.with(|s| {
        let mut sched = s.borrow_mut();
        sched.queue.set_max_in_flight(read_concurrency());
        if sched.drain_scheduled {
            false
        } else {
            sched.drain_scheduled = true;
            true
        }
    });
    if !should_spawn {
        return;
    }
    // Defer to the microtask turn so synchronous `.wait()` calls in the same
    // frame turn can cancel queued jobs before `record()` dispatches to JS.
    wasm_bindgen_futures::spawn_local(async {
        let max_in_flight = read_concurrency();
        SCHEDULER.with(|s| {
            s.borrow_mut().queue.set_max_in_flight(max_in_flight);
        });
        loop {
            let next = SCHEDULER.with(|s| {
                let mut sched = s.borrow_mut();
                match sched.queue.pop_next() {
                    Some((_id, prio, job)) => Some((prio, job)),
                    None => {
                        sched.drain_scheduled = false;
                        None
                    }
                }
            });
            let Some((prio, job)) = next else {
                break;
            };
            (job.run)(prio);
        }
    });
}

fn finish_in_flight(priority: Priority) {
    SCHEDULER.with(|s| {
        s.borrow_mut().queue.finish(priority);
    });
    schedule_drain();
}

pub(crate) fn release_background() {
    let moved = SCHEDULER.with(|s| s.borrow_mut().queue.release_background());
    if moved > 0 {
        stat(|s| s.requested += moved as u32);
        schedule_drain();
    }
}

pub(crate) fn promote_job(id: u64) {
    let promoted = SCHEDULER.with(|s| s.borrow_mut().queue.promote(id));
    if let Some(was_held) = promoted {
        if was_held {
            stat(|s| s.requested += 1);
        }
        schedule_drain();
    }
}

fn cancel_job(
    id: u64,
    how: &'static str,
    remove_dedup: &Rc<dyn Fn()>,
    settled: &Rc<Cell<bool>>,
    idx: Option<usize>,
) {
    let cancelled = SCHEDULER.with(|s| s.borrow_mut().queue.cancel(id));
    if let Some((was_active, job)) = cancelled {
        drop(job.run);
        (job.on_cancel)(was_active, how);
    } else {
        // Already dispatched into `device.ts`: drop dedup entry and settle stats.
        remove_dedup();
        if how == "waited" {
            stat(|s| s.waited += 1);
        }
        finish(settled, idx, how);
    }
}

fn make_ticket<P>(
    id: u64,
    slot: Arc<TicketSlot<P>>,
    fallback: WebFallbackSlot<P>,
    remove_dedup: Rc<dyn Fn()>,
    settled: Rc<Cell<bool>>,
    idx: Option<usize>,
) -> PipelineTicket<P> {
    let promote: Rc<dyn Fn()> = Rc::new(move || promote_job(id));
    let cancel: Rc<dyn Fn(&'static str)> = Rc::new(move |how| {
        cancel_job(id, how, &remove_dedup, &settled, idx);
    });
    PipelineTicket {
        slot,
        owned: true,
        web_fallback: Some(fallback),
        promote: Some(promote),
        cancel: Some(cancel),
    }
}

pub(crate) fn submit_render(
    device: &wgpu::Device,
    desc: OwnedRenderPipelineDesc,
    priority: Priority,
) -> PipelineTicket<wgpu::RenderPipeline> {
    if !asks_async() || !hooked() {
        stat(|s| s.sync += 1);
        return PipelineTicket::ready(desc.compile_sync(device));
    }
    let eff_priority = if WARMING.with(|w| w.get()) > 0 {
        Priority::Background
    } else {
        priority
    };
    let key = RenderPipelineKey {
        device: device.clone(),
        desc,
    };
    let existing = SCHEDULER.with(|s| {
        let sched = s.borrow();
        let entry = sched.in_flight_render.get(&key)?;
        let slot = entry.slot.upgrade()?;
        if !slot.try_acquire_owner() {
            return None;
        }
        Some((
            entry.id,
            make_ticket(
                entry.id,
                slot,
                entry.fallback.clone(),
                entry.remove_dedup.clone(),
                entry.settled.clone(),
                entry.idx,
            ),
        ))
    });
    if let Some((existing_id, ticket)) = existing {
        if eff_priority == Priority::Frame {
            promote_job(existing_id);
        }
        return ticket;
    }
    let label = key.desc.label.to_string();
    let key_compile = key.clone();
    let make: Rc<dyn Fn() -> wgpu::RenderPipeline> =
        Rc::new(move || key_compile.desc.compile_sync(&key_compile.device));
    submit_with_dedup(
        label,
        eff_priority,
        make,
        move |id, slot, fallback, settled, idx| {
            let weak = Arc::downgrade(slot);
            let key_remove = key.clone();
            let weak_remove = weak.clone();
            let remove_dedup: Rc<dyn Fn()> = Rc::new(move || {
                SCHEDULER.with(|s| {
                    let mut sched = s.borrow_mut();
                    if sched
                        .in_flight_render
                        .get(&key_remove)
                        .is_some_and(|e| Weak::ptr_eq(&e.slot, &weak_remove))
                    {
                        sched.in_flight_render.remove(&key_remove);
                    }
                });
            });
            SCHEDULER.with(|s| {
                s.borrow_mut().in_flight_render.insert(
                    key,
                    WebDedupEntry {
                        id,
                        slot: weak,
                        fallback: fallback.clone(),
                        remove_dedup: remove_dedup.clone(),
                        settled: settled.clone(),
                        idx,
                    },
                );
            });
            remove_dedup
        },
    )
}

pub(crate) fn submit_compute(
    device: &wgpu::Device,
    desc: OwnedComputePipelineDesc,
    priority: Priority,
) -> PipelineTicket<wgpu::ComputePipeline> {
    if !asks_async() || !hooked() {
        stat(|s| s.sync += 1);
        return PipelineTicket::ready(desc.compile_sync(device));
    }
    let eff_priority = if WARMING.with(|w| w.get()) > 0 {
        Priority::Background
    } else {
        priority
    };
    let key = ComputePipelineKey {
        device: device.clone(),
        desc,
    };
    let existing = SCHEDULER.with(|s| {
        let sched = s.borrow();
        let entry = sched.in_flight_compute.get(&key)?;
        let slot = entry.slot.upgrade()?;
        if !slot.try_acquire_owner() {
            return None;
        }
        Some((
            entry.id,
            make_ticket(
                entry.id,
                slot,
                entry.fallback.clone(),
                entry.remove_dedup.clone(),
                entry.settled.clone(),
                entry.idx,
            ),
        ))
    });
    if let Some((existing_id, ticket)) = existing {
        if eff_priority == Priority::Frame {
            promote_job(existing_id);
        }
        return ticket;
    }
    let label = key.desc.label.to_string();
    let key_compile = key.clone();
    let make: Rc<dyn Fn() -> wgpu::ComputePipeline> =
        Rc::new(move || key_compile.desc.compile_sync(&key_compile.device));
    submit_with_dedup(
        label,
        eff_priority,
        make,
        move |id, slot, fallback, settled, idx| {
            let weak = Arc::downgrade(slot);
            let key_remove = key.clone();
            let weak_remove = weak.clone();
            let remove_dedup: Rc<dyn Fn()> = Rc::new(move || {
                SCHEDULER.with(|s| {
                    let mut sched = s.borrow_mut();
                    if sched
                        .in_flight_compute
                        .get(&key_remove)
                        .is_some_and(|e| Weak::ptr_eq(&e.slot, &weak_remove))
                    {
                        sched.in_flight_compute.remove(&key_remove);
                    }
                });
            });
            SCHEDULER.with(|s| {
                s.borrow_mut().in_flight_compute.insert(
                    key,
                    WebDedupEntry {
                        id,
                        slot: weak,
                        fallback: fallback.clone(),
                        remove_dedup: remove_dedup.clone(),
                        settled: settled.clone(),
                        idx,
                    },
                );
            });
            remove_dedup
        },
    )
}

/// Makes `make`'s value at `priority`, its pipelines compiled by the browser's
/// asynchronous constructors when the mode asks for that.
pub(crate) fn submit<P: 'static>(
    label: String,
    priority: Priority,
    make: Rc<dyn Fn() -> P>,
) -> PipelineTicket<P> {
    if !asks_async() || !hooked() {
        stat(|s| s.sync += 1);
        return PipelineTicket::ready(make());
    }
    let eff_priority = if WARMING.with(|w| w.get()) > 0 {
        Priority::Background
    } else {
        priority
    };
    submit_with_dedup(label, eff_priority, make, |_, _, _, _, _| Rc::new(|| {}))
}

fn submit_with_dedup<P: 'static>(
    label: String,
    priority: Priority,
    make: Rc<dyn Fn() -> P>,
    register_dedup: impl FnOnce(
        u64,
        &Arc<TicketSlot<P>>,
        &WebFallbackSlot<P>,
        &Rc<Cell<bool>>,
        Option<usize>,
    ) -> Rc<dyn Fn()>,
) -> PipelineTicket<P> {
    stat(|s| s.asks += 1);
    let idx = COMPILES.with(|c| {
        let mut v = c.borrow_mut();
        if v.len() >= MAX_COMPILES_LOG {
            return None;
        }
        v.push(PipelineCompile {
            label,
            asked: now(),
            made: None,
            how: None,
        });
        Some(v.len() - 1)
    });
    let id = SCHEDULER.with(|s| s.borrow_mut().queue.alloc_id());
    let settled = Rc::new(Cell::new(false));
    let slot = TicketSlot::new(CompileState::Queued);
    let fallback: WebFallbackSlot<P> = Rc::new(RefCell::new(Some(make.clone())));
    let remove_dedup = register_dedup(id, &slot, &fallback, &settled, idx);

    let pending = Arc::downgrade(&slot);
    let settled_async = settled.clone();
    let fallback_async = fallback.clone();
    let remove_async = remove_dedup.clone();
    let replayed = make;

    let run = Box::new(move |dispatched_priority: Priority| {
        wasm_bindgen_futures::spawn_local(async move {
            let started = {
                let Some(slot) = pending.upgrade() else {
                    remove_async();
                    let _ = fallback_async.borrow_mut().take();
                    finish(&settled_async, idx, "cancelled");
                    finish_in_flight(dispatched_priority);
                    return;
                };
                if slot.try_get().is_some() {
                    remove_async();
                    let _ = fallback_async.borrow_mut().take();
                    finish_in_flight(dispatched_priority);
                    return;
                }
                slot.mark_compiling();
                let (value, started) = record(&*replayed);
                if started.length() == 0 {
                    remove_async();
                    let _ = fallback_async.borrow_mut().take();
                    slot.resolve(Ok(value));
                    finish(&settled_async, idx, "async");
                    finish_in_flight(dispatched_priority);
                    return;
                }
                started
            };
            let compiled =
                wasm_bindgen_futures::JsFuture::from(js_sys::Promise::all(&started)).await;
            remove_async();
            let _ = fallback_async.borrow_mut().take();
            let Some(slot) = pending.upgrade() else {
                // The renderer dropped it (destroyed, or made again after a lost device).
                finish(&settled_async, idx, "cancelled");
                finish_in_flight(dispatched_priority);
                return;
            };
            if slot.try_get().is_some() {
                finish_in_flight(dispatched_priority);
                return;
            }
            match compiled {
                Ok(pipelines) => {
                    slot.resolve(Ok(replay(&pipelines, &*replayed)));
                    finish(&settled_async, idx, "async");
                }
                // The worker retired this device. Its renderer and tickets are
                // discarded on recovery; never replay the backlog on a lost GPU.
                Err(error)
                    if error
                        .dyn_ref::<js_sys::Error>()
                        .is_some_and(|e| e.name() == "OgPipelineCancelled") =>
                {
                    finish(&settled_async, idx, "cancelled");
                }
                // A refused pipeline is made synchronously, so wgpu reports its error as it would.
                Err(_) => {
                    slot.resolve(Ok(replayed()));
                    finish(&settled_async, idx, "refused");
                }
            }
            finish_in_flight(dispatched_priority);
        });
    });

    let settled_cancel = settled.clone();
    let remove_cancel = remove_dedup.clone();
    let on_cancel = Box::new(move |was_active: bool, how: &'static str| {
        remove_cancel();
        if how == "waited" {
            stat(|s| s.waited += 1);
        }
        if was_active {
            finish(&settled_cancel, idx, how);
        } else if !settled_cancel.replace(true) {
            // Held jobs were never added to `STATS.requested`; only log them.
            record_log(idx, how);
        }
    });

    let active = SCHEDULER.with(|s| {
        s.borrow_mut()
            .queue
            .push(id, priority, WebJob { run, on_cancel })
    });
    if active {
        stat(|s| s.requested += 1);
        schedule_drain();
    }
    make_ticket(id, slot, fallback, remove_dedup, settled, idx)
}
