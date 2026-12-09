//! Sparse ZST tags, persistent `og.Parent` hierarchy, and addressable entity names.

use super::{MAX_NAME, World, dead};
use crate::entity::Entity;
use crate::persistent::PersistentId;
use crate::registry::SchemaId;
use og_core::handle::RawHandle;
use og_core::{Error, ErrorKind, Result, Rng};

impl World {
    pub(super) fn sync_parent_bytes(&self, child: Entity, id: SchemaId, bytes: &[u8]) {
        if self.parent_id == Some(id) && bytes.len() >= 8 {
            let bits = u64::from_le_bytes([
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            ]);
            let mut h = self.hierarchy.borrow_mut();
            if bits == 0 {
                h.clear_parent(child);
            } else {
                h.set_parent(child, Entity(RawHandle::from_bits(bits)));
            }
        }
    }

    pub(crate) fn rebuild_hierarchy(&mut self) {
        let mut h = self.hierarchy.borrow_mut();
        h.clear();
        let Some(parent_id) = self.parent_id else {
            return;
        };
        for arch in &self.archetypes {
            let Some(pos) = arch.position(parent_id) else {
                continue;
            };
            let col_idx = arch.columns_of(pos).start;
            let col = arch.columns[col_idx].borrow();
            for (row, &child) in arch.entities.iter().enumerate() {
                let b = col.row(row);
                if b.len() >= 8 {
                    let bits = u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]);
                    if bits != 0 {
                        h.set_parent(child, Entity(RawHandle::from_bits(bits)));
                    }
                }
            }
        }
    }

    /// Returns the direct parent of `child` from the persistent [`HierarchyIndex`].
    pub fn parent_of(&self, child: Entity) -> Option<Entity> {
        self.hierarchy.borrow().parent_of(child)
    }

    /// Returns direct children of `parent` from the persistent [`HierarchyIndex`].
    pub fn children_of(&self, parent: Entity) -> Vec<Entity> {
        self.hierarchy.borrow().children_of(parent).to_vec()
    }

    /// Returns `root` and all descendants in deterministic BFS order (`O(subtree)`).
    pub fn descendants_of(&self, root: Entity) -> Vec<Entity> {
        let mut out = Vec::new();
        self.hierarchy.borrow().collect_subtree_into(root, &mut out);
        out
    }

    /// Despawns `root` and every live descendant in `O(subtree_size)` using the
    /// persistent [`HierarchyIndex`]. Returns the count of despawned entities.
    pub fn despawn_recursive(&mut self, root: Entity) -> Result<usize> {
        if !self.is_alive(root) {
            return Err(dead(root));
        }
        let subtree = self.descendants_of(root);
        let mut removed = 0;
        for e in subtree.into_iter().rev() {
            if self.is_alive(e) {
                self.despawn(e)?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// Sets sparse ZST tag `tag` on `e` without moving archetypes.
    pub fn add_tag(&mut self, e: Entity, tag: SchemaId) -> Result<bool> {
        self.registry.check(tag)?;
        self.location(e)?;
        Ok(self.tags.set(tag, e))
    }

    /// Clears sparse ZST tag `tag` from `e` without moving archetypes.
    pub fn remove_tag(&mut self, e: Entity, tag: SchemaId) -> Result<bool> {
        self.registry.check(tag)?;
        self.location(e)?;
        Ok(self.tags.clear_tag(tag, e))
    }

    /// Whether `e` currently holds sparse ZST tag `tag`.
    pub fn has_tag(&self, e: Entity, tag: SchemaId) -> Result<bool> {
        self.registry.check(tag)?;
        self.location(e)?;
        Ok(self.tags.has(tag, e))
    }

    /// Names a live entity: the probe, the command channel, scenes and
    /// `world.find` address it by this name. One name per entity (naming it
    /// again renames it) and one entity per name: a name another live entity
    /// holds is refused. A name is non-empty, at most 256 bytes, does not
    /// start with `#` and holds no whitespace, `:`, `;` or `=` (the command
    /// grammar could not address it). Names are in snapshots and the world
    /// hash, and leave with the entity when it is despawned.
    pub fn set_name(&mut self, e: Entity, name: &str) -> Result<()> {
        if !self.is_alive(e) {
            return Err(dead(e));
        }
        Self::validate_name(name)?;
        match self.by_name.get(name) {
            Some(&holder) if holder == e => return Ok(()),
            Some(&holder) => {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    format!("the name '{name}' already belongs to entity {holder}"),
                ));
            }
            None => {}
        }
        if let Some(old) = self.names.insert(e, name.to_owned()) {
            self.by_name.remove(&old);
        }
        self.by_name.insert(name.to_owned(), e);
        Ok(())
    }

    /// Checks the addressable name grammar before a deferred spawn or rename.
    /// Ownership of the name is checked against the caller's live world.
    pub fn validate_name(name: &str) -> Result<()> {
        let addressable = !name.is_empty()
            && name.len() <= MAX_NAME
            && !name.starts_with('#')
            && !name
                .chars()
                .any(|c| c == ':' || c == ';' || c == '=' || c.is_whitespace());
        if !addressable {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "'{name}' is not an entity name: non-empty, at most {MAX_NAME} bytes, no whitespace, ':', ';' or '=', and not starting with '#'"
                ),
            ));
        }
        Ok(())
    }

    /// Removes an entity's name, if it has one.
    pub fn clear_name(&mut self, e: Entity) -> Result<()> {
        if !self.is_alive(e) {
            return Err(dead(e));
        }
        if let Some(old) = self.names.remove(&e) {
            self.by_name.remove(&old);
        }
        Ok(())
    }

    /// The name of an entity, if it has one.
    pub fn name(&self, e: Entity) -> Option<&str> {
        self.names.get(&e).map(String::as_str)
    }

    /// The live entity holding a name.
    pub fn find(&self, name: &str) -> Option<Entity> {
        self.by_name.get(name).copied()
    }

    /// Every named entity with its name, in entity order (index, then
    /// generation).
    pub fn names(&self) -> Vec<(Entity, &str)> {
        self.names.iter().map(|(e, n)| (*e, n.as_str())).collect()
    }

    pub(super) fn sync_persistent_bytes(&self, entity: Entity, id: SchemaId, bytes: &[u8]) {
        if self.persistent_id == Some(id) && bytes.len() >= 8 {
            let hi = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            let lo = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
            self.persistent_index
                .borrow_mut()
                .set(entity, PersistentId::new(hi, lo));
        }
    }

    pub(crate) fn rebuild_persistent_index(&mut self) {
        let mut idx = self.persistent_index.borrow_mut();
        idx.clear();
        let Some(pid) = self.persistent_id else {
            return;
        };
        for arch in &self.archetypes {
            let Some(pos) = arch.position(pid) else {
                continue;
            };
            let mut cols = arch.columns_of(pos);
            let (Some(c0), Some(c1)) = (cols.next(), cols.next()) else {
                continue;
            };
            let hi_col = arch.columns[c0].borrow();
            let lo_col = arch.columns[c1].borrow();
            for (row, &entity) in arch.entities.iter().enumerate() {
                let hb = hi_col.row(row);
                let lb = lo_col.row(row);
                if hb.len() >= 4 && lb.len() >= 4 {
                    let hi = u32::from_le_bytes([hb[0], hb[1], hb[2], hb[3]]);
                    let lo = u32::from_le_bytes([lb[0], lb[1], lb[2], lb[3]]);
                    let p = PersistentId::new(hi, lo);
                    if !p.is_zero() {
                        idx.set(entity, p);
                    }
                }
            }
        }
    }

    /// Looks up the live entity holding `PersistentId(hi, lo)` in `O(1)`.
    pub fn find_persistent(&self, hi: u32, lo: u32) -> Option<Entity> {
        self.persistent_index.borrow().find(hi, lo)
    }

    /// Returns the `PersistentId` of `e` if present and non-zero.
    pub fn persistent_id_of(&self, e: Entity) -> Option<PersistentId> {
        self.persistent_index.borrow().id_of(e)
    }

    /// Mints a deterministic, non-zero, collision-free `PersistentId` from the
    /// world's [`Rng`] resource.
    pub fn mint_persistent_id(&mut self) -> Result<PersistentId> {
        loop {
            let (hi, lo) = {
                let rng = self.resource_mut::<Rng>()?;
                (rng.next_u32(), rng.next_u32())
            };
            if (hi != 0 || lo != 0) && self.find_persistent(hi, lo).is_none() {
                return Ok(PersistentId::new(hi, lo));
            }
        }
    }
}
