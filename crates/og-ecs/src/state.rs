//! State blocks: world state a module keeps outside archetypes and
//! resources, because it is neither fixed-layout nor per entity (a physics
//! engine's contact manifolds, solver warm starts and broad-phase tree, say).
//! A block is part of the world: [`World::snapshot`](crate::World::snapshot)
//! saves it, [`World::world_hash`](crate::World::world_hash) covers it, and a
//! restore brings it back. Like systems, blocks are code: restore into a
//! world that registered the same blocks.

use og_core::block_form::BlockForm;
use og_core::{Result, StateScope};
use std::any::Any;
use std::io::Write;
use std::sync::Arc;

/// One module's state, saved and restored with the world.
///
/// `save` must be a function of the state: equal state, equal bytes (the
/// hash compares them). A restore first calls `decode` on every block and
/// applies nothing unless the whole snapshot is valid, then `apply` on each;
/// `apply(None)` means the snapshot had no bytes for this block (an older
/// format, or a world that did not have it), and the block starts empty, or
/// is removed when it is [`lazy`](Self::lazy).
pub trait StateBlock: Send {
    /// Whether this block holds authoritative simulation state (`StateScope::Sim`)
    /// or per-peer local session state (`StateScope::Session`). No default: every
    /// block explicitly declares its scope (Seam 1).
    fn scope(&self) -> StateScope;
    /// Streams simulation state only, without build identity or other envelope
    /// metadata: `World::world_hash` streams directly into `HashWriter` with zero
    /// intermediate allocation.
    fn save(&self, out: &mut dyn Write) -> Result<()>;
    /// Decodes saved bytes without changing the block.
    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>>;
    /// Takes the decoded state (`Some`, from [`Self::decode`]) or resets.
    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>);
    /// Moves every place in the world the block keeps by `shift.d`: the
    /// world's zero moved ([`crate::World::shift`], R12's og.WorldOrigin).
    /// A value in an entity's Transform frame moves only on a root
    /// ([`crate::Shift::of`]). A block with no world positions does
    /// nothing, and says so: there is no default, so a new block decides.
    fn shift(&mut self, shift: &crate::Shift);
    /// Saved bytes (another world's too, [`Self::save`]'s) by entity, for a
    /// comparison that pairs two worlds' entities whatever ids they hold (a
    /// restart check, og-net's `restart_diff`): [`BlockForm::Global`] for a
    /// block that holds no entity id, else every entity's records (fields
    /// by name, entity references as [`Field::Entity`](og_core::block_form::Field))
    /// and the rest. Read through the block's own decoding, changing nothing.
    /// No default: a new block decides.
    fn form(&self, bytes: &[u8]) -> Result<BlockForm>;

    /// Whether its module adds it only once a game uses it. A restore of a
    /// snapshot that does not hold it resets it (`apply(None)`) and removes
    /// it, so the world is the snapshot's and hashes as a run that never
    /// used it did; the module adds it again on its next use. A block that
    /// is not lazy starts empty instead.
    fn lazy(&self) -> bool {
        false
    }

    /// Optional fast in-memory rollback capture (e.g., `PhysicsRollbackFrame`
    /// sharing immutable shapes via `Arc`) for 60Hz same-process rollback.
    fn capture_rollback(&self) -> Option<Arc<dyn Any + Send + Sync>> {
        None
    }

    /// Restores an in-memory rollback snapshot produced by [`Self::capture_rollback`].
    fn restore_rollback(&mut self, _snap: &dyn Any) -> bool {
        false
    }

    /// Extracts per-entity out-of-archetype state for `entities` (about to be
    /// unloaded with a persisted `StreamCell`), returning `(entity, bytes)` pairs
    /// in deterministic order. Default: empty (block holds no per-entity cell state).
    fn extract_entities(
        &self,
        _entities: &[crate::Entity],
    ) -> Result<Vec<(crate::Entity, Vec<u8>)>> {
        Ok(Vec::new())
    }

    /// Restores per-entity state previously produced by [`Self::extract_entities`]
    /// onto newly spawned `(new_entity, bytes)` pairs. Default: no-op.
    fn restore_entities(&mut self, _rows: &[(crate::Entity, Vec<u8>)]) -> Result<()> {
        Ok(())
    }
}

pub(crate) struct Block {
    pub name: String,
    pub block: Box<dyn StateBlock>,
}

/// Optional tagged state sections after a block's current payload: OGXT, then
/// a u16 tag, u32 length and bytes, little-endian, with strictly ascending tags.
/// The enclosing snapshot checks the exact engine build identity.
pub mod trailer {
    use og_core::{Error, ErrorKind, Result};

    /// The trailer's first four bytes.
    pub const TRAILER_MAGIC: [u8; 4] = *b"OGXT";
    /// Appends the trailer holding `sections` (`(tag, bytes)`, tags strictly
    /// ascending) to `out`; nothing when `sections` is empty.
    pub fn write(out: &mut Vec<u8>, sections: &[(u16, Vec<u8>)]) {
        if sections.is_empty() {
            return;
        }
        assert!(
            sections.windows(2).all(|w| w[0].0 < w[1].0),
            "extension trailer tags must be strictly ascending"
        );
        out.extend_from_slice(&TRAILER_MAGIC);
        for (tag, bytes) in sections {
            out.extend_from_slice(&tag.to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(bytes);
        }
    }

    /// The sections of the trailer `rest` (the bytes after a block's first
    /// form; empty is no trailer), in tag order. `block` names the block in
    /// errors.
    pub fn read<'a>(block: &str, mut rest: &'a [u8]) -> Result<Vec<(u16, &'a [u8])>> {
        let bad = |why: &str| {
            Error::new(
                ErrorKind::Parse,
                format!("{block}'s extension trailer {why}"),
            )
        };
        let mut out: Vec<(u16, &[u8])> = Vec::new();
        if rest.is_empty() {
            return Ok(out);
        }
        rest = rest
            .strip_prefix(&TRAILER_MAGIC)
            .ok_or_else(|| bad("does not start with OGXT"))?;
        if rest.is_empty() {
            return Err(bad("has no sections"));
        }
        while !rest.is_empty() {
            if rest.len() < 6 {
                return Err(bad("ends inside a section header"));
            }
            let tag = u16::from_le_bytes([rest[0], rest[1]]);
            let len = u32::from_le_bytes([rest[2], rest[3], rest[4], rest[5]]) as usize;
            rest = &rest[6..];
            if rest.len() < len {
                return Err(bad("ends inside a section"));
            }
            if out.last().is_some_and(|&(last, _)| last >= tag) {
                return Err(bad("repeats a tag or has them out of order"));
            }
            out.push((tag, &rest[..len]));
            rest = &rest[len..];
        }
        Ok(out)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn ascending_tags_round_trip() {
            let mut buf = Vec::new();
            write(&mut buf, &[(8, vec![1, 2]), (9, vec![3, 4, 5])]);
            let read_back = read("test", &buf).unwrap();
            assert_eq!(read_back, vec![(8, &[1, 2][..]), (9, &[3, 4, 5][..])]);
        }

        #[test]
        #[should_panic(expected = "strictly ascending")]
        fn out_of_order_tags_panic() {
            let mut buf = Vec::new();
            write(&mut buf, &[(9, vec![1]), (8, vec![2])]);
        }

        #[test]
        #[should_panic(expected = "strictly ascending")]
        fn duplicate_tags_panic() {
            let mut buf = Vec::new();
            write(&mut buf, &[(8, vec![1]), (8, vec![2])]);
        }
    }
}
