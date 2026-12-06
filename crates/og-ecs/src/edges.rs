//! Cached archetype transition graph edges (`add` / `remove`), eliminating
//! repeated `Vec<SchemaId>` cloning and `BTreeMap` lookups on structural moves.

use crate::registry::SchemaId;
use og_core::IdMap;

/// Outgoing `O(1)` transition cache stored on each archetype.
#[derive(Clone, Debug, Default)]
pub(crate) struct ArchetypeEdges {
    add: IdMap<u32, u32>,
    remove: IdMap<u32, u32>,
}

impl ArchetypeEdges {
    #[inline]
    pub fn get_add(&self, id: SchemaId) -> Option<u32> {
        self.add.get(&id.index()).copied()
    }

    #[inline]
    pub fn set_add(&mut self, id: SchemaId, target: u32) {
        self.add.insert(id.index(), target);
    }

    #[inline]
    pub fn get_remove(&self, id: SchemaId) -> Option<u32> {
        self.remove.get(&id.index()).copied()
    }

    #[inline]
    pub fn set_remove(&mut self, id: SchemaId, target: u32) {
        self.remove.insert(id.index(), target);
    }
}
