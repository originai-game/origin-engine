//! Deferred pipelines compiled by the browser's asynchronous constructors.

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

pub(crate) fn submit_render(
    device: &wgpu::Device,
    desc: OwnedRenderPipelineDesc,
) -> PipelineTicket<wgpu::RenderPipeline> {
    let label = desc.label.to_string();
    let device = device.clone();
    submit(label, Rc::new(move || desc.compile_sync(&device)))
}

pub(crate) fn submit_compute(
    device: &wgpu::Device,
    desc: OwnedComputePipelineDesc,
) -> PipelineTicket<wgpu::ComputePipeline> {
    let label = desc.label.to_string();
    let device = device.clone();
    submit(label, Rc::new(move || desc.compile_sync(&device)))
}

const MAX_COMPILES_LOG: usize = 4096;

fn finish(settled: &Cell<bool>, idx: Option<usize>, how: &'static str) {
    // A frame may have taken the value before its promises settled.
    if settled.replace(true) {
        return;
    }
    stat(|s| s.settled += 1);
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

/// Makes `make`'s value, its pipelines compiled by the browser's
/// asynchronous constructors when the mode asks for that: Chrome compiles
/// them on Dawn's worker threads, off the GPU process's main task. `make` runs
/// twice: once with every pipeline call started asynchronously (its value
/// dropped), and once the promises resolve, with each call answered by its
/// compiled pipeline. A draw that cannot wait runs it synchronously instead.
pub(crate) fn submit<P: 'static>(label: String, make: Rc<dyn Fn() -> P>) -> PipelineTicket<P> {
    if !asks_async() || !hooked() {
        stat(|s| s.sync += 1);
        return PipelineTicket::ready(make());
    }
    stat(|s| {
        s.asks += 1;
        s.requested += 1;
    });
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
    let settled = Rc::new(Cell::new(false));
    let settled_async = settled.clone();
    let slot = TicketSlot::new(CompileState::Compiling);
    let pending = std::sync::Arc::downgrade(&slot);
    let replayed = make.clone();
    wasm_bindgen_futures::spawn_local(async move {
        // Even a display frame can wait in a non-skippable pass. Give it
        // this turn to take the ticket before dispatching a second compile.
        let started = {
            let Some(slot) = pending.upgrade() else {
                finish(&settled_async, idx, "cancelled");
                return;
            };
            if slot.try_get().is_some() {
                return;
            }
            let (value, started) = record(&*replayed);
            if started.length() == 0 {
                slot.resolve(Ok(value));
                finish(&settled_async, idx, "async");
                return;
            }
            started
        };
        let compiled = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::all(&started)).await;
        let Some(slot) = pending.upgrade() else {
            // The renderer dropped it (destroyed, or made again after a lost device).
            finish(&settled_async, idx, "refused");
            return;
        };
        if slot.try_get().is_some() {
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
    });
    PipelineTicket {
        slot,
        web_fallback: Some(Rc::new(move || {
            stat(|s| s.waited += 1);
            finish(&settled, idx, "waited");
            make()
        })),
    }
}
