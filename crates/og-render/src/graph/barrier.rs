//! Automatic barrier synthesis and debug/validation-mode barrier verification
//! for `wgpu-flash`'s home-state discipline.
//!
//! `wgpu-flash` strips per-resource state tracking inside render passes for zero
//! CPU overhead: compute passes return buffers to readable home state, while
//! raster passes that write storage buffers (`BufferAccess::StorageWrite` or
//! `BufferAccess::StorageReadWrite`) MUST issue `CommandEncoder::transition_resources`
//! immediately before opening the pass. This module synthesizes those barriers
//! automatically from `RenderGraph` declarations and verifies them in debug and
//! `graph-validate` builds.

use crate::graph::{BufferAccess, GraphBuffer, PassKind};
use std::collections::HashSet;

/// One explicit barrier operation synthesized by [`crate::graph::RenderGraph::compile`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BarrierOp {
    /// Emits `encoder.transition_resources([BufferTransition { buffer, state }], [])`
    /// immediately before opening a raster pass.
    RasterStorageBuffer {
        buffer: GraphBuffer,
        state: wgpu::BufferUses,
    },
    /// Records a compute-to-compute or compute-to-raster buffer hazard verified in
    /// validation builds.
    ComputeBufferHazard {
        buffer: GraphBuffer,
        prev: BufferAccess,
        next: BufferAccess,
    },
}

/// All barriers synthesized for one compiled pass in execution order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PassBarriers {
    pub ops: Vec<BarrierOp>,
}

impl PassBarriers {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// Buffers declared for writable storage access inside this raster pass.
    pub fn raster_storage_buffers(
        &self,
    ) -> impl Iterator<Item = (GraphBuffer, wgpu::BufferUses)> + '_ {
        self.ops.iter().filter_map(|op| match *op {
            BarrierOp::RasterStorageBuffer { buffer, state } => Some((buffer, state)),
            BarrierOp::ComputeBufferHazard { .. } => None,
        })
    }

    /// Emits `encoder.transition_resources(...)` for every [`BarrierOp::RasterStorageBuffer`]
    /// resolved to a live `wgpu::Buffer`.
    #[allow(dead_code)]
    pub(crate) fn emit_for_pass<'a, F>(&self, encoder: &mut crate::Encoder, mut resolve: F) -> usize
    where
        F: FnMut(GraphBuffer) -> Option<&'a wgpu::Buffer>,
    {
        let mut transitions: Vec<wgpu::BufferTransition<&'a wgpu::Buffer>> = Vec::new();
        for (buf, state) in self.raster_storage_buffers() {
            if let Some(gpu_buf) = resolve(buf) {
                transitions.push(wgpu::BufferTransition {
                    buffer: gpu_buf,
                    state,
                });
            }
        }
        let count = transitions.len();
        if count > 0 {
            encoder.transition_resources(transitions.into_iter(), std::iter::empty());
        }
        count
    }
}

/// Synthesizes barriers for every pass in compiled execution order.
pub(crate) fn synthesize(
    order: &[usize],
    pass_kinds: &[PassKind],
    pass_buf_reads: &[Vec<(GraphBuffer, BufferAccess)>],
    pass_buf_writes: &[Vec<(GraphBuffer, BufferAccess)>],
) -> Vec<PassBarriers> {
    let mut last_write: std::collections::HashMap<GraphBuffer, (PassKind, BufferAccess)> =
        std::collections::HashMap::new();
    let mut result = Vec::with_capacity(order.len());

    for &pass_idx in order {
        let kind = pass_kinds[pass_idx];
        let mut ops = Vec::new();
        let mut seen_raster_bufs: HashSet<GraphBuffer> = HashSet::new();

        // Record compute hazards when reading or overwriting a previously written buffer.
        for &(buf, access) in pass_buf_reads[pass_idx]
            .iter()
            .chain(&pass_buf_writes[pass_idx])
        {
            if let Some(&(prev_kind, prev_access)) = last_write.get(&buf)
                && (prev_kind == PassKind::Compute || kind == PassKind::Compute)
            {
                ops.push(BarrierOp::ComputeBufferHazard {
                    buffer: buf,
                    prev: prev_access,
                    next: access,
                });
            }
        }

        // wgpu-flash does zero per-resource tracking inside RenderPasses: every
        // writable storage buffer declared by a Raster pass requires an explicit
        // pre-pass `transition_resources` barrier.
        if kind == PassKind::Raster {
            for &(buf, access) in &pass_buf_writes[pass_idx] {
                if matches!(
                    access,
                    BufferAccess::StorageWrite | BufferAccess::StorageReadWrite
                ) && seen_raster_bufs.insert(buf)
                {
                    ops.push(BarrierOp::RasterStorageBuffer {
                        buffer: buf,
                        state: wgpu::BufferUses::STORAGE_READ_WRITE,
                    });
                }
            }
        }

        for &(buf, access) in &pass_buf_writes[pass_idx] {
            if access.is_write() {
                last_write.insert(buf, (kind, access));
            }
        }

        result.push(PassBarriers { ops });
    }

    result
}

/// Runtime guard enforcing that every writable fragment storage buffer bound
/// inside a raster pass was declared in the `RenderGraph` and had its
/// `transition_resources` barrier emitted before opening the pass.
#[derive(Clone, Debug, Default)]
#[cfg_attr(
    not(any(debug_assertions, feature = "graph-validate")),
    allow(dead_code)
)]
pub struct BarrierGuard {
    pass_label: &'static str,
    declared: HashSet<GraphBuffer>,
    emitted: HashSet<GraphBuffer>,
}

impl BarrierGuard {
    pub fn new(pass_label: &'static str, barriers: &PassBarriers) -> Self {
        let declared = barriers.raster_storage_buffers().map(|(b, _)| b).collect();
        Self {
            pass_label,
            declared,
            emitted: HashSet::new(),
        }
    }

    /// Marks `buffer` as transitioned via `encoder.transition_resources`.
    #[inline]
    pub fn mark_emitted(&mut self, buffer: GraphBuffer) {
        self.emitted.insert(buffer);
    }

    /// Clears the per-render-pass emitted set before opening another render
    /// pass inside the same logical graph node (since `wgpu-flash` returns
    /// storage buffers to their home state at the end of every render pass).
    #[inline]
    pub fn reset_emitted(&mut self) {
        self.emitted.clear();
    }

    /// Emits all `RasterStorageBuffer` barriers for this pass and records them.
    pub(crate) fn emit_all<'a, F>(
        &mut self,
        encoder: &mut crate::Encoder,
        barriers: &PassBarriers,
        mut resolve: F,
    ) -> usize
    where
        F: FnMut(GraphBuffer) -> Option<&'a wgpu::Buffer>,
    {
        let mut transitions: Vec<wgpu::BufferTransition<&'a wgpu::Buffer>> = Vec::new();
        for (buf, state) in barriers.raster_storage_buffers() {
            if let Some(gpu_buf) = resolve(buf) {
                transitions.push(wgpu::BufferTransition {
                    buffer: gpu_buf,
                    state,
                });
                self.emitted.insert(buf);
            }
        }
        let count = transitions.len();
        if count > 0 {
            encoder.transition_resources(transitions.into_iter(), std::iter::empty());
        }
        count
    }

    /// Asserts that `buffer` was declared AND transitioned before being bound for
    /// fragment storage write inside a raster pass.
    ///
    /// Panics under `debug_assertions` or `feature = "graph-validate"`.
    #[inline]
    pub fn verify_raster_storage_write(&self, buffer: GraphBuffer) {
        #[cfg(any(debug_assertions, feature = "graph-validate"))]
        {
            assert!(
                self.declared.contains(&buffer),
                "render graph barrier violation: undeclared writable storage buffer {buffer:?} bound in raster pass '{}'",
                self.pass_label
            );
            assert!(
                self.emitted.contains(&buffer),
                "render graph barrier violation: writable storage buffer {buffer:?} was not transitioned before raster pass '{}'",
                self.pass_label
            );
        }
        #[cfg(not(any(debug_assertions, feature = "graph-validate")))]
        let _ = buffer;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn barrier_guard_passes_when_declared_and_emitted() {
        let mut barriers = PassBarriers::default();
        barriers.ops.push(BarrierOp::RasterStorageBuffer {
            buffer: GraphBuffer::OitArena,
            state: wgpu::BufferUses::STORAGE_READ_WRITE,
        });
        let mut guard = BarrierGuard::new("main (oit)", &barriers);
        guard.mark_emitted(GraphBuffer::OitArena);
        guard.verify_raster_storage_write(GraphBuffer::OitArena);
    }

    #[test]
    #[cfg(any(debug_assertions, feature = "graph-validate"))]
    #[should_panic(expected = "undeclared writable storage buffer")]
    fn barrier_guard_panics_on_undeclared_raster_storage_write() {
        let barriers = PassBarriers::default();
        let guard = BarrierGuard::new("main (oit)", &barriers);
        guard.verify_raster_storage_write(GraphBuffer::OitArena);
    }

    #[test]
    #[cfg(any(debug_assertions, feature = "graph-validate"))]
    #[should_panic(expected = "was not transitioned before raster pass")]
    fn barrier_guard_panics_when_declared_but_not_emitted() {
        let mut barriers = PassBarriers::default();
        barriers.ops.push(BarrierOp::RasterStorageBuffer {
            buffer: GraphBuffer::OitArena,
            state: wgpu::BufferUses::STORAGE_READ_WRITE,
        });
        let guard = BarrierGuard::new("main (oit)", &barriers);
        guard.verify_raster_storage_write(GraphBuffer::OitArena);
    }
}
