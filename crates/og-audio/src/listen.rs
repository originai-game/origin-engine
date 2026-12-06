//! What the mixer rendered last, for the probe's `listen`: a lock-free ring
//! of the newest stereo frames (two seconds at the mixer's rate) that the
//! sink's mixer writes after every render with **0 locks and 0 allocations**
//! once prepared.
#![allow(clippy::disallowed_methods)]

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};

/// Seconds the ring keeps.
pub const LISTEN_SECONDS: u32 = 2;

struct Ring {
    rate: u32,
    cap_frames: usize,
    /// Interleaved stereo stored as `f32::to_bits`, `cap_frames * 2` samples.
    pcm: Box<[AtomicU32]>,
    /// Frames written, ever.
    written: AtomicU64,
}

impl Ring {
    fn new(rate: u32) -> Self {
        let rate = rate.max(1);
        let cap_frames = (rate * LISTEN_SECONDS) as usize;
        let pcm = (0..cap_frames * 2)
            .map(|_| AtomicU32::new(0))
            .collect::<Vec<_>>()
            .into_boxed_slice();
        Self {
            rate,
            cap_frames,
            pcm,
            written: AtomicU64::new(0),
        }
    }
}

/// The ring an engine's mixer records into. Cloning shares it.
#[derive(Clone, Default)]
pub struct Listen(Arc<OnceLock<Ring>>);

impl std::fmt::Debug for Listen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Listen")
    }
}

impl Listen {
    /// Pre-allocates the lock-free ring at `rate` Hz before entering the RT
    /// callback so [`Listen::record`] performs 0 locks and 0 heap allocations.
    pub fn prepare(&self, rate: u32) {
        let _ = self.0.get_or_init(|| Ring::new(rate));
    }

    /// Appends rendered interleaved stereo frames at `rate`.
    /// When [`Listen::prepare`] was called beforehand, this is strictly
    /// lock-free and allocation-free.
    #[inline]
    pub fn record(&self, pcm: &[f32], rate: u32) {
        let r = self.0.get_or_init(|| Ring::new(rate));
        let cap = r.cap_frames as u64;
        if cap == 0 {
            return;
        }
        let mut w = r.written.load(Ordering::Relaxed);
        for f in pcm.as_chunks::<2>().0 {
            let at = (w % cap) as usize * 2;
            r.pcm[at].store(f[0].to_bits(), Ordering::Relaxed);
            r.pcm[at + 1].store(f[1].to_bits(), Ordering::Relaxed);
            w += 1;
        }
        r.written.store(w, Ordering::Release);
    }

    /// The newest `seconds` (at most what was recorded): interleaved stereo
    /// frames, oldest first, and the rate; `None` before anything was recorded.
    pub fn last(&self, seconds: f32) -> Option<(Vec<f32>, u32)> {
        let r = self.0.get()?;
        let written = r.written.load(Ordering::Acquire);
        if r.rate == 0 || written == 0 {
            return None;
        }
        let cap = r.cap_frames as u64;
        let want = ((seconds.clamp(0.0, LISTEN_SECONDS as f32) * r.rate as f32) as u64)
            .min(written)
            .min(cap);
        let mut out = Vec::with_capacity(want as usize * 2);
        for k in written - want..written {
            let at = (k % cap) as usize * 2;
            out.push(f32::from_bits(r.pcm[at].load(Ordering::Relaxed)));
            out.push(f32::from_bits(r.pcm[at + 1].load(Ordering::Relaxed)));
        }
        Some((out, r.rate))
    }

    /// Frames recorded so far.
    pub fn frames(&self) -> u64 {
        self.0
            .get()
            .map_or(0, |r| r.written.load(Ordering::Acquire))
    }
}
