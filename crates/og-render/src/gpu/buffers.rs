//! Buffers that grow to what is written to them.

/// Replaces `buffer` with a larger one of the same usage when `len` bytes
/// do not fit; true when it did.
#[track_caller]
pub(crate) fn grow(
    device: &wgpu::Device,
    buffer: &mut wgpu::Buffer,
    label: &str,
    len: u64,
) -> bool {
    if len <= buffer.size() {
        return false;
    }
    *buffer = crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some(label),
            size: len.next_power_of_two(),
            usage: buffer.usage(),
            mapped_at_creation: false,
        },
    );
    true
}

/// Words two buffers may hold a copy of, each written only what changed.
#[derive(Clone, Copy, Default)]
pub(crate) struct VersionedWords<'a> {
    pub words: &'a [u32],
    /// Counts up as they change.
    pub version: u64,
    /// Which are others than at the version before (from, to).
    pub fresh: &'a [[usize; 2]],
}

impl VersionedWords<'_> {
    /// Writes them at byte `at` of `buffer`, which holds those of version
    /// `held` there.
    pub fn write(&self, queue: &wgpu::Queue, buffer: &wgpu::Buffer, at: u64, held: Option<u64>) {
        let whole = [[0, self.words.len()]];
        let parts = match held {
            Some(held) if held == self.version => return,
            Some(held) if held + 1 == self.version => self.fresh,
            _ => &whole,
        };
        for &[from, to] in parts {
            let bytes = bytemuck::cast_slice(&self.words[from..to]);
            crate::traffic::write_buffer(queue, buffer, at + 4 * from as u64, bytes);
        }
    }
}

/// Writes `bytes` at the start of `buffer`, replacing it with a larger one first if needed.
#[track_caller]
pub(crate) fn grow_and_write(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    buffer: &mut wgpu::Buffer,
    label: &str,
    bytes: &[u8],
) {
    grow(device, buffer, label, bytes.len() as u64);
    if !bytes.is_empty() {
        crate::traffic::write_buffer(queue, buffer, 0, bytes);
    }
}

/// CPU bytes last uploaded to one retained stream. The buffer handle ties
/// the snapshot to its allocation, so even a same-sized replacement gets
/// fully initialized. Only this writer may change that buffer's contents.
#[derive(Default)]
pub(crate) struct RetainedUpload {
    buffer: Option<wgpu::Buffer>,
    bytes: Vec<u8>,
}

impl RetainedUpload {
    /// Writes changed elements of `values` to `buffer`, growing it if needed.
    /// Returns `true` when `buffer` was reallocated.
    #[track_caller]
    pub(crate) fn write<T: bytemuck::Pod>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        buffer: &mut wgpu::Buffer,
        label: &str,
        values: &[T],
    ) -> bool {
        let bytes = bytemuck::cast_slice(values);
        let replaced = grow(device, buffer, label, bytes.len() as u64);
        let same_buffer = !replaced && self.buffer.as_ref() == Some(buffer);
        if same_buffer && self.bytes.as_slice() == bytes {
            return false;
        }
        let previous = same_buffer.then_some(self.bytes.as_slice());
        let mut any_changed = false;
        changed_ranges(previous, values, |range| {
            any_changed = true;
            crate::traffic::write_buffer(queue, buffer, range.start as u64, &bytes[range]);
        });
        if !same_buffer {
            self.buffer = Some(buffer.clone());
        }
        if any_changed || !same_buffer {
            self.bytes.resize(bytes.len(), 0);
            self.bytes.copy_from_slice(bytes);
        } else if bytes.len() < self.bytes.len() {
            // Shrink snapshot so regrown tails are treated as new bytes.
            self.bytes.truncate(bytes.len());
        }
        replaced
    }
}

/// Maximum unchanged gap (in bytes) bridged when coalescing adjacent dirty
/// runs into a single `queue.write_buffer` call to cut WebGPU IPC overhead.
const GAP_MERGE_BYTES: usize = 256;

/// Visits byte ranges of changed whole stream elements, coalescing adjacent
/// runs separated by at most [`GAP_MERGE_BYTES`] unchanged bytes.
/// Element sizes must be nonzero multiples of COPY_BUFFER_ALIGNMENT. A missing
/// snapshot means a new allocation, not an empty previous live prefix.
/// Truncated tails need no clearing: draws use live counts; regrown tails
/// are new bytes and must be uploaded even if old allocation bytes match.
pub(crate) fn changed_ranges<T: bytemuck::Pod>(
    previous: Option<&[u8]>,
    values: &[T],
    mut write: impl FnMut(std::ops::Range<usize>),
) {
    let alignment = wgpu::COPY_BUFFER_ALIGNMENT as usize;
    let stride = std::mem::size_of::<T>();
    assert!(stride > 0);
    assert_eq!(stride % alignment, 0);
    let bytes = bytemuck::cast_slice(values);
    let Some(previous) = previous else {
        if !bytes.is_empty() {
            write(0..bytes.len());
        }
        return;
    };
    let mut run: Option<(usize, usize)> = None;
    for offset in (0..bytes.len()).step_by(stride) {
        let end = offset + stride;
        if previous.get(offset..end) != Some(&bytes[offset..end]) {
            match run {
                Some((rs, re)) if offset - re <= GAP_MERGE_BYTES => {
                    run = Some((rs, end));
                }
                Some((rs, re)) => {
                    write(rs..re);
                    run = Some((offset, end));
                }
                None => {
                    run = Some((offset, end));
                }
            }
        }
    }
    if let Some((rs, re)) = run {
        write(rs..re);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changed_ranges_skips_identical_and_detects_edits_and_regrowth() {
        let initial = [1u32, 2, 3, 4];
        let mut ranges = Vec::new();
        changed_ranges(None, &initial, |r| ranges.push(r));
        assert_eq!(ranges, vec![0..16]);

        let snapshot: Vec<u8> = bytemuck::cast_slice(&initial).to_vec();
        ranges.clear();
        changed_ranges(Some(&snapshot), &initial, |r| ranges.push(r));
        assert!(ranges.is_empty());

        // Edits separated by <= GAP_MERGE_BYTES coalesce into one aligned write.
        let edited = [1u32, 99, 3, 42];
        ranges.clear();
        changed_ranges(Some(&snapshot), &edited, |r| ranges.push(r));
        assert_eq!(ranges, vec![4..16]);

        // Edits separated by > GAP_MERGE_BYTES remain separate writes.
        let large_initial = vec![0u32; 80];
        let large_snap: Vec<u8> = bytemuck::cast_slice(&large_initial).to_vec();
        let mut large_edited = large_initial;
        large_edited[1] = 7; // bytes 4..8
        large_edited[66] = 9; // bytes 264..268 (gap = 256 bytes -> merges)
        ranges.clear();
        changed_ranges(Some(&large_snap), &large_edited, |r| ranges.push(r));
        assert_eq!(ranges, vec![4..268]);

        large_edited[66] = 0;
        large_edited[67] = 9; // bytes 268..272 (gap = 260 bytes > 256 -> splits)
        ranges.clear();
        changed_ranges(Some(&large_snap), &large_edited, |r| ranges.push(r));
        assert_eq!(ranges, vec![4..8, 268..272]);

        // Shrinking to an identical prefix emits no write; regrowing after
        // truncating the snapshot uploads the regrown tail.
        ranges.clear();
        changed_ranges(Some(&snapshot), &initial[..2], |r| ranges.push(r));
        assert!(ranges.is_empty());

        let truncated = &snapshot[..8];
        ranges.clear();
        changed_ranges(Some(truncated), &initial, |r| ranges.push(r));
        assert_eq!(ranges, vec![8..16]);
    }
}
