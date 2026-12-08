//! Archetype storage: one archetype per distinct set of component types;
//! inside it, one column per (component, field), structure of arrays.
//!
//! Each column is a 16-byte-aligned byte buffer of `rows × field size`, so a
//! field can be viewed as `&[f32]`, `&[Vec3]`, `&[Quat]`... (and, on the web,
//! as a `Float32Array` over wasm memory) without copying.
//!
//! Change tracking uses [`DirtyBitset`] + per-world [`WriteClock`] (no global
//! `AtomicU64` and no full-column `shadow` byte mirrors).

use crate::dirty::{ChangeTick, DirtyBitset, RowTicks};
use crate::edges::ArchetypeEdges;
use crate::entity::Entity;
use crate::registry::{Registry, SchemaId};
use std::cell::RefCell;

#[derive(Clone, Copy, bytemuck::Zeroable, bytemuck::Pod)]
#[repr(C, align(16))]
struct Block([u8; 16]);

/// Maximum sparse row indices tracked per column before falling back to a full scan.
const SPARSE_DIRTY_LIMIT: usize = 64;

/// One field's values for every row of an archetype.
pub(crate) struct Column {
    size: usize,
    rows: usize,
    blocks: Vec<Block>,
    /// Per-world write clock at its last mutable access; never read by the simulation.
    written: u64,
    /// Sparse rows mutated via [`Self::set_row`] since the last [`Archetype::diff`].
    dirty_rows: Vec<usize>,
    /// Set when a bulk slice write (`bytes_mut`, `fill_from`, `extend_from`) or
    /// sparse overflow occurred, requiring a full-column scan on the next `diff`.
    dirty_all: bool,
}

impl Column {
    pub fn new(size: usize, stamp: u64) -> Column {
        Column {
            size,
            rows: 0,
            blocks: Vec::new(),
            written: stamp,
            dirty_rows: Vec::new(),
            dirty_all: false,
        }
    }

    /// The write clock at its last mutable access.
    #[inline]
    pub fn written(&self) -> u64 {
        self.written
    }

    #[inline]
    pub fn bytes(&self) -> &[u8] {
        &bytemuck::cast_slice(&self.blocks)[..self.rows * self.size]
    }

    #[inline]
    pub fn bytes_mut(&mut self, stamp: u64) -> &mut [u8] {
        self.written = stamp;
        self.dirty_all = true;
        self.dirty_rows.clear();
        let len = self.rows * self.size;
        &mut bytemuck::cast_slice_mut(&mut self.blocks)[..len]
    }

    #[inline]
    pub fn row(&self, row: usize) -> &[u8] {
        &self.bytes()[row * self.size..(row + 1) * self.size]
    }

    #[inline]
    pub fn set_row(&mut self, row: usize, value: &[u8], stamp: u64) {
        self.written = stamp;
        let size = self.size;
        bytemuck::cast_slice_mut::<Block, u8>(&mut self.blocks)[row * size..(row + 1) * size]
            .copy_from_slice(value);
        if !self.dirty_all {
            if !self.dirty_rows.contains(&row) {
                if self.dirty_rows.len() < SPARSE_DIRTY_LIMIT {
                    self.dirty_rows.push(row);
                } else {
                    self.dirty_all = true;
                    self.dirty_rows.clear();
                }
            }
        }
    }

    #[inline]
    pub fn clear_dirty_tracking(&mut self) {
        self.dirty_rows.clear();
        self.dirty_all = false;
    }

    fn resize_rows(&mut self, rows: usize, stamp: u64) {
        self.written = stamp;
        self.rows = rows;
        self.blocks
            .resize((rows * self.size).div_ceil(16), Block([0; 16]));
    }

    pub fn push(&mut self, value: &[u8], stamp: u64) {
        debug_assert_eq!(value.len(), self.size);
        let row = self.rows;
        self.resize_rows(row + 1, stamp);
        let size = self.size;
        bytemuck::cast_slice_mut::<Block, u8>(&mut self.blocks)[row * size..(row + 1) * size]
            .copy_from_slice(value);
    }

    pub fn swap_remove(&mut self, row: usize, stamp: u64) {
        let last = self.rows - 1;
        if row != last {
            let size = self.size;
            let buf =
                &mut bytemuck::cast_slice_mut::<Block, u8>(&mut self.blocks)[..self.rows * size];
            buf.copy_within(last * size..(last + 1) * size, row * size);
        }
        if !self.dirty_rows.is_empty() {
            self.dirty_all = true;
            self.dirty_rows.clear();
        }
        self.resize_rows(last, stamp);
    }

    /// Replaces every row with `bytes` (`rows × size` long).
    pub fn fill_from(&mut self, rows: usize, bytes: &[u8], stamp: u64) {
        self.resize_rows(rows, stamp);
        self.dirty_all = true;
        self.dirty_rows.clear();
        let len = self.rows * self.size;
        bytemuck::cast_slice_mut::<Block, u8>(&mut self.blocks)[..len].copy_from_slice(bytes);
    }

    /// Appends `rows` rows from `bytes` (`rows × size` long).
    pub fn extend_from(&mut self, rows: usize, bytes: &[u8], stamp: u64) {
        let start = self.rows * self.size;
        self.resize_rows(self.rows + rows, stamp);
        self.dirty_all = true;
        self.dirty_rows.clear();
        let len = self.rows * self.size;
        bytemuck::cast_slice_mut::<Block, u8>(&mut self.blocks)[start..len].copy_from_slice(bytes);
    }
}

pub(crate) struct Archetype {
    /// Component types, sorted by id.
    pub types: Vec<SchemaId>,
    /// For each type, the index of its first column.
    pub first_column: Vec<usize>,
    pub columns: Vec<RefCell<Column>>,
    pub entities: Vec<Entity>,
    /// For each type, its [`DirtyBitset`] change tracking when the world tracks it.
    pub ticks: Vec<Option<DirtyBitset>>,
    /// Cached `O(1)` add/remove archetype transition edges.
    pub edges: ArchetypeEdges,
}

impl Archetype {
    pub fn new(types: Vec<SchemaId>, registry: &Registry, write_stamp: u64) -> Archetype {
        debug_assert!(types.windows(2).all(|w| w[0] < w[1]));
        let mut first_column = Vec::with_capacity(types.len());
        let mut columns = Vec::new();
        for &id in &types {
            first_column.push(columns.len());
            let layout = &registry.info(id).layout;
            for f in 0..layout.field_count() {
                columns.push(RefCell::new(Column::new(
                    layout.range(f).len(),
                    write_stamp,
                )));
            }
        }
        Archetype {
            ticks: vec![None; types.len()],
            types,
            first_column,
            columns,
            entities: Vec::new(),
            edges: ArchetypeEdges::default(),
        }
    }

    /// Computes the 64-bit row hash across all field columns of `position` at `row`.
    pub(crate) fn compute_row_hash(&self, position: usize, row: usize) -> u64 {
        let mut h = og_core::hash::StableHasher::new();
        for c in self.columns_of(position) {
            let col = self.columns[c]
                .try_borrow()
                .expect("a column is mutably borrowed; drop active column borrows first");
            h.write(col.row(row));
        }
        h.finish()
    }

    fn compute_row_hash_mut(&mut self, position: usize, row: usize) -> u64 {
        let mut h = og_core::hash::StableHasher::new();
        for c in self.columns_of(position) {
            h.write(self.columns[c].get_mut().row(row));
        }
        h.finish()
    }

    /// Starts tracking the type at `position`: every row present counts as
    /// added and changed at tick 0 (before any system ran).
    pub fn track(&mut self, position: usize) {
        if self.ticks[position].is_some() {
            return;
        }
        let rows = self.len();
        let row_hashes = (0..rows)
            .map(|r| self.compute_row_hash_mut(position, r))
            .collect();
        let last_written = self
            .columns_of(position)
            .map(|c| {
                let col = self.columns[c].get_mut();
                col.clear_dirty_tracking();
                col.written()
            })
            .collect();
        self.ticks[position] = Some(DirtyBitset::new(row_hashes, last_written));
    }

    /// Appends the change ticks of a row just pushed at the end of `position` (if tracked).
    pub fn push_ticks(&mut self, position: usize, from: Option<RowTicks>, stamp: u64) {
        if self.ticks[position].is_none() {
            return;
        }
        let row = self.len() - 1;
        let (added, changed, row_hash, dirty) = match from {
            Some(carried) => carried,
            None => (
                stamp,
                stamp,
                self.compute_row_hash_mut(position, row),
                false,
            ),
        };
        let t = self.ticks[position].as_mut().expect("tracked");
        t.push_row(added, changed, row_hash, dirty);
    }

    /// The change ticks of `row` of the type at `position`, to carry to another archetype.
    pub fn take_row_ticks(&self, position: usize, row: usize) -> Option<RowTicks> {
        let t = self.ticks[position].as_ref()?;
        Some((
            t.added[row],
            t.changed[row],
            t.row_hashes[row],
            t.is_dirty(row),
        ))
    }

    /// The (added, changed) ticks of `row` of the type at `position`.
    pub fn row_ticks(&self, position: usize, row: usize) -> Option<(u64, u64)> {
        self.ticks[position]
            .as_ref()
            .map(|t| (t.added[row], t.changed[row]))
    }

    /// Reconciles every row of the tracked type at `position` against its
    /// [`DirtyBitset`] fingerprint: a row whose hash differs changed at `stamp`.
    /// Untouched columns skip scanning in O(1).
    pub fn diff(&mut self, position: usize, stamp: u64) -> usize {
        let range = self.columns_of(position);
        let Some(t) = &mut self.ticks[position] else {
            return 0;
        };
        let mut any_written = false;
        let mut full_scan = false;
        let mut sparse_rows: Vec<usize> = Vec::new();
        for (k, c) in range.clone().enumerate() {
            let col = self.columns[c].get_mut();
            let written = col.written();
            if t.last_written.get(k) != Some(&written) {
                any_written = true;
                if let Some(lw) = t.last_written.get_mut(k) {
                    *lw = written;
                }
                if col.dirty_all {
                    full_scan = true;
                } else if !full_scan {
                    for &r in &col.dirty_rows {
                        if !sparse_rows.contains(&r) {
                            sparse_rows.push(r);
                        }
                    }
                }
            }
            col.clear_dirty_tracking();
        }
        if !any_written {
            return 0;
        }
        let rows = self.entities.len();
        let mut changed = 0;
        let cols = &mut self.columns;
        let tick = ChangeTick(stamp);
        if full_scan {
            for row in 0..rows {
                let mut h = og_core::hash::StableHasher::new();
                for c in range.clone() {
                    h.write(cols[c].get_mut().row(row));
                }
                let now_hash = h.finish();
                if now_hash != t.row_hashes[row] {
                    t.row_hashes[row] = now_hash;
                    if t.changed[row] != stamp {
                        t.mark_row(row, tick);
                        changed += 1;
                    } else {
                        t.set_dirty_bit(row, true);
                    }
                } else {
                    t.set_dirty_bit(row, false);
                }
            }
        } else {
            t.clear_all_dirty();
            for row in sparse_rows {
                if row >= rows {
                    continue;
                }
                let mut h = og_core::hash::StableHasher::new();
                for c in range.clone() {
                    h.write(cols[c].get_mut().row(row));
                }
                let now_hash = h.finish();
                if now_hash != t.row_hashes[row] {
                    t.row_hashes[row] = now_hash;
                    if t.changed[row] != stamp {
                        t.mark_row(row, tick);
                        changed += 1;
                    } else {
                        t.set_dirty_bit(row, true);
                    }
                }
            }
        }
        changed
    }

    /// Reconciles a single row (`position`, `row`) in O(fields).
    pub fn diff_row(&mut self, position: usize, row: usize, stamp: u64) {
        if self.ticks[position].is_none() {
            return;
        }
        let now_hash = self.compute_row_hash_mut(position, row);
        let range = self.columns_of(position);
        let t = self.ticks[position].as_mut().expect("tracked");
        if now_hash != t.row_hashes[row] {
            t.row_hashes[row] = now_hash;
            t.mark_row(row, ChangeTick(stamp));
        }
        // If every column of this component only had `row` pending, advance
        // `last_written` so the next `diff()` skips scanning in O(1).
        let mut all_only_row = true;
        for c in range.clone() {
            let col = self.columns[c].get_mut();
            if col.dirty_all || col.dirty_rows.iter().any(|&r| r != row) {
                all_only_row = false;
                break;
            }
        }
        if all_only_row {
            for (k, c) in range.enumerate() {
                let col = self.columns[c].get_mut();
                col.clear_dirty_tracking();
                if let Some(lw) = t.last_written.get_mut(k) {
                    *lw = col.written();
                }
            }
        }
    }

    /// Whether `row` of the tracked type at `position` currently differs from
    /// its last reconciled fingerprint.
    pub fn dirty(&self, position: usize, row: usize) -> bool {
        let Some(t) = &self.ticks[position] else {
            return false;
        };
        self.compute_row_hash(position, row) != t.row_hashes[row]
    }

    /// Last reconciled 64-bit fingerprint of `row` at `position`.
    pub fn row_hash(&self, position: usize, row: usize) -> u64 {
        self.ticks[position]
            .as_ref()
            .map_or(0, |t| t.row_hashes[row])
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    #[inline]
    pub fn position(&self, id: SchemaId) -> Option<usize> {
        self.types.binary_search(&id).ok()
    }

    #[inline]
    pub fn has(&self, id: SchemaId) -> bool {
        self.position(id).is_some()
    }

    /// Columns of the type at `position` in [`Self::types`].
    #[inline]
    pub fn columns_of(&self, position: usize) -> std::ops::Range<usize> {
        let start = self.first_column[position];
        let end = self
            .first_column
            .get(position + 1)
            .copied()
            .unwrap_or(self.columns.len());
        start..end
    }

    pub fn column_index(&self, id: SchemaId, field: u32) -> Option<usize> {
        let range = self.columns_of(self.position(id)?);
        let index = range.start + field as usize;
        (index < range.end).then_some(index)
    }

    /// Packed bytes of component `id` at `row`.
    pub fn read_packed(&self, position: usize, row: usize, out: &mut Vec<u8>) -> bool {
        for c in self.columns_of(position) {
            match self.columns[c].try_borrow() {
                Ok(col) => out.extend_from_slice(col.row(row)),
                Err(_) => return false,
            }
        }
        true
    }

    /// Removes `row`; returns the entity that moved into it, if any.
    pub fn swap_remove(&mut self, row: usize, stamp: u64) -> Option<Entity> {
        for c in &mut self.columns {
            c.get_mut().swap_remove(row, stamp);
        }
        for t in self.ticks.iter_mut().flatten() {
            t.swap_remove_row(row);
        }
        self.entities.swap_remove(row);
        self.entities.get(row).copied()
    }
}
