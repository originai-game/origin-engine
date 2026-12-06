//! Deterministic static Rust-System `ParallelBatch` DAG scheduler & native
//! `DoubleBufferedScene` for Sim/Render pipelining (RFC-01 §3.1.6).
//!
//! Pure Rust internal systems with disjoint read/write sets are statically grouped
//! into deterministic `ParallelBatch`es; TS systems (sharing the single JS thread)
//! form deterministic serial barriers. Native hosts alternate between two
//! `ExtractedScene` slots so rendering reads slot `read_idx` while the next frame's
//! read-only extract fills `write_idx` (degrading cleanly to single-slot sync on WASM).

use std::collections::BTreeSet;

/// Execution kind of one scheduled system node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemKind {
    /// Pure Rust system eligible for static DAG batching via `og-lanes`.
    RustPure,
    /// JavaScript/TypeScript system (pinned to JS host thread; acts as serial barrier).
    TypeScript,
}

/// Static read/write declaration of one system for DAG batch compilation.
#[derive(Clone, Debug)]
pub struct SystemNode {
    pub index: usize,
    pub kind: SystemKind,
    pub reads: BTreeSet<String>,
    pub writes: BTreeSet<String>,
}

/// One deterministic execution stage: either a single serial system or a batch of
/// non-conflicting pure-Rust systems executed via `og-lanes` and committed in
/// registration order (`system_indices` sorted ascending).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParallelBatch {
    pub system_indices: Vec<usize>,
    pub parallel: bool,
}

/// Compiles an ordered list of systems into deterministic [`ParallelBatch`] stages.
///
/// Invariant: two systems `a` and `b` share a parallel batch iff:
/// 1. Both are [`SystemKind::RustPure`],
/// 2. `a.writes` is disjoint from `b.writes`,
/// 3. `a.writes` is disjoint from `b.reads`, and
/// 4. `b.writes` is disjoint from `a.reads`.
///
/// Relative order of conflicting systems is strictly preserved, guaranteeing
/// bit-identical simulation results across 1-thread and N-thread runs.
pub fn compile_parallel_batches(nodes: &[SystemNode]) -> Vec<ParallelBatch> {
    let mut batches: Vec<ParallelBatch> = Vec::new();
    let mut batch_reads: BTreeSet<String> = BTreeSet::new();
    let mut batch_writes: BTreeSet<String> = BTreeSet::new();
    let mut current: Vec<usize> = Vec::new();

    let flush = |batches: &mut Vec<ParallelBatch>,
                 current: &mut Vec<usize>,
                 reads: &mut BTreeSet<String>,
                 writes: &mut BTreeSet<String>| {
        if !current.is_empty() {
            let parallel = current.len() > 1;
            batches.push(ParallelBatch {
                system_indices: core::mem::take(current),
                parallel,
            });
            reads.clear();
            writes.clear();
        }
    };

    for node in nodes {
        if node.kind == SystemKind::TypeScript {
            flush(
                &mut batches,
                &mut current,
                &mut batch_reads,
                &mut batch_writes,
            );
            batches.push(ParallelBatch {
                system_indices: vec![node.index],
                parallel: false,
            });
            continue;
        }
        let conflicts = !node.writes.is_disjoint(&batch_writes)
            || !node.writes.is_disjoint(&batch_reads)
            || !node.reads.is_disjoint(&batch_writes);
        if conflicts {
            flush(
                &mut batches,
                &mut current,
                &mut batch_reads,
                &mut batch_writes,
            );
        }
        current.push(node.index);
        batch_reads.extend(node.reads.iter().cloned());
        batch_writes.extend(node.writes.iter().cloned());
    }
    flush(
        &mut batches,
        &mut current,
        &mut batch_reads,
        &mut batch_writes,
    );
    batches
}

/// Double-buffered extraction scene container (`[S; 2]`) for native Sim/Render pipelining.
///
/// Write slot receives immutable `&World` extraction while the render backend consumes
/// the opposite read slot; on `wasm32`, both indices alias slot `0` to avoid extra RAM.
pub struct DoubleBufferedScene<S> {
    slots: Vec<S>,
    write_idx: usize,
    read_idx: usize,
}

impl<S: Default> Default for DoubleBufferedScene<S> {
    fn default() -> Self {
        Self::new(S::default)
    }
}

impl<S> DoubleBufferedScene<S> {
    /// Creates a 2-slot buffer natively or a 1-slot buffer on `wasm32`.
    pub fn new(mut make: impl FnMut() -> S) -> Self {
        let count = if cfg!(target_arch = "wasm32") { 1 } else { 2 };
        let mut slots = Vec::with_capacity(count);
        for _ in 0..count {
            slots.push(make());
        }
        Self {
            slots,
            write_idx: 0,
            read_idx: 0,
        }
    }

    /// Number of backing scene slots (2 on native, 1 on `wasm32`).
    #[inline]
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    /// Mutable access to the current extraction write slot.
    #[inline]
    pub fn write_slot_mut(&mut self) -> &mut S {
        &mut self.slots[self.write_idx]
    }

    /// Immutable access to the latest published render read slot.
    #[inline]
    pub fn read_slot(&self) -> &S {
        &self.slots[self.read_idx]
    }

    /// Publishes the completed write slot as the new read slot and advances the write slot.
    #[inline]
    pub fn publish(&mut self) -> &S {
        self.read_idx = self.write_idx;
        if self.slots.len() > 1 {
            self.write_idx = (self.write_idx + 1) % self.slots.len();
        }
        &self.slots[self.read_idx]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(index: usize, kind: SystemKind, r: &[&str], w: &[&str]) -> SystemNode {
        SystemNode {
            index,
            kind,
            reads: r.iter().map(|s| (*s).to_string()).collect(),
            writes: w.iter().map(|s| (*s).to_string()).collect(),
        }
    }

    #[test]
    fn batches_disjoint_rust_systems_and_preserves_conflicts_and_ts_barriers() {
        let nodes = vec![
            node(0, SystemKind::RustPure, &["Transform"], &["Velocity"]),
            node(1, SystemKind::RustPure, &["Transform"], &["Health"]),
            node(2, SystemKind::RustPure, &["Velocity"], &["Transform"]),
            node(3, SystemKind::TypeScript, &["Transform"], &["Score"]),
            node(4, SystemKind::RustPure, &["Audio"], &["AudioOut"]),
            node(5, SystemKind::RustPure, &["Light"], &["Shadow"]),
        ];
        let batches = compile_parallel_batches(&nodes);
        assert_eq!(
            batches,
            vec![
                ParallelBatch {
                    system_indices: vec![0, 1],
                    parallel: true,
                },
                ParallelBatch {
                    system_indices: vec![2],
                    parallel: false,
                },
                ParallelBatch {
                    system_indices: vec![3],
                    parallel: false,
                },
                ParallelBatch {
                    system_indices: vec![4, 5],
                    parallel: true,
                },
            ]
        );
    }

    #[test]
    fn double_buffered_scene_alternates_slots_natively() {
        let mut db = DoubleBufferedScene::new(Vec::<u32>::new);
        db.write_slot_mut().push(1);
        assert_eq!(db.publish(), &[1]);
        if !cfg!(target_arch = "wasm32") {
            assert_eq!(db.slot_count(), 2);
            db.write_slot_mut().clear();
            db.write_slot_mut().push(2);
            // Previous read slot stays intact until publish()!
            assert_eq!(db.read_slot(), &[1]);
            assert_eq!(db.publish(), &[2]);
        }
    }
}
