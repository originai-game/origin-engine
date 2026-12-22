//! The run's trace (`og run --trace`, the web shell's trace):
//! spans the engine records while tracing is on,
//! each where it ran, as Chrome trace events (the Trace Event Format's
//! `X` and `M` events). Measurement only: nothing in the tick reads it.
//!
//! Every span carries its own start, read from the clock it was timed
//! with: each tick (from before its first system to after its last) with
//! its systems inside it (the world's clock, `SystemInfo::start`/`ms`);
//! each rendered frame with its render-graph passes' CPU encoding
//! (og-render's `pass_timings`); each frame's passes on the GPU (timestamp
//! queries, og-render's `gpu_timings`: each pass's time alone on the GPU,
//! and apart from it its time in flight), anchored at
//! the frame's submit since the GPU's clock is its own, and after the
//! frame before it, since the GPU runs them in order; each cooked output read by a load; and
//! every job og-lanes ran on a pool thread, on that thread's own track.
//!
//! Thread ids: 1 engine, 2 render, 3 load, 5 gpu (96 + n its passes in
//! flight, [`gpu_frames`]), [`LANE_THREADS`] + n for
//! pool thread n (and [`LANE_THREADS`] − 1 for a job off the pool); og
//! adds 4 cook and its cook threads (og-cli's `trace.rs`). `ts` and `dur`
//! are whole microseconds on the engine's clock (`now_ms`), each span's
//! ends rounded alike so a span inside another stays inside it; the host
//! moves them onto its own origin with the clock's reading [`take`]
//! returns.

use og_api::wire::EngineTraceEvent;
use og_core::IdMap;
use og_ecs::World;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// The first thread id of og-lanes' pool threads.
pub const LANE_THREADS: u32 = 16;

const ENGINE: u32 = 1;
const RENDER: u32 = 2;
const LOAD: u32 = 3;
const GPU: u32 = 5;
const TEXTURES: u32 = 6;
// The web host uses 7 for the engine Worker.
const STAGES: u32 = 8;
/// The first of the threads the GPU's passes in flight go on, as many as
/// overlap at once (past the cook's threads, og-cli's `trace.rs`).
const GPU_LANE: u32 = 96;

#[derive(Default)]
struct Trace {
    tick_start: f64,
    events: Vec<EngineTraceEvent>,
    /// Where the GPU finished the last frame it timed (engine clock).
    gpu_end: f64,
    /// Lane threads already named in this trace.
    named: BTreeSet<u32>,
}

thread_local! {
    /// Per engine, while tracing is on.
    static TRACES: RefCell<IdMap<u32, Trace>> = const { RefCell::new(IdMap::new()) };
    /// Loads, for whichever engine takes them first (the assets layer reads
    /// without knowing the engine).
    static LOADS: RefCell<Vec<EngineTraceEvent>> = const { RefCell::new(Vec::new()) };
}

/// The key that traces loads before an engine is made (engine ids start at 0).
pub const BEFORE_ENGINE: u32 = u32::MAX;

fn on() -> bool {
    TRACES.with(|t| !t.borrow().is_empty())
}

fn now() -> f64 {
    crate::author::probe::now_ms()
}

/// A complete span (`ph: X`) from `start` for `ms` (engine clock, ms).
fn span(name: &str, cat: &str, tid: u32, start: f64, ms: f64, args: Value) -> EngineTraceEvent {
    span_to(name, cat, tid, start, start + ms.max(0.0), args)
}

/// A complete span from `start` to `end` (engine clock, ms). Spans that
/// share an instant pass the same value here: one rounding, one
/// microsecond, so a child's end never lands past its parent's.
fn span_to(name: &str, cat: &str, tid: u32, start: f64, end: f64, args: Value) -> EngineTraceEvent {
    let ts = (start * 1000.0).round() as i64;
    let end = (end.max(start) * 1000.0).round() as i64;
    EngineTraceEvent {
        name: name.into(),
        cat: Some(cat.into()),
        ph: "X".into(),
        pid: 1,
        tid,
        ts: Some(ts as f64),
        dur: Some((end - ts) as f64),
        args: args.into(),
        ..Default::default()
    }
}

/// A thread's name and its place among the trace's threads.
fn thread_named(tid: u32, name: &str) -> [EngineTraceEvent; 2] {
    [
        EngineTraceEvent {
            name: "thread_name".into(),
            ph: "M".into(),
            pid: 1,
            tid,
            args: json!({ "name": name }).into(),
            ..Default::default()
        },
        EngineTraceEvent {
            name: "thread_sort_index".into(),
            ph: "M".into(),
            pid: 1,
            tid,
            args: json!({ "sort_index": tid }).into(),
            ..Default::default()
        },
    ]
}

/// Turns tracing on or off for an engine; off drops what was not taken.
/// [`BEFORE_ENGINE`] records loads before the engine exists (its boot
/// scene's), for the first engine that takes them. og-lanes times its
/// jobs while any engine traces.
pub fn set(engine: u32, on: bool) {
    let any = TRACES.with(|t| {
        let mut t = t.borrow_mut();
        if on {
            t.entry(engine).or_default();
        } else {
            t.remove(&engine);
        }
        !t.is_empty()
    });
    og_lanes::set_trace(any);
}

pub(crate) fn before_tick(engine: u32) {
    if !on() {
        return;
    }
    let at = now();
    TRACES.with(|t| {
        if let Some(tr) = t.borrow_mut().get_mut(&engine) {
            tr.tick_start = at;
        }
    });
}

pub(crate) fn after_tick(engine: u32, world: &World) {
    if !on() {
        return;
    }
    let end = now();
    let tick = world.time().tick;
    TRACES.with(|t| {
        let mut t = t.borrow_mut();
        let Some(tr) = t.get_mut(&engine) else {
            return;
        };
        let ran = tick.saturating_sub(1);
        tr.events.push(span(
            &format!("tick {tick}"),
            "tick",
            ENGINE,
            tr.tick_start,
            end - tr.tick_start,
            json!({ "tick": tick }),
        ));
        // The systems of the tick that just ran (og.Time has advanced), as
        // they were timed: each from its own start.
        for s in world.system_info() {
            if s.last_tick != Some(ran) {
                continue;
            }
            if let (Some(start), Some(ms)) = (s.start, s.ms)
                && start >= tr.tick_start
            {
                tr.events.push(span(
                    &s.name,
                    "system",
                    ENGINE,
                    start,
                    ms,
                    json!({ "tick": tick }),
                ));
            }
        }
    });
}

/// CPU work around graph encoding, on a separate track from the passes
/// so a submission wait is never attributed to the last encoded pass.
pub(crate) fn stages(engine: u32, tick: u64, stages: &[og_render::PassTiming]) {
    if stages.is_empty() || !on() {
        return;
    }
    TRACES.with(|t| {
        if let Some(tr) = t.borrow_mut().get_mut(&engine) {
            if tr.named.insert(STAGES) {
                tr.events.extend(thread_named(STAGES, "render stages"));
            }
            for s in stages {
                tr.events.push(span(
                    &s.name,
                    "stage",
                    STAGES,
                    s.start,
                    s.ms,
                    json!({ "tick": tick }),
                ));
            }
        }
    });
}

/// A rendered frame: its start, length and passes in execution order,
/// each with its own start.
pub(crate) fn frame(engine: u32, tick: u64, start: f64, ms: f64, passes: &[og_render::PassTiming]) {
    if !on() {
        return;
    }
    TRACES.with(|t| {
        if let Some(tr) = t.borrow_mut().get_mut(&engine) {
            let args = json!({ "tick": tick });
            tr.events.push(span(
                &format!("frame {tick}"),
                "render",
                RENDER,
                start,
                ms,
                args.clone(),
            ));
            for p in passes {
                tr.events
                    .push(span(&p.name, "pass", RENDER, p.start, p.ms, args.clone()));
            }
        }
    });
}

/// Frames timed on the GPU (og-render's `gpu_timings`), oldest first.
///
/// On the gpu thread, each frame is a span from its first timestamp to
/// its last, and inside it each render-graph pass a span for every stretch
/// it ran alone on the GPU (og-render's `GpuPass::alone`: its cost; they
/// never overlap). Each pass's beginning to its end, waits included, is a
/// span named `<pass> (in flight)` on the "gpu in flight N" threads
/// ([`GPU_LANE`], as many as overlap). A pass the GPU could not time is an
/// instant at the frame's start with why (`args.untimed`), never a span of
/// 0. The frame's `args` hold every pass's alone milliseconds (`passes`,
/// those of one name summed; `null`: untimed), its in-flight ones
/// (`inFlight`), and the frame's `overlapped` and `idle` milliseconds: the
/// alone time, `overlapped` and `idle` sum to the frame's span.
pub(crate) fn gpu_frames(engine: u32, frames: &[og_render::GpuFrame]) {
    if !on() || frames.is_empty() {
        return;
    }
    TRACES.with(|t| {
        if let Some(tr) = t.borrow_mut().get_mut(&engine) {
            for f in frames {
                // The GPU starts a frame once it is submitted and the one
                // before it is done.
                let at = f.submitted.max(tr.gpu_end);
                // No `submitted`: it is on the engine's clock, which the host
                // moves only `ts` off (`take`); the frame's `ts` is it.
                let args = json!({ "frame": f.frame });
                // A pass's end and the frame's are the same sum (at + the
                // same value): one rounding, so a pass never leaves it.
                let end = at + f.ms();
                let of = |m: fn(&og_render::GpuPass) -> Option<f64>| {
                    let mut sums: BTreeMap<&str, Option<f64>> = BTreeMap::new();
                    for p in &f.passes {
                        let sum = sums.entry(&p.name).or_default();
                        *sum = m(p).map_or(*sum, |ms| Some(sum.unwrap_or(0.0) + ms));
                    }
                    json!(sums)
                };
                let mut frame_args = args.clone();
                frame_args["passes"] = of(og_render::GpuPass::ms);
                frame_args["inFlight"] = of(og_render::GpuPass::in_flight_ms);
                frame_args["overlapped"] = json!(f.overlapped_ms());
                frame_args["idle"] = json!(f.idle);
                tr.events.push(span_to(
                    &format!("gpu frame {}", f.frame),
                    "gpu",
                    GPU,
                    at,
                    end,
                    frame_args,
                ));
                for p in &f.passes {
                    for &(b, e) in &p.alone {
                        tr.events
                            .push(span_to(&p.name, "gpu", GPU, at + b, at + e, args.clone()));
                    }
                }
                let mut stretches: Vec<(&str, f64, f64)> = f
                    .passes
                    .iter()
                    .flat_map(|p| {
                        p.busy
                            .iter()
                            .map(|&(b, e)| (p.name.as_str(), at + b, at + e))
                    })
                    .collect();
                stretches.sort_by(|a, b| a.1.total_cmp(&b.1));
                // Each in-flight thread's last end (µs, as written).
                let mut lanes: Vec<i64> = Vec::new();
                for (name, b, e) in stretches {
                    let (from, to) = ((b * 1000.0).round() as i64, (e * 1000.0).round() as i64);
                    let lane = match lanes.iter().position(|&last| last <= from) {
                        Some(l) => l,
                        None => {
                            lanes.push(i64::MIN);
                            lanes.len() - 1
                        }
                    };
                    lanes[lane] = lanes[lane].max(to);
                    let tid = GPU_LANE + lane as u32;
                    if tr.named.insert(tid) {
                        tr.events
                            .extend(thread_named(tid, &format!("gpu in flight {}", lane + 1)));
                    }
                    tr.events.push(span_to(
                        &format!("{name} (in flight)"),
                        "gpu",
                        tid,
                        b,
                        e,
                        args.clone(),
                    ));
                }
                for p in &f.passes {
                    if let Some(why) = p.untimed {
                        let mut a = args.clone();
                        a["untimed"] = json!(why.reason());
                        tr.events.push(EngineTraceEvent {
                            name: p.name.clone(),
                            cat: Some("gpu".into()),
                            ph: "i".into(),
                            s: Some("t".into()),
                            pid: 1,
                            tid: GPU,
                            ts: Some((at * 1000.0).round()),
                            args: a.into(),
                            ..Default::default()
                        });
                    }
                }
                tr.gpu_end = end;
            }
        }
    });
}

/// A cooked output read for a load, `bytes` long.
pub(crate) fn load(id: &str, start: f64, bytes: usize) {
    if !on() {
        return;
    }
    let ms = (now() - start).max(0.0);
    LOADS.with(|l| {
        l.borrow_mut()
            .push(span(id, "load", LOAD, start, ms, json!({ "bytes": bytes })))
    });
}

/// CPU work outside the ECS schedule, including polling/committing loads.
pub(crate) fn preparation(name: &str, start: f64) {
    if !on() || start == 0.0 {
        return;
    }
    LOADS.with(|l| {
        l.borrow_mut().push(span(
            name,
            "asset preparation",
            ENGINE,
            start,
            now() - start,
            json!({}),
        ))
    });
}

/// A completed native texture job, timed on its worker, then moved onto
/// the engine clock using the enqueue instant (no host call off-thread).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn texture_work(id: &str, start: f64, offset: f64, ms: f64) {
    if !on() || start == 0.0 {
        return;
    }
    LOADS.with(|l| {
        l.borrow_mut().push(span(
            id,
            "texture transcode",
            TEXTURES,
            start + offset,
            ms,
            json!({}),
        ))
    });
}

/// The start of a span when tracing (0 otherwise, never read).
pub(crate) fn start() -> f64 {
    if on() { now() } else { 0.0 }
}

/// og-lanes' jobs since the last take, moved onto the engine's clock.
fn lanes(tr: &mut Trace) -> Vec<EngineTraceEvent> {
    let taken = og_lanes::take_trace();
    // The lanes' clock against the engine's, read together now.
    let shift = now() - taken.now;
    let mut out = Vec::new();
    for j in taken.jobs {
        let (tid, name) = match j.thread {
            u32::MAX => (LANE_THREADS - 1, "lane (caller)".to_string()),
            n => (LANE_THREADS + n, format!("lane {n}")),
        };
        if tr.named.insert(tid) {
            out.extend(thread_named(tid, &name));
        }
        let site = j.site.map_or("lane", og_lanes::Site::name);
        out.push(span(
            site,
            "lane",
            tid,
            j.start + shift,
            j.ms,
            json!({ "items": j.items }),
        ));
    }
    if taken.dropped > 0 {
        // A process-scoped instant event: the trace says what it lacks.
        out.push(EngineTraceEvent {
            name: "lane jobs not kept".into(),
            ph: "i".into(),
            s: Some("p".into()),
            pid: 1,
            tid: LANE_THREADS - 1,
            ts: Some((now() * 1000.0).round()),
            args: json!({ "dropped": taken.dropped }).into(),
            ..Default::default()
        });
    }
    out
}

/// The spans recorded since the last take as Chrome trace events (their
/// `ts` on the engine's clock, in µs), with the clock's reading now
/// (`now`, ms), so a host places them on its own origin: it adds
/// `(its time now − now) × 1000` to every `ts`. With `last`, the GPU's
/// frames still in flight are waited for first (natively), so the last
/// take misses none; otherwise they arrive in a later take.
pub fn take(engine: u32, last: bool) -> og_api::wire::EngineTraceBatch {
    if last && let Ok(eng) = crate::engine::engine(engine) {
        let frames = eng
            .render
            .borrow_mut()
            .backend
            .as_mut()
            .map(|b| b.gpu_timings(true))
            .unwrap_or_default();
        gpu_frames(engine, &frames);
    }
    let mut events = TRACES.with(|t| {
        let mut t = t.borrow_mut();
        let Some(tr) = t.get_mut(&engine) else {
            return Vec::new();
        };
        let mut events = std::mem::take(&mut tr.events);
        if tr.named.insert(TEXTURES) {
            events.extend(thread_named(TEXTURES, "texture worker"));
        }
        events.extend(lanes(tr));
        events
    });
    events.extend(LOADS.with(|l| std::mem::take(&mut *l.borrow_mut())));
    og_api::wire::EngineTraceBatch { now: now(), events }
}
