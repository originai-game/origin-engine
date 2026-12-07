//! Web direct-async pipeline compilation (zero `StandIns`, zero `probe`/`take`
//! double execution, zero WGSL re-parsing on sync fallback).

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
