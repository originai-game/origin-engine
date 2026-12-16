//! Instance uploads that write only what a draw reads and what changed
//! since the last frame.
//!
//! The instance buffers (the CPU path's vertex buffer and GPU culling's
//! input) are rewritten every frame from the sorted transforms. A scene
//! whose objects stand still sends the same bytes again; this keeps a copy
//! of what the buffer holds and writes only the runs of [`BLOCK`]-byte
//! blocks that differ, on both tiers (owed in the README's "What phase 2
//! owes": dirty tracking). A frame also names the ranges its draws read:
//! the CPU path draws a batch that lost more than a tenth of its instances
//! to culling from copies appended after the sorted instances, so the
//! sorted records no list draws whole are never read and are not written
//! (a field of 20,000 spheres, a fifth of them off screen, wrote its
//! 20,000 sorted records and the 16,000 copies drawn: 116 bytes an
//! instance against the 64 of one record).

use std::ops::Range;

/// The comparison and write granularity: 4 KiB, 64 instances of 64
/// bytes (`instances::GpuTransform`). Smaller blocks write fewer bytes for
/// scattered changes but issue more writes.
pub(crate) const BLOCK: usize = 4096;

/// A buffer's contents as last written, for writing only the changes.
#[derive(Default)]
pub(crate) struct DirtyUpload {
    /// What the buffer holds from its start, as far as any frame wrote it:
    /// a shorter frame leaves the bytes past its end as they were, and a
    /// later longer one compares against them.
    held: Vec<u8>,
    /// Per [`BLOCK`] of `held`, whether it is what the buffer holds (false
    /// until the block is written, and for every block after the buffer is
    /// replaced). Neither shrinks with a shorter frame: a shadow layer the
    /// static cache keeps (shadow_cache.rs) appends no copies, so a still
    /// scene's records shorten without changing, and when the layer is
    /// drawn again its copies come back at the same offsets, which the
    /// buffer still holds.
    known: Vec<bool>,
    /// Contiguous prefix (in bytes) from offset 0 guaranteed up to date in
    /// both `held` and the GPU buffer. Enables O(|slots|) sparse patching via
    /// [`Self::write_slots`] and [`Self::patch_pairs`].
    known_prefix: usize,
}

impl DirtyUpload {
    /// The buffer was replaced: every block is written again.
    pub fn invalidate(&mut self) {
        self.known.fill(false);
        self.known_prefix = 0;
    }

    /// Whether `0..len` is guaranteed mirrored in `held` and on the GPU.
    #[inline]
    pub(crate) fn is_known(&self, len: usize) -> bool {
        self.known_prefix >= len && self.held.len() >= len
    }

    /// Writes the blocks of `bytes` (the buffer's contents from its start)
    /// that hold a byte of a `drawn` range and differ from what the buffer
    /// holds; the bytes of other blocks are left as they were (no draw
    /// reads them). Returns the bytes written. `bytes.len()` is a multiple
    /// of 4 (wgpu's copy alignment), and so is every block run. `drawn` is
    /// sorted and its ranges do not overlap.
    pub fn write(
        &mut self,
        queue: &wgpu::Queue,
        buffer: &wgpu::Buffer,
        bytes: &[u8],
        drawn: &[Range<usize>],
    ) -> u64 {
        let runs = self.runs(bytes, drawn);
        let mut written = 0;
        for (start, end) in runs {
            crate::traffic::write_buffer(queue, buffer, start as u64, &bytes[start..end]);
            written += (end - start) as u64;
        }
        self.known_prefix =
            if drawn.len() == 1 && drawn[0].start == 0 && drawn[0].end >= bytes.len() {
                bytes.len()
            } else {
                0
            };
        written
    }

    /// [`DirtyUpload::write`] with every byte of `bytes` drawn: the blocks
    /// that differ from what the buffer holds. Returns the bytes written.
    pub fn write_all(&mut self, queue: &wgpu::Queue, buffer: &wgpu::Buffer, bytes: &[u8]) -> u64 {
        self.write(
            queue,
            buffer,
            bytes,
            std::slice::from_ref(&(0..bytes.len())),
        )
    }

    /// Writes only the ascending `sorted_slots` (each `stride` bytes) when
    /// `0..bytes.len()` is already known and the dirty set is sparse, falling
    /// back to [`Self::write_all`] otherwise.
    pub fn write_slots(
        &mut self,
        queue: &wgpu::Queue,
        buffer: &wgpu::Buffer,
        bytes: &[u8],
        stride: usize,
        sorted_slots: &[u32],
    ) -> u64 {
        if !self.is_known(bytes.len())
            || stride == 0
            || sorted_slots.len() > 256
            || sorted_slots.len() * 16 > (bytes.len() / stride).max(16)
        {
            return self.write_all(queue, buffer, bytes);
        }
        if sorted_slots.is_empty() {
            return 0;
        }
        let mut written = 0u64;
        let mut i = 0usize;
        while i < sorted_slots.len() {
            let start_slot = sorted_slots[i] as usize;
            let Some(start) = start_slot.checked_mul(stride) else {
                break;
            };
            if start + stride > bytes.len() {
                break;
            }
            let mut end_slot = start_slot + 1;
            i += 1;
            while i < sorted_slots.len() {
                let next = sorted_slots[i] as usize;
                if next < end_slot {
                    i += 1;
                    continue;
                }
                if next == end_slot && (end_slot + 1) * stride <= bytes.len() {
                    end_slot += 1;
                    i += 1;
                } else {
                    break;
                }
            }
            let end = end_slot * stride;
            if self.held[start..end] != bytes[start..end] {
                self.held[start..end].copy_from_slice(&bytes[start..end]);
                crate::traffic::write_buffer(queue, buffer, start as u64, &bytes[start..end]);
                written += (end - start) as u64;
            }
        }
        written
    }

    /// Patches sparse ascending `(slot, value)` pairs directly into a buffer
    /// whose prefix is already known, coalescing adjacent slots via `scratch`.
    pub fn patch_pairs<T: bytemuck::Pod>(
        &mut self,
        queue: &wgpu::Queue,
        buffer: &wgpu::Buffer,
        pairs: &[(u32, T)],
        scratch: &mut Vec<T>,
    ) -> u64 {
        let stride = std::mem::size_of::<T>();
        if stride == 0 || pairs.is_empty() {
            return 0;
        }
        let mut written = 0u64;
        let mut i = 0usize;
        while i < pairs.len() {
            let start_slot = pairs[i].0 as usize;
            let Some(start) = start_slot.checked_mul(stride) else {
                break;
            };
            if start + stride > self.held.len() {
                break;
            }
            scratch.clear();
            scratch.push(pairs[i].1);
            let mut end_slot = start_slot + 1;
            i += 1;
            while i < pairs.len() {
                let next = pairs[i].0 as usize;
                if next == end_slot && (end_slot + 1) * stride <= self.held.len() {
                    scratch.push(pairs[i].1);
                    end_slot += 1;
                    i += 1;
                } else {
                    break;
                }
            }
            let end = end_slot * stride;
            let bytes: &[u8] = bytemuck::cast_slice(scratch);
            if self.held[start..end] != *bytes {
                self.held[start..end].copy_from_slice(bytes);
                crate::traffic::write_buffer(queue, buffer, start as u64, bytes);
                written += (end - start) as u64;
            }
        }
        written
    }

    /// Marks every block at or after `byte_offset` unknown so subsequent
    /// static writes cannot skip bytes overwritten by a separate upload.
    pub(crate) fn invalidate_from(&mut self, byte_offset: usize) {
        let first = byte_offset / BLOCK;
        if first < self.known.len() {
            self.known[first..].fill(false);
        }
        self.known_prefix = self.known_prefix.min(byte_offset);
    }

    /// The block runs [`DirtyUpload::write`] writes, taken as written:
    /// `held` and `known` describe the buffer after them.
    fn runs(&mut self, bytes: &[u8], drawn: &[Range<usize>]) -> Vec<(usize, usize)> {
        let old = self.held.len();
        if bytes.len() > old {
            self.held.resize(bytes.len(), 0);
            self.known.resize(bytes.len().div_ceil(BLOCK), false);
            // A block the old length ended in holds bytes past it that
            // `held` never saw.
            if !old.is_multiple_of(BLOCK) {
                self.known[old / BLOCK] = false;
            }
        }
        let mut runs: Vec<(usize, usize)> = Vec::new();
        // Two ranges may end and start in one block: it is seen once.
        let mut next = 0;
        for r in drawn.iter().filter(|r| r.start < r.end) {
            let end = r.end.min(bytes.len());
            for i in (r.start / BLOCK).max(next)..end.div_ceil(BLOCK) {
                let (start, end) = (i * BLOCK, ((i + 1) * BLOCK).min(bytes.len()));
                next = i + 1;
                if self.known[i] && self.held[start..end] == bytes[start..end] {
                    continue;
                }
                self.held[start..end].copy_from_slice(&bytes[start..end]);
                self.known[i] = true;
                match runs.last_mut() {
                    Some(r) if r.1 == start => r.1 = end,
                    _ => runs.push((start, end)),
                }
            }
        }
        runs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_prefix_tracks_whole_writes_and_exact_invalidate_from() {
        let mut d = DirtyUpload::default();
        let bytes = vec![1u8; BLOCK + 128];
        let _ = d.runs(&bytes, std::slice::from_ref(&(0..bytes.len())));
        d.known_prefix = bytes.len();
        assert!(d.is_known(bytes.len()));

        // Invalidating at the exact static-prefix boundary (mid-block) clears
        // the trailing block's `known` bit for full-block diffs while keeping
        // the exact static byte prefix known for sparse slot patches.
        d.invalidate_from(bytes.len());
        assert!(!d.known[1]);
        assert!(d.is_known(bytes.len()));
        assert!(!d.is_known(bytes.len() + 64));

        d.invalidate_from(BLOCK);
        assert!(d.is_known(BLOCK));
        assert!(!d.is_known(BLOCK + 64));

        d.invalidate();
        assert!(!d.is_known(1));
    }
}
