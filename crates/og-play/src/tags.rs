//! Hierarchical dot-path gameplay tags (`"State.Combat.Stunned"`) with
//! ref-counted per-entity storage.
//!
//! Prefix queries match exact tags OR proper dot-bounded prefixes:
//! an entity holding `"State.Combat.Stunned"` matches `"State"`,
//! `"State.Combat"`, and `"State.Combat.Stunned"`, but NOT `"State.Com"`.

use og_core::Result;
use og_core::bytes::{ByteReader, ByteWriter};
use std::collections::BTreeMap;

/// Returns true if `tag` equals `prefix` or starts with `"{prefix}."`.
#[inline]
pub fn matches_prefix(tag: &str, prefix: &str) -> bool {
    if prefix.is_empty() {
        return false;
    }
    tag == prefix
        || (tag.len() > prefix.len()
            && tag.starts_with(prefix)
            && tag.as_bytes()[prefix.len()] == b'.')
}

/// Ref-counted hierarchical gameplay tags per entity (deterministic `BTreeMap`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagStore {
    /// entity bits -> (tag -> refcount >= 1)
    by_entity: BTreeMap<u64, BTreeMap<String, u32>>,
}

impl TagStore {
    /// Increments the refcount of `tag` on `entity`, returning the new count.
    /// Ignores empty tags (returns 0).
    pub fn add(&mut self, entity: u64, tag: &str) -> u32 {
        if tag.is_empty() {
            return 0;
        }
        let map = self.by_entity.entry(entity).or_default();
        let entry = map.entry(tag.to_owned()).or_insert(0);
        *entry = entry.saturating_add(1);
        *entry
    }

    /// Decrements the refcount of `tag` on `entity`, removing it at 0.
    /// Returns the remaining count.
    pub fn remove(&mut self, entity: u64, tag: &str) -> u32 {
        let Some(map) = self.by_entity.get_mut(&entity) else {
            return 0;
        };
        let mut left = 0;
        if let Some(count) = map.get_mut(tag) {
            if *count <= 1 {
                map.remove(tag);
            } else {
                *count -= 1;
                left = *count;
            }
        }
        if map.is_empty() {
            self.by_entity.remove(&entity);
        }
        left
    }

    /// Removes every tag on `entity`.
    pub fn clear_entity(&mut self, entity: u64) {
        self.by_entity.remove(&entity);
    }

    /// Returns true if `entity` holds any tag matching `prefix` (exact or dot-prefix).
    pub fn has(&self, entity: u64, prefix: &str) -> bool {
        let Some(map) = self.by_entity.get(&entity) else {
            return false;
        };
        map.keys().any(|t| matches_prefix(t, prefix))
    }

    /// Returns true if `entity` matches EVERY tag in `required` (empty slice -> true).
    pub fn has_all<S: AsRef<str>>(&self, entity: u64, required: &[S]) -> bool {
        required.iter().all(|r| self.has(entity, r.as_ref()))
    }

    /// Returns true if `entity` matches ANY tag in `any` (empty slice -> false).
    pub fn has_any<S: AsRef<str>>(&self, entity: u64, any: &[S]) -> bool {
        any.iter().any(|r| self.has(entity, r.as_ref()))
    }

    /// Returns all active tags on `entity` in lexicographical order.
    pub fn list(&self, entity: u64) -> Vec<String> {
        self.by_entity
            .get(&entity)
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.by_entity.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (u64, &BTreeMap<String, u32>)> {
        self.by_entity.iter().map(|(&e, m)| (e, m))
    }

    pub fn encode(&self, w: &mut ByteWriter<'_>) {
        w.u32(self.by_entity.len() as u32);
        for (&entity, map) in &self.by_entity {
            w.u64(entity);
            w.u32(map.len() as u32);
            for (tag, &count) in map {
                w.str(tag);
                w.u32(count);
            }
        }
    }

    pub fn decode(r: &mut ByteReader<'_>) -> Result<Self> {
        let mut by_entity = BTreeMap::new();
        for _ in 0..r.u32()? {
            let entity = r.u64()?;
            let mut map = BTreeMap::new();
            for _ in 0..r.u32()? {
                let tag = r.string()?;
                let count = r.u32()?;
                if count > 0 && !tag.is_empty() {
                    map.insert(tag, count);
                }
            }
            if !map.is_empty() {
                by_entity.insert(entity, map);
            }
        }
        Ok(Self { by_entity })
    }

    pub fn extract_entity(&self, entity: u64) -> Option<Vec<u8>> {
        let map = self.by_entity.get(&entity)?;
        if map.is_empty() {
            return None;
        }
        let mut buf = Vec::new();
        let mut w = ByteWriter::new(&mut buf);
        w.u32(map.len() as u32);
        for (tag, &count) in map {
            w.str(tag);
            w.u32(count);
        }
        Some(buf)
    }

    pub fn restore_entity(&mut self, entity: u64, bytes: &[u8]) -> Result<()> {
        let mut r = ByteReader::new(bytes, "og.play tags entity");
        let mut map = BTreeMap::new();
        for _ in 0..r.u32()? {
            let tag = r.string()?;
            let count = r.u32()?;
            if count > 0 && !tag.is_empty() {
                map.insert(tag, count);
            }
        }
        r.finish()?;
        if !map.is_empty() {
            self.by_entity.insert(entity, map);
        }
        Ok(())
    }
}
