//! Lock-free SPSC channels (backed by `rtrb`) and atomic telemetry for RT-safe
//! audio callbacks.
//!
//! Designed so the audio hardware callback (`cpal` / `AudioWorklet`) performs
//! **0 blocking locks**, **0 heap allocations**, and **0 custom `unsafe`**.
#![allow(clippy::disallowed_methods)]

use crate::command::TickPacket;
use crate::mixer::MixStats;
use crate::schema::MAX_BUSES;
use crate::sound::SoundData;
use rtrb::{Consumer, Producer, PushError, RingBuffer};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

/// Default capacity of each lock-free SPSC channel between simulation, RT audio,
/// and the background decode worker.
pub const RT_RING_CAPACITY: usize = 256;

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

/// Maximum concurrent voices tracked by lock-free RT viseme metering.
pub const VISEME_SLOTS: usize = 32;

/// Lock-free 3-band speech/viseme energy envelope metered directly on the RT audio thread.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VisemeWeights {
    pub rms: f32,
    pub jaw: f32,
    pub oo: f32,
    pub ee: f32,
    pub silence: f32,
}

impl Default for VisemeWeights {
    fn default() -> Self {
        Self {
            rms: 0.0,
            jaw: 0.0,
            oo: 0.0,
            ee: 0.0,
            silence: 1.0,
        }
    }
}

struct AtomicVisemeSlot {
    voice: AtomicU32,
    rms: AtomicU32,
    jaw: AtomicU32,
    oo: AtomicU32,
    ee: AtomicU32,
    silence: AtomicU32,
}

impl AtomicVisemeSlot {
    fn new() -> Self {
        Self {
            voice: AtomicU32::new(0),
            rms: AtomicU32::new(0),
            jaw: AtomicU32::new(0),
            oo: AtomicU32::new(0),
            ee: AtomicU32::new(0),
            silence: AtomicU32::new(1.0f32.to_bits()),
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
    visemes: [AtomicVisemeSlot; VISEME_SLOTS],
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
            visemes: std::array::from_fn(|_| AtomicVisemeSlot::new()),
        }
    }

    /// Lock-free RT slot claim for per-voice viseme metering.
    #[inline]
    pub fn claim_viseme(&self, voice: u32) -> Option<usize> {
        if voice == 0 {
            return None;
        }
        for (i, s) in self.visemes.iter().enumerate() {
            if s.voice
                .compare_exchange(0, voice, Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
            {
                s.rms.store(0, Ordering::Relaxed);
                s.jaw.store(0, Ordering::Relaxed);
                s.oo.store(0, Ordering::Relaxed);
                s.ee.store(0, Ordering::Relaxed);
                s.silence.store(1.0f32.to_bits(), Ordering::Relaxed);
                return Some(i);
            }
        }
        None
    }

    #[inline]
    pub fn store_viseme(&self, slot: usize, w: VisemeWeights) {
        if let Some(s) = self.visemes.get(slot) {
            s.rms.store(w.rms.to_bits(), Ordering::Relaxed);
            s.jaw.store(w.jaw.to_bits(), Ordering::Relaxed);
            s.oo.store(w.oo.to_bits(), Ordering::Relaxed);
            s.ee.store(w.ee.to_bits(), Ordering::Relaxed);
            s.silence.store(w.silence.to_bits(), Ordering::Relaxed);
        }
    }

    #[inline]
    pub fn release_viseme(&self, slot: usize) {
        if let Some(s) = self.visemes.get(slot) {
            s.rms.store(0, Ordering::Relaxed);
            s.jaw.store(0, Ordering::Relaxed);
            s.oo.store(0, Ordering::Relaxed);
            s.ee.store(0, Ordering::Relaxed);
            s.silence.store(1.0f32.to_bits(), Ordering::Relaxed);
            s.voice.store(0, Ordering::Release);
        }
    }

    #[inline]
    pub fn load_viseme(&self, voice: u32) -> VisemeWeights {
        if voice == 0 {
            return VisemeWeights::default();
        }
        for s in &self.visemes {
            if s.voice.load(Ordering::Acquire) == voice {
                return VisemeWeights {
                    rms: f32::from_bits(s.rms.load(Ordering::Relaxed)),
                    jaw: f32::from_bits(s.jaw.load(Ordering::Relaxed)),
                    oo: f32::from_bits(s.oo.load(Ordering::Relaxed)),
                    ee: f32::from_bits(s.ee.load(Ordering::Relaxed)),
                    silence: f32::from_bits(s.silence.load(Ordering::Relaxed)),
                };
            }
        }
        VisemeWeights::default()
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

/// Shared lock-free telemetry across simulation, RT audio, and host threads.
pub struct AudioRtTelemetry {
    /// RT audio thread -> main/probe thread (lock-free stats & 16-bus meters).
    pub stats: Arc<AtomicMixStats>,
    /// Packets dropped when `sim_to_rt` was full.
    pub dropped_rt: AtomicU64,
    /// Decode requests dropped when `rt_to_decode` was full.
    pub dropped_decode: AtomicU64,
}

impl AudioRtTelemetry {
    pub fn new(stats: Arc<AtomicMixStats>) -> Self {
        Self {
            stats,
            dropped_rt: AtomicU64::new(0),
            dropped_decode: AtomicU64::new(0),
        }
    }
}

/// Heap-backed buffers retired by the RT audio thread and returned to the
/// simulation thread for deallocation so the RT callback performs 0 `dealloc`s.
#[allow(dead_code)]
pub(crate) enum RtGarbage {
    Commands(Vec<crate::command::Command>),
    Live(Vec<u32>),
    Decode(DecodeResponse),
}

/// Simulation-thread endpoint for pushing [`TickPacket`]s to the RT audio thread.
pub struct AudioSimTx {
    sim_to_rt: Producer<TickPacket>,
    rt_garbage_rx: Consumer<RtGarbage>,
    telemetry: Arc<AudioRtTelemetry>,
}

impl AudioSimTx {
    /// Drops heap buffers retired by the RT thread back on the simulation thread.
    #[inline]
    pub fn drain_garbage(&mut self) {
        while self.rt_garbage_rx.pop().is_ok() {}
    }

    /// Attempts to enqueue `packet` without blocking or allocating.
    #[inline]
    pub fn try_push(&mut self, packet: TickPacket) -> Result<(), TickPacket> {
        self.drain_garbage();
        match self.sim_to_rt.push(packet) {
            Ok(()) => Ok(()),
            Err(PushError::Full(packet)) => {
                self.telemetry.dropped_rt.fetch_add(1, Ordering::Relaxed);
                Err(packet)
            }
        }
    }

    pub fn telemetry(&self) -> &Arc<AudioRtTelemetry> {
        &self.telemetry
    }
}

/// RT-audio-thread endpoints owned directly by [`crate::Mixer`].
pub struct AudioRtEndpoints {
    pub(crate) sim_to_rt: Consumer<TickPacket>,
    pub(crate) rt_to_decode: Producer<DecodeRequest>,
    pub(crate) decode_to_rt: Consumer<DecodeResponse>,
    pub(crate) rt_to_sim_garbage: Producer<RtGarbage>,
    pub telemetry: Arc<AudioRtTelemetry>,
}

/// Background-decode-worker endpoints owned directly by [`crate::AudioDecodeWorker`].
pub struct AudioDecodeEndpoints {
    pub(crate) rt_to_decode: Consumer<DecodeRequest>,
    pub(crate) decode_to_rt: Producer<DecodeResponse>,
}

/// Factory for the split lock-free SPSC channels isolating simulation, RT audio,
/// and background chunk/codec decoding threads.
pub struct AudioRtBus;

impl AudioRtBus {
    /// Creates the three lock-free SPSC channels and shared atomic telemetry,
    /// returning single-owner endpoints for each thread.
    pub fn split(
        stats: Arc<AtomicMixStats>,
    ) -> (
        AudioSimTx,
        AudioRtEndpoints,
        AudioDecodeEndpoints,
        Arc<AudioRtTelemetry>,
    ) {
        let (sim_tx, sim_rx) = RingBuffer::new(RT_RING_CAPACITY);
        let (dec_req_tx, dec_req_rx) = RingBuffer::new(RT_RING_CAPACITY);
        let (dec_res_tx, dec_res_rx) = RingBuffer::new(RT_RING_CAPACITY);
        let (garb_tx, garb_rx) = RingBuffer::new(RT_RING_CAPACITY * 4);
        let telemetry = Arc::new(AudioRtTelemetry::new(stats));
        (
            AudioSimTx {
                sim_to_rt: sim_tx,
                rt_garbage_rx: garb_rx,
                telemetry: telemetry.clone(),
            },
            AudioRtEndpoints {
                sim_to_rt: sim_rx,
                rt_to_decode: dec_req_tx,
                decode_to_rt: dec_res_rx,
                rt_to_sim_garbage: garb_tx,
                telemetry: telemetry.clone(),
            },
            AudioDecodeEndpoints {
                rt_to_decode: dec_req_rx,
                decode_to_rt: dec_res_tx,
            },
            telemetry,
        )
    }
}
