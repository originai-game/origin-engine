//! Per-world monotonic change/write clock and 64-row [`DirtyBitset`] change
//! tracking (replacing full-column `shadow` byte copies and process-global
//! `static WRITES: AtomicU64`).

use std::cell::Cell;

/// Monotonic per-world change tick (never a wall clock).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChangeTick(pub u64);

/// Per-world monotonic write stamp counter (`Send`, zero atomic contention).
#[derive(Debug, Default)]
pub(crate) struct WriteClock(Cell<u64>);

impl WriteClock {
    #[inline]
    pub fn current(&self) -> u64 {
        self.0.get()
    }

    #[inline]
    pub fn next(&self) -> u64 {
        let next = self.0.get().wrapping_add(1);
        self.0.set(next);
        next
    }
}

/// A row's change metadata carried across archetype moves: `(added, changed, row_hash, dirty)`.
pub(crate) type RowTicks = (u64, u64, u64, bool);

/// Per-component change tracking inside one archetype using a 1-bit-per-row
/// [`DirtyBitset`] (64 rows per `u64` word) and an 8-byte per-row hash instead
/// of full-column `shadow: Vec<Vec<u8>>` byte mirrors.
#[derive(Clone, Debug, Default)]
pub struct DirtyBitset {
    pub(crate) added: Vec<u64>,
    pub(crate) changed: Vec<u64>,
    /// 1 bit per row (64 rows per `u64` word): set when a row was modified
    /// since the last reconciled snapshot/diff.
    pub(crate) words: Vec<u64>,
    /// 64-bit FNV-1a fingerprint of each row's packed field bytes as last
    /// observed (8 bytes/row regardless of component size).
    pub(crate) row_hashes: Vec<u64>,
    /// Per field column: the `Column::written` stamp observed at the last
    /// `diff()`. Untouched columns skip scanning in O(1).
    pub(crate) last_written: Vec<u64>,
    /// Last `ChangeTick` at which any row of this tracked component changed.
    pub(crate) last_write_tick: ChangeTick,
}

impl DirtyBitset {
    /// Creates tracking state for `rows` existing rows whose initial row hashes
    /// are provided, stamped as added/changed at tick 0.
    pub fn new(row_hashes: Vec<u64>, last_written: Vec<u64>) -> Self {
        let rows = row_hashes.len();
        Self {
            added: vec![0; rows],
            changed: vec![0; rows],
            words: vec![0; rows.div_ceil(64)],
            row_hashes,
            last_written,
            last_write_tick: ChangeTick(0),
        }
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.added.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.added.is_empty()
    }

    #[inline]
    pub fn last_write_tick(&self) -> ChangeTick {
        self.last_write_tick
    }

    /// Marks `row` dirty in the bitset and stamps `changed[row] = tick`.
    #[inline]
    pub fn mark_row(&mut self, row: usize, tick: ChangeTick) {
        self.words[row >> 6] |= 1u64 << (row & 63);
        self.changed[row] = tick.0;
        if tick > self.last_write_tick {
            self.last_write_tick = tick;
        }
    }

    #[inline]
    pub fn is_dirty(&self, row: usize) -> bool {
        (self.words[row >> 6] & (1u64 << (row & 63))) != 0
    }

    #[inline]
    pub fn set_dirty_bit(&mut self, row: usize, dirty: bool) {
        let word = &mut self.words[row >> 6];
        let mask = 1u64 << (row & 63);
        if dirty {
            *word |= mask;
        } else {
            *word &= !mask;
        }
    }

    #[inline]
    pub fn clear_all_dirty(&mut self) {
        self.words.fill(0);
    }

    /// Appends a new row at the end of the bitset.
    pub fn push_row(&mut self, added: u64, changed: u64, row_hash: u64, dirty: bool) {
        let row = self.added.len();
        self.added.push(added);
        self.changed.push(changed);
        self.row_hashes.push(row_hash);
        let needed = (row + 1).div_ceil(64);
        if self.words.len() < needed {
            self.words.resize(needed, 0);
        }
        self.set_dirty_bit(row, dirty);
        if changed > self.last_write_tick.0 {
            self.last_write_tick = ChangeTick(changed);
        }
    }

    /// Removes `row` via swap-remove, keeping bitset bits in sync.
    pub fn swap_remove_row(&mut self, row: usize) {
        let last = self.added.len() - 1;
        let last_dirty = self.is_dirty(last);
        self.added.swap_remove(row);
        self.changed.swap_remove(row);
        self.row_hashes.swap_remove(row);
        if row != last {
            self.set_dirty_bit(row, last_dirty);
        }
        self.set_dirty_bit(last, false);
        self.words.truncate(self.added.len().div_ceil(64));
    }

    /// Iterates indices of all rows currently flagged dirty in the 64-row bitset.
    pub fn iter_dirty_rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.words
            .iter()
            .enumerate()
            .flat_map(|(w_idx, &word)| BitIter(word).map(move |bit| (w_idx << 6) | bit))
    }
}

struct BitIter(u64);

impl Iterator for BitIter {
    type Item = usize;

    #[inline]
    fn next(&mut self) -> Option<usize> {
        if self.0 == 0 {
            return None;
        }
        let tz = self.0.trailing_zeros() as usize;
        self.0 &= self.0 - 1;
        Some(tz)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_bitset_mark_iter_and_swap_remove() {
        let mut bs = DirtyBitset::new(vec![10, 20, 30, 40], vec![0]);
        assert_eq!(bs.iter_dirty_rows().count(), 0);

        bs.mark_row(1, ChangeTick(5));
        bs.mark_row(3, ChangeTick(7));
        assert_eq!(bs.iter_dirty_rows().collect::<Vec<_>>(), vec![1, 3]);
        assert_eq!(bs.last_write_tick(), ChangeTick(7));

        // Swap-remove row 0 brings row 3 (dirty) into slot 0.
        bs.swap_remove_row(0);
        assert_eq!(bs.len(), 3);
        assert_eq!(bs.iter_dirty_rows().collect::<Vec<_>>(), vec![0, 1]);
        assert_eq!(bs.row_hashes[0], 40);
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(10)]
    fn bit_iter_yields_exact_ascending_set_bits() {
        let byte: u8 = kani::any();
        let shift: u32 = kani::any();
        kani::assume(shift <= 56);
        let word = u64::from(byte) << shift;
        let mut iter = BitIter(word);
        let mut count = 0u32;
        let mut prev: Option<usize> = None;
        let mut rebuilt = 0u64;
        while let Some(bit) = iter.next() {
            assert!(bit < 64);
            if let Some(p) = prev {
                assert!(bit > p);
            }
            prev = Some(bit);
            rebuilt |= 1u64 << bit;
            count += 1;
        }
        assert_eq!(count, word.count_ones());
        assert_eq!(rebuilt, word);
    }

    #[kani::proof]
    #[kani::unwind(4)]
    fn dirty_bitset_swap_remove_across_64_row_word_boundary() {
        // 65 rows span two u64 words: word 0 covers 0..64, word 1 covers row 64.
        let mut bs = DirtyBitset::new(vec![0u64; 65], vec![0]);
        let row: usize = kani::any();
        kani::assume(row < 65);
        let row_dirty: bool = kani::any();
        let last_dirty: bool = kani::any();
        let other_dirty: bool = kani::any();

        // Set arbitrary dirty state on `row`, `last` (64), and a neighbor in word 0.
        let witness = if row == 0 { 1 } else { 0 };
        bs.set_dirty_bit(witness, other_dirty);
        bs.set_dirty_bit(row, row_dirty);
        bs.set_dirty_bit(64, last_dirty);
        let expected_last_dirty = bs.is_dirty(64);
        let expected_witness_dirty = bs.is_dirty(witness);

        bs.swap_remove_row(row);

        assert_eq!(bs.len(), 64);
        assert_eq!(bs.words.len(), 1);
        if row != 64 {
            assert_eq!(bs.is_dirty(row), expected_last_dirty);
        }
        if witness != row {
            assert_eq!(bs.is_dirty(witness), expected_witness_dirty);
        }
    }
}
