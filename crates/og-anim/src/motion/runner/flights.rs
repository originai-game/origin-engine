//! The batches of a resident model: started, run non-blockingly in a
//! 3-in-flight [`GpuFlightRing`] (or across CPU lanes), landed and decoded into
//! their characters' frames at their due ticks.
//!
//! Neither native nor web ever calls `wgpu::PollType::wait_indefinitely()`;
//! GPU readbacks are polled strictly non-blockingly via `wgpu::PollType::Poll`.

use super::{Compute, Ready};
use crate::motion::contract::{FRAMES, MOTION_FEATURES};
use crate::motion::cpu::{Job, gather};
use crate::motion::glue::{StudentOutput, decoder_inputs, finish_character, student_inputs};
use crate::motion::gpu::GpuError;
use crate::motion::intent::Batch;
use std::collections::{BTreeSet, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

/// Maximum concurrent GPU motion batches in flight (3 independent staging/scratch
/// pipelines so frames never stall on a single-slot GPU lock).
pub const MAX_GPU_IN_FLIGHT: usize = 3;

pub type Running = Pin<Box<dyn Future<Output = Result<(StudentOutput, Vec<f32>), GpuError>>>>;

/// A batch's student output and decoder features.
pub type Generated = (StudentOutput, Vec<f32>);

/// One in-flight GPU batch inside [`GpuFlightRing`].
pub struct InFlightBatch {
    pub future: Running,
    pub batch: Batch,
    pub started: f64,
    /// The tick its frames are taken at.
    pub due: u64,
    /// Started before a restore: its result is dropped when it lands.
    pub stale: bool,
    /// Estimated FLOPs of this batch for rolling throughput calibration.
    pub estimated_flops: f64,
}

/// Non-blocking 3-in-flight GPU batch ring with rolling wall-clock throughput
/// calibration (`measured_gflops_per_ms`) for backends without `TIMESTAMP_QUERY`.
pub struct GpuFlightRing {
    slots: [Option<InFlightBatch>; MAX_GPU_IN_FLIGHT],
    submit_idx: usize,
    complete_idx: usize,
    /// Rolling EMA of observed GPU throughput in GFLOP/ms (1.0 = 1 TFLOP/s).
    measured_gflops_per_ms: f32,
}

impl Default for GpuFlightRing {
    fn default() -> Self {
        Self::new()
    }
}

impl GpuFlightRing {
    pub fn new() -> Self {
        Self {
            slots: [None, None, None],
            submit_idx: 0,
            complete_idx: 0,
            measured_gflops_per_ms: 1.0,
        }
    }

    /// Whether at least one of the 3 ring slots is free for a new submission.
    pub fn has_free_slot(&self) -> bool {
        self.slots.iter().any(Option::is_none)
    }

    /// Number of currently occupied slots (`0..=MAX_GPU_IN_FLIGHT`).
    pub fn in_flight_count(&self) -> usize {
        self.slots.iter().filter(|s| s.is_some()).count()
    }

    /// Rolling wall-clock throughput estimate in GFLOP/ms.
    pub fn measured_gflops_per_ms(&self) -> f32 {
        self.measured_gflops_per_ms
    }

    /// Updates rolling EMA throughput (`GFLOP/ms`) from one completed batch.
    pub fn record_completion(&mut self, flops: f64, wall_ms: f64) {
        if !(flops > 0.0 && wall_ms > 0.25) {
            return;
        }
        let gflops_per_ms = ((flops / 1.0e9) / wall_ms).clamp(0.01, 100.0) as f32;
        self.measured_gflops_per_ms = 0.7 * self.measured_gflops_per_ms + 0.3 * gflops_per_ms;
    }

    /// Inserts `item` into the next free ring slot. Returns `false` if full.
    pub fn submit(&mut self, item: InFlightBatch) -> bool {
        for offset in 0..MAX_GPU_IN_FLIGHT {
            let idx = (self.submit_idx + offset) % MAX_GPU_IN_FLIGHT;
            if self.slots[idx].is_none() {
                self.slots[idx] = Some(item);
                self.submit_idx = (idx + 1) % MAX_GPU_IN_FLIGHT;
                return true;
            }
        }
        false
    }

    /// Marks every in-flight batch stale so its readback is dropped on landing.
    pub fn mark_all_stale(&mut self) {
        for slot in self.slots.iter_mut().flatten() {
            slot.stale = true;
        }
    }

    /// Whether any occupied slot matches `pred`.
    pub fn any_matching(&self, pred: impl Fn(&Batch, u64) -> bool) -> bool {
        self.slots.iter().flatten().any(|b| pred(&b.batch, b.due))
    }

    /// Non-stale batches currently in flight.
    pub fn outstanding(&self) -> Vec<(Batch, u64)> {
        self.slots
            .iter()
            .flatten()
            .filter(|b| !b.stale)
            .map(|b| (b.batch.clone(), b.due))
            .collect()
    }

    /// Characters currently covered by non-stale in-flight GPU batches.
    pub fn busy_characters(&self, out: &mut BTreeSet<usize>) {
        for b in self.slots.iter().flatten().filter(|b| !b.stale) {
            out.extend(b.batch.characters.iter().copied());
        }
    }
}

/// How a CPU batch is computed.
pub enum Work {
    /// On the CPU: each character's job, a share of its units a tick
    /// across the lanes, the rest when its tick comes ([`run_flights`]).
    Cpu(Vec<Job>),
}

/// A CPU batch being computed.
pub struct Flight {
    pub work: Work,
    pub batch: Batch,
    pub started: f64,
    /// The tick its frames are taken at ([`BATCH_SECONDS`] after its start).
    pub due: u64,
    /// Started before a restore: its result is dropped when it lands.
    pub stale: bool,
}

/// A batch read back, held until its tick, then decoded into its agents'
/// frames.
pub struct Landing {
    pub batch: Batch,
    pub student: StudentOutput,
    pub local: Vec<f32>,
    /// The next character to decode.
    pub next: usize,
    /// One character's motion, reused.
    pub motion: Vec<f32>,
    pub started: f64,
    pub due: u64,
}

/// The batches a checkpoint keeps: in flight, landed and held for their
/// tick, or queued after a restore; by due tick, then by character.
pub fn outstanding(r: &Ready) -> Vec<(Batch, u64)> {
    let mut all: Vec<(Batch, u64)> = match &r.compute {
        Compute::Cpu(_) => r
            .flights
            .iter()
            .filter(|f| !f.stale)
            .map(|f| (f.batch.clone(), f.due))
            .collect(),
        Compute::Gpu { .. } => r.gpu_ring.outstanding(),
    };
    all.extend(r.landings.iter().map(|l| (l.batch.clone(), l.due)));
    all.extend(r.queued.iter().cloned());
    all.sort_by(|a, b| (a.1, &a.0.characters).cmp(&(b.1, &b.0.characters)));
    all
}

/// Whether a poll's future asked to be polled again (a slice's turn ended).
#[derive(Default)]
pub struct Woken(std::sync::atomic::AtomicBool);

impl std::task::Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Runs the batches in flight a step at tick `tick`.
///
/// On the GPU, polls the device strictly non-blockingly (`PollType::Poll`) and
/// advances every active slot in [`GpuFlightRing`]; never calls
/// `PollType::wait_indefinitely()`. On the CPU, runs each job's share of units
/// across `og_lanes::Site::Motion` (or all remaining units when `wait` selects
/// it). Answers whether every flight `wait` picks has landed.
pub fn run_flights(
    r: &mut Ready,
    tick: u64,
    wait: impl Fn(&Batch, u64) -> bool,
    may_wait: bool,
    errors: &mut Vec<String>,
) -> bool {
    let now_ms = r.clock;
    match &mut r.compute {
        Compute::Cpu(cpu) => {
            if r.flights.is_empty() {
                return true;
            }
            let start = now_ms();
            let cpu = &**cpu;
            let statics = &*r.statics;
            let mut work: Vec<(&mut Job, usize)> = Vec::new();
            for f in &mut r.flights {
                let ticks = f.due.saturating_sub(tick).max(1) as usize;
                let all = wait(&f.batch, f.due);
                let Work::Cpu(jobs) = &mut f.work;
                for job in jobs {
                    let share = if all {
                        usize::MAX
                    } else {
                        job.left(cpu).div_ceil(ticks)
                    };
                    work.push((job, share));
                }
            }
            og_lanes::for_each_mut(og_lanes::Site::Motion, &mut work, 1, |(job, share)| {
                cpu.run(statics, job, *share);
            });
            let ms = now_ms() - start;
            if r.startup.first_inference_wall_ms.is_none() {
                r.startup.first_inference_poll_ms += ms;
            }
            r.cpu_ticks.add(tick, ms);
            let mut done = Vec::new();
            for (k, f) in r.flights.iter().enumerate() {
                let Work::Cpu(jobs) = &f.work;
                if jobs.iter().all(|j| j.left(cpu) == 0) {
                    done.push((k, gather(jobs)));
                }
            }
            for (k, (student, local)) in done.into_iter().rev() {
                let flight = r.flights.remove(k);
                if r.startup.first_inference_wall_ms.is_none() {
                    let finished = now_ms();
                    r.startup.first_inference_wall_ms = Some(finished - flight.started);
                    r.startup.inference_finished_at = Some(finished);
                }
                if flight.stale {
                    continue;
                }
                r.failure = None;
                r.landings.push(Landing {
                    batch: flight.batch,
                    student,
                    local,
                    next: 0,
                    motion: vec![0.0; FRAMES * MOTION_FEATURES],
                    started: flight.started,
                    due: flight.due,
                });
            }
            r.flights.iter().all(|f| !wait(&f.batch, f.due))
        }
        Compute::Gpu { gpu, device } => {
            let ring = &mut r.gpu_ring;
            if ring.in_flight_count() == 0 {
                return true;
            }
            // Non-blocking maintenance poll so completed readbacks trigger their
            // callbacks without ever stalling the main thread.
            #[cfg(not(target_arch = "wasm32"))]
            let _ = device.poll(wgpu::PollType::Poll);
            #[cfg(target_arch = "wasm32")]
            let _ = device;

            let woken = Arc::new(Woken::default());
            let waker = Waker::from(woken.clone());
            let mut cx = Context::from_waker(&waker);
            let mut completed: Vec<(usize, Result<Generated, String>)> = Vec::new();

            for offset in 0..MAX_GPU_IN_FLIGHT {
                let idx = (ring.complete_idx + offset) % MAX_GPU_IN_FLIGHT;
                let Some(slot) = ring.slots[idx].as_mut() else {
                    continue;
                };
                let advance_slices = may_wait && wait(&slot.batch, slot.due);
                #[cfg(not(target_arch = "wasm32"))]
                if !advance_slices && now_ms() - slot.started < readback_delay_ms() {
                    continue;
                }
                // Advance non-blocking slice submissions (never blocking on GPU
                // fences — returns Pending as soon as a readback is awaited).
                let mut polled_result = None;
                let max_polls = if advance_slices { 64 } else { 1 };
                for _ in 0..max_polls {
                    let start = now_ms();
                    woken.0.store(false, std::sync::atomic::Ordering::Relaxed);
                    let polled = slot.future.as_mut().poll(&mut cx);
                    if r.startup.first_inference_wall_ms.is_none() {
                        r.startup.first_inference_poll_ms += now_ms() - start;
                    }
                    match polled {
                        Poll::Ready(answer) => {
                            polled_result = Some(answer.map_err(|e| e.to_string()));
                            break;
                        }
                        Poll::Pending
                            if advance_slices
                                && woken.0.load(std::sync::atomic::Ordering::Relaxed) =>
                        {
                            // Yielded between compute slices; submit the next slice
                            // non-blockingly and continue.
                        }
                        Poll::Pending => break,
                    }
                }
                if let Some(res) = polled_result {
                    completed.push((idx, res));
                }
            }

            // One more non-blocking poll to flush any newly queued callbacks.
            #[cfg(not(target_arch = "wasm32"))]
            if !completed.is_empty() {
                let _ = device.poll(wgpu::PollType::Poll);
            }

            for (idx, result) in completed {
                let Some(flight) = ring.slots[idx].take() else {
                    continue;
                };
                ring.complete_idx = (idx + 1) % MAX_GPU_IN_FLIGHT;
                let finished = now_ms();
                let wall_ms = (finished - flight.started).max(0.0);
                ring.record_completion(flight.estimated_flops, wall_ms);
                gpu.record_wall_throughput(flight.estimated_flops, wall_ms);
                r.rate = gpu.rate();
                if r.startup.first_inference_wall_ms.is_none() {
                    r.startup.first_inference_wall_ms = Some(wall_ms);
                    r.startup.inference_finished_at = Some(finished);
                }
                if flight.stale {
                    continue;
                }
                match result {
                    Ok((student, local)) => {
                        r.failure = None;
                        r.landings.push(Landing {
                            batch: flight.batch,
                            student,
                            local,
                            next: 0,
                            motion: vec![0.0; FRAMES * MOTION_FEATURES],
                            started: flight.started,
                            due: flight.due,
                        });
                    }
                    Err(e) => {
                        if errors.len() < 8 {
                            errors.push(e.clone());
                        }
                        r.failure = Some(e);
                    }
                }
            }

            !ring.any_matching(|b, due| wait(b, due))
        }
    }
}

/// `OG_MOTION_READBACK_DELAY_MS`, read once (0 without it).
#[cfg(not(target_arch = "wasm32"))]
pub fn readback_delay_ms() -> f64 {
    static DELAY: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *DELAY.get_or_init(|| {
        std::env::var("OG_MOTION_READBACK_DELAY_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0)
    })
}

/// How many batches `dump_motion`'s `taken` lists.
pub const TAKEN: usize = 256;

/// The batches decoded, the last one's characters and wall time, and the
/// last [`TAKEN`] batches' ticks taken and due (the caller's ticks).
pub type Stats = (u64, (usize, f64), VecDeque<(u64, u64)>);

/// Advances batches due by `tick` (or covering `starved`). On GPU, strictly
/// non-blocking on both native and web (`PollType::Poll`); returns `false`
/// while any wanted batch is still in flight so the caller blends/falls back
/// without stalling.
pub fn settle_batches(
    r: &mut Ready,
    tick: u64,
    starved: Option<usize>,
    may_wait: bool,
    errors: &mut Vec<String>,
) -> bool {
    let gpu = matches!(r.compute, Compute::Gpu { .. });
    let wanted = |b: &Batch, due: u64| {
        due <= tick || starved.is_some_and(|c| gpu || b.characters.contains(&c))
    };
    loop {
        let has_wanted_in_flight = match &r.compute {
            Compute::Cpu(_) => r.flights.iter().any(|f| wanted(&f.batch, f.due)),
            Compute::Gpu { .. } => r.gpu_ring.any_matching(wanted),
        };
        if has_wanted_in_flight {
            if !run_flights(r, tick, wanted, may_wait, errors) {
                return false;
            }
        } else if r.queued.iter().any(|(b, due)| wanted(b, *due)) && r.free() {
            start_flights(r, 0);
        } else {
            return true;
        }
    }
}

/// Decodes the landed batches due by `tick` (and with `starved`, the one
/// with that character; on the GPU, the one landed) into their frames, all
/// their characters: how many are decoded never depends on the time it
/// takes. In the order they landed.
pub fn decode(r: &mut Ready, stats: &mut Stats, tick: u64, starved: Option<usize>) {
    let now_ms = r.clock;
    let gpu = matches!(r.compute, Compute::Gpu { .. });
    let mut k = 0;
    while k < r.landings.len() {
        let l = &r.landings[k];
        let forced =
            starved.is_some() && (gpu || l.batch.characters.contains(&starved.unwrap_or(0)));
        if l.due > tick && !forced {
            k += 1;
            continue;
        }
        let mut l = r.landings.remove(k);
        let n = l.batch.characters.len();
        while l.next < n {
            let i = l.next;
            finish_character(
                &r.statics,
                &l.batch.inputs,
                &l.student,
                &l.local,
                i,
                &mut l.motion,
            );
            r.motion
                .accept_character(&l.batch, i, l.student.counts[i], &l.motion);
            l.next += 1;
        }
        // Wall time, a diagnostic.
        r.generations += n as u64;
        stats.0 += 1;
        stats.1 = (n, now_ms() - l.started);
        if stats.2.len() == TAKEN {
            stats.2.pop_front();
        }
        stats.2.push_back((tick, l.due));
    }
}

/// Starts the next batches, their frames due at tick `due`: a restored
/// checkpoint's first, each with its own tick. On the GPU up to
/// [`MAX_GPU_IN_FLIGHT`] (3) overlapping batches may run concurrently in
/// [`GpuFlightRing`]. On the CPU one per character asking that has none
/// outstanding.
pub fn start_flights(r: &mut Ready, due: u64) {
    let now_ms = r.clock;
    if let Compute::Cpu(_) = r.compute {
        let motion = &r.motion;
        r.flights
            .retain(|f| (0..f.batch.characters.len()).all(|i| motion.is_current(&f.batch, i)));
        r.landings
            .retain(|l| (0..l.batch.characters.len()).all(|i| motion.is_current(&l.batch, i)));
    }
    loop {
        if !r.free() {
            return;
        }
        let next = if r.queued.is_empty() {
            match &r.compute {
                Compute::Gpu { .. } => {
                    let mut busy = BTreeSet::new();
                    r.gpu_ring.busy_characters(&mut busy);
                    for l in &r.landings {
                        busy.extend(l.batch.characters.iter().copied());
                    }
                    r.motion
                        .batch_where(usize::MAX, |c| !busy.contains(&c))
                        .map(|b| (b, due))
                }
                Compute::Cpu(_) => {
                    let busy: BTreeSet<usize> = r
                        .flights
                        .iter()
                        .map(|f| &f.batch)
                        .chain(r.landings.iter().map(|l| &l.batch))
                        .flat_map(|b| b.characters.iter().copied())
                        .collect();
                    (0..r.motion.len())
                        .find(|c| !busy.contains(c) && r.motion.goals(*c) > 0)
                        .and_then(|c| r.motion.batch_where(usize::MAX, |x| x == c))
                        .map(|b| (b, due))
                }
            }
        } else {
            Some(r.queued.remove(0))
        };
        let Some((batch, due)) = next else {
            return;
        };
        let started = now_ms();
        r.startup
            .first_dispatch_delay_ms
            .get_or_insert(started - r.startup.resident_at);
        match &mut r.compute {
            Compute::Cpu(cpu) => {
                let work = Work::Cpu(
                    (0..batch.inputs.n)
                        .map(|i| cpu.job(&r.statics, batch.inputs.character(i)))
                        .collect(),
                );
                r.flights.push(Flight {
                    work,
                    batch,
                    started,
                    due,
                    stale: false,
                });
            }
            Compute::Gpu { gpu, .. } => {
                let gpu_arc = gpu.clone();
                let estimated_flops = gpu.estimated_batch_flops(batch.inputs.n);
                let inputs = batch.inputs.clone();
                let statics = r.statics.clone();
                let future: Running = Box::pin(async move {
                    let student = gpu_arc.student(&student_inputs(&statics, &inputs)).await?;
                    let local = gpu_arc
                        .decoder(&decoder_inputs(&statics, &inputs, &student))
                        .await?;
                    Ok((student, local))
                });
                let submitted = r.gpu_ring.submit(InFlightBatch {
                    future,
                    batch,
                    started,
                    due,
                    stale: false,
                    estimated_flops,
                });
                debug_assert!(submitted, "free() verified a slot was available");
            }
        }
    }
}
