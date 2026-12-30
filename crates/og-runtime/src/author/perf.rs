//! The run's performance record (`og run --perf`, the web shell's
//! `perf()`): one fixed-size row of plain counters per
//! frame (drawn, or a frame with nothing to draw it), written into a ring allocated when it is turned on, and a report
//! made from it only when asked (at exit). Measurement only: nothing in the
//! tick reads it. It is the engine's only record of frame times: `og run
//! --json`'s frame figures, `og run --device`'s, the desktop shell's exit
//! report and field telemetry's binned frames ([`take_frames`]) are views
//! of it.
//!
//! A row holds the frame's interval, which its work is part of (a presenting
//! host's, from its display frames' timestamps, `present/pacing.rs`: from
//! this frame's to the next one's, so the row has it once the next is drawn;
//! for a harness's frame, which no display paces, the engine's clock since
//! the frame before it ended: a scripted
//! run's elapsed time is one tick whatever it took), the frame's work (the
//! engine's time from the frame call to the end of its render submission;
//! the rest of the interval passed outside the engine's frame, waiting for
//! the display or for whatever held the host),
//! whether it is a hitch ([`hitch`]), its CPU time per engine stage (ticks, physics, UI, the game's systems,
//! the engine's other systems; between the ticks, the host's pump, which
//! runs the TSX UI, and what only a test run pays, its script's steps and
//! the invariants ([`timed`]); the scene's extraction; the render's wait
//! for the GPU, its sync, its build, its passes' encoding and its submit,
//! from og-render's frame stages; and the rest of the frame's work, which
//! no line names), its GPU time (the frame's span, each pass's time alone,
//! [`og_render::GpuPass::alone`], and the time passes overlapped or the GPU
//! idled), what moved between the CPU and the GPU
//! ([`og_render::traffic`]: bytes uploaded, buffers made, readbacks
//! started, blocking waits for the GPU and pipelines made, each with its
//! call site) and what it drew. The report gives each line's mean, median, p95, p99 and max, flags a line
//! over its budget (the project's `perf.budgets`, passed in), and lists
//! every hitch with its cause: the line that grew most over its own
//! median, or the first-use work named (a pipeline compiled in the frame).
//! A scripted frame's waits for the exact pipelines of its picture, which a
//! player's frame draws on without, are no hitch: they are listed apart.

use og_api::wire::{
    EnginePerfCost, EnginePerfData, EnginePerfHitch, EnginePerfLine, EnginePerfReport,
    EnginePerfSite,
};
use og_core::IdMap;
use og_ecs::World;
use std::cell::RefCell;

/// Rows kept: the last this many frames. A development build keeps a whole
/// match (nine minutes at 60 Hz); a page and a shipped game a short window.
const ROWS: usize = if cfg!(any(target_arch = "wasm32", feature = "publish")) {
    4096
} else {
    32768
};
/// The frames before a row its hitch is judged against: about a second.
const HITCH_WINDOW: usize = 64;
/// The pipelines a frame's line names; the others it counts.
const NAMED: usize = 6;
/// Frames before any is judged a hitch (a first build has none before it).
const HITCH_AFTER: usize = 8;
/// A hitch this long is a long one: a stall the player sees as a freeze.
const LONG_HITCH_MS: f32 = 250.0;
/// The upper edges of [`take_frames`]' bins, ms: 120, 90, 60, 50, 40, 30,
/// 24, 20, 15 and 10 Hz, and 4 Hz; the last bin is everything above.
const FRAME_BINS: [f32; 11] = [
    8.4, 11.2, 16.8, 20.1, 25.1, 33.4, 41.7, 50.1, 66.7, 100.0, 250.0,
];
/// GPU passes told apart (a frame's passes past this go uncounted).
const PASSES: usize = 64;
/// Natively, one frame in this many runs serial while the record is on
/// (`Renderer::set_gpu_serial`): each pass waits for the one before it,
/// so its time alone is its cost even where passes overlap in the other
/// frames. Those frames give only the passes' `(serial)` lines.
const SERIAL_EVERY: u32 = 30;

/// The CPU lines of a row, in report order.
const CPU: [&str; 16] = [
    "cpu ticks",
    "cpu physics",
    "cpu ui",
    "cpu game systems",
    "cpu engine systems",
    "cpu host and tsx ui",
    "cpu script (test only)",
    "cpu invariants (test only)",
    "cpu scene extraction",
    "cpu wait for gpu",
    "cpu wait for display",
    "cpu render sync",
    "cpu render build",
    "cpu render encode",
    "cpu render submit",
    "cpu rest",
];
const TICKS: usize = 0;
const PHYSICS: usize = 1;
const UI: usize = 2;
const GAME: usize = 3;
const ENGINE: usize = 4;
/// The host's pump at a tick boundary: its answers and the TSX UI.
pub(crate) const HOST: usize = 5;
/// The command channel's steps (`--commands`, a `play:` action's callback).
pub(crate) const SCRIPT: usize = 6;
/// The game's and the engine's invariants after a tick and the diagnostics'
/// record of it, which a published game does not have.
pub(crate) const INVARIANTS: usize = 7;
pub(crate) const EXTRACT: usize = 8;
const WAIT: usize = 9;
/// The wait for the surface's next image.
const DISPLAY: usize = 10;
const SYNC: usize = 11;
const BUILD: usize = 12;
const ENCODE: usize = 13;
const SUBMIT: usize = 14;
const REST: usize = 15;
/// The lines that are part of [`TICKS`].
const IN_TICKS: std::ops::RangeInclusive<usize> = PHYSICS..=ENGINE;

#[derive(Clone, Copy)]
struct Row {
    /// The renderer's frame index ([`og_render::FrameStats::frame`]), which
    /// the GPU's timing names when it lands frames later.
    frame: u64,
    tick: u64,
    ticks: u32,
    /// NaN for a frame with no interval (a display's last so far, or
    /// before the clock stopped).
    interval: f32,
    work: f32,
    hitch: bool,
    cpu: [f32; CPU.len()],
    /// NaN until the GPU's timing lands (or where it has none).
    gpu_frame: f32,
    gpu_overlapped: f32,
    gpu_idle: f32,
    gpu: [f32; PASSES],
    /// Each pass's time in flight (begin to end, waits included).
    flight: [f32; PASSES],
    /// Isolated counts never contribute to frame timings or hitches.
    sample: bool,
    /// Only a serial sample also measures isolated pass costs.
    serial: bool,
    compile_us: u32,
    /// The part of `compile_us` only a scripted frame waits.
    script_us: u32,
    /// Fades held at nothing this frame, and whether a pipeline made ahead
    /// of a hidden instance was still compiling (the hold's reason).
    held: u32,
    compiling_ahead: bool,
    traffic: og_render::traffic::Traffic,
    draws: u32,
    triangles: u64,
}

impl Row {
    /// The CPU time the lines name, each moment once.
    fn counted(&self) -> f32 {
        let named = self.cpu.iter().enumerate();
        named
            .filter(|(i, _)| !IN_TICKS.contains(i) && *i != REST)
            .map(|(_, ms)| ms)
            .sum()
    }
}

const EMPTY: Row = Row {
    frame: 0,
    tick: 0,
    ticks: 0,
    interval: f32::NAN,
    work: 0.0,
    hitch: false,
    cpu: [0.0; CPU.len()],
    gpu_frame: f32::NAN,
    gpu_overlapped: f32::NAN,
    gpu_idle: f32::NAN,
    gpu: [f32::NAN; PASSES],
    flight: [f32::NAN; PASSES],
    sample: false,
    serial: false,
    compile_us: 0,
    script_us: 0,
    held: 0,
    compiling_ahead: false,
    traffic: og_render::traffic::EMPTY,
    draws: 0,
    triangles: 0,
};

struct Perf {
    rows: Vec<Row>,
    // Keep three minutes at 144 Hz without extending the large per-pass ring.
    display: Vec<(u64, f32)>,
    display_frames: u64,
    isolate_passes: bool,
    sampled: bool,
    /// The next row's slot, and rows written in all.
    next: usize,
    written: u64,
    /// The row being filled by the ticks before the frame that ends it.
    open: Row,
    /// The worker's frame can finish after the next frame's ticks.
    in_flight: Option<Row>,
    tick_start: f64,
    /// The last display frame's row, until the next one gives its interval.
    shown: Option<usize>,
    /// When the last frame's row closed (engine clock).
    last_frame: f64,
    /// GPU pass names, in order of first sight; a row's `gpu[i]` is pass i's.
    passes: Vec<String>,
    /// The frames since the last [`take_frames`], binned.
    binned: Binned,
    /// What the frames that waited for a pipeline waited to draw, by the
    /// frame's number in its traffic ([`waited_to_draw`]).
    waited: Vec<(u64, String)>,
}

impl Perf {
    fn rendered(&mut self) -> &mut Row {
        self.in_flight.as_mut().unwrap_or(&mut self.open)
    }

    /// Gives the frame in `slot` its interval: whether it is a hitch, by
    /// the frames before it, and its place in the binned frames.
    fn interval(&mut self, slot: usize, ms: f32) {
        let row = &mut self.rows[slot];
        row.interval = ms;
        if row.sample {
            return;
        }
        let row = *row;
        let mut before = [0.0f32; HITCH_WINDOW];
        let mut n = 0;
        for back in 1..ROWS.min(self.written as usize) {
            let r = &self.rows[(slot + ROWS - back) % ROWS];
            if !r.sample && r.interval.is_finite() {
                before[n] = r.interval;
                n += 1;
                if n == HITCH_WINDOW {
                    break;
                }
            }
        }
        // A player's frame has the interval without a script's waits.
        let hitch = hitch(ms - row.script_us as f32 / 1000.0, &before[..n]);
        self.rows[slot].hitch = hitch;
        let b = &mut self.binned;
        b.interval[bin(ms)] += 1;
        b.work[bin(row.work)] += 1;
        b.count += 1;
        b.ms += f64::from(ms);
        b.hitches += u32::from(hitch);
        b.long += u32::from(hitch && ms >= LONG_HITCH_MS);
        b.max = b.max.max(ms);
    }
}

/// Frames binned by interval and by work ([`take_frames`]): field
/// telemetry's `frames`.
#[derive(Clone, Copy, Default)]
struct Binned {
    interval: [u32; FRAME_BINS.len() + 1],
    work: [u32; FRAME_BINS.len() + 1],
    count: u32,
    ms: f64,
    hitches: u32,
    long: u32,
    max: f32,
}

fn bin(ms: f32) -> usize {
    FRAME_BINS
        .iter()
        .position(|&edge| ms <= edge)
        .unwrap_or(FRAME_BINS.len())
}

/// A frame is a hitch when its interval is more than twice the median of
/// the [`HITCH_WINDOW`] real frames before it (at least [`HITCH_AFTER`]
/// of them): the one definition every view of the record counts.
fn hitch(interval: f32, before: &[f32]) -> bool {
    if before.len() < HITCH_AFTER || !interval.is_finite() {
        return false;
    }
    let mut v = [0.0f32; HITCH_WINDOW];
    let v = &mut v[..before.len()];
    v.copy_from_slice(before);
    v.sort_by(f32::total_cmp);
    interval > 2.0 * v[v.len() / 2]
}

thread_local! {
    static PERF: RefCell<IdMap<u32, Perf>> = const { RefCell::new(IdMap::new()) };
}

fn now() -> f64 {
    crate::author::probe::now_ms()
}

fn on() -> bool {
    PERF.with(|p| !p.borrow().is_empty())
}

fn recording(engine: u32) -> bool {
    PERF.with(|p| p.borrow().contains_key(&engine))
}

pub(crate) fn continuous_counts(engine: u32) -> bool {
    PERF.with(|p| p.borrow().get(&engine).is_some_and(|pf| !pf.isolate_passes))
}

pub(crate) fn dispatched(engine: u32) {
    PERF.with(|p| {
        if let Some(pf) = p.borrow_mut().get_mut(&engine) {
            pf.in_flight = Some(std::mem::replace(&mut pf.open, EMPTY));
        }
    });
}

/// Also sample the first drawn frame, even when recording starts mid-run.
pub(crate) fn sample(engine: u32, stats: &og_render::FrameStats) -> bool {
    PERF.with(|p| {
        let mut p = p.borrow_mut();
        let Some(pf) = p.get_mut(&engine) else {
            return false;
        };
        let sample = pf.isolate_passes
            && (!pf.sampled
                || sampled_serial(stats)
                || (stats.frame + 1).is_multiple_of(u64::from(SERIAL_EVERY)));
        pf.rendered().sample = sample;
        sample
    })
}

/// Names what the frame of `traffic` waited longest for a pipeline to draw
/// ([`og_render::traffic::Traffic::waited`]).
#[cfg(not(feature = "publish"))]
pub(crate) fn waited_to_draw(
    engine: u32,
    traffic: &og_render::traffic::Traffic,
    name: impl FnOnce([usize; 2]) -> Option<String>,
) {
    PERF.with(|p| {
        if let Some(pf) = p.borrow_mut().get_mut(&engine)
            && let Some(name) = traffic.waited.and_then(name)
        {
            pf.waited.push((traffic.frame, name));
        }
    });
}

/// Turns an engine's record on (a fresh ring) or off.
pub fn set(engine: u32, on: bool, isolate_passes: bool) {
    PERF.with(|p| {
        let mut p = p.borrow_mut();
        if on {
            p.insert(
                engine,
                Perf {
                    rows: vec![EMPTY; ROWS],
                    display: Vec::new(),
                    display_frames: 0,
                    isolate_passes: isolate_passes
                        && !cfg!(any(target_arch = "wasm32", feature = "publish")),
                    sampled: false,
                    next: 0,
                    written: 0,
                    open: EMPTY,
                    in_flight: None,
                    tick_start: 0.0,
                    shown: None,
                    // The first frame's interval runs from here: a first
                    // build is a hitch like any other.
                    last_frame: now(),
                    passes: Vec::with_capacity(PASSES),
                    binned: Binned::default(),
                    waited: Vec::new(),
                },
            );
        } else {
            p.remove(&engine);
        }
        // The renderer's traffic belongs to the process: counted while any
        // engine records.
        og_render::traffic::set_clock((!p.is_empty()).then(crate::author::probe::render_clock));
        // Natively a frame in SERIAL_EVERY runs serial, unless the run is
        // serial throughout (`og run --gpu-serial`). On the web a submit
        // does not wait for the GPU, so no frame there is serial.
        #[cfg(not(any(target_arch = "wasm32", feature = "publish")))]
        if !whole_run_serial() {
            og_render::Renderer::set_gpu_serial(if p.values().any(|p| p.isolate_passes) {
                SERIAL_EVERY
            } else {
                0
            });
        }
    });
}

pub(crate) fn before_tick(engine: u32) {
    if !on() {
        return;
    }
    let at = now();
    PERF.with(|p| {
        if let Some(pf) = p.borrow_mut().get_mut(&engine) {
            pf.tick_start = at;
        }
    });
}

// The benchmark runs one engine on the host thread. A join can occur inside
// a script callback: charge it only to the wait, never subtract it as test work.
#[cfg(feature = "frame-bench")]
pub(crate) mod bench {
    use std::cell::Cell;

    thread_local! {
        static TIMES: Cell<[f64; 3]> = const { Cell::new([0.0; 3]) };
    }

    pub(crate) fn time<T>(line: usize, f: impl FnOnce() -> T) -> T {
        let before = TIMES.get();
        let start = super::now();
        let result = f();
        let mut after = TIMES.get();
        let nested = after.iter().sum::<f64>() - before.iter().sum::<f64>();
        let end = super::now();
        after[line] += (end - start - nested).max(0.0);
        og_lanes::bench::span(["script", "checks", "join"][line], start, end);
        TIMES.set(after);
        result
    }

    pub(crate) fn boundary() {
        let [script, checks, wait] = TIMES.take();
        eprintln!("@boundary {} {script} {checks} {wait}", super::now());
    }
}

/// Runs `f` and adds its time to `line` of the engine's open row, less what
/// the other lines took within it, so no two lines count the same time.
pub(crate) fn timed<T>(engine: u32, line: usize, f: impl FnOnce() -> T) -> T {
    if !recording(engine) {
        #[cfg(feature = "frame-bench")]
        if matches!(line, SCRIPT | INVARIANTS) {
            return bench::time(line - SCRIPT, f);
        }
        return f();
    }
    let counted = || PERF.with(|p| p.borrow().get(&engine).map_or(0.0, |pf| pf.open.counted()));
    let (start, before) = (now(), counted());
    let out = f();
    let own = (now() - start) as f32 - (counted() - before);
    PERF.with(|p| {
        if let Some(pf) = p.borrow_mut().get_mut(&engine) {
            pf.open.cpu[line] += own.max(0.0);
        }
    });
    out
}

/// The tick that just ran: its whole time, and its systems' by stage.
pub(crate) fn after_tick(engine: u32, world: &World) {
    if !on() {
        return;
    }
    let end = now();
    PERF.with(|p| {
        let mut p = p.borrow_mut();
        let Some(pf) = p.get_mut(&engine) else {
            return;
        };
        let row = &mut pf.open;
        row.cpu[TICKS] += (end - pf.tick_start) as f32;
        row.ticks += 1;
        world.each_system_ms(world.time().tick.saturating_sub(1), |name, ms| {
            let line = if name.starts_with("og.physics") {
                PHYSICS
            } else if name.starts_with("og.ui") {
                UI
            } else if name.starts_with("og.") {
                ENGINE
            } else {
                GAME
            };
            row.cpu[line] += ms as f32;
        });
    });
}

/// The frame's render stages (og-render's frame stages), into its row:
/// the wait for the GPU, the sync, the encode and the submit by name; the
/// rest is the build.
pub(crate) fn stages(engine: u32, stages: &[og_render::PassTiming]) {
    if !on() {
        return;
    }
    PERF.with(|p| {
        let mut p = p.borrow_mut();
        let Some(pf) = p.get_mut(&engine) else {
            return;
        };
        let row = pf.rendered();
        for stage in stages {
            let line = match stage.name.as_str() {
                "wait for frame N-2" => WAIT,
                "acquire surface" => DISPLAY,
                "sync" => SYNC,
                "graph encode" => ENCODE,
                "submit" => SUBMIT,
                _ => BUILD,
            };
            row.cpu[line] += stage.ms as f32;
        }
    });
}

/// The fades the frame held for pipelines (present/reveal.rs), into its
/// row: what a spawn's first frames still wait for.
pub(crate) fn held(engine: u32, compiling_ahead: bool, fades: u32) {
    if !on() {
        return;
    }
    PERF.with(|p| {
        if let Some(pf) = p.borrow_mut().get_mut(&engine) {
            let row = pf.rendered();
            row.held = fades;
            row.compiling_ahead = compiling_ahead;
        }
    });
}

/// A frame: closes its row with the render's numbers, and fills
/// the rows of the frames the GPU's timing names. `host_interval` is a
/// presenting host's time since its last drawn frame, that frame's interval
/// (0: none, the first after a resume); `None` for a harness's frame, whose
/// interval is the engine's clock since the last row. `work_ms` is the frame's work.
#[allow(clippy::too_many_arguments)]
pub(crate) fn frame(
    engine: u32,
    tick: u64,
    host_interval: Option<f64>,
    work_ms: f64,
    render_ms: f64,
    passes: &[og_render::PassTiming],
    gpu: &[og_render::GpuFrame],
    stats: &og_render::FrameStats,
) {
    if !on() {
        return;
    }
    PERF.with(|p| {
        let mut p = p.borrow_mut();
        let Some(pf) = p.get_mut(&engine) else {
            return;
        };
        let at = now();
        let mut row = pf
            .in_flight
            .take()
            .unwrap_or_else(|| std::mem::replace(&mut pf.open, EMPTY));
        pf.sampled |= row.sample;
        row.frame = stats.frame;
        row.serial = sampled_serial(stats);
        row.tick = tick;
        row.work = work_ms as f32;
        // A display's time since its last frame is that frame's: this one's
        // work comes after it.
        if let Some(ms) = host_interval
            && let Some(shown) = pf.shown.take()
            && ms > 0.0
        {
            pf.interval(shown, ms as f32);
            if !pf.rows[shown].sample {
                pf.display_frames += 1;
                if pf.display.len() < 32768 {
                    pf.display.push((pf.rows[shown].tick, ms as f32));
                }
            }
        }
        let since = (at - std::mem::replace(&mut pf.last_frame, at)) as f32;
        // Without the renderer's stages (a backend that keeps none), the
        // passes' encoding and the rest of the render call.
        let staged: f32 = row.cpu[WAIT..=SUBMIT].iter().sum();
        if staged == 0.0 {
            let encode: f64 = passes.iter().map(|p| p.ms).sum();
            row.cpu[ENCODE] = encode as f32;
            row.cpu[BUILD] = (render_ms - encode).max(0.0) as f32;
        }
        row.cpu[REST] = (row.work - row.counted()).max(0.0);
        row.compile_us = stats.compile_wait_us;
        row.script_us = stats.script_wait_us;
        row.traffic = stats.traffic;
        row.draws = stats.draw_calls;
        row.triangles = stats.triangles;
        let slot = pf.next;
        pf.rows[slot] = row;
        pf.next = (slot + 1) % ROWS;
        pf.written += 1;
        if host_interval.is_some() {
            pf.shown = Some(slot);
        } else {
            pf.interval(slot, since);
        }
        for f in gpu {
            let Some(i) = (1..=ROWS.min(pf.written as usize))
                .map(|back| (pf.next + ROWS - back) % ROWS)
                .take(16)
                .find(|&i| pf.rows[i].frame == f.frame)
            else {
                continue;
            };
            pf.rows[i].gpu_frame = f.ms() as f32;
            pf.rows[i].gpu_overlapped = f.overlapped_ms() as f32;
            pf.rows[i].gpu_idle = f.idle as f32;
            for pass in &f.passes {
                let (Some(ms), Some(flight)) = (pass.ms(), pass.in_flight_ms()) else {
                    continue;
                };
                let k = match pf.passes.iter().position(|n| *n == pass.name) {
                    Some(k) => k,
                    None if pf.passes.len() < PASSES => {
                        pf.passes.push(pass.name.clone());
                        pf.passes.len() - 1
                    }
                    None => continue,
                };
                let add = |cell: &mut f32, ms: f64| {
                    *cell = if cell.is_nan() {
                        ms as f32
                    } else {
                        *cell + ms as f32
                    }
                };
                add(&mut pf.rows[i].gpu[k], ms);
                add(&mut pf.rows[i].flight[k], flight);
            }
        }
    });
}

/// Whether `stats` is one of the record's sampled serial frames
/// ([`SERIAL_EVERY`]), not a run serial throughout: its times are not a
/// real frame's.
pub(crate) fn sampled_serial(stats: &og_render::FrameStats) -> bool {
    stats.serial && !whole_run_serial()
}

/// Whether every frame of the run is serial (`og run --gpu-serial`,
/// OG_GPU_SERIAL=1): its lines are those frames', as they are.
fn whole_run_serial() -> bool {
    cfg!(not(target_arch = "wasm32")) && std::env::var("OG_GPU_SERIAL").is_ok_and(|v| v == "1")
}

/// A report line: its name and how a row gives its value.
type Line = (String, Box<dyn Fn(&Row) -> f32>);

/// One line's values over the rows that have it, sorted.
fn sorted(values: impl Iterator<Item = f32>) -> Vec<f32> {
    let mut v: Vec<f32> = values.filter(|x| x.is_finite()).collect();
    v.sort_by(f32::total_cmp);
    v
}

fn at(v: &[f32], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    f64::from(v[((v.len() - 1) as f64 * q).round() as usize])
}

fn r2(x: f64) -> f64 {
    // + 0.0: a pass that only ever overlapped reads 0, not -0.
    (x * 100.0).round() / 100.0 + 0.0
}

/// The report of the rows recorded so far, as typed data and text:
/// `{ json, text }`. `budgets` maps a line name to the most
/// milliseconds its median may take (`"gpu frame"`, `"gpu <pass>"`, a
/// [`CPU`] line, `"frame interval"`); a line over its budget is flagged.
pub fn report(
    engine: u32,
    budgets: &std::collections::BTreeMap<String, f64>,
) -> og_api::wire::EnginePerfReport {
    PERF.with(|p| {
        let p = p.borrow();
        let Some(pf) = p.get(&engine) else {
            return EnginePerfReport { json: None, text: "perf: not recording".into() };
        };
        let n = (pf.written as usize).min(ROWS);
        let all: Vec<&Row> = (0..n).map(|k| &pf.rows[(pf.next + ROWS - n + k) % ROWS]).collect();
        let (samples, rows): (Vec<&Row>, Vec<&Row>) = all.into_iter().partition(|r| r.sample);
        let serial_rows: Vec<_> = samples.iter().copied().filter(|r| r.serial).collect();
        let counts = if pf.isolate_passes { &samples } else { &rows };
        let n = rows.len();
        // The lines: name and each row's value.
        let mut lines: Vec<Line> = vec![
            ("frame interval".into(), Box::new(|r: &Row| r.interval)),
            ("frame work".into(), Box::new(|r: &Row| r.work)),
            (
                "frame work without tests".into(),
                Box::new(|r: &Row| r.work - r.cpu[SCRIPT] - r.cpu[INVARIANTS]),
            ),
            (
                "outside the frame".into(),
                Box::new(|r: &Row| {
                    let outside = r.interval - r.work;
                    if outside < 0.0 { 0.0 } else { outside }
                }),
            ),
            ("gpu frame".into(), Box::new(|r: &Row| r.gpu_frame)),
            ("gpu overlapped".into(), Box::new(|r: &Row| r.gpu_overlapped)),
            ("gpu idle".into(), Box::new(|r: &Row| r.gpu_idle)),
        ];
        for (i, name) in CPU.iter().enumerate() {
            lines.push(((*name).into(), Box::new(move |r: &Row| r.cpu[i])));
        }
        for (i, name) in pf.passes.iter().enumerate() {
            lines.push((format!("gpu {name}"), Box::new(move |r: &Row| r.gpu[i])));
        }
        for (i, name) in pf.passes.iter().enumerate() {
            lines.push((format!("gpu {name} (in flight)"), Box::new(move |r: &Row| r.flight[i])));
        }
        // What moved between the CPU and the GPU: two times (the frame's
        // blocking waits for the GPU, and its pipelines made), then counts.
        let us = |x: u32| x as f32 / 1000.0;
        lines.push(("cpu blocking gpu waits".into(), Box::new(move |r: &Row| us(r.traffic.wait_us))));
        lines.push(("cpu pipelines made".into(), Box::new(move |r: &Row| us(r.traffic.pipeline_us))));
        let times = lines.len();
        lines.push(("upload kb".into(), Box::new(|r: &Row| r.traffic.upload_bytes as f32 / 1024.0)));
        lines.push(("uploads".into(), Box::new(|r: &Row| r.traffic.uploads as f32)));
        lines.push(("buffers made".into(), Box::new(|r: &Row| r.traffic.buffers as f32)));
        lines.push(("buffer kb made".into(), Box::new(|r: &Row| r.traffic.buffer_bytes as f32 / 1024.0)));
        lines.push(("readbacks".into(), Box::new(|r: &Row| r.traffic.readbacks as f32)));
        lines.push(("blocking gpu waits".into(), Box::new(|r: &Row| r.traffic.waits as f32)));
        lines.push(("pipelines made".into(), Box::new(|r: &Row| r.traffic.pipelines as f32)));
        lines.push(("fades held".into(), Box::new(|r: &Row| r.held as f32)));
        lines.push((
            "frames compiling ahead".into(),
            Box::new(|r: &Row| f32::from(u8::from(r.compiling_ahead))),
        ));
        // Lines that are another line's consequence, never a hitch's cause:
        // the interval itself, the GPU's whole frame and overlap, the
        // CPU's wait for the GPU, and the pipelines made, on their workers'
        // time (what the frame waited for one is named apart).
        // Under `--gpu-serial` every pass waits for the GPU as it encodes,
        // so the encode is the GPU's time too.
        let serial = whole_run_serial();
        let effect = |name: &str| {
            matches!(name, "frame interval" | "frame work" | "frame work without tests" | "gpu frame" | "gpu overlapped" | "cpu wait for gpu" | "cpu pipelines made")
                || (serial && name == "cpu render encode")
        };
        let count_start = lines.len();
        lines.push(("draw calls".into(), Box::new(|r: &Row| r.draws as f32)));
        lines.push(("triangles".into(), Box::new(|r: &Row| r.triangles as f32)));
        let values = |i: usize, f: &dyn Fn(&Row) -> f32| {
            let source = if i >= count_start { counts } else { &rows };
            sorted(source.iter().map(|r| f(r)))
        };
        let medians: Vec<f64> = lines
            .iter()
            .enumerate()
            .map(|(i, (_, f))| at(&values(i, f), 0.5))
            .collect();
        let mut out_lines = Vec::new();
        let mut text = match og_probe::BUILD {
            "dev" | "iterate" => format!("NOT A RELEASE BUILD ({}): these CPU times say nothing of a shipped game's\n", og_probe::BUILD),
            _ => String::new(),
        };
        if pf.written as usize > ROWS {
            text += &format!("only the last {ROWS} of {} frames: measure a shorter run\n", pf.written);
        }
        text += &format!("og perf: {n} frames\n{:<34} {:>9} {:>9} {:>9}  budget\n", "line", "median", "p95", "max");
        let ticks: u64 = rows.iter().map(|r| u64::from(r.ticks)).sum();
        let frame_median = medians[0].max(1e-6);
        for (i, ((name, f), &median)) in lines.iter().zip(&medians).enumerate() {
            if i == count_start && counts.is_empty() {
                text += "draw calls and triangles: no count samples\n";
            } else if i == count_start && pf.isolate_passes {
                text += &format!("draw calls and triangles: {} separate samples, excluded from frame times\n", counts.len());
            }
            let v = values(i, f);
            if v.is_empty() {
                continue;
            }
            let budget = budgets.get(name).copied();
            let over = budget.is_some_and(|b| median > b);
            let (p95, max) = (at(&v, 0.95), at(&v, 1.0));
            let mean = v.iter().map(|&x| f64::from(x)).sum::<f64>() / v.len() as f64;
            // Every measured line is in the JSON, a near-zero one too (a
            // playtest's timings read the submit and the sync from it); the
            // text leaves out what stayed under 0.05 ms and never reached 1.
            out_lines.push(EnginePerfLine {
                line: name.clone(), mean: r2(mean), median: r2(median), p95: r2(p95),
                p99: r2(at(&v, 0.99)), max: r2(max), frames: v.len() as u32,
                share: r2(median / frame_median), budget, over,
            });
            if median < 0.05 && max < 1.0 && budget.is_none() {
                continue;
            }
            text += &format!(
                "{:<34} {:>9.2} {:>9.2} {:>9.2}  {}\n",
                name,
                r2(median),
                r2(p95),
                r2(max),
                match budget {
                    Some(b) if over => format!("OVER {b}"),
                    Some(b) => format!("ok {b}"),
                    None => String::new(),
                }
            );
        }
        // Each pass's cost in isolation, from the serial frames: what the
        // real frame's overlapped time is made of, pass by pass.
        let mut costs = Vec::new();
        if !serial_rows.is_empty() {
            // A serial frame times a pass in parts (`"main: opaque"`): the
            // pass's own line is all of them together.
            let part = |k: usize| {
                let whole = pf.passes[k].split_once(": ").map(|(whole, _)| whole);
                whole.filter(|whole| pf.passes.iter().any(|n| n == whole))
            };
            let mut total = 0.0;
            for (i, name) in pf.passes.iter().enumerate() {
                let own: Vec<usize> = (0..pf.passes.len())
                    .filter(|&k| k == i || part(k) == Some(name.as_str()))
                    .collect();
                let sum = |r: &&Row| {
                    let timed = own.iter().map(|&k| r.gpu[k]).filter(|ms| ms.is_finite());
                    timed.reduce(|a, b| a + b).unwrap_or(f32::NAN)
                };
                let v = sorted(serial_rows.iter().map(sum));
                if !v.is_empty() {
                    let median = at(&v, 0.5);
                    if part(i).is_none() {
                        total += median;
                    }
                    costs.push((name.as_str(), median, at(&v, 1.0)));
                }
            }
            costs.sort_by(|a, b| b.1.total_cmp(&a.1));
            let gpu_frame = medians[lines.iter().position(|(name, _)| name == "gpu frame").unwrap_or(0)];
            text += &format!(
                "gpu cost per pass, alone ({} serial frames, one in {SERIAL_EVERY}): {total:.2} ms in all, the real frame {gpu_frame:.2} ms\n",
                serial_rows.len()
            );
            for (name, median, max) in costs.iter().filter(|c| c.1 >= 0.05) {
                text += &format!(
                    "  {name:<32} {:>9.2} {:>9.2}  {:>4.0}%\n",
                    r2(*median),
                    r2(*max),
                    100.0 * median / total.max(1e-6)
                );
            }
        }
        let costs: Vec<EnginePerfCost> = costs
            .iter()
            .map(|(name, median, max)| EnginePerfCost { pass: (*name).into(), median: r2(*median), max: r2(*max) })
            .collect();
        // Hitches: each with the line that grew most over its median, or
        // the pipeline compiled in it.
        let made = og_render::traffic::made();
        // The pipelines a frame made, each by how it differs from the likest
        // made before it: the feature that turned on or off.
        let pipelines = |t: &og_render::traffic::Traffic| {
            let mut told: Vec<String> = Vec::new();
            for m in made.iter().filter(|m| m.frame == t.frame) {
                let one = match m.told_from(&made) {
                    Some(how) if !how.is_empty() => format!("{} {how}", m.label),
                    _ => m.label.clone(),
                };
                if !told.contains(&one) {
                    told.push(one);
                }
            }
            let more = told.len().saturating_sub(NAMED);
            told.truncate(NAMED);
            let mut text = format!("{} pipelines made", t.pipelines);
            if !told.is_empty() {
                text += &format!(" ({})", told.join("; "));
            }
            if more > 0 {
                text += &format!(" and {more} more");
            }
            text
        };
        let mut hitches = Vec::new();
        for r in &rows {
            if !r.hitch {
                continue;
            }
            let compile_us = r.compile_us.saturating_sub(r.script_us);
            let mut cause = if compile_us > 1000 {
                format!("pipeline compile {:.1} ms", f64::from(compile_us) / 1000.0)
            } else if r.script_us > 1000 {
                // Its render lines hold the wait, so none of them tells.
                format!("{:.1} ms beside a script wait", f64::from(r.interval - us(r.script_us)))
            } else {
                lines[..times]
                    .iter()
                    .zip(&medians)
                    .filter(|((name, _), _)| !effect(name))
                    .map(|((name, f), m)| (name.as_str(), f64::from(f(r)) - m))
                    .filter(|(_, d)| d.is_finite())
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map_or("unknown".into(), |(name, d)| format!("{name} +{d:.1} ms"))
            };
            // The first-use work the frame did, named: a frame after load
            // or Play has no steady median to stand out from.
            let t = &r.traffic;
            let mut work = Vec::new();
            if t.pipelines > 0 {
                work.push(pipelines(t));
            }
            if t.buffers > 0 {
                work.push(format!("{} buffers made ({} kb)", t.buffers, t.buffer_bytes / 1024));
            }
            if t.waits > 0 {
                work.push(format!("{} blocking gpu waits ({:.1} ms)", t.waits, us(t.wait_us)));
            }
            if t.upload_bytes >= 1 << 20 {
                work.push(format!("{} kb uploaded", t.upload_bytes / 1024));
            }
            if !work.is_empty() {
                cause += &format!("; {}", work.join(", "));
            }
            hitches.push(EnginePerfHitch { tick: r.tick as f64, interval: r2(f64::from(r.interval)), work: r2(f64::from(r.work)), ticks: r.ticks, cause });
        }
        text += &format!(
            "hitches (interval over 2x the median of the {HITCH_WINDOW} frames before it): {}\n",
            hitches.len()
        );
        for h in hitches.iter().take(40) {
            text += &format!(
                "  tick {:>7}  {:>8.2} ms  {} ticks  work {:.2} ms  {}\n",
                h.tick, h.interval, h.ticks, h.work, h.cause
            );
        }
        let script_waits: Vec<EnginePerfHitch> = (rows.iter().filter(|r| r.script_us > 1000))
            .map(|r| EnginePerfHitch {
                tick: r.tick as f64,
                interval: r2(f64::from(r.interval)),
                work: r2(f64::from(r.work)),
                ticks: r.ticks,
                cause: {
                    let drawn = pf.waited.iter().find(|(frame, _)| *frame == r.traffic.frame);
                    let drawn = drawn.map_or(String::new(), |(_, name)| format!(" to draw {name}"));
                    format!("waited {:.1} ms{drawn}; {}", us(r.script_us), pipelines(&r.traffic))
                },
            })
            .collect();
        if !script_waits.is_empty() {
            text += &format!(
                "script waits (a scripted frame waits for the exact pipelines of its picture; a player's draws on without, so these are no hitches): {}\n",
                script_waits.len()
            );
            for h in script_waits.iter().take(40) {
                text += &format!("  tick {:>7}  {:>8.2} ms  {} ticks  work {:.2} ms  {}\n", h.tick, h.interval, h.ticks, h.work, h.cause);
            }
        }
        let (sites, sites_text) = sites(n);
        text += &sites_text;
        let json = Some(EnginePerfData {
            build: og_api::wire::BuildProfile::parse(og_probe::BUILD).expect("BUILD names a BuildProfile"),
            display_frames: pf.display_frames as f64,
            display_samples: pf.display.iter().map(|&(tick, interval)| og_api::wire::DisplaySample {
                tick: tick as f64, interval: f64::from(interval),
            }).collect(),
            frames: n as u32, ticks: ticks as f64, lines: out_lines, costs, hitches, script_waits, sites,
            draws: (!counts.is_empty()).then(|| r2(medians[count_start])),
            triangles: (!counts.is_empty()).then(|| r2(medians[count_start + 1])),
        });
        EnginePerfReport { json, text }
    })
}

/// The frames recorded since the last call, binned (field telemetry's
/// `frames`), as a typed record, or `None` while the
/// record is off. Only real frames with an interval count; the counts
/// start again.
pub fn take_frames(engine: u32) -> Option<og_api::wire::EnginePerfFrames> {
    PERF.with(|p| {
        let mut p = p.borrow_mut();
        let pf = p.get_mut(&engine)?;
        let b = std::mem::take(&mut pf.binned);
        Some(og_api::wire::EnginePerfFrames {
            count: b.count,
            ms: b.ms.round(),
            bins: FRAME_BINS
                .iter()
                .map(|&e| f64::from(e))
                .map(|e| (e * 10.0).round() / 10.0)
                .collect(),
            interval: b.interval.to_vec(),
            work: b.work.to_vec(),
            hitches: b.hitches,
            long_hitches: b.long,
            max: (f64::from(b.max) * 10.0).round() / 10.0,
        })
    })
}

/// The renderer's call sites that moved data, for the report: the
/// biggest uploaders and buffer makers, every blocking wait and readback,
/// and the pipelines made after the first frames (late: a frame waited or
/// will wait for them). `frames` is the record's, for per-frame bytes.
fn sites(frames: usize) -> (Vec<EnginePerfSite>, String) {
    use og_render::traffic::{Kind, Site};
    let mut all: Vec<Site> = Vec::new();
    let lost = og_render::traffic::each_site(|s| all.push(*s));
    let frames = frames.max(1) as f64;
    let name = |s: &Site| {
        let file = s.at.file();
        let file = file.rsplit_once("src/").map_or(file, |(_, f)| f);
        match s.name() {
            "" => format!("{file}:{}", s.at.line()),
            label => format!("{label} ({file}:{})", s.at.line()),
        }
    };
    let mut out = Vec::new();
    let mut text = String::new();
    // `steady`: Some(true) only sites still moving after the first frames
    // (late, per frame), Some(false) only those done by then (load), None
    // every site.
    let mut section = |title: &str,
                       kind: Kind,
                       steady: Option<bool>,
                       key: fn(&Site) -> f64,
                       take: usize| {
        let mut v: Vec<&Site> = all
            .iter()
            .filter(|s| s.kind == kind && steady.is_none_or(|on| (s.last_frame > 2) == on))
            .collect();
        v.sort_by(|a, b| key(b).total_cmp(&key(a)));
        if v.is_empty() {
            return;
        }
        let total: u64 = v.iter().map(|s| s.bytes).sum();
        text += &format!(
            "{title} ({} sites, {:.1} MB)\n",
            v.len(),
            total as f64 / 1048576.0
        );
        for s in v.iter().take(take) {
            let site = name(s);
            text += &format!(
                "  {site:<60} {:>8} calls {:>10.1} MB {:>10.1} kb/frame {:>8.1} ms  frames {}..{}\n",
                s.count,
                s.bytes as f64 / 1048576.0,
                s.bytes as f64 / 1024.0 / frames,
                s.ms,
                s.first_frame,
                s.last_frame
            );
            out.push(EnginePerfSite {
                kind: format!("{kind:?}").to_lowercase(),
                site,
                count: s.count as f64,
                bytes: s.bytes as f64,
                ms: r2(s.ms),
                first_frame: s.first_frame as f64,
                last_frame: s.last_frame as f64,
                late: s.last_frame > 2,
            });
        }
    };
    section(
        "uploads in steady play, by bytes",
        Kind::Upload,
        Some(true),
        |s| s.bytes as f64,
        12,
    );
    section(
        "uploads at load only, by bytes",
        Kind::Upload,
        Some(false),
        |s| s.bytes as f64,
        12,
    );
    section(
        "buffers made, by bytes",
        Kind::Buffer,
        None,
        |s| s.bytes as f64,
        16,
    );
    section("readbacks", Kind::Readback, None, |s| s.count as f64, 12);
    section(
        "blocking gpu waits, by time",
        Kind::Wait,
        None,
        |s| s.ms,
        12,
    );
    // The latest first: the ones a played frame waited for, not the many
    // a loading screen's frames made ahead.
    section(
        "pipelines made after the first frames",
        Kind::Pipeline,
        Some(true),
        |s| s.last_frame as f64 + s.ms.min(999.0) / 1000.0,
        24,
    );
    if lost > 0 {
        text += &format!("({lost} events past the site table)\n");
    }
    (out, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(any(target_arch = "wasm32", feature = "publish")))]
    #[test]
    fn sampled_counts_and_frame_times_do_not_mix() {
        const ENGINE: u32 = u32::MAX - 2;
        set(ENGINE, true, true);
        let empty = report(ENGINE, &Default::default());
        assert!(empty.text.contains("no count samples"));
        let empty = empty.json.unwrap();
        assert_eq!((empty.draws, empty.triangles), (None, None));
        for i in 9..31 {
            let stats = og_render::FrameStats {
                frame: i,
                draw_calls: if i == 9 || i == 29 { 17 } else { 2 },
                triangles: if i == 9 || i == 29 { 991 } else { 3 },
                ..Default::default()
            };
            let work = if sample(ENGINE, &stats) { 300.0 } else { 8.0 };
            frame(ENGINE, i, None, work, 0.0, &[], &[], &stats);
            if i == 9 {
                let one = report(ENGINE, &Default::default()).json.unwrap();
                assert_eq!((one.draws, one.triangles), (Some(17.0), Some(991.0)));
            }
        }
        let data = report(ENGINE, &Default::default()).json.unwrap();
        set(ENGINE, false, false);
        assert_eq!(
            (data.frames, data.draws, data.triangles),
            (20, Some(17.0), Some(991.0))
        );
        let line = |name| data.lines.iter().find(|l| l.line == name).unwrap();
        assert_eq!(line("triangles").frames, 2);
        assert_eq!(line("frame work").max, 8.0);
    }

    #[test]
    fn a_scripts_wait_for_pipelines_is_listed_apart_from_the_hitches() {
        const ENGINE: u32 = u32::MAX;
        set(ENGINE, true, false);
        let mut tick = 0;
        let mut since = 0.0;
        let mut drawn = |interval: f64, compile_ms: u32, script_ms: u32| {
            tick += 1;
            let traffic = og_render::traffic::Traffic {
                frame: tick,
                waited: (script_ms > 0).then_some([3, 5]),
                ..Default::default()
            };
            waited_to_draw(ENGINE, &traffic, |what| {
                (what == [3, 5]).then(|| format!("gate-{tick}"))
            });
            let stats = og_render::FrameStats {
                traffic,
                frame: tick,
                compile_wait_us: compile_ms * 1000,
                script_wait_us: script_ms * 1000,
                ..Default::default()
            };
            frame(
                ENGINE,
                tick,
                Some(std::mem::replace(&mut since, interval)),
                interval,
                0.0,
                &[],
                &[],
                &stats,
            );
        };
        (0..HITCH_WINDOW).for_each(|_| drawn(10.0, 0, 0));
        drawn(500.0, 490, 490); // 65: all of it the script's
        drawn(500.0, 490, 0); // 66: a player's frame would wait too
        drawn(500.0, 490, 400); // 67: 100 ms are left without the script's
        drawn(10.0, 0, 0);
        let made = report(ENGINE, &Default::default());
        set(ENGINE, false, false);
        let data = made.json.unwrap();
        let ticks = |list: &[EnginePerfHitch]| list.iter().map(|h| h.tick).collect::<Vec<_>>();
        assert_eq!(ticks(&data.hitches), [66.0, 67.0]);
        assert_eq!(ticks(&data.script_waits), [65.0, 67.0]);
        assert!(
            data.hitches[1]
                .cause
                .starts_with("pipeline compile 90.0 ms")
        );
        assert!(
            data.script_waits[1]
                .cause
                .starts_with("waited 400.0 ms to draw gate-67;")
        );
    }

    #[test]
    fn a_displays_hitch_is_the_frame_that_worked_or_the_time_outside_it() {
        const ENGINE: u32 = u32::MAX - 1;
        set(ENGINE, true, false);
        // Each frame's work, and the display's time from it to the next.
        let mut drawn = vec![(5.0, 16.0); HITCH_WINDOW];
        drawn.extend([(300.0, 316.0), (6.0, 16.0), (5.0, 200.0), (7.0, 16.0)]);
        let mut since = 0.0;
        for (i, (work, until_next)) in drawn.into_iter().enumerate() {
            let tick = i as u64 + 1;
            let stats = og_render::FrameStats {
                frame: tick,
                ..Default::default()
            };
            let host = Some(std::mem::replace(&mut since, until_next));
            frame(ENGINE, tick, host, work, 0.0, &[], &[], &stats);
        }
        let binned = take_frames(ENGINE).unwrap();
        let data = report(ENGINE, &Default::default()).json.unwrap();
        set(ENGINE, false, false);
        let told: Vec<_> = (data.hitches.iter())
            .map(|h| (h.tick, h.interval, h.work, h.cause.as_str()))
            .collect();
        assert_eq!(
            told,
            [
                (65.0, 316.0, 300.0, "cpu rest +295.0 ms"),
                (67.0, 200.0, 5.0, "outside the frame +184.0 ms"),
            ]
        );
        // The last frame has no interval until another is drawn.
        assert_eq!(
            (binned.count, binned.hitches, data.display_frames),
            (67, 2, 67.0)
        );
    }
}
