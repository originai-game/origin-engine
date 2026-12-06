//! Sparse bitset storage for zero-sized tags (`#[og::tag]` / ZST components).
//!
//! Storing transient tags in per-tag `Vec<u64>` bitsets indexed by entity slot
//! avoids archetype fragmentation and keeps SoA columns contiguous without
//! invalidating zero-copy column views.

use crate::entity::Entity;
use crate::registry::SchemaId;
use og_core::IdMap;

/// Sparse bitset storage keyed by tag [`SchemaId::index`] in deterministic order.
#[derive(Clone, Debug, Default)]
pub struct TagStorage {
    /// For each tag schema id, a bitset indexed by `entity.index()`.
    bits: IdMap<u32, Vec<u64>>,
}

impl TagStorage {
    pub fn clear(&mut self) {
        self.bits.clear();
    }

    /// Sets `tag` on `entity`. Returns `true` if the tag was newly added.
    pub fn set(&mut self, tag: SchemaId, entity: Entity) -> bool {
        let idx = entity.index() as usize;
        let word_idx = idx >> 6;
        let mask = 1u64 << (idx & 63);
        let words = self.bits.entry(tag.index()).or_default();
        if words.len() <= word_idx {
            words.resize(word_idx + 1, 0);
        }
        let was_set = (words[word_idx] & mask) != 0;
        words[word_idx] |= mask;
        !was_set
    }

    /// Clears `tag` from `entity`. Returns `true` if the tag was present.
    pub fn clear_tag(&mut self, tag: SchemaId, entity: Entity) -> bool {
        let idx = entity.index() as usize;
        let word_idx = idx >> 6;
        let mask = 1u64 << (idx & 63);
        let Some(words) = self.bits.get_mut(&tag.index()) else {
            return false;
        };
        if word_idx >= words.len() {
            return false;
        }
        let was_set = (words[word_idx] & mask) != 0;
        words[word_idx] &= !mask;
        was_set
    }

    /// Whether `entity` currently carries `tag`.
    #[inline]
    pub fn has(&self, tag: SchemaId, entity: Entity) -> bool {
        let idx = entity.index() as usize;
        let word_idx = idx >> 6;
        let Some(words) = self.bits.get(&tag.index()) else {
            return false;
        };
        word_idx < words.len() && (words[word_idx] & (1u64 << (idx & 63))) != 0
    }

    /// Clears every tag bit for `entity` (called on despawn).
    pub fn clear_entity(&mut self, entity: Entity) {
        let idx = entity.index() as usize;
        let word_idx = idx >> 6;
        let inv_mask = !(1u64 << (idx & 63));
        for words in self.bits.values_mut() {
            if word_idx < words.len() {
                words[word_idx] &= inv_mask;
            }
        }
    }

    /// Replaces the raw word bitset for `tag` (used when restoring a snapshot).
    pub fn set_words(&mut self, tag: SchemaId, words: Vec<u64>) {
        if words.iter().any(|&w| w != 0) {
            self.bits.insert(tag.index(), words);
        }
    }

    /// Deterministic ordered iteration over `(SchemaId, &[u64])` for streaming hashing.
    pub fn iter_sets(&self) -> impl Iterator<Item = (SchemaId, &[u64])> + '_ {
        self.bits
            .iter()
            .map(|(&id, words)| (SchemaId::from_index(id), words.as_slice()))
    }

    /// Number of entities with `tag` set.
    pub fn count(&self, tag: SchemaId) -> usize {
        self.bits
            .get(&tag.index())
            .map_or(0, |w| w.iter().map(|x| x.count_ones() as usize).sum())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_core::handle::RawHandle;

    fn ent(idx: u32) -> Entity {
        Entity(RawHandle::from_bits(u64::from(idx)))
    }

    #[test]
    fn sparse_tag_set_clear_and_despawn_cleanup() {
        let mut tags = TagStorage::default();
        let t1 = SchemaId::from_index(3);
        let t2 = SchemaId::from_index(9);
        let e = ent(130);

        assert!(!tags.has(t1, e));
        assert!(tags.set(t1, e));
        assert!(!tags.set(t1, e));
        assert!(tags.has(t1, e));
        assert_eq!(tags.count(t1), 1);

        tags.set(t2, e);
        tags.clear_entity(e);
        assert!(!tags.has(t1, e));
        assert!(!tags.has(t2, e));
        assert_eq!(tags.count(t1), 0);
    }
}
