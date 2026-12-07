//! Reusable off-thread (native) / budgeted-queue (WASM) [`ResidencyDecoder`]
//! with mandatory `cook_stamp` verification and deterministic tick-boundary commit.
//!
//! Architecture (RFC-05 §4.1–§4.3, RFC-00 §2.2A):
//! - Background worker threads (native: fixed pool `min(cores - 1, 4).max(1)`)
//!   or frame-budgeted decoder steps (WASM: 2 ms budget) perform CPU-heavy
//!   decompression (`meshopt`, `LZ4`, `og.Model`, `og.GeometryChunk`,
//!   `og.TerrainChunk`) using thread-local reusable [`MeshoptScratch`] buffers.
//! - Every decode MUST supply a non-optional `expected_stamp: u64` from the
//!   bundle manifest; tampered or mismatched blobs fail with
//!   `BlobError::StampMismatch`.
//! - Workers NEVER mutate ECS, physics, `RenderScene`, or the host-thread
//!   `SHARED` buffer directly. They push [`DecodedArtifact`]s into the ready
//!   queue and increment an atomic `pending_commits` counter; the host thread
//!   mirrors that counter into
//!   [`crate::data_plane::frame_header::set_pending_residency_commits`] (`0x18`)
//!   via [`ResidencyDecoder::sync_frame_header`].
//! - At `tick_boundary`, [`ResidencyDecoder::drain_and_commit_at_tick_boundary`]
//!   atomically drains all completed artifacts and sorts them deterministically
//!   by `(stage, asset_id)` so async completion-order jitter NEVER alters commit
//!   order or simulation state.

use og_bundle::format::{BlobKind, GeometryChunk, Model, TerrainChunk};
use og_bundle::meshopt_codec::MeshoptScratch;
use og_bundle::og_blob::{AlignedBytes, Blob, Expect};
use og_bundle::runtime::{
    Bundle, ControlChunk, CookedModel, DecodedGeometryChunk, GeometryChunkView, HeightChunk,
    TerrainView,
};
use og_render::MeshData;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Condvar;

/// Deterministic decode stage priority. Lower discriminant commits first at a
/// tick boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum DecodeStage {
    CoarseGeometry = 0,
    FineGeometry = 1,
    SplatControl = 2,
    CollisionHeight = 3,
    Sound = 4,
}

/// Commit barrier policy separating presentation upgrades from simulation data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommitPolicy {
    /// Presentation-only upgrades (`StateScope::Session`): visible on the next
    /// frame after the tick boundary, never read by simulation systems.
    VisualSession,
    /// Simulation-affecting residency (e.g. collision heightfield): commits
    /// strictly at `tick_boundary` on or after `min_tick`.
    SimTickBarrier(u64),
}

impl DecodeStage {
    /// Default commit policy for a given decode stage.
    #[inline]
    pub const fn default_policy(self, barrier_tick: u64) -> CommitPolicy {
        match self {
            DecodeStage::CollisionHeight => CommitPolicy::SimTickBarrier(barrier_tick),
            DecodeStage::CoarseGeometry
            | DecodeStage::FineGeometry
            | DecodeStage::SplatControl
            | DecodeStage::Sound => CommitPolicy::VisualSession,
        }
    }
}

/// A self-contained decode job submitted to [`ResidencyDecoder`].
pub struct DecodeRequest {
    pub asset_id: String,
    pub stage: DecodeStage,
    /// Mandatory cook stamp from `BundleManifest`; verified against blob header.
    pub expected_stamp: u64,
    /// Expected `BlobKind::type_hash()`.
    pub expected_type_hash: u64,
    /// 16-byte aligned raw `.ogb` bytes.
    pub payload: Arc<AlignedBytes>,
    /// Optional artificial delay (microseconds) for deterministic jitter tests.
    #[cfg(test)]
    pub test_delay_us: u64,
}

impl DecodeRequest {
    /// Constructs a decode request for a full `og.Model` blob.
    pub fn model(
        asset_id: impl Into<String>,
        expected_stamp: u64,
        payload: Arc<AlignedBytes>,
    ) -> Self {
        Self {
            asset_id: asset_id.into(),
            stage: DecodeStage::FineGeometry,
            expected_stamp,
            expected_type_hash: Model::type_hash(),
            payload,
            #[cfg(test)]
            test_delay_us: 0,
        }
    }

    /// Constructs a decode request for an `og.GeometryChunk` (coarse or fine).
    pub fn geometry_chunk(
        asset_id: impl Into<String>,
        stage: DecodeStage,
        expected_stamp: u64,
        payload: Arc<AlignedBytes>,
    ) -> Self {
        Self {
            asset_id: asset_id.into(),
            stage,
            expected_stamp,
            expected_type_hash: GeometryChunk::type_hash(),
            payload,
            #[cfg(test)]
            test_delay_us: 0,
        }
    }

    /// Constructs a decode request for an `og.TerrainChunk` (collision height or splat control).
    pub fn terrain_chunk(
        asset_id: impl Into<String>,
        stage: DecodeStage,
        expected_stamp: u64,
        payload: Arc<AlignedBytes>,
    ) -> Self {
        Self {
            asset_id: asset_id.into(),
            stage,
            expected_stamp,
            expected_type_hash: TerrainChunk::type_hash(),
            payload,
            #[cfg(test)]
            test_delay_us: 0,
        }
    }
}

/// Decoded payload produced on a worker thread (or budgeted WASM step).
pub enum DecodedPayload {
    Model(Box<CookedModel>),
    CoarseMesh(MeshData),
    FineGeometry(Box<DecodedGeometryChunk>),
    HeightChunk(HeightChunk),
    ControlChunk(Option<ControlChunk>),
    Error(String),
}

/// One completed decode artifact waiting to commit at `tick_boundary`.
pub struct DecodedArtifact {
    pub asset_id: String,
    pub stage: DecodeStage,
    pub expected_stamp: u64,
    pub payload: DecodedPayload,
}

/// Optional one-shot callback channel for streaming-slot model decodes.
type ModelCallback = std::sync::mpsc::Sender<Result<Box<CookedModel>, String>>;

enum PoolJob {
    Artifact(DecodeRequest),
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
    ready: Arc<Mutex<Vec<DecodedArtifact>>>,
    pending_commits: Arc<AtomicU32>,
    in_flight: Arc<AtomicU32>,
    mirror_header: bool,
    #[cfg(target_arch = "wasm32")]
    scratch: Mutex<MeshoptScratch>,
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
        let ready = Arc::new(Mutex::new(Vec::new()));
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
                let r = Arc::clone(&ready);
                let pending = Arc::clone(&pending_commits);
                let active = Arc::clone(&in_flight);
                let spawn = std::thread::Builder::new()
                    .name(format!("og-residency-{i}"))
                    .spawn(move || {
                        worker_loop(q, cv, r, pending, active);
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
            ready,
            pending_commits,
            in_flight,
            mirror_header,
            #[cfg(target_arch = "wasm32")]
            scratch: Mutex::new(MeshoptScratch::default()),
            #[cfg(not(target_arch = "wasm32"))]
            workers,
        }
    }

    /// Enqueues a [`DecodeRequest`] for asynchronous decoding.
    pub fn submit(&self, req: DecodeRequest) {
        self.in_flight.fetch_add(1, Ordering::AcqRel);
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        q.jobs.push_back(PoolJob::Artifact(req));
        #[cfg(not(target_arch = "wasm32"))]
        self.wake.notify_one();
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

    /// WASM cooperative step: decodes queued jobs in deterministic `(stage, asset_id)`
    /// order up to `budget_ms` (default 2.0 ms). On native, worker threads drain the
    /// queue automatically, so this is a no-op.
    pub fn step_budgeted(&self, budget_ms: f64) {
        #[cfg(target_arch = "wasm32")]
        {
            let limit = if budget_ms.is_finite() && budget_ms > 0.0 {
                budget_ms
            } else {
                2.0
            };
            let start = crate::author::probe::now_ms();
            let mut scratch = self.scratch.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                let job = {
                    let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
                    q.jobs.pop_front()
                };
                let Some(job) = job else {
                    break;
                };
                execute_job(
                    job,
                    &mut scratch,
                    &self.ready,
                    &self.pending_commits,
                    &self.in_flight,
                );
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

    /// Number of decoded artifacts ready to commit at the next tick boundary.
    #[inline]
    pub fn pending_commits(&self) -> u32 {
        self.pending_commits.load(Ordering::Acquire)
    }

    /// Number of jobs still queued or actively decoding on worker threads.
    #[inline]
    pub fn in_flight(&self) -> u32 {
        self.in_flight.load(Ordering::Acquire)
    }

    /// Drains all completed artifacts at `tick_boundary`, sorting them deterministically
    /// by `(stage, asset_id)` so async completion jitter NEVER changes commit order,
    /// and resets `pending_commits` + `FrameHeader@0x18` to `0`.
    pub fn drain_and_commit_at_tick_boundary(&self, _tick: u64) -> Vec<DecodedArtifact> {
        let mut drained = {
            let mut r = self.ready.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut *r)
        };
        self.pending_commits.store(0, Ordering::Release);
        if self.mirror_header {
            crate::data_plane::frame_header::set_pending_residency_commits(0);
        }
        og_core::sort::sort_by(&mut drained, |a, b| {
            a.stage
                .cmp(&b.stage)
                .then_with(|| a.asset_id.cmp(&b.asset_id))
                .then_with(|| a.expected_stamp.cmp(&b.expected_stamp))
        });
        drained
    }

    /// Blocks until every submitted job has finished decoding (useful for tests
    /// and deterministic barrier sync).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn wait_idle(&self) {
        while self.in_flight.load(Ordering::Acquire) > 0 {
            std::thread::yield_now();
        }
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
    ready: Arc<Mutex<Vec<DecodedArtifact>>>,
    pending_commits: Arc<AtomicU32>,
    in_flight: Arc<AtomicU32>,
) {
    let mut scratch = MeshoptScratch::default();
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
        execute_job(job, &mut scratch, &ready, &pending_commits, &in_flight);
    }
}

fn execute_job(
    job: PoolJob,
    scratch: &mut MeshoptScratch,
    ready: &Arc<Mutex<Vec<DecodedArtifact>>>,
    pending_commits: &Arc<AtomicU32>,
    in_flight: &Arc<AtomicU32>,
) {
    match job {
        PoolJob::Artifact(req) => {
            #[cfg(test)]
            if req.test_delay_us > 0 {
                std::thread::sleep(std::time::Duration::from_micros(req.test_delay_us));
            }
            let payload = decode_request(&req, scratch);
            let artifact = DecodedArtifact {
                asset_id: req.asset_id,
                stage: req.stage,
                expected_stamp: req.expected_stamp,
                payload,
            };
            {
                let mut r = ready.lock().unwrap_or_else(|e| e.into_inner());
                r.push(artifact);
            }
            pending_commits.fetch_add(1, Ordering::AcqRel);
            in_flight.fetch_sub(1, Ordering::AcqRel);
        }
        PoolJob::ModelOneshot {
            asset_id,
            expected_stamp,
            payload,
            tx,
        } => {
            let res = Bundle::decode_model(&asset_id, &payload, expected_stamp)
                .map(Box::new)
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
            pending_commits.fetch_add(1, Ordering::AcqRel);
            in_flight.fetch_sub(1, Ordering::AcqRel);
        }
        #[cfg(not(target_arch = "wasm32"))]
        PoolJob::Shutdown => {}
    }
}

/// Executes one [`DecodeRequest`] synchronously on the caller's thread with
/// mandatory `expected_stamp` verification.
pub fn decode_request(req: &DecodeRequest, scratch: &mut MeshoptScratch) -> DecodedPayload {
    let bytes: &[u8] = &req.payload;
    let expect = Expect {
        type_hash: req.expected_type_hash,
        stamp: Some(req.expected_stamp),
    };
    let blob = match Blob::open(bytes, &req.asset_id, &expect) {
        Ok(b) => b,
        Err(e) => return DecodedPayload::Error(e.to_string()),
    };

    if req.expected_type_hash == Model::type_hash() {
        return match Bundle::decode_model(&req.asset_id, bytes, req.expected_stamp) {
            Ok(model) => DecodedPayload::Model(Box::new(model)),
            Err(e) => DecodedPayload::Error(e.to_string()),
        };
    }

    if req.expected_type_hash == GeometryChunk::type_hash() {
        let view = match GeometryChunkView::from_blob(blob) {
            Ok(v) => v,
            Err(e) => return DecodedPayload::Error(e.to_string()),
        };
        return match req.stage {
            DecodeStage::CoarseGeometry => match view.decode_coarse(scratch) {
                Ok(mesh) => DecodedPayload::CoarseMesh(mesh),
                Err(e) => DecodedPayload::Error(e.to_string()),
            },
            _ => match view.decode_fine(scratch) {
                Ok(chunk) => DecodedPayload::FineGeometry(Box::new(chunk)),
                Err(e) => DecodedPayload::Error(e.to_string()),
            },
        };
    }

    if req.expected_type_hash == TerrainChunk::type_hash() {
        let view = match TerrainView::from_blob(blob) {
            Ok(v) => v,
            Err(e) => return DecodedPayload::Error(e.to_string()),
        };
        return match req.stage {
            DecodeStage::SplatControl => match view.decode_splat_control() {
                Ok(ctrl) => DecodedPayload::ControlChunk(ctrl),
                Err(e) => DecodedPayload::Error(e.to_string()),
            },
            _ => match view.decode_height_and_holes() {
                Ok(hc) => DecodedPayload::HeightChunk(hc),
                Err(e) => DecodedPayload::Error(e.to_string()),
            },
        };
    }

    DecodedPayload::Error(format!(
        "{}: unsupported type_hash 0x{:016x} for ResidencyDecoder",
        req.asset_id, req.expected_type_hash
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_bundle::format::{TerrainChunk, TerrainChunkMeta, row_hash};
    use og_bundle::og_blob::BlobWriter;
    use og_core::hash::StableHasher;

    fn make_terrain_chunk_blob(cx: i32, cz: i32, stamp: u64) -> Arc<AlignedBytes> {
        let cols = 5u32;
        let rows = 5u32;
        let mut raw_heights = Vec::with_capacity((cols * rows * 2) as usize);
        for i in 0..(cols * rows) {
            let v =
                ((i * 2500 + (cx.unsigned_abs() * 700 + cz.unsigned_abs() * 300)) % 65535) as u16;
            raw_heights.extend_from_slice(&v.to_le_bytes());
        }
        let compressed_heights = og_bundle::og_blob::lz4::compress(&raw_heights);
        let meta = TerrainChunkMeta {
            cx,
            cz,
            size_x: 64.0,
            size_z: 64.0,
            origin_x: cx as f32 * 64.0,
            origin_z: cz as f32 * 64.0,
            columns: cols,
            rows,
            height_min: 0.0,
            height_max: 100.0,
            control_width: 0,
            control_height: 0,
            control_pages: 0,
            has_holes: 0,
            flags: 0,
        };
        let mut w = BlobWriter::new(TerrainChunk::type_hash(), stamp);
        w.table("meta", &[meta], row_hash::<TerrainChunkMeta>())
            .raw("heights", compressed_heights, 4);
        Arc::new(AlignedBytes::from_slice(&w.finish()))
    }

    fn hash_artifacts(artifacts: &[DecodedArtifact]) -> u64 {
        let mut h = StableHasher::new();
        h.write_u64(artifacts.len() as u64);
        for a in artifacts {
            h.write_str(&a.asset_id);
            h.write_u64(a.stage as u64);
            h.write_u64(a.expected_stamp);
            match &a.payload {
                DecodedPayload::HeightChunk(hc) => {
                    h.write_u64(1);
                    h.write_u64(hc.cx as u64);
                    h.write_u64(hc.cz as u64);
                    for &v in &hc.heights {
                        h.write_u64(v.to_bits() as u64);
                    }
                }
                DecodedPayload::Error(e) => {
                    h.write_u64(99);
                    h.write_str(e);
                }
                _ => h.write_u64(2),
            }
        }
        h.finish()
    }

    #[test]
    fn residency_async_jitter_determinism() {
        let specs = [
            ("terrain/c_0_0", 0, 0, 1001u64),
            ("terrain/c_1_0", 1, 0, 1002u64),
            ("terrain/c_0_1", 0, 1, 1003u64),
            ("terrain/c_1_1", 1, 1, 1004u64),
            ("terrain/c_2_0", 2, 0, 1005u64),
            ("terrain/c_2_1", 2, 1, 1006u64),
        ];

        // 1. Synchronous deterministic baseline.
        let mut scratch = MeshoptScratch::default();
        let mut baseline = Vec::new();
        for (id, cx, cz, stamp) in &specs {
            let payload = make_terrain_chunk_blob(*cx, *cz, *stamp);
            let req =
                DecodeRequest::terrain_chunk(*id, DecodeStage::CollisionHeight, *stamp, payload);
            let decoded = decode_request(&req, &mut scratch);
            assert!(
                matches!(decoded, DecodedPayload::HeightChunk(_)),
                "baseline decode must succeed"
            );
            baseline.push(DecodedArtifact {
                asset_id: (*id).to_string(),
                stage: DecodeStage::CollisionHeight,
                expected_stamp: *stamp,
                payload: decoded,
            });
        }
        og_core::sort::sort_by(&mut baseline, |a, b| {
            a.stage
                .cmp(&b.stage)
                .then_with(|| a.asset_id.cmp(&b.asset_id))
        });
        let baseline_hash = hash_artifacts(&baseline);

        // 2. Async multi-threaded pool with reversed artificial completion jitter
        //    and FrameHeader@0x18 mirroring enabled.
        crate::data_plane::frame_header::init(0, 0);
        let decoder = ResidencyDecoder::with_options(4, true);
        for (idx, (id, cx, cz, stamp)) in specs.iter().enumerate() {
            let payload = make_terrain_chunk_blob(*cx, *cz, *stamp);
            let mut req =
                DecodeRequest::terrain_chunk(*id, DecodeStage::CollisionHeight, *stamp, payload);
            // Reverse completion order via microsecond jitter (first job slowest, last fastest).
            req.test_delay_us = ((specs.len() - idx) as u64) * 800;
            decoder.submit(req);
        }
        decoder.wait_idle();
        decoder.sync_frame_header();

        assert_eq!(decoder.pending_commits(), specs.len() as u32);
        assert_eq!(
            crate::data_plane::frame_header::read().pending_residency_commits,
            specs.len() as u32,
            "FrameHeader@0x18 must mirror pending_residency_commits before tick boundary"
        );

        let committed = decoder.drain_and_commit_at_tick_boundary(1);
        assert_eq!(decoder.pending_commits(), 0);
        assert_eq!(
            crate::data_plane::frame_header::read().pending_residency_commits,
            0,
            "FrameHeader@0x18 must reset to 0 after tick-boundary commit"
        );
        assert_eq!(
            hash_artifacts(&committed),
            baseline_hash,
            "async completion-order jitter must produce bit-identical tick-boundary commit state"
        );

        // 3. Mandatory cook_stamp verification: 1-byte tampered stamp MUST fail.
        let tampered_payload = make_terrain_chunk_blob(0, 0, 1001);
        let bad_req = DecodeRequest::terrain_chunk(
            "terrain/tampered",
            DecodeStage::CollisionHeight,
            1001 ^ 1, // 1-bit/byte tampered expected stamp
            tampered_payload,
        );
        match decode_request(&bad_req, &mut scratch) {
            DecodedPayload::Error(msg) => {
                assert!(
                    msg.contains("stamp") || msg.contains("Stamp") || msg.contains("mismatch"),
                    "expected stamp mismatch error, got: {msg}"
                );
            }
            _ => panic!("tampered stamp must be rejected by ResidencyDecoder"),
        }
    }
}
