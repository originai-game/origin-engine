//! Zero-allocation streaming deterministic world hashing over [`StateScope::Sim`]
//! (Seam 1).
//!
//! Both [`World::world_hash`] and `og_net::shared_hash` consume this single
//! `StateScope::Sim` stream via [`HashWriter`], allocating **0 bytes** on the heap.

use crate::registry::SchemaId;
use crate::world::{PENDING, ResourceValue, World};
use og_core::hash_writer::{HashParts, HashWriter};
use og_core::scope::StateScope;
use std::io::Write;

const HASH_MAGIC: &[u8; 4] = b"OGHS";
const NAMES_TAG: &[u8; 4] = b"NAME";
const BLOCKS_TAG: &[u8; 4] = b"BLOK";
const TAGS_TAG: &[u8; 4] = b"TAGS";
const RESUME_TAG: &[u8; 4] = b"RSUM";

impl World {
    /// Streams all [`StateScope::Sim`] state directly into `w` with zero heap
    /// allocations.
    pub fn hash_sim(&self, w: &mut HashWriter) {
        self.hash_sim_with(w, None);
    }

    fn hash_sim_with(&self, w: &mut HashWriter, running: Option<&str>) {
        let in_system = running.is_some();
        w.0.write(HASH_MAGIC);
        self.hash_sim_entities(w, in_system);
        self.hash_sim_archetypes(w);
        self.hash_sim_resources(w);
        self.hash_sim_events(w);
        self.hash_sim_names(w);
        self.hash_sim_tags(w);
        self.hash_sim_blocks(w);
        self.hash_sim_resume(w, running);
    }

    /// Deterministic 64-bit FNV-1a hash of the world's [`StateScope::Sim`] state.
    /// Allocates 0 bytes on the heap.
    pub fn world_hash(&self) -> u64 {
        let mut w = HashWriter::new();
        self.hash_sim(&mut w);
        w.finish()
    }

    /// [`Self::world_hash`] from inside a running system, whose columns its
    /// host holds while it runs ([`crate::SystemContext::world_hash`]).
    pub(crate) fn world_hash_in_system(&self, system: &str) -> u64 {
        let mut w = HashWriter::new();
        self.hash_sim_with(&mut w, Some(system));
        w.finish()
    }

    fn hash_sim_entities(&self, w: &mut HashWriter, in_system: bool) {
        let entities = self.entities.borrow();
        let pending = |i: usize| {
            in_system
                && entities
                    .locations
                    .get(i)
                    .is_some_and(|l| l.archetype == PENDING)
        };
        w.write_length(entities.alloc.slot_count());
        let mut freed = Vec::new();
        for (i, slot) in entities.alloc.slots().enumerate() {
            if slot.alive && pending(i) {
                w.write_length(slot.generation as usize + 1);
                w.write_u8(0);
                if slot.generation + 1 < og_core::handle::RETIRED_GENERATION {
                    freed.push(i);
                }
            } else {
                w.write_length(slot.generation as usize);
                w.write_u8(u8::from(slot.alive));
            }
        }
        w.write_length(entities.alloc.free_list().len() + freed.len());
        for &i in entities.alloc.free_list() {
            w.write_length(i as usize);
        }
        for i in freed.into_iter().rev() {
            w.write_length(i);
        }
    }

    /// Whether `id` is simulated, and its layout hash (name and fields), which
    /// tells its values from another type's: the types a world registered and
    /// holds nothing of are no state, and are not hashed.
    fn sim_layout(&self, id: SchemaId) -> Option<u64> {
        let info = self.registry.info(id);
        (info.scope == StateScope::Sim).then_some(info.layout_hash)
    }

    fn hash_sim_archetypes(&self, w: &mut HashWriter) {
        w.write_length(self.archetypes.len());
        for arch in &self.archetypes {
            w.write_length(arch.len());
            for e in &arch.entities {
                w.write_u64(e.to_bits());
            }
            let mut parts = HashParts::default();
            for (pos, &id) in arch.types.iter().enumerate() {
                let Some(layout) = self.sim_layout(id) else {
                    continue;
                };
                parts.add(layout, |w| {
                    for c in arch.columns_of(pos) {
                        let col = arch.columns[c].try_borrow().expect(
                            "a column is mutably borrowed; drop active column borrows first",
                        );
                        w.0.write(col.bytes());
                    }
                });
            }
            parts.write(w);
        }
    }

    fn hash_sim_resources(&self, w: &mut HashWriter) {
        let mut parts = HashParts::default();
        for (i, cell) in self.resources.iter().enumerate() {
            let Some(cell) = cell else { continue };
            let id = SchemaId(i as u32);
            let Some(layout) = self.sim_layout(id) else {
                continue;
            };
            let info = self.registry.info(id);
            parts.add(layout, |w| match &*cell.borrow() {
                ResourceValue::Raw(bytes) => w.write_sized(bytes),
                ResourceValue::Typed(any) => {
                    // Stack buffer avoids heap allocation for all typical resources (<= 256 B).
                    let size = info.layout.size();
                    w.write_length(size);
                    let rust = info.rust.as_ref().expect("typed resource has RustType");
                    if size <= 256 {
                        let mut stack = [0u8; 256];
                        let buf = &mut stack[..size];
                        (rust.encode_into)(&info.layout, &**any, buf)
                            .expect("typed resource encodes into stack buffer");
                        w.0.write(buf);
                    } else {
                        let bytes =
                            (rust.encode)(&info.layout, &**any).expect("typed resource encodes");
                        w.0.write(&bytes);
                    }
                }
            });
        }
        parts.write(w);
    }

    fn hash_sim_events(&self, w: &mut HashWriter) {
        let mut parts = HashParts::default();
        for (i, q) in self.events.iter().enumerate() {
            let Some(layout) = self.sim_layout(SchemaId(i as u32)) else {
                continue;
            };
            let q = q.borrow();
            if q.current.is_empty() && q.pending.is_empty() {
                continue;
            }
            parts.add(layout, |w| {
                for list in [&q.current, &q.pending] {
                    w.write_length(list.len());
                    for item in list.iter() {
                        w.0.write(item);
                    }
                }
            });
        }
        parts.write(w);
    }

    fn hash_sim_names(&self, w: &mut HashWriter) {
        if !self.names.is_empty() {
            w.0.write(NAMES_TAG);
            w.write_length(self.names.len());
            for (e, name) in &self.names {
                w.write_u64(e.to_bits());
                w.write_str(name);
            }
        }
    }

    fn hash_sim_tags(&self, w: &mut HashWriter) {
        let mut parts = HashParts::default();
        for (id, words) in self.tags.iter_sets() {
            let live_words = words
                .iter()
                .rposition(|&x| x != 0)
                .map_or(0, |last| last + 1);
            let Some(layout) = self.sim_layout(id).filter(|_| live_words > 0) else {
                continue;
            };
            parts.add(layout, |w| {
                w.write_length(live_words);
                for &word in &words[..live_words] {
                    w.write_u64(word);
                }
            });
        }
        if !parts.is_empty() {
            w.0.write(TAGS_TAG);
            parts.write(w);
        }
    }

    fn hash_sim_blocks(&self, w: &mut HashWriter) {
        let sim_blocks = self
            .blocks
            .iter()
            .filter(|b| b.block.scope() == StateScope::Sim)
            .count();
        let reactive = self.reactive.enabled();
        if sim_blocks == 0 && !reactive {
            return;
        }
        w.0.write(BLOCKS_TAG);
        w.write_length(sim_blocks + usize::from(reactive));
        for b in &self.blocks {
            if b.block.scope() != StateScope::Sim {
                continue;
            }
            w.write_str(&b.name);
            let _ = b.block.save(w);
            let _ = w.flush();
        }
        if reactive {
            w.write_str(crate::reactive::BLOCK);
            self.hash_reactive_into(w);
        }
    }

    fn hash_sim_resume(&self, w: &mut HashWriter, running: Option<&str>) {
        let resume = running.or_else(|| {
            self.resume
                .and_then(|k| k.checked_sub(1))
                .and_then(|i| self.systems.get(i))
                .map(|s| s.name.as_str())
        });
        if let Some(sys) = resume {
            w.0.write(RESUME_TAG);
            w.write_str(sys);
        }
    }
}
