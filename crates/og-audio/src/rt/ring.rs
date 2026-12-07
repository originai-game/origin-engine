//! Lock-free SPSC ring buffer and atomic telemetry for RT-safe audio callbacks.
//!
//! Designed so the audio hardware callback (`cpal` / `AudioWorklet`) performs
//! **0 blocking locks** and **0 heap allocations**.
#![allow(clippy::disallowed_methods)]

use crate::command::TickPacket;
use crate::mixer::MixStats;
use crate::schema::MAX_BUSES;
use crate::sound::SoundData;
use std::cell::UnsafeCell;
use std::mem::MaybeUninit;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};

/// Cache-line padded atomic index to prevent false sharing between producer
/// and consumer threads.
#[repr(align(64))]
struct CachePadded<T>(T);

/// Fixed-capacity wait-free / lock-free Single-Producer Single-Consumer ring.
/// `N` must be a non-zero power of two.
pub struct SpscRing<T, const N: usize> {
    head: CachePadded<AtomicUsize>,
    tail: CachePadded<AtomicUsize>,
    slots: Box<[UnsafeCell<MaybeUninit<T>>; N]>,
}

// SAFETY: Single producer exclusively writes through `tail` and publishes with
// `Ordering::Release`; single consumer exclusively reads through `head` after
// observing with `Ordering::Acquire`. Ownership of each `T` transfers cleanly.
unsafe impl<T: Send, const N: usize> Send for SpscRing<T, N> {}
// SAFETY: Producer and consumer hold disjoint `&SpscRing` handles separated by atomic head/tail indices.
unsafe impl<T: Send, const N: usize> Sync for SpscRing<T, N> {}

impl<T, const N: usize> SpscRing<T, N> {
    /// Creates an empty ring with power-of-two capacity `N`.
    pub fn new() -> Self {
        assert!(
            N > 0 && N.is_power_of_two(),
            "SpscRing capacity must be power of 2"
        );
        let mut vec = Vec::with_capacity(N);
        for _ in 0..N {
            vec.push(UnsafeCell::new(MaybeUninit::uninit()));
        }
        let slots: Box<[UnsafeCell<MaybeUninit<T>>; N]> = vec
            .into_boxed_slice()
            .try_into()
            .unwrap_or_else(|_| unreachable!("SpscRing exact capacity"));
        Self {
            head: CachePadded(AtomicUsize::new(0)),
            tail: CachePadded(AtomicUsize::new(0)),
            slots,
        }
    }

    /// Attempts to push `value` without blocking or allocating. Returns
    /// `Err(value)` if the ring is full.
    #[inline]
    pub fn try_push(&self, value: T) -> Result<(), T> {
        let tail = self.tail.0.load(Ordering::Relaxed);
        let head = self.head.0.load(Ordering::Acquire);
        if tail.wrapping_sub(head) >= N {
            return Err(value);
        }
        let idx = tail & (N - 1);
        // SAFETY: `tail - head < N` guarantees consumer will not read `idx`
        // until `tail` is incremented with `Release`.
        unsafe {
            (*self.slots[idx].get()).write(value);
        }
        self.tail.0.store(tail.wrapping_add(1), Ordering::Release);
        Ok(())
    }

    /// Attempts to pop the oldest element without blocking or allocating.
    #[inline]
    pub fn try_pop(&self) -> Option<T> {
        let head = self.head.0.load(Ordering::Relaxed);
        let tail = self.tail.0.load(Ordering::Acquire);
        if head == tail {
            return None;
        }
        let idx = head & (N - 1);
        // SAFETY: `head != tail` with `Acquire` guarantees `idx` was written
        // and published by the producer.
        let value = unsafe { (*self.slots[idx].get()).assume_init_read() };
        self.head.0.store(head.wrapping_add(1), Ordering::Release);
        Some(value)
    }

    /// Approximate number of queued elements.
    #[inline]
    pub fn len(&self) -> usize {
        let tail = self.tail.0.load(Ordering::Acquire);
        let head = self.head.0.load(Ordering::Acquire);
        tail.wrapping_sub(head)
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Drains all remaining elements (producer/consumer side cleanup).
    pub fn clear(&self) {
        while self.try_pop().is_some() {}
    }
}

impl<T, const N: usize> Default for SpscRing<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, const N: usize> Drop for SpscRing<T, N> {
    fn drop(&mut self) {
        let mut head = *self.head.0.get_mut();
        let tail = *self.tail.0.get_mut();
        while head != tail {
            let idx = head & (N - 1);
            // SAFETY: Every slot in `[head, tail)` is initialized.
            unsafe {
                (*self.slots[idx].get()).assume_init_drop();
            }
            head = head.wrapping_add(1);
        }
    }
}

/// Seam 5 read-only per-bus audio level fact derived from lock-free RT atomics.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BusMeterFact {
    pub bus: u32,
    pub peak: f32,
    pub rms: f32,
    pub peak_db: f32,
    pub rms_db: f32,
    pub clipping: bool,
}

fn linear_to_db(x: f32) -> f32 {
    if x <= 1e-6 || !x.is_finite() {
        -120.0
    } else {
        20.0 * x.log10()
    }
}

/// Snapshot of real-time peak and RMS levels for all 16 buses (linear amplitude).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BusMeterSnapshot {
    pub peak: [f32; MAX_BUSES],
    pub rms: [f32; MAX_BUSES],
}

impl BusMeterSnapshot {
    /// Converts all buses into Seam 5 [`BusMeterFact`] records.
    pub fn facts(&self) -> [BusMeterFact; MAX_BUSES] {
        std::array::from_fn(|b| {
            let peak = self.peak[b];
            let rms = self.rms[b];
            BusMeterFact {
                bus: b as u32,
                peak,
                rms,
                peak_db: linear_to_db(peak),
                rms_db: linear_to_db(rms),
                clipping: peak >= 0.999,
            }
        })
    }
}

impl Default for BusMeterSnapshot {
    fn default() -> Self {
        Self {
            peak: [0.0; MAX_BUSES],
            rms: [0.0; MAX_BUSES],
        }
    }
}

/// Lock-free atomic telemetry written by the RT mixer thread and read by the
/// main thread / `og-probe` without ever blocking the audio callback.
pub struct AtomicMixStats {
    rendered: AtomicBool,
    frames: AtomicU64,
    commands: AtomicU64,
    late: AtomicU64,
    reanchors: AtomicU64,
    voices: AtomicU32,
    voices_peak: AtomicU32,
    limited: AtomicU64,
    bus_peak: [AtomicU32; MAX_BUSES],
    bus_rms: [AtomicU32; MAX_BUSES],
}

impl Default for AtomicMixStats {
    fn default() -> Self {
        Self::new()
    }
}

impl AtomicMixStats {
    pub fn new() -> Self {
        Self {
            rendered: AtomicBool::new(false),
            frames: AtomicU64::new(0),
            commands: AtomicU64::new(0),
            late: AtomicU64::new(0),
            reanchors: AtomicU64::new(0),
            voices: AtomicU32::new(0),
            voices_peak: AtomicU32::new(0),
            limited: AtomicU64::new(0),
            bus_peak: std::array::from_fn(|_| AtomicU32::new(0)),
            bus_rms: std::array::from_fn(|_| AtomicU32::new(0)),
        }
    }

    #[inline]
    pub fn store(&self, s: MixStats) {
        self.frames.store(s.frames, Ordering::Relaxed);
        self.commands.store(s.commands, Ordering::Relaxed);
        self.late.store(s.late, Ordering::Relaxed);
        self.reanchors.store(s.reanchors, Ordering::Relaxed);
        self.voices.store(s.voices, Ordering::Relaxed);
        self.voices_peak.store(s.voices_peak, Ordering::Relaxed);
        self.limited.store(s.limited, Ordering::Relaxed);
        self.rendered.store(true, Ordering::Release);
    }

    #[inline]
    pub fn load(&self) -> Option<MixStats> {
        if !self.rendered.load(Ordering::Acquire) {
            return None;
        }
        Some(MixStats {
            frames: self.frames.load(Ordering::Relaxed),
            commands: self.commands.load(Ordering::Relaxed),
            late: self.late.load(Ordering::Relaxed),
            reanchors: self.reanchors.load(Ordering::Relaxed),
            voices: self.voices.load(Ordering::Relaxed),
            voices_peak: self.voices_peak.load(Ordering::Relaxed),
            limited: self.limited.load(Ordering::Relaxed),
        })
    }

    #[inline]
    pub fn store_bus_meter(&self, bus: usize, peak: f32, rms: f32) {
        if bus < MAX_BUSES {
            self.bus_peak[bus].store(peak.to_bits(), Ordering::Relaxed);
            self.bus_rms[bus].store(rms.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn bus_meters(&self) -> BusMeterSnapshot {
        let mut out = BusMeterSnapshot::default();
        for b in 0..MAX_BUSES {
            out.peak[b] = f32::from_bits(self.bus_peak[b].load(Ordering::Relaxed));
            out.rms[b] = f32::from_bits(self.bus_rms[b].load(Ordering::Relaxed));
        }
        out
    }
}

/// Non-blocking decode request sent from the RT mixer to the background worker
/// when a streamed QOA/Opus frame misses the decoded cache.
pub struct DecodeRequest {
    pub sound: Arc<SoundData>,
    pub block: usize,
}

/// Completed decode notification returned from the background worker.
pub struct DecodeResponse {
    pub sound_id_hash: u64,
    pub block: usize,
    pub samples: Arc<[i16]>,
}

/// Lock-free real-time communication bus isolating simulation, RT audio, and
/// background chunk/codec decoding threads.
pub struct AudioRtBus {
    /// Simulation thread -> RT audio thread (tick command packets).
    pub sim_to_rt: SpscRing<TickPacket, 256>,
    /// RT audio thread -> background decode worker (non-blocking cache miss jobs).
    pub rt_to_decode: SpscRing<DecodeRequest, 256>,
    /// Background decode worker -> RT audio thread (completed block notices).
    pub decode_to_rt: SpscRing<DecodeResponse, 256>,
    /// RT audio thread -> main/probe thread (lock-free stats & 16-bus meters).
    pub stats: Arc<AtomicMixStats>,
    /// Packets dropped when `sim_to_rt` was full.
    pub dropped_rt: AtomicU64,
    /// Decode requests dropped when `rt_to_decode` was full.
    pub dropped_decode: AtomicU64,
}

impl Default for AudioRtBus {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioRtBus {
    pub fn new() -> Self {
        Self::with_stats(Arc::new(AtomicMixStats::new()))
    }

    pub fn with_stats(stats: Arc<AtomicMixStats>) -> Self {
        Self {
            sim_to_rt: SpscRing::new(),
            rt_to_decode: SpscRing::new(),
            decode_to_rt: SpscRing::new(),
            stats,
            dropped_rt: AtomicU64::new(0),
            dropped_decode: AtomicU64::new(0),
        }
    }
}
