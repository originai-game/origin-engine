//! Reusable off-thread (native) / budgeted-queue (WASM) [`ResidencyDecoder`]
//! with mandatory `cook_stamp` verification for streaming model upgrades.

use og_bundle::og_blob::AlignedBytes;
use og_bundle::runtime::{Bundle, CookedModel};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Condvar;

/// One-shot callback channel for streaming-slot model decodes.
type ModelCallback = std::sync::mpsc::Sender<Result<Box<CookedModel>, String>>;

enum PoolJob {
    ModelOneshot {
        asset_id: String,
        expected_stamp: u64,
        payload: Arc<AlignedBytes>,
        tx: ModelCallback,
    },
    #[cfg(not(target_arch = "wasm32"))]
    Shutdown,
}

struct QueueState {
    jobs: VecDeque<PoolJob>,
    #[cfg(not(target_arch = "wasm32"))]
    closed: bool,
}

/// Reusable background decode pool (native) or 2 ms budgeted decoder (WASM).
pub struct ResidencyDecoder {
    queue: Arc<Mutex<QueueState>>,
    #[cfg(not(target_arch = "wasm32"))]
    wake: Arc<Condvar>,
    pending_commits: Arc<AtomicU32>,
    in_flight: Arc<AtomicU32>,
    mirror_header: bool,
    #[cfg(not(target_arch = "wasm32"))]
    workers: Vec<std::thread::JoinHandle<()>>,
}

impl ResidencyDecoder {
    /// Creates a decoder with the default worker count (`min(cores - 1, 4).max(1)` on native)
    /// that mirrors `pending_commits` into `FrameHeader@0x18`.
    pub fn new() -> Self {
        Self::with_options(default_worker_count(), true)
    }

    /// Creates a decoder with an explicit worker count and optional `FrameHeader@0x18` mirroring.
    pub fn with_options(worker_count: usize, mirror_header: bool) -> Self {
        let queue = Arc::new(Mutex::new(QueueState {
            jobs: VecDeque::new(),
            #[cfg(not(target_arch = "wasm32"))]
            closed: false,
        }));
        let pending_commits = Arc::new(AtomicU32::new(0));
        let in_flight = Arc::new(AtomicU32::new(0));

        #[cfg(not(target_arch = "wasm32"))]
        let wake = Arc::new(Condvar::new());

        #[cfg(not(target_arch = "wasm32"))]
        let mut workers = Vec::new();
        #[cfg(not(target_arch = "wasm32"))]
        {
            let count = worker_count.max(1);
            for i in 0..count {
                let q = Arc::clone(&queue);
                let cv = Arc::clone(&wake);
                let pending = Arc::clone(&pending_commits);
                let active = Arc::clone(&in_flight);
                let spawn = std::thread::Builder::new()
                    .name(format!("og-residency-{i}"))
                    .spawn(move || {
                        worker_loop(q, cv, pending, active);
                    });
                if let Ok(handle) = spawn {
                    workers.push(handle);
                }
            }
        }
        #[cfg(target_arch = "wasm32")]
        let _ = worker_count;

        Self {
            queue,
            #[cfg(not(target_arch = "wasm32"))]
            wake,
            pending_commits,
            in_flight,
            mirror_header,
            #[cfg(not(target_arch = "wasm32"))]
            workers,
        }
    }

    /// Submits a model decode to the reusable pool, returning a non-blocking receiver
    /// used by streaming slot upgrades. Mandatory `expected_stamp` is enforced.
    pub fn submit_model_oneshot(
        &self,
        asset_id: String,
        expected_stamp: u64,
        payload: Arc<AlignedBytes>,
    ) -> std::sync::mpsc::Receiver<Result<Box<CookedModel>, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.in_flight.fetch_add(1, Ordering::AcqRel);
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.jobs.push_back(PoolJob::ModelOneshot {
            asset_id,
            expected_stamp,
            payload,
            tx,
        });
        #[cfg(not(target_arch = "wasm32"))]
        self.wake.notify_one();
        rx
    }

    /// WASM cooperative step: decodes queued jobs up to `budget_ms` (default 2.0 ms).
    /// On native, worker threads drain the queue automatically, so this is a no-op.
    pub fn step_budgeted(&self, budget_ms: f64) {
        #[cfg(target_arch = "wasm32")]
        {
            let limit = if budget_ms.is_finite() && budget_ms > 0.0 {
                budget_ms
            } else {
                2.0
            };
            let start = crate::author::probe::now_ms();
            loop {
                let job = {
                    let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
                    q.jobs.pop_front()
                };
                let Some(job) = job else {
                    break;
                };
                execute_job(job, &self.pending_commits, &self.in_flight);
                if crate::author::probe::now_ms() - start >= limit {
                    break;
                }
            }
            self.sync_frame_header();
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = budget_ms;
    }

    /// Mirrors the current atomic `pending_commits` count into `FrameHeader@0x18`
    /// on the host thread (`host::shared` is thread-local).
    #[inline]
    pub fn sync_frame_header(&self) -> u32 {
        let count = self.pending_commits.load(Ordering::Acquire);
        if self.mirror_header {
            crate::data_plane::frame_header::set_pending_residency_commits(count);
        }
        count
    }

    /// Decrements `pending_commits` when a one-shot streaming slot consumes its
    /// decoded model on the host thread, and mirrors the updated count to `FrameHeader@0x18`.
    #[inline]
    pub fn acknowledge_oneshot(&self) {
        let _ = self
            .pending_commits
            .try_update(Ordering::AcqRel, Ordering::Acquire, |c| {
                Some(c.saturating_sub(1))
            });
        self.sync_frame_header();
    }

    /// Number of decoded models ready to commit at the next tick boundary.
    #[inline]
    pub fn pending_commits(&self) -> u32 {
        self.pending_commits.load(Ordering::Acquire)
    }

    /// Number of jobs still queued or actively decoding on worker threads.
    #[inline]
    pub fn in_flight(&self) -> u32 {
        self.in_flight.load(Ordering::Acquire)
    }
}

impl Default for ResidencyDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for ResidencyDecoder {
    fn drop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            {
                let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
                q.closed = true;
                for _ in 0..self.workers.len() {
                    q.jobs.push_back(PoolJob::Shutdown);
                }
                self.wake.notify_all();
            }
            for h in self.workers.drain(..) {
                let _ = h.join();
            }
        }
    }
}

/// Process-wide reusable [`ResidencyDecoder`] shared by streaming upgrades.
pub(crate) fn global() -> &'static ResidencyDecoder {
    static GLOBAL: OnceLock<ResidencyDecoder> = OnceLock::new();
    GLOBAL.get_or_init(ResidencyDecoder::new)
}

fn default_worker_count() -> usize {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(2);
        cores.saturating_sub(1).clamp(1, 4)
    }
    #[cfg(target_arch = "wasm32")]
    {
        1
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn worker_loop(
    queue: Arc<Mutex<QueueState>>,
    wake: Arc<Condvar>,
    pending_commits: Arc<AtomicU32>,
    in_flight: Arc<AtomicU32>,
) {
    loop {
        let job = {
            let mut q = queue.lock().unwrap_or_else(|e| e.into_inner());
            while q.jobs.is_empty() && !q.closed {
                q = wake.wait(q).unwrap_or_else(|e| e.into_inner());
            }
            match q.jobs.pop_front() {
                Some(PoolJob::Shutdown) | None => return,
                Some(job) => job,
            }
        };
        // On this thread alone: a tick's or a frame's lanes never queue
        // behind a model that streams in.
        og_lanes::with_enabled(false, || execute_job(job, &pending_commits, &in_flight));
    }
}

fn execute_job(job: PoolJob, pending_commits: &Arc<AtomicU32>, in_flight: &Arc<AtomicU32>) {
    match job {
        PoolJob::ModelOneshot {
            asset_id,
            expected_stamp,
            payload,
            tx,
        } => {
            let res = Bundle::decode_model(&asset_id, &payload, expected_stamp)
                .map(Box::new)
                .map_err(|e| e.to_string());
            pending_commits.fetch_add(1, Ordering::AcqRel);
            let _ = tx.send(res);
            in_flight.fetch_sub(1, Ordering::AcqRel);
        }
        #[cfg(not(target_arch = "wasm32"))]
        PoolJob::Shutdown => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_bundle::format::{BlobKind, Model, ModelMeta, row_hash};
    use og_bundle::og_blob::BlobWriter;

    #[test]
    fn oneshot_model_decode_enforces_expected_stamp() {
        crate::data_plane::frame_header::init(0, 0);
        let mut w = BlobWriter::new(Model::type_hash(), 1001);
        w.table("meta", &[ModelMeta::default()], row_hash::<ModelMeta>());
        let payload = Arc::new(AlignedBytes::from_slice(&w.finish()));

        let decoder = ResidencyDecoder::with_options(1, true);
        let rx = decoder.submit_model_oneshot("models/tampered".into(), 1001 ^ 1, payload);
        let res = rx.recv().expect("worker replies");
        assert!(decoder.pending_commits() >= 1);
        decoder.acknowledge_oneshot();
        assert_eq!(decoder.pending_commits(), 0);
        let err = match res {
            Ok(_) => panic!("tampered stamp must be rejected"),
            Err(e) => e,
        };
        assert!(
            err.contains("stamp") || err.contains("Stamp") || err.contains("mismatch"),
            "expected stamp mismatch error, got: {err}"
        );
    }
}
