//! Pooled dirty-block rollback ring buffer for zero-allocation 60 Hz captures.
//!
//! Pre-allocates `max_prediction_ticks + 2` slots and reuses each slot's
//! `ecs_bytes` buffer capacity across ticks. Module `StateBlock`s are captured
//! incrementally by `(block_name, dirty_rev)`: unchanged blocks reuse the
//! previous slot's `Arc` via an $O(1)$ `Arc::clone` instead of re-serializing.

use std::any::Any;
use std::sync::Arc;

/// One saved module state block in a rollback slot.
#[derive(Clone)]
pub enum BlockSnap {
    /// Serialized `StateScope::Sim` bytes shared across unchanged ticks.
    Bytes(Arc<[u8]>),
    /// In-memory zero-copy handle (for example `PhysicsRollbackFrame`).
    InMemory(Arc<dyn Any + Send + Sync>),
}

impl std::fmt::Debug for BlockSnap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BlockSnap::Bytes(b) => f.debug_tuple("Bytes").field(&b.len()).finish(),
            BlockSnap::InMemory(_) => f.write_str("InMemory(..)"),
        }
    }
}

/// One pooled slot in [`RollbackRing`].
#[derive(Debug, Default)]
pub struct RollbackSlot {
    pub tick: u64,
    pub sim_hash: u64,
    /// Reused ECS `StateScope::Sim` snapshot buffer (retains allocation across ticks).
    pub ecs_bytes: Vec<u8>,
    /// Incremental `(name, dirty_rev, snap)` list; unchanged blocks share `Arc`s.
    pub blocks: Vec<(String, u64, BlockSnap)>,
    occupied: bool,
}

impl RollbackSlot {
    /// Looks up a captured block by name.
    pub fn block(&self, name: &str) -> Option<(u64, &BlockSnap)> {
        self.blocks
            .iter()
            .find(|(n, _, _)| n == name)
            .map(|(_, rev, snap)| (*rev, snap))
    }
}

/// Fixed-capacity pooled ring of recent unconfirmed rollback snapshots.
#[derive(Debug)]
pub struct RollbackRing {
    slots: Vec<RollbackSlot>,
    last_written: Option<usize>,
}

impl RollbackRing {
    /// Creates a ring sized for `max_prediction_ticks` (`capacity = max_prediction_ticks + 2`).
    pub fn new(max_prediction_ticks: usize) -> Self {
        let cap = max_prediction_ticks.saturating_add(2).max(2);
        let mut slots = Vec::with_capacity(cap);
        for _ in 0..cap {
            slots.push(RollbackSlot::default());
        }
        Self {
            slots,
            last_written: None,
        }
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn len(&self) -> usize {
        self.slots.iter().filter(|s| s.occupied).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn slot_index(&self, tick: u64) -> usize {
        (tick as usize) % self.slots.len()
    }

    /// Captures a tick into its pooled slot, reusing `ecs_bytes` capacity and
    /// sharing `Arc`s for any block whose `dirty_rev` matches the most recently
    /// captured slot.
    pub fn capture<F, B>(&mut self, tick: u64, sim_hash: u64, write_ecs: F, blocks: B)
    where
        F: FnOnce(&mut Vec<u8>),
        B: IntoIterator<Item = (String, u64, Box<dyn FnOnce() -> BlockSnap>)>,
    {
        let idx = self.slot_index(tick);
        // Snapshot reusable block references from the previous slot (if distinct).
        let prev_blocks: Vec<(String, u64, BlockSnap)> = self
            .last_written
            .filter(|&prev| prev != idx && self.slots[prev].occupied)
            .map(|prev| self.slots[prev].blocks.clone())
            .unwrap_or_default();

        let slot = &mut self.slots[idx];
        slot.tick = tick;
        slot.sim_hash = sim_hash;
        slot.ecs_bytes.clear();
        write_ecs(&mut slot.ecs_bytes);
        slot.blocks.clear();
        for (name, rev, make_snap) in blocks {
            if let Some((_, _, reused)) = prev_blocks
                .iter()
                .find(|(prev_name, prev_rev, _)| *prev_name == name && *prev_rev == rev)
            {
                slot.blocks.push((name, rev, reused.clone()));
            } else {
                slot.blocks.push((name, rev, make_snap()));
            }
        }
        slot.occupied = true;
        self.last_written = Some(idx);
    }

    /// Returns the captured slot for `tick`, if still held in the ring.
    pub fn get(&self, tick: u64) -> Option<&RollbackSlot> {
        let slot = &self.slots[self.slot_index(tick)];
        (slot.occupied && slot.tick == tick).then_some(slot)
    }

    /// Marks slots strictly newer than `tick` unoccupied (preserving their
    /// allocated `ecs_bytes` buffers for reuse) and returns the slot at `tick`.
    pub fn rewind_to(&mut self, tick: u64) -> Option<&RollbackSlot> {
        let idx = self.slot_index(tick);
        if !self.slots[idx].occupied || self.slots[idx].tick != tick {
            return None;
        }
        for slot in &mut self.slots {
            if slot.occupied && slot.tick > tick {
                slot.occupied = false;
            }
        }
        self.last_written = Some(idx);
        Some(&self.slots[idx])
    }

    /// Releases logical occupancy of confirmed ticks strictly below `floor`
    /// without freeing pooled buffer capacity.
    pub fn prune_before(&mut self, floor: u64) {
        for slot in &mut self.slots {
            if slot.occupied && slot.tick < floor {
                slot.occupied = false;
            }
        }
    }

    /// Total occupied ECS payload bytes currently held in the ring.
    pub fn total_ecs_bytes(&self) -> usize {
        self.slots
            .iter()
            .filter(|s| s.occupied)
            .map(|s| s.ecs_bytes.len())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn reuses_ecs_capacity_and_shares_unchanged_blocks_in_o1() {
        let mut ring = RollbackRing::new(4);
        assert_eq!(ring.capacity(), 6);

        let nav_builds = Arc::new(AtomicUsize::new(0));
        let phys_builds = Arc::new(AtomicUsize::new(0));

        // Capture 12 ticks: nav stays rev=1, physics bumps every tick.
        let mut slot0_ptr = 0usize;
        for tick in 0..12u64 {
            let nav_c = nav_builds.clone();
            let phys_c = phys_builds.clone();
            ring.capture(
                tick,
                tick * 17,
                |buf| buf.extend_from_slice(&[tick as u8; 128]),
                vec![
                    (
                        "og.nav".to_string(),
                        1,
                        Box::new(move || {
                            nav_c.fetch_add(1, Ordering::Relaxed);
                            BlockSnap::Bytes(Arc::from([7u8; 64]))
                        }) as Box<dyn FnOnce() -> BlockSnap>,
                    ),
                    (
                        "og.physics".to_string(),
                        tick,
                        Box::new(move || {
                            phys_c.fetch_add(1, Ordering::Relaxed);
                            BlockSnap::InMemory(Arc::new(tick))
                        }) as Box<dyn FnOnce() -> BlockSnap>,
                    ),
                ],
            );
            if tick == 0 {
                slot0_ptr = ring.get(0).unwrap().ecs_bytes.as_ptr() as usize;
            }
            if tick == 6 {
                // Slot 0 reused with same heap allocation (zero realloc).
                assert_eq!(ring.get(6).unwrap().ecs_bytes.as_ptr() as usize, slot0_ptr);
            }
        }

        // Unchanged nav block was built ONLY ONCE across 12 ticks.
        assert_eq!(nav_builds.load(Ordering::Relaxed), 1);
        assert_eq!(phys_builds.load(Ordering::Relaxed), 12);

        let s10 = ring.get(10).unwrap();
        let s11 = ring.get(11).unwrap();
        match (
            s10.block("og.nav").unwrap().1,
            s11.block("og.nav").unwrap().1,
        ) {
            (BlockSnap::Bytes(a), BlockSnap::Bytes(b)) => assert!(Arc::ptr_eq(a, b)),
            _ => panic!("expected shared Bytes arc"),
        }

        let rewound = ring.rewind_to(9).unwrap();
        assert_eq!(rewound.tick, 9);
        assert!(ring.get(10).is_none());
        assert!(ring.get(11).is_none());
        assert!(ring.get(9).is_some());
    }
}
