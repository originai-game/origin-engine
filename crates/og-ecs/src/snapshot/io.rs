//! World snapshot writing (`SnapshotMode::Full` / `SimOnly`) and pre-restore checks.

use super::migrate::{decode_blocks, plan};
use super::parse::{layout_difference, not_registered, only_added, parse, resume_at};
use super::{MAGIC, MigrationReport};
use crate::registry::SchemaId;
use crate::world::{PENDING, World, resource_to_bytes};
use og_core::bytes::ByteWriter;
use og_core::{Error, ErrorKind, Result, SnapshotMode, StateScope};

impl World {
    /// The snapshot writer. `running` is the system taking the snapshot
    /// ([`crate::SystemContext::snapshot`]): a column it holds mutably is
    /// read as it is, and the snapshot resumes after it. Otherwise a world
    /// restored mid-tick and not stepped since resumes where it would.
    fn write_columns(&self, running: Option<&str>, mode: SnapshotMode) -> Vec<u8> {
        let in_system = running.is_some();
        let sim_only = mode == SnapshotMode::SimOnly;
        let in_scope =
            |i: usize| -> bool { !sim_only || self.registry.types[i].scope == StateScope::Sim };
        // What an entity carries goes with it whatever its scope: an entity
        // brought back without it would be another entity.
        let mut included: Vec<bool> = (0..self.registry.len()).map(in_scope).collect();
        let carried = (self.archetypes.iter()).flat_map(|a| a.types.iter().copied());
        for id in carried.chain(self.tags.iter_sets().map(|(id, _)| id)) {
            included[id.0 as usize] = true;
        }
        let resume = running.or_else(|| {
            self.resume
                .and_then(|k| k.checked_sub(1))
                .and_then(|i| self.systems.get(i))
                .map(|s| s.name.as_str())
        });
        let mut out = Vec::new();
        let mut w = ByteWriter::new(&mut out);
        w.bytes(MAGIC);
        w.build_identity();
        w.bool(false);

        let mut type_map: Vec<Option<usize>> = Vec::with_capacity(self.registry.len());
        let mut included_types = 0usize;
        for &kept in &included {
            type_map.push(kept.then_some(included_types));
            included_types += usize::from(kept);
        }
        w.length(included_types);
        for (t, _) in (self.registry.types.iter().zip(&included)).filter(|(_, kept)| **kept) {
            w.sized(t.schema.name.as_bytes());
            w.u64(t.layout_hash);
            w.u8(t.scope as u8);
            w.length(t.schema.fields.len());
            for f in &t.schema.fields {
                w.sized(f.name.as_bytes());
                w.sized(f.ty.name().as_bytes());
                w.length(f.variants.len());
                for v in &f.variants {
                    w.sized(v.as_bytes());
                }
            }
        }

        let entities = self.entities.borrow();
        let pending = |i: usize| {
            in_system
                && entities
                    .locations
                    .get(i)
                    .is_some_and(|l| l.archetype == PENDING)
        };
        w.length(entities.alloc.slot_count());
        let mut freed = Vec::new();
        for (i, slot) in entities.alloc.slots().enumerate() {
            if slot.alive && pending(i) {
                w.length(slot.generation as usize + 1);
                w.u8(0);
                if slot.generation + 1 < og_core::handle::RETIRED_GENERATION {
                    freed.push(i);
                }
            } else {
                w.length(slot.generation as usize);
                w.u8(u8::from(slot.alive));
            }
        }
        w.length(entities.alloc.free_list().len() + freed.len());
        for &i in entities.alloc.free_list() {
            w.length(i as usize);
        }
        for i in freed.into_iter().rev() {
            w.length(i);
        }

        w.length(self.archetypes.len());
        for arch in &self.archetypes {
            w.length(arch.types.len());
            for &id in &arch.types {
                if let Some(mapped) = type_map[id.0 as usize] {
                    w.length(mapped);
                }
            }
            w.length(arch.len());
            for e in &arch.entities {
                w.u64(e.to_bits());
            }
            for pos in 0..arch.types.len() {
                for c_idx in arch.columns_of(pos) {
                    let col = arch.columns[c_idx]
                        .try_borrow()
                        .expect("a column is mutably borrowed; drop active column borrows first");
                    w.bytes(col.bytes());
                }
            }
        }

        let present: Vec<(usize, usize)> = (0..self.resources.len())
            .filter(|&i| in_scope(i) && self.resources[i].is_some())
            .filter_map(|i| Some((i, type_map[i]?)))
            .collect();
        w.length(present.len());
        for (i, mapped) in present {
            let id = SchemaId(i as u32);
            let value = self.resources[i]
                .as_ref()
                .expect("present")
                .try_borrow()
                .expect("a resource is mutably borrowed during snapshot");
            let bytes = resource_to_bytes(&self.registry, id, &value)
                .expect("resources were validated against their layout on insert");
            w.length(mapped);
            w.sized(&bytes);
        }

        let queues: Vec<(usize, usize)> = (0..self.events.len())
            .filter(|&i| in_scope(i))
            .filter_map(|i| {
                let mapped = type_map[i]?;
                let q = self.events[i]
                    .try_borrow()
                    .expect("an event queue is mutably borrowed during snapshot");
                (!q.current.is_empty() || !q.pending.is_empty()).then_some((i, mapped))
            })
            .collect();
        w.length(queues.len());
        for (i, mapped) in queues {
            let q = self.events[i]
                .try_borrow()
                .expect("an event queue is mutably borrowed during snapshot");
            w.length(mapped);
            for list in [&q.current, &q.pending] {
                w.length(list.len());
                for e in list.iter() {
                    w.bytes(e);
                }
            }
        }

        w.length(self.names.len());
        for (e, name) in &self.names {
            w.u64(e.to_bits());
            w.sized(name.as_bytes());
        }

        let live_tags: Vec<(usize, &[u64])> = self
            .tags
            .iter_sets()
            .filter_map(|(id, words)| {
                let mapped = type_map[id.0 as usize]?;
                let live = words
                    .iter()
                    .rposition(|&x| x != 0)
                    .map_or(0, |last| last + 1);
                (live > 0).then_some((mapped, &words[..live]))
            })
            .collect();
        w.length(live_tags.len());
        for (mapped, words) in live_tags {
            w.length(mapped);
            w.length(words.len());
            for &word in words {
                w.u64(word);
            }
        }

        let reactive = self.reactive.enabled();
        let kept_blocks = self
            .blocks
            .iter()
            .filter(|b| !sim_only || b.block.scope() == StateScope::Sim)
            .count();
        w.length(kept_blocks + usize::from(reactive));
        let mut saved = Vec::new();
        for b in &self.blocks {
            if sim_only && b.block.scope() != StateScope::Sim {
                continue;
            }
            saved.clear();
            b.block
                .save(&mut saved)
                .expect("in-memory Vec<u8> write is infallible");
            w.sized(b.name.as_bytes());
            w.u8(b.block.scope() as u8);
            w.sized(&saved);
        }
        if reactive {
            w.sized(crate::reactive::BLOCK.as_bytes());
            w.u8(StateScope::Sim as u8);
            w.sized(&self.save_reactive());
        }

        w.sized(resume.unwrap_or_default().as_bytes());
        out
    }

    /// The whole world as current bytes, including state blocks. See the
    /// module docs for what is included.
    pub fn snapshot(&self) -> Vec<u8> {
        self.write_columns(None, SnapshotMode::Full)
    }

    /// [`Self::snapshot`] from inside a running system, whose columns its
    /// host holds while it runs ([`crate::SystemContext::snapshot`]).
    pub(crate) fn snapshot_in_system(&self, system: &str) -> Vec<u8> {
        self.write_columns(Some(system), SnapshotMode::Full)
    }

    /// The names of the state blocks a whole-world snapshot holds and this
    /// world has not, in its order: a host adds the ones it adds on a first
    /// use before restoring it.
    pub fn blocks_to_add(&self, bytes: &[u8]) -> Result<Vec<String>> {
        let parsed = super::parse::parse_any(&self.registry, bytes)?;
        Ok(parsed
            .blocks
            .iter()
            .filter(|(name, ..)| *name != crate::reactive::BLOCK && !self.has_state_block(name))
            .map(|(name, ..)| (*name).to_owned())
            .collect())
    }

    /// Whether [`Self::restore`] (or, with `migrate`, [`Self::restore_migrating`])
    /// would take `bytes`, without changing anything: the same refusals,
    /// a type of another layout naming the fields that differ.
    pub fn check_snapshot(&self, bytes: &[u8], migrate: bool) -> Result<()> {
        self.check_snapshot_replacing(bytes, migrate, &[], &|_| false)
            .map(|_| ())
    }

    /// [`Self::check_snapshot`] for a caller that overwrites the types
    /// `replaced` names after the restore (a save's host session: the
    /// input it keeps): those may have another layout without a refusal.
    /// A type `grown` accepts (a host's own records, whose new fields have
    /// declared defaults) may also have fields this world added since the
    /// snapshot, each of its saved fields still here with its type: the
    /// restore gives the added ones their defaults. Answers whether one of
    /// either differed, so the restore must be [`Self::restore_migrating`]
    /// (which, for every other type, then equals [`Self::restore`]).
    pub fn check_snapshot_replacing(
        &self,
        bytes: &[u8],
        migrate: bool,
        replaced: &[&str],
        grown: &dyn Fn(&str) -> bool,
    ) -> Result<bool> {
        let parsed = parse(&self.registry, bytes)?;
        if migrate {
            let mut report = MigrationReport::default();
            for t in &parsed.types {
                if let Ok(id) = self.registry.id_by_name(&t.name) {
                    plan(&self.registry, t, id, &mut report)?;
                }
            }
            decode_blocks(
                &self.blocks,
                self.own_blocks,
                &parsed.blocks,
                Some(&mut report),
            )?;
            self.saved_reactive(&parsed, Some(&mut report))?;
            return Ok(!report.is_exact());
        }
        resume_at(self, parsed.resume, None)?;
        let mut differs = false;
        for (i, t) in parsed.types.iter().enumerate() {
            let id = self
                .registry
                .id_by_name(&t.name)
                .map_err(|_| not_registered(&t.name))?;
            let info = self.registry.info(id);
            if info.layout_hash != t.hash && !parsed.holds(i) {
                // Nothing of it saved: nothing to misread (Parsed::holds).
            } else if info.layout_hash != t.hash
                && (replaced.contains(&t.name.as_str())
                    || grown(&t.name) && only_added(&t.schema, &info.schema))
            {
                differs = true;
            } else if info.layout_hash != t.hash {
                let detail = layout_difference(&t.schema, &info.schema);
                return Err(Error::new(
                    ErrorKind::Schema,
                    format!(
                        "snapshot: type '{}' has a different layout in this world{detail}",
                        t.name
                    ),
                ));
            }
        }
        decode_blocks(&self.blocks, self.own_blocks, &parsed.blocks, None)?;
        self.saved_reactive(&parsed, None)?;
        Ok(differs)
    }

    /// Snapshots the world filtered by [`SnapshotMode`]: `Full` keeps every
    /// scope (equivalent to [`Self::snapshot`]); `SimOnly` retains the
    /// [`StateScope::Sim`] resources, events and blocks, and every entity with
    /// all it carries, for rollback and lockstep.
    pub fn snapshot_with_mode(&self, mode: SnapshotMode) -> Vec<u8> {
        self.write_columns(None, mode)
    }

    /// Convenience wrapper for [`SnapshotMode::SimOnly`].
    pub fn snapshot_sim(&self) -> Vec<u8> {
        self.write_columns(None, SnapshotMode::SimOnly)
    }
}
