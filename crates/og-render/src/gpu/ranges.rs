//! Free-list range allocator and growable GPU buffer slabs shared across
//! mesh geometry, meshlet pools, particles and ribbons.

/// Coalescing first-fit free list of element ranges within a growing buffer.
/// Freed ranges merge with neighbours and shrink `end` when touching the tail.
#[derive(Default, Debug, Clone)]
pub(crate) struct Ranges {
    free: Vec<(u64, u64)>,
    /// One past the last element in use: the buffer's required length.
    pub(crate) end: u64,
    /// Sum of all free gaps strictly below `end`.
    free_total: u64,
}

impl Ranges {
    /// Total free elements strictly below [`Self::end`].
    #[inline]
    pub(crate) fn free_total(&self) -> u64 {
        self.free_total
    }

    /// Whether no ranges are currently allocated.
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.end == 0
    }

    /// Unbounded first-fit allocation of `len` elements at alignment 1.
    pub(crate) fn alloc(&mut self, len: u64) -> u64 {
        self.try_alloc_aligned(len, 1, 1, u64::MAX)
            .expect("unbounded range allocation overflow")
            .0
    }

    /// Allocates `len` elements aligned to `align` (a power of two >= 1),
    /// absorbing trailing free remainders smaller than `min_split` into the
    /// returned `(base, capacity)`. Returns `None` without mutating state if
    /// allocation would exceed `limit`.
    pub(crate) fn try_alloc_aligned(
        &mut self,
        len: u64,
        align: u64,
        min_split: u64,
        limit: u64,
    ) -> Option<(u64, u64)> {
        debug_assert!(align.is_power_of_two());
        if len == 0 {
            return Some((0, 0));
        }
        let min_split = min_split.max(1);
        for i in 0..self.free.len() {
            let (f_base, f_len) = self.free[i];
            let aligned = f_base.next_multiple_of(align);
            let lead = aligned - f_base;
            let Some(need) = lead.checked_add(len) else {
                continue;
            };
            if f_len < need {
                continue;
            }
            let trail = f_len - need;
            let (cap, rem) = if trail < min_split {
                (len + trail, 0)
            } else {
                (len, trail)
            };
            self.free_total -= cap;
            match (lead > 0, rem > 0) {
                (true, true) => {
                    self.free[i] = (f_base, lead);
                    self.free.insert(i + 1, (aligned + cap, rem));
                }
                (true, false) => {
                    self.free[i] = (f_base, lead);
                }
                (false, true) => {
                    self.free[i] = (aligned + cap, rem);
                }
                (false, false) => {
                    self.free.remove(i);
                }
            }
            return Some((aligned, cap));
        }
        let aligned = self.end.next_multiple_of(align);
        let end = aligned.checked_add(len)?;
        if end > limit {
            return None;
        }
        let gap = aligned - self.end;
        if gap > 0 {
            self.free.push((self.end, gap));
            self.free_total += gap;
        }
        self.end = end;
        Some((aligned, len))
    }

    /// Frees `len` elements starting at `base`.
    pub(crate) fn release(&mut self, base: u64, len: u64) {
        if len == 0 {
            return;
        }
        debug_assert!(base + len <= self.end);
        let mut i = self.free.partition_point(|f| f.0 < base);
        self.free.insert(i, (base, len));
        self.free_total += len;
        if i + 1 < self.free.len() && self.free[i].0 + self.free[i].1 == self.free[i + 1].0 {
            self.free[i].1 += self.free[i + 1].1;
            self.free.remove(i + 1);
        }
        if i > 0 && self.free[i - 1].0 + self.free[i - 1].1 == self.free[i].0 {
            self.free[i - 1].1 += self.free[i].1;
            self.free.remove(i);
            i -= 1;
        }
        if i + 1 == self.free.len() && self.free[i].0 + self.free[i].1 == self.end {
            let (_, tail) = self.free.pop().expect("tail present");
            self.end -= tail;
            self.free_total -= tail;
        }
    }

    /// Frees every range.
    pub(crate) fn clear(&mut self) {
        self.free.clear();
        self.end = 0;
        self.free_total = 0;
    }
}

/// Past this many elements a buffer grows by a quarter, not to the next
/// power of two: doubling leaves up to half of a large buffer unused (a
/// 300 MB vertex pool would hold 512 MB).
const FINE_GROWTH_ELEMS: u64 = 1 << 20;

/// Geometric growth clamped to `[needed, limit]` with floor `initial`: to
/// the next power of two up to [`FINE_GROWTH_ELEMS`], then a quarter over
/// `needed` in steps of 65 536 elements.
pub(crate) fn grown_capacity(needed: u64, current: u64, initial: u64, limit: u64) -> u64 {
    if needed <= current {
        return current;
    }
    let doubled = needed
        .max(current.saturating_mul(2))
        .max(initial)
        .checked_next_power_of_two()
        .unwrap_or(limit);
    let capacity = if needed > FINE_GROWTH_ELEMS {
        needed
            .saturating_add(needed / 4)
            .checked_next_multiple_of(1 << 16)
            .map_or(doubled, |fine| fine.min(doubled))
    } else {
        doubled
    };
    capacity.clamp(needed, limit)
}

/// A single GPU buffer slab backed by [`Ranges`] that grows geometrically
/// while preserving live data via an immediate GPU copy.
pub(crate) struct GrowableSlab {
    pub(crate) label: &'static str,
    pub(crate) stride: u64,
    pub(crate) initial_elems: u64,
    pub(crate) max_elems: u64,
    pub(crate) usage: wgpu::BufferUsages,
    pub(crate) ranges: Ranges,
    pub(crate) buffer: wgpu::Buffer,
    pub(crate) capacity_elems: u64,
    pub(crate) generation: u64,
}

impl GrowableSlab {
    /// Creates an empty slab (16-byte placeholder until the first allocation).
    pub(crate) fn new(
        device: &wgpu::Device,
        label: &'static str,
        stride: u64,
        initial_elems: u64,
        max_elems: u64,
        usage: wgpu::BufferUsages,
    ) -> Self {
        let usage = usage | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC;
        let buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some(label),
                size: 16,
                usage,
                mapped_at_creation: false,
            },
        );
        Self {
            label,
            stride,
            initial_elems,
            max_elems,
            usage,
            ranges: Ranges::default(),
            buffer,
            capacity_elems: 0,
            generation: 0,
        }
    }

    /// Ensures the backing buffer holds at least `needed_elems`. When growing a
    /// live buffer, copies `0..copy_old_end_elems` immediately via a dedicated
    /// submit so prior `queue.write_buffer` writes land first and subsequent
    /// writes (including into recycled holes) land strictly after the copy.
    /// Returns `true` if the buffer was replaced.
    pub(crate) fn ensure_capacity(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        needed_elems: u64,
        copy_old_end_elems: u64,
    ) -> bool {
        if needed_elems <= self.capacity_elems {
            return false;
        }
        let new_cap = grown_capacity(
            needed_elems,
            self.capacity_elems,
            self.initial_elems,
            self.max_elems,
        );
        let new_buf = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some(self.label),
                size: (new_cap * self.stride).max(16),
                usage: self.usage,
                mapped_at_creation: false,
            },
        );
        if copy_old_end_elems > 0 && self.capacity_elems > 0 {
            let copy_bytes = copy_old_end_elems.min(self.capacity_elems) * self.stride;
            if copy_bytes > 0 {
                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some(self.label),
                });
                encoder.copy_buffer_to_buffer(&self.buffer, 0, &new_buf, 0, copy_bytes);
                queue.submit([encoder.finish()]);
            }
        }
        self.replace_buffer(new_buf, new_cap).destroy();
        true
    }

    /// Writes `bytes` at `elem_offset * stride`.
    pub(crate) fn write_bytes(&self, queue: &wgpu::Queue, elem_offset: u64, bytes: &[u8]) {
        if !bytes.is_empty() {
            crate::traffic::write_buffer(queue, &self.buffer, elem_offset * self.stride, bytes);
        }
    }

    /// Replaces the backing buffer with one of `new_cap` elements and returns
    /// the old one, which the caller destroys once the copies out of it are
    /// submitted.
    #[must_use]
    pub(crate) fn replace_buffer(&mut self, new_buf: wgpu::Buffer, new_cap: u64) -> wgpu::Buffer {
        self.capacity_elems = new_cap;
        self.generation += 1;
        std::mem::replace(&mut self.buffer, new_buf)
    }

    /// Allocated GPU bytes of this slab.
    #[inline]
    pub(crate) fn bytes(&self) -> u64 {
        self.buffer.size()
    }
}

/// Freed at once, as a buffer outgrown is: a browser keeps what is only
/// dropped until it collects garbage, which the bytes on the GPU do not hurry
/// (a forest's outgrown slabs held 8 GB at its first frame). Slabs grow and go
/// in the frame's sync, before anything is encoded, and WebGPU finishes what
/// is submitted before it frees.
impl Drop for GrowableSlab {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_invariants(r: &Ranges) {
        let mut sum = 0u64;
        for w in r.free.windows(2) {
            assert!(w[0].1 > 0);
            assert!(
                w[0].0 + w[0].1 < w[1].0,
                "non-coalesced or overlapping free spans"
            );
        }
        if let Some(&(b, l)) = r.free.last() {
            assert!(l > 0);
            assert!(b + l < r.end, "tail free span was not shrunk");
        }
        for &(_, l) in &r.free {
            sum += l;
        }
        assert_eq!(sum, r.free_total);
    }

    #[test]
    fn alloc_release_coalesces_and_shrinks_tail() {
        let mut r = Ranges::default();
        let a = r.alloc(10);
        let b = r.alloc(20);
        let c = r.alloc(30);
        assert_eq!((a, b, c, r.end), (0, 10, 30, 60));
        r.release(b, 20);
        assert_invariants(&r);
        assert_eq!(r.free_total(), 20);
        r.release(a, 10);
        assert_invariants(&r);
        assert_eq!(r.free, vec![(0, 30)]);
        r.release(c, 30);
        assert_invariants(&r);
        assert!(r.is_empty());
        assert_eq!(r.free_total(), 0);
    }

    #[test]
    fn aligned_alloc_preserves_gaps_absorbs_slack_and_enforces_limit() {
        let mut r = Ranges::default();
        // Tail alignment gap: end = 5 -> aligned to 4 = 8, gap (5, 3) stays free.
        assert_eq!(r.try_alloc_aligned(5, 1, 1, 100), Some((0, 5)));
        assert_eq!(r.try_alloc_aligned(6, 4, 1, 100), Some((8, 6)));
        assert_invariants(&r);
        assert_eq!(r.free, vec![(5, 3)]);
        assert_eq!(r.end, 14);

        // Reuse leading + trailing split inside a free hole.
        assert_eq!(r.try_alloc_aligned(10, 1, 1, 100), Some((14, 10)));
        r.release(8, 6); // merges with (5, 3) -> (5, 9)
        assert_invariants(&r);
        assert_eq!(r.free, vec![(5, 9)]);

        // Request 3 at align 4 with min_split 4: aligned=8 (lead=3), trail=3 < 4 -> absorbs to cap=6.
        assert_eq!(r.try_alloc_aligned(3, 4, 4, 100), Some((8, 6)));
        assert_invariants(&r);
        assert_eq!(r.free, vec![(5, 3)]);

        // Limit rejection must not mutate state.
        let before_end = r.end;
        let before_free = r.free_total();
        assert_eq!(r.try_alloc_aligned(80, 4, 1, 100), None);
        assert_eq!(r.end, before_end);
        assert_eq!(r.free_total(), before_free);
        assert_invariants(&r);

        // Release everything -> completely empty.
        r.release(14, 10);
        r.release(8, 6);
        r.release(0, 5);
        assert_invariants(&r);
        assert!(r.is_empty());
    }

    #[test]
    fn grown_capacity_doubles_and_clamps_to_limit() {
        assert_eq!(grown_capacity(10, 0, 64, 1024), 64);
        assert_eq!(grown_capacity(65, 64, 64, 1024), 128);
        assert_eq!(grown_capacity(600, 64, 64, 1024), 1024);
        assert_eq!(grown_capacity(900, 512, 64, 950), 950);
        assert_eq!(grown_capacity(50, 64, 64, 1024), 64);
        // Past a million elements: a quarter over what is needed, not double.
        assert_eq!(grown_capacity(5 << 20, 4 << 20, 64, u64::MAX), 100 << 16);
        assert_eq!(
            grown_capacity((1 << 20) + 1, 1 << 20, 64, u64::MAX),
            21 << 16
        );
        assert_eq!(grown_capacity(5 << 20, 4 << 20, 64, 5 << 20), 5 << 20);
    }
}
