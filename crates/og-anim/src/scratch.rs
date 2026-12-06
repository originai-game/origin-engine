//! Reusable scratch buffers for skeletal FK, IK and constraint solving.
//!
//! Eliminates per-constraint heap allocations (`chain_model`, FABRIK passes,
//! look-at paths) and provides incremental dirty-subtree FK updates so
//! multi-chain constraints (foot locks, IK, spring bones) recompute only the
//! nodes whose local transforms changed instead of the whole skeleton.

use crate::asset::{NONE, SkeletonAsset};
use crate::xform::Trs;
use og_core::glam::{Mat4, Quat, Vec3};

/// Per-lane / per-tick reusable scratch workspace for FK and IK evaluation.
#[derive(Clone, Debug, Default)]
pub struct AnimScratch {
    /// Model-space `Trs` per skeleton node.
    pub model: Vec<Trs>,
    /// Model-space `Mat4` per skeleton node.
    pub matrices: Vec<Mat4>,
    /// World-space `Mat4` per skeleton node (optional caller scratch).
    pub world: Vec<Mat4>,
    /// Visited flags for sparse ancestor-chain evaluation.
    pub done: Vec<bool>,
    /// Dirty flags for incremental subtree FK updates on `matrices`.
    pub dirty: Vec<bool>,
    /// Scratch node path (ancestor walk).
    pub path: Vec<u32>,
    /// Scratch sorted node indices (topological order).
    pub chain: Vec<usize>,
    /// Scratch joint positions for FABRIK.
    pub positions: Vec<Vec3>,
    /// Scratch bone lengths for FABRIK.
    pub lengths: Vec<f32>,
    /// Scratch saved animated rotations for weighted blends.
    pub animated: Vec<Quat>,
    /// Whether `matrices` currently holds a valid base FK for the active skeleton.
    matrices_valid: bool,
    /// Entity bits the cached `matrices` belong to (invalidated on switch).
    active_entity: u64,
}

impl AnimScratch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets incremental FK tracking when switching to a different skeleton
    /// entity (or after a pose reset). Preserves all allocated capacities.
    pub fn begin_skeleton(&mut self, entity_bits: u64, node_count: usize) {
        if self.active_entity != entity_bits || self.matrices.len() != node_count {
            self.active_entity = entity_bits;
            self.matrices_valid = false;
        }
        if self.model.len() < node_count {
            self.model.resize(node_count, Trs::IDENTITY);
        }
        if self.done.len() < node_count {
            self.done.resize(node_count, false);
        }
        if self.dirty.len() < node_count {
            self.dirty.resize(node_count, false);
        }
    }

    /// Invalidates cached FK matrices (e.g. if the caller changed skeleton or
    /// replaced the whole pose).
    pub fn invalidate_fk(&mut self) {
        self.matrices_valid = false;
    }

    /// Computes model-space `Trs` for `nodes` and their ancestors into
    /// `self.model` without allocating, bit-for-bit matching
    /// [`SkeletonAsset::model_space`].
    pub fn chain_model(&mut self, skeleton: &SkeletonAsset, pose: &[Trs], nodes: &[u32]) {
        let n = skeleton.nodes.len();
        if self.model.len() < n {
            self.model.resize(n, Trs::IDENTITY);
        }
        self.done.clear();
        self.done.resize(n, false);
        self.path.clear();
        for &node in nodes {
            let mut cur = node;
            while cur != NONE && !self.done[cur as usize] {
                self.path.push(cur);
                cur = skeleton.nodes[cur as usize].parent;
            }
            for &m in self.path.iter().rev() {
                let idx = m as usize;
                self.model[idx] = match skeleton.nodes[idx].parent {
                    NONE => pose[idx],
                    p => self.model[p as usize].mul(&pose[idx]),
                };
                self.done[idx] = true;
            }
            self.path.clear();
        }
    }

    /// Computes full-skeleton model-space `Mat4` once into `self.matrices` and
    /// clears all dirty bits.
    pub fn compute_full_matrices(&mut self, skeleton: &SkeletonAsset, pose: &[Trs]) {
        skeleton.model_matrices_into(pose, &mut self.matrices);
        self.dirty.clear();
        self.dirty.resize(skeleton.nodes.len(), false);
        self.matrices_valid = true;
    }

    /// Marks `root_node` and all of its descendants dirty so the next
    /// [`Self::ensure_matrices`] recomputes only that subtree.
    ///
    /// Because `SkeletonAsset::nodes` is guaranteed to be in topological order
    /// (parents precede children), a single forward scan from `root_node`
    /// captures the entire subtree in O(nodes - root_node) with zero allocations.
    pub fn mark_dirty_subtree(&mut self, skeleton: &SkeletonAsset, root_node: u32) {
        if !self.matrices_valid {
            return;
        }
        let root = root_node as usize;
        let n = skeleton.nodes.len();
        if root >= n {
            return;
        }
        if self.dirty.len() < n {
            self.dirty.resize(n, false);
        }
        self.dirty[root] = true;
        for i in (root + 1)..n {
            let p = skeleton.nodes[i].parent;
            if p != NONE && self.dirty[p as usize] {
                self.dirty[i] = true;
            }
        }
    }

    /// Marks every node in `nodes` and their subtrees dirty.
    pub fn mark_dirty_nodes(&mut self, skeleton: &SkeletonAsset, nodes: &[u32]) {
        if !self.matrices_valid || nodes.is_empty() {
            return;
        }
        let n = skeleton.nodes.len();
        if self.dirty.len() < n {
            self.dirty.resize(n, false);
        }
        let mut min_idx = n;
        for &node in nodes {
            let idx = node as usize;
            if idx < n {
                self.dirty[idx] = true;
                min_idx = min_idx.min(idx);
            }
        }
        for i in (min_idx + 1)..n {
            let p = skeleton.nodes[i].parent;
            if p != NONE && self.dirty[p as usize] {
                self.dirty[i] = true;
            }
        }
    }

    /// Ensures `self.matrices` is up-to-date for `pose`: runs a full FK pass
    /// on first use, and incremental dirty-subtree FK on subsequent calls.
    pub fn ensure_matrices(&mut self, skeleton: &SkeletonAsset, pose: &[Trs]) -> &[Mat4] {
        let n = skeleton.nodes.len();
        if !self.matrices_valid || self.matrices.len() != n {
            self.compute_full_matrices(skeleton, pose);
        } else {
            for i in 0..n {
                if self.dirty[i] {
                    let local = pose[i].to_mat4();
                    self.matrices[i] = match skeleton.nodes[i].parent {
                        NONE => local,
                        p => self.matrices[p as usize] * local,
                    };
                    self.dirty[i] = false;
                }
            }
        }
        &self.matrices[..n]
    }
}
