//! Dedicated background decode worker for RT-safe audio.
//!
//! Drains `AudioRtBus::rt_to_decode` off the real-time audio callback thread so
//! `ChunkLoader` file I/O and QOA/Opus decoding never block the hardware audio
//! thread.
#![allow(clippy::disallowed_methods)]

use crate::rt::ring::{AudioRtBus, DecodeResponse};
use og_core::hash::StableHasher;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(target_arch = "wasm32"))]
use std::thread::{self, JoinHandle};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

/// Owns the background decode worker thread on native hosts. Joined on drop.
pub struct AudioDecodeWorker {
    stop: Arc<AtomicBool>,
    #[cfg(not(target_arch = "wasm32"))]
    handle: Option<JoinHandle<()>>,
}

impl AudioDecodeWorker {
    /// Spawns a background worker servicing `bus.rt_to_decode`.
    pub fn spawn(bus: Arc<AudioRtBus>) -> Self {
        #[cfg(target_arch = "wasm32")]
        let _ = bus;
        let stop = Arc::new(AtomicBool::new(false));
        #[cfg(not(target_arch = "wasm32"))]
        let handle = {
            let stop_flag = stop.clone();
            thread::Builder::new()
                .name("og-audio-decode".into())
                .spawn(move || {
                    while !stop_flag.load(Ordering::Acquire) {
                        let mut worked = false;
                        while let Some(req) = bus.rt_to_decode.try_pop() {
                            worked = true;
                            if let Some(samples) = req.sound.decode_block_off_rt(req.block) {
                                let mut h = StableHasher::new();
                                h.write(req.sound.id.as_bytes());
                                let _ = bus.decode_to_rt.try_push(DecodeResponse {
                                    sound_id_hash: h.finish(),
                                    block: req.block,
                                    samples,
                                });
                            }
                        }
                        if !worked {
                            thread::sleep(Duration::from_millis(2));
                        }
                    }
                })
                .ok()
        };
        Self {
            stop,
            #[cfg(not(target_arch = "wasm32"))]
            handle,
        }
    }

    /// Processes all currently queued decode requests synchronously (useful on
    /// WASM and in deterministic unit tests).
    pub fn drain_once(bus: &AudioRtBus) -> usize {
        let mut count = 0;
        while let Some(req) = bus.rt_to_decode.try_pop() {
            if let Some(samples) = req.sound.decode_block_off_rt(req.block) {
                let mut h = StableHasher::new();
                h.write(req.sound.id.as_bytes());
                let _ = bus.decode_to_rt.try_push(DecodeResponse {
                    sound_id_hash: h.finish(),
                    block: req.block,
                    samples,
                });
                count += 1;
            }
        }
        count
    }
}

impl Drop for AudioDecodeWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
