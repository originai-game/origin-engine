//! Zero-allocation streaming deterministic world hashing over [`StateScope::Sim`]
//! (Seam 1).
//!
//! Both [`World::world_hash`] and `og_net::shared_hash` consume this single
//! `StateScope::Sim` stream via [`HashWriter`], allocating **0 bytes** on the heap.

use crate::registry::SchemaId;
use crate::world::{PENDING, ResourceValue, World};
use og_core::hash_writer::HashWriter;
use og_core::reflect::FieldType;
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
        let unguarded = running.is_some();
        w.0.write(HASH_MAGIC);
        self.hash_sim_types(w);
        self.hash_sim_entities(w, unguarded);
        self.hash_sim_archetypes(w, unguarded);
        self.hash_sim_resources(w);
        self.hash_sim_events(w);
        self.hash_sim_names(w);
        self.hash_sim_tags(w);
        self.hash_sim_blocks(w, unguarded);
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

    /// Compact 0-based ordinal of a `StateScope::Sim` type among all registered
    /// `StateScope::Sim` types (0 heap allocations; invariant to `Session` types).
    #[inline]
    fn sim_ordinal(&self, target: SchemaId) -> usize {
        self.registry.types[..target.0 as usize]
            .iter()
            .filter(|t| t.scope == StateScope::Sim)
            .count()
    }

    fn hash_sim_types(&self, w: &mut HashWriter) {
        let sim_types = self
            .registry
            .types
            .iter()
            .filter(|t| t.scope == StateScope::Sim)
            .count();
        w.write_length(sim_types);
        let mut sim_idx = 0usize;
        for info in &self.registry.types {
            if info.scope != StateScope::Sim {
                continue;
            }
            w.write_length(sim_idx);
            sim_idx += 1;
            w.write_str(&info.schema.name);
            w.write_u64(info.layout_hash);
            w.write_length(info.schema.fields.len());
            for f in &info.schema.fields {
                w.write_str(&f.name);
                w.write_str(&f.ty.name());
                if f.ty == FieldType::Enum {
                    w.write_length(f.variants.len());
                    for v in &f.variants {
                        w.write_str(v);
                    }
                }
            }
        }
    }

    fn hash_sim_entities(&self, w: &mut HashWriter, unguarded: bool) {
        let entities = self.entities.borrow();
        let pending = |i: usize| {
            unguarded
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

    fn hash_sim_archetypes(&self, w: &mut HashWriter, unguarded: bool) {
        w.write_length(self.archetypes.len());
        for arch in &self.archetypes {
            let sim_count = arch
                .types
                .iter()
                .filter(|&&id| self.registry.info(id).scope == StateScope::Sim)
                .count();
            w.write_length(sim_count);
            for &id in &arch.types {
                if self.registry.info(id).scope == StateScope::Sim {
                    w.write_length(self.sim_ordinal(id));
                }
            }
            w.write_length(arch.len());
            for e in &arch.entities {
                w.write_u64(e.to_bits());
            }
            for (pos, &id) in arch.types.iter().enumerate() {
                if self.registry.info(id).scope != StateScope::Sim {
                    continue;
                }
                for c in arch.columns_of(pos) {
                    let cell = &arch.columns[c];
                    match cell.try_borrow() {
                        Ok(col) => w.0.write(col.bytes()),
                        Err(_) if unguarded => {
                            // SAFETY: only the running system holds a column
                            // mutably (its typed views), and it is not running
                            // while this does.
                            w.0.write(unsafe { &*cell.as_ptr() }.bytes());
                        }
                        Err(_) => panic!("a column is borrowed outside a system"),
                    }
                }
            }
        }
    }

    fn hash_sim_resources(&self, w: &mut HashWriter) {
        let count = self
            .resources
            .iter()
            .enumerate()
            .filter(|&(i, cell)| {
                cell.is_some() && self.registry.info(SchemaId(i as u32)).scope == StateScope::Sim
            })
            .count();
        w.write_length(count);
        for (i, cell) in self.resources.iter().enumerate() {
            let Some(cell) = cell else { continue };
            let id = SchemaId(i as u32);
            let info = self.registry.info(id);
            if info.scope != StateScope::Sim {
                continue;
            }
            w.write_length(self.sim_ordinal(id));
            let value = cell.borrow();
            match &*value {
                ResourceValue::Raw(bytes) => w.write_sized(bytes),
                ResourceValue::Typed(any) => {
                    // Stack buffer avoids heap allocation for all typical resources (<= 256 B).
                    let size = info.layout.size();
                    w.write_length(size);
                    if size <= 256 {
                        let mut stack = [0u8; 256];
                        let buf = &mut stack[..size];
                        let rust = info.rust.as_ref().expect("typed resource has RustType");
                        (rust.encode_into)(&info.layout, &**any, buf)
                            .expect("typed resource encodes into stack buffer");
                        w.0.write(buf);
                    } else {
                        let rust = info.rust.as_ref().expect("typed resource has RustType");
                        let bytes =
                            (rust.encode)(&info.layout, &**any).expect("typed resource encodes");
                        w.0.write(&bytes);
                    }
                }
            }
        }
    }

    fn hash_sim_events(&self, w: &mut HashWriter) {
        let count = self
            .events
            .iter()
            .enumerate()
            .filter(|&(i, q)| {
                if self.registry.info(SchemaId(i as u32)).scope != StateScope::Sim {
                    return false;
                }
                let q = q.borrow();
                !q.current.is_empty() || !q.pending.is_empty()
            })
            .count();
        w.write_length(count);
        for (i, q) in self.events.iter().enumerate() {
            if self.registry.info(SchemaId(i as u32)).scope != StateScope::Sim {
                continue;
            }
            let q = q.borrow();
            if q.current.is_empty() && q.pending.is_empty() {
                continue;
            }
            w.write_length(self.sim_ordinal(SchemaId(i as u32)));
            for list in [&q.current, &q.pending] {
                w.write_length(list.len());
                for item in list {
                    w.0.write(item);
                }
            }
        }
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
        let count = self
            .tags
            .iter_sets()
            .filter(|(id, words)| {
                self.registry.info(*id).scope == StateScope::Sim && words.iter().any(|&x| x != 0)
            })
            .count();
        if count > 0 {
            w.0.write(TAGS_TAG);
            w.write_length(count);
            for (id, words) in self.tags.iter_sets() {
                if self.registry.info(id).scope != StateScope::Sim {
                    continue;
                }
                let live_words = words
                    .iter()
                    .rposition(|&x| x != 0)
                    .map_or(0, |last| last + 1);
                if live_words == 0 {
                    continue;
                }
                w.write_length(self.sim_ordinal(id));
                w.write_length(live_words);
                for &word in &words[..live_words] {
                    w.write_u64(word);
                }
            }
        }
    }

    fn hash_sim_blocks(&self, w: &mut HashWriter, unguarded: bool) {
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
            self.hash_reactive_into(w, unguarded);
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
