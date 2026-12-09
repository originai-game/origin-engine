//! Persistent bidirectional `og.Parent` <-> children index for `O(subtree_size)`
//! recursive despawn and hierarchy queries (eliminating `O(K * P)` full-world scans).

use crate::entity::Entity;
use og_core::IdMap;

/// Maintains bidirectional parent-child links in deterministic insertion order.
#[derive(Clone, Debug, Default)]
pub struct HierarchyIndex {
    parent_of: IdMap<u64, Entity>,
    children_of: IdMap<u64, Vec<Entity>>,
}

impl HierarchyIndex {
    pub fn clear(&mut self) {
        self.parent_of.clear();
        self.children_of.clear();
    }

    /// Returns the direct parent of `child`, if any.
    #[inline]
    pub fn parent_of(&self, child: Entity) -> Option<Entity> {
        self.parent_of.get(&child.to_bits()).copied()
    }

    /// Returns the direct children of `parent` in deterministic order.
    #[inline]
    pub fn children_of(&self, parent: Entity) -> &[Entity] {
        self.children_of
            .get(&parent.to_bits())
            .map_or(&[], Vec::as_slice)
    }

    /// Sets (or updates) `child`'s parent to `parent`.
    pub fn set_parent(&mut self, child: Entity, parent: Entity) {
        let child_bits = child.to_bits();
        if let Some(&old_parent) = self.parent_of.get(&child_bits) {
            if old_parent == parent {
                return;
            }
            self.detach_from_parent(child, old_parent);
        }
        self.parent_of.insert(child_bits, parent);
        let list = self.children_of.entry(parent.to_bits()).or_default();
        if !list.contains(&child) {
            list.push(child);
        }
    }

    /// Removes `child`'s parent link (e.g., when `og.Parent` is removed).
    pub fn clear_parent(&mut self, child: Entity) {
        if let Some(old_parent) = self.parent_of.remove(&child.to_bits()) {
            self.detach_from_parent(child, old_parent);
        }
    }

    /// Removes `entity` completely from the hierarchy (on despawn).
    pub fn remove_entity(&mut self, entity: Entity) {
        self.clear_parent(entity);
        if let Some(children) = self.children_of.remove(&entity.to_bits()) {
            for child in children {
                self.parent_of.remove(&child.to_bits());
            }
        }
    }

    /// Collects `root` and all its descendants into `out` in deterministic
    /// breadth-first order (`O(subtree_size)`), guarding against cycles.
    pub fn collect_subtree_into(&self, root: Entity, out: &mut Vec<Entity>) {
        if self.children_of(root).is_empty() {
            out.push(root);
            return;
        }
        let start = out.len();
        let mut seen = std::collections::HashSet::with_capacity(8);
        seen.insert(root.to_bits());
        out.push(root);
        let mut cursor = start;
        while cursor < out.len() {
            let current = out[cursor];
            cursor += 1;
            for &child in self.children_of(current) {
                if seen.insert(child.to_bits()) {
                    out.push(child);
                }
            }
        }
    }

    fn detach_from_parent(&mut self, child: Entity, parent: Entity) {
        let p_bits = parent.to_bits();
        if let Some(list) = self.children_of.get_mut(&p_bits) {
            if let Some(pos) = list.iter().position(|&c| c == child) {
                list.remove(pos);
            }
            if list.is_empty() {
                self.children_of.remove(&p_bits);
            }
        }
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
    fn subtree_collection_reparenting_and_cycle_guard() {
        let mut idx = HierarchyIndex::default();
        let (r, a, b, c) = (ent(1), ent(2), ent(3), ent(4));
        idx.set_parent(a, r);
        idx.set_parent(b, r);
        idx.set_parent(c, a);
        assert_eq!(idx.parent_of(c), Some(a));
        assert_eq!(idx.children_of(r), &[a, b]);

        let mut tree = Vec::new();
        idx.collect_subtree_into(r, &mut tree);
        assert_eq!(tree, vec![r, a, b, c]);

        // Reparent c -> b.
        idx.set_parent(c, b);
        assert!(idx.children_of(a).is_empty());
        assert_eq!(idx.children_of(b), &[c]);

        // Cycle safety: r -> c -> b -> r.
        idx.set_parent(r, c);
        tree.clear();
        idx.collect_subtree_into(r, &mut tree);
        assert_eq!(tree, vec![r, a, b, c]);
    }

    #[test]
    fn collect_subtree_scales_linearly_for_5000_nodes() {
        let mut idx = HierarchyIndex::default();
        let n = 5_000u32;
        for i in 2..=n {
            idx.set_parent(ent(i), ent(i - 1));
        }
        let mut out = Vec::with_capacity(n as usize);
        idx.collect_subtree_into(ent(1), &mut out);
        assert_eq!(out.len(), n as usize);
        assert_eq!(out[0], ent(1));
        assert_eq!(out[n as usize - 1], ent(n));

        // Wide fan-out tree under a single root.
        let mut wide = HierarchyIndex::default();
        for i in 2..=n {
            wide.set_parent(ent(i), ent(1));
        }
        out.clear();
        wide.collect_subtree_into(ent(1), &mut out);
        assert_eq!(out.len(), n as usize);
    }
}
