//! Scene geometry, materials, textures and resource handles.

pub use og_draw::{
    EnvironmentMapHandle, LutHandle, MaterialHandle, MeshHandle, PaletteHandle, ShaderHandle,
    SpriteArray, TerrainHandle, TextureArrayHandle, TextureHandle,
};

/// Which slots of one kind of resource hold one, and their generations:
/// `remove_*` empties a slot and moves its generation on, and the next
/// `add_*` of the kind fills it again (last freed first), so handles are
/// reused without an old one reaching the new resource.
#[derive(Debug, Default)]
pub(super) struct Slots {
    generation: Vec<u8>,
    removed: Vec<bool>,
    free: Vec<u32>,
    /// Whether any slot of the kind was ever removed (no check is needed
    /// before).
    pub(super) any_removed: bool,
    /// Monotonic removal counter (bumped on every `remove`).
    pub(super) removals: u64,
}

impl Slots {
    /// The nth allocation while a submitted scene is read-only.
    pub(super) fn upcoming(&self, n: usize) -> (usize, u8) {
        if let Some(&slot) = self.free.iter().rev().nth(n) {
            (slot as usize, self.generation[slot as usize])
        } else {
            (self.generation.len() + (n - self.free.len()), 0)
        }
    }

    /// The slot to fill: a freed one, or a new one at `len` (the kind's
    /// length). Returns the slot, its generation and whether it was reused.
    pub(super) fn take(&mut self, len: usize) -> (usize, u8, bool) {
        if let Some(i) = self.free.pop() {
            let i = i as usize;
            self.removed[i] = false;
            return (i, self.generation[i], true);
        }
        debug_assert_eq!(len, self.generation.len());
        self.generation.push(0);
        self.removed.push(false);
        (len, 0, false)
    }

    pub(super) fn live(&self, index: usize, generation: u8) -> bool {
        index < self.generation.len()
            && self.generation[index] == generation
            && !self.removed[index]
    }

    /// Empties a live slot for a later add to fill.
    pub(super) fn remove(&mut self, index: usize) {
        self.removed[index] = true;
        self.generation[index] = self.generation[index].wrapping_add(1);
        self.any_removed = true;
        self.removals = self.removals.wrapping_add(1);
        self.free.push(index as u32);
    }

    pub(super) fn generation(&self, index: usize) -> u8 {
        self.generation.get(index).copied().unwrap_or(0)
    }
}
