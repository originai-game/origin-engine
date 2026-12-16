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
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn free_total(&self) -> u64 {
        self.free_total
    }

    /// Whether no ranges are currently allocated.
    #[inline]
    #[cfg_attr(not(test), allow(dead_code))]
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

/// Geometric growth clamped to `[needed, limit]` with floor `initial`.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn grown_capacity(needed: u64, current: u64, initial: u64, limit: u64) -> u64 {
    if needed <= current {
        return current;
    }
    needed
        .max(current.saturating_mul(2))
        .max(initial)
        .checked_next_power_of_two()
        .unwrap_or(limit)
        .clamp(needed, limit)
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
    }
}
