//! Pace upstream wgpu's synchronous pipeline constructors on the browser queue.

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

pub(crate) fn submit_render(
    device: &wgpu::Device,
    desc: OwnedRenderPipelineDesc,
) -> PipelineTicket<wgpu::RenderPipeline> {
    submit(device, desc.label.to_string(), move |d| {
        desc.compile_sync(d)
    })
}

pub(crate) fn submit_compute(
    device: &wgpu::Device,
    desc: OwnedComputePipelineDesc,
) -> PipelineTicket<wgpu::ComputePipeline> {
    submit(device, desc.label.to_string(), move |d| {
        desc.compile_sync(d)
    })
}

type Job = Box<dyn FnOnce() -> Option<usize>>;

thread_local! {
    static JOBS: RefCell<std::collections::VecDeque<(wgpu::Device, Job)>> = const { RefCell::new(std::collections::VecDeque::new()) };
    static DRAINING: Cell<bool> = const { Cell::new(false) };
}

fn finish(idx: usize, how: &'static str) {
    COMPILES.with(|c| {
        let mut c = c.borrow_mut();
        // A frame may have taken the job and dropped its ticket before drain.
        if c[idx].how.is_some() {
            return;
        }
        stat(|s| s.settled += 1);
        c[idx].made = Some(now());
        c[idx].how = Some(how);
    });
}

// Returning to a microtask does not flush Chrome's wire. Fence small batches
// so a cold scene cannot enqueue every compile in a single GPU-process task.
async fn drain() {
    while let Some((device, job)) = JOBS.with(|q| q.borrow_mut().pop_front()) {
        let Some(first) = job() else { continue };
        let mut batch = vec![first];
        while batch.len() < 3 {
            let next = JOBS.with(|q| {
                let mut q = q.borrow_mut();
                if q.front()?.0 != device {
                    return None;
                }
                q.pop_front()
            });
            let Some((_, job)) = next else { break };
            if let Some(idx) = job() {
                batch.push(idx);
            }
        }
        let queue = device.as_webgpu().expect("browser WebGPU device").queue();
        queue.submit(&[]);
        let done = wasm_bindgen_futures::JsFuture::from(queue.on_submitted_work_done()).await;
        for idx in batch {
            finish(idx, if done.is_ok() { "async" } else { "refused" });
        }
    }
    DRAINING.set(false);
}

fn submit<P: 'static>(
    device: &wgpu::Device,
    label: String,
    make: impl Fn(&wgpu::Device) -> P + 'static,
) -> PipelineTicket<P> {
    if !asks_async() {
        stat(|s| s.sync += 1);
        return PipelineTicket::ready(make(device));
    }
    stat(|s| {
        s.asks += 1;
        s.requested += 1;
    });
    let idx = COMPILES.with(|c| {
        let mut v = c.borrow_mut();
        v.push(PipelineCompile {
            label,
            asked: now(),
            made: None,
            how: None,
        });
        v.len() - 1
    });
    let slot = TicketSlot::new(CompileState::Compiling);
    let pending = std::sync::Arc::downgrade(&slot);
    let dev = device.clone();
    let compile = Rc::new(move || make(&dev));
    let queued = compile.clone();
    let job = move || {
        let Some(slot) = pending.upgrade() else {
            finish(idx, "refused");
            return None;
        };
        if slot.try_get().is_some() {
            return None;
        }
        slot.resolve(Ok(queued()));
        Some(idx)
    };
    JOBS.with(|q| q.borrow_mut().push_back((device.clone(), Box::new(job))));
    if !DRAINING.replace(true) {
        wasm_bindgen_futures::spawn_local(drain());
    }
    PipelineTicket {
        slot,
        web_fallback: Some(Rc::new(move || {
            stat(|s| s.waited += 1);
            finish(idx, "waited");
            compile()
        })),
    }
}
