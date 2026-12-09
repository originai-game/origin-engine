//! Stable 64-bit persistent entity identity (`og.PersistentId`) and its
//! bidirectional live-entity index (`PersistentIndex`).
//!
//! Unlike generational `Entity` handles (which change when an entity is
//! unloaded/reloaded by a `StreamCell` or re-spawned across sessions), a
//! `PersistentId` stays identical across cell streaming and save/restore,
//! allowing cross-cell quests, AI memories, and dialogue references to resolve
//! the live entity in `O(1)`.

use crate::entity::Entity;
use og_core::{IdMap, Reflect};

/// Stable 64-bit identity stored as two exact 32-bit lanes (`hi`, `lo`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Reflect)]
#[reflect(name = "og.PersistentId")]
pub struct PersistentId {
    /// High 32 bits of the persistent identity.
    pub hi: u32,
    /// Low 32 bits of the persistent identity.
    pub lo: u32,
}

impl PersistentId {
    #[inline]
    pub const fn new(hi: u32, lo: u32) -> Self {
        Self { hi, lo }
    }

    #[inline]
    pub const fn bits(self) -> u64 {
        ((self.hi as u64) << 32) | (self.lo as u64)
    }

    #[inline]
    pub const fn from_bits(bits: u64) -> Self {
        Self {
            hi: (bits >> 32) as u32,
            lo: bits as u32,
        }
    }

    #[inline]
    pub const fn is_zero(self) -> bool {
        self.hi == 0 && self.lo == 0
    }
}

/// Bidirectional index between live `Entity` handles and non-zero `PersistentId`s.
#[derive(Clone, Debug, Default)]
pub struct PersistentIndex {
    by_id: IdMap<u64, Entity>,
    by_entity: IdMap<u64, u64>,
}

impl PersistentIndex {
    pub fn clear(&mut self) {
        self.by_id.clear();
        self.by_entity.clear();
    }

    /// Associates `entity` with `id` (or clears any prior mapping if `id.is_zero()`).
    pub fn set(&mut self, entity: Entity, id: PersistentId) {
        self.clear_entity(entity);
        if id.is_zero() {
            return;
        }
        let bits = id.bits();
        let e_bits = entity.to_bits();
        if let Some(prev) = self.by_id.insert(bits, entity)
            && prev != entity
        {
            self.by_entity.remove(&prev.to_bits());
        }
        self.by_entity.insert(e_bits, bits);
    }

    /// Removes `entity` from the index (on `og.PersistentId` removal or despawn).
    pub fn clear_entity(&mut self, entity: Entity) {
        if let Some(old_bits) = self.by_entity.remove(&entity.to_bits())
            && self.by_id.get(&old_bits).copied() == Some(entity)
        {
            self.by_id.remove(&old_bits);
        }
    }

    /// Looks up the live entity holding `(hi, lo)`, if any.
    #[inline]
    pub fn find(&self, hi: u32, lo: u32) -> Option<Entity> {
        let id = PersistentId::new(hi, lo);
        if id.is_zero() {
            return None;
        }
        self.by_id.get(&id.bits()).copied()
    }

    /// Looks up the `PersistentId` of `entity`, if indexed.
    #[inline]
    pub fn id_of(&self, entity: Entity) -> Option<PersistentId> {
        self.by_entity
            .get(&entity.to_bits())
            .copied()
            .map(PersistentId::from_bits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StateBlock, World, WorldDesc};
    use og_core::block_form::BlockForm;
    use og_core::bytes::{ByteReader, ByteWriter};
    use og_core::{Result, StateScope};
    use std::any::Any;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    #[derive(Clone, Default)]
    struct TestBlock(Arc<Mutex<BTreeMap<u64, u32>>>);

    impl StateBlock for TestBlock {
        fn scope(&self) -> StateScope {
            StateScope::Sim
        }
        fn save(&self, out: &mut dyn std::io::Write) -> Result<()> {
            let map = self.0.lock().unwrap();
            let mut buf = Vec::new();
            let mut w = ByteWriter::new(&mut buf);
            w.u32(map.len() as u32);
            for (&k, &v) in map.iter() {
                w.u64(k);
                w.u32(v);
            }
            out.write_all(&buf).unwrap();
            Ok(())
        }
        fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
            let mut r = ByteReader::new(bytes, "test");
            let mut map = BTreeMap::new();
            for _ in 0..r.u32()? {
                map.insert(r.u64()?, r.u32()?);
            }
            Ok(Box::new(map))
        }
        fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
            *self.0.lock().unwrap() = decoded
                .and_then(|b| b.downcast::<BTreeMap<u64, u32>>().ok())
                .map(|b| *b)
                .unwrap_or_default();
        }
        fn shift(&mut self, _shift: &crate::Shift) {}
        fn form(&self, _bytes: &[u8]) -> Result<BlockForm> {
            Ok(BlockForm::Global)
        }
        fn extract_entities(&self, entities: &[Entity]) -> Result<Vec<(Entity, Vec<u8>)>> {
            let map = self.0.lock().unwrap();
            Ok(entities
                .iter()
                .filter_map(|&e| map.get(&e.to_bits()).map(|v| (e, v.to_le_bytes().to_vec())))
                .collect())
        }
        fn restore_entities(&mut self, rows: &[(Entity, Vec<u8>)]) -> Result<()> {
            let mut map = self.0.lock().unwrap();
            for (e, bytes) in rows {
                let v = u32::from_le_bytes(bytes.as_slice().try_into().unwrap());
                map.insert(e.to_bits(), v);
            }
            Ok(())
        }
    }

    #[test]
    fn persistent_id_mint_find_mutate_despawn_and_snapshot_restore() {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        world.register::<PersistentId>().unwrap();

        let p1 = world.mint_persistent_id().unwrap();
        let p2 = world.mint_persistent_id().unwrap();
        assert!(!p1.is_zero());
        assert_ne!(p1, p2);

        let e1 = world.spawn((p1,)).unwrap();
        let e2 = world.spawn(()).unwrap();
        world.insert(e2, p2).unwrap();

        assert_eq!(world.find_persistent(p1.hi, p1.lo), Some(e1));
        assert_eq!(world.find_persistent(p2.hi, p2.lo), Some(e2));
        assert_eq!(world.persistent_id_of(e1), Some(p1));

        // Snapshot & restore into a fresh world with a foreign build identity string.
        let snap = world.snapshot();
        let mut reader = ByteReader::new(&snap, "snapshot");
        let magic = reader.take(4).unwrap();
        let _ = reader.read_build_identity().unwrap();
        let mut foreign = Vec::new();
        let mut w = ByteWriter::new(&mut foreign);
        w.bytes(magic);
        w.str("foreign-engine-build-999");
        w.bytes(&snap[snap.len() - reader.remaining()..]);

        let mut restored = World::new(&WorldDesc::default()).unwrap();
        restored.register::<PersistentId>().unwrap();
        restored.restore(&foreign).unwrap();
        assert_eq!(restored.find_persistent(p1.hi, p1.lo), Some(e1));
        assert_eq!(restored.find_persistent(p2.hi, p2.lo), Some(e2));
        assert_eq!(restored.world_hash(), world.world_hash());

        // Removing and despawning keep the reverse index clean.
        restored.remove::<PersistentId>(e1).unwrap();
        assert_eq!(restored.find_persistent(p1.hi, p1.lo), None);
        assert_eq!(restored.persistent_id_of(e1), None);
        restored.despawn(e2).unwrap();
        assert_eq!(restored.find_persistent(p2.hi, p2.lo), None);
    }

    #[test]
    fn extract_and_restore_block_entities_remaps_to_new_entity() {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        let shared = Arc::new(Mutex::new(BTreeMap::new()));
        world
            .add_state_block("test.block", Box::new(TestBlock(shared.clone())))
            .unwrap();
        let old = world.spawn(()).unwrap();
        shared.lock().unwrap().insert(old.to_bits(), 42);

        let extracted = world.extract_block_entities(&[old]).unwrap();
        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].0, "test.block");
        assert_eq!(extracted[0].1.len(), 1);

        world.despawn(old).unwrap();
        let fresh = world.spawn(()).unwrap();
        assert_ne!(old, fresh);
        let payload = extracted[0].1[0].1.clone();
        world
            .restore_block_entities("test.block", &[(fresh, payload)])
            .unwrap();
        assert_eq!(shared.lock().unwrap().get(&fresh.to_bits()), Some(&42));
    }
}
