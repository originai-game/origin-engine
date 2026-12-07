//! Dedicated background decode worker for RT-safe audio.
//!
//! Drains [`AudioDecodeEndpoints`] off the real-time audio callback thread so
//! `ChunkLoader` file I/O and QOA/Opus decoding never block the hardware audio
//! thread.
#![allow(clippy::disallowed_methods)]

use crate::rt::ring::{AudioDecodeEndpoints, DecodeResponse};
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
    /// Spawns a background worker servicing `endpoints.rt_to_decode`.
    pub fn spawn(mut endpoints: AudioDecodeEndpoints) -> Self {
        #[cfg(target_arch = "wasm32")]
        let _ = &mut endpoints;
        let stop = Arc::new(AtomicBool::new(false));
        #[cfg(not(target_arch = "wasm32"))]
        let handle = {
            let stop_flag = stop.clone();
            thread::Builder::new()
                .name("og-audio-decode".into())
                .spawn(move || {
                    while !stop_flag.load(Ordering::Acquire) {
                        let worked = Self::drain_once(&mut endpoints) > 0;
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
    pub fn drain_once(endpoints: &mut AudioDecodeEndpoints) -> usize {
        let mut count = 0;
        while let Ok(req) = endpoints.rt_to_decode.pop() {
            if let Some(samples) = req.sound.decode_block_off_rt(req.block) {
                let mut h = StableHasher::new();
                h.write(req.sound.id.as_bytes());
                let _ = endpoints.decode_to_rt.push(DecodeResponse {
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
