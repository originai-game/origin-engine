//! World snapshot restoration (exact and migrating) and atomic commit.

use super::migrate::{BlockAction, Plan, decode_blocks, plan, resource_value};
use super::parse::{not_registered, other_layout, parse, resume_at};
use super::{MigrationReport, Parsed, bad};
use crate::entity::Entity;
use crate::registry::SchemaId;
use crate::storage::Archetype;
use crate::world::{Entities, EventQueue, Location, PENDING, World};
use og_core::handle::HandleAllocator;
use og_core::{Result, StateScope};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// The restored state, committed only once all of it is built.
struct State {
    alloc: HandleAllocator,
    locations: Vec<Location>,
    archetypes: Vec<Archetype>,
    by_types: BTreeMap<Vec<SchemaId>, u32>,
    resources: Vec<Option<crate::world::ResourceCell>>,
    events: Vec<RefCell<EventQueue>>,
    names: Vec<(Entity, String)>,
    /// Sparse ZST tag bitsets restored into `World::tags`.
    tags: Vec<(SchemaId, Vec<u64>)>,
    /// Per state block, in added order.
    blocks: Vec<BlockAction>,
    /// The reactive block (`reactive`), when the snapshot had one.
    reactive: Option<crate::reactive::SavedReactive>,
    /// The system the next step starts at (a mid-tick snapshot).
    resume: Option<usize>,
}

impl World {
    /// Replaces the world's state (entities, components, resources, events,
    /// names, state blocks) with a snapshot's. Systems and registrations stay,
    /// but a resource the snapshot is from before counts as not registered
    /// ([`Self::id_by_name`]). Refused,
    /// with nothing changed, when the snapshot is malformed or names a type
    /// this world lacks or has with another layout; a type the snapshot
    /// holds no data of (no component row, resource value or event) may
    /// differ, and keeps this world's layout.
    pub fn restore(&mut self, bytes: &[u8]) -> Result<()> {
        let parsed = parse(&self.registry, bytes)?;
        let mut map = Vec::with_capacity(parsed.types.len());
        for (i, t) in parsed.types.iter().enumerate() {
            let id = self
                .registry
                .id_by_name(&t.name)
                .map_err(|_| not_registered(&t.name))?;
            // A type the snapshot holds nothing of takes this world's layout.
            if self.registry.info(id).layout_hash != t.hash && parsed.holds(i) {
                return Err(other_layout(&t.name));
            }
            map.push(id);
        }

        let mut locations = vec![
            Location {
                archetype: PENDING,
                row: 0
            };
            parsed.slot_count
        ];
        let mut archetypes = Vec::with_capacity(parsed.archetypes.len());
        let mut by_types = BTreeMap::new();
        for (a, snap) in parsed.archetypes.iter().enumerate() {
            let stored: Vec<SchemaId> = snap.stored.iter().map(|&t| map[t]).collect();
            let mut types = stored.clone();
            og_core::sort::sort(&mut types);
            if by_types.insert(types.clone(), a as u32).is_some() {
                return Err(bad(format!("archetype {a} duplicates another")));
            }
            let stamp = self.write_clock.next();
            let mut arch = Archetype::new(types, &self.registry, stamp);
            let rows = snap.entities.len();
            for (row, e) in snap.entities.iter().enumerate() {
                locations[e.index() as usize] = Location {
                    archetype: a as u32,
                    row: row as u32,
                };
            }
            arch.entities = snap.entities.clone();
            for (s, id) in stored.iter().enumerate() {
                let position = arch.position(*id).expect("own type");
                for (c, data) in arch.columns_of(position).zip(&snap.columns[s]) {
                    arch.columns[c].get_mut().fill_from(rows, data, stamp);
                }
            }
            archetypes.push(arch);
        }

        let mut in_snapshot = vec![false; self.registry.len()];
        for &id in &map {
            in_snapshot[id.0 as usize] = true;
        }
        let mut resources: Vec<Option<crate::world::ResourceCell>> =
            (0..self.registry.len()).map(|_| None).collect();
        for &(t, data) in &parsed.resources {
            let id = map[t];
            resources[id.0 as usize] = Some(crate::world::ResourceCell::new(
                resource_value(&self.registry, id, data)?,
                self.write_clock.next(),
            ));
        }
        if resources[self.time_id.0 as usize].is_none() {
            return Err(bad("no Time resource"));
        }

        let mut events: Vec<RefCell<EventQueue>> = (0..self.registry.len())
            .map(|_| Default::default())
            .collect();
        for (t, current, pending) in &parsed.events {
            let queue = events[map[*t].0 as usize].get_mut();
            for b in current {
                queue.current.push(b);
            }
            for b in pending {
                queue.pending.push(b);
            }
        }
        let blocks = decode_blocks(&self.blocks, self.own_blocks, &parsed.blocks, None)?;
        let reactive = self.saved_reactive(&parsed, None)?;
        let resume = resume_at(self, parsed.resume, None)?;
        let tags: Vec<(SchemaId, Vec<u64>)> = parsed
            .tags
            .into_iter()
            .map(|(t, words)| (map[t], words))
            .collect();

        // Preserve live StateScope::Session resources and event queues omitted from a SimOnly snapshot.
        for (i, &present) in in_snapshot.iter().enumerate() {
            if !present && self.registry.info(SchemaId(i as u32)).scope == StateScope::Session {
                resources[i] = self.resources[i].take();
                events[i] = std::mem::take(&mut self.events[i]);
            }
        }

        self.commit(State {
            alloc: parsed.alloc,
            locations,
            archetypes,
            by_types,
            resources,
            events,
            names: parsed.names,
            tags,
            blocks,
            reactive,
            resume,
        });
        Ok(())
    }

    /// Restores a snapshot taken by a world whose types have since changed
    /// (a hot reload): types are mapped by name and, where a layout differs,
    /// fields by name. A field this world added starts at its default, a
    /// field the snapshot had and this world dropped is dropped, a field
    /// whose type changed starts at its default, enum values are mapped by
    /// variant name, and a type this world no longer registers is dropped
    /// with its components, resources and events. A resource of a type the
    /// snapshot does not know keeps its current value. Entity ids, iteration
    /// order (archetypes that only a dropped type kept apart are merged, in
    /// snapshot order), names, `Time` and the rng states are kept.
    ///
    /// Refused, with nothing changed, for a malformed snapshot or another
    /// engine build. The report says what was mapped; for a snapshot that
    /// fits exactly it is empty and the result equals [`Self::restore`].
    pub fn restore_migrating(&mut self, bytes: &[u8]) -> Result<MigrationReport> {
        let parsed = parse(&self.registry, bytes)?;
        let mut report = MigrationReport::default();
        let mut plans: Vec<Option<Plan>> = Vec::with_capacity(parsed.types.len());
        for t in &parsed.types {
            let Ok(id) = self.registry.id_by_name(&t.name) else {
                report.dropped.push(t.name.clone());
                plans.push(None);
                continue;
            };
            let p = plan(&self.registry, t, id, &mut report)?;
            plans.push(Some(p));
        }
        let storable = |t: usize| plans[t].as_ref();

        let mut locations = vec![
            Location {
                archetype: PENDING,
                row: 0
            };
            parsed.slot_count
        ];
        let mut archetypes: Vec<Archetype> = Vec::new();
        let mut by_types: BTreeMap<Vec<SchemaId>, u32> = BTreeMap::new();
        let mut buf = Vec::new();
        for snap in &parsed.archetypes {
            // (index in snap.stored, plan) of the types that survive.
            let mut kept: Vec<(usize, &Plan)> = snap
                .stored
                .iter()
                .enumerate()
                .filter_map(|(s, &t)| storable(t).map(|p| (s, p)))
                .collect();
            og_core::sort::sort_by_key(&mut kept, |(_, p)| p.target);
            let types: Vec<SchemaId> = kept.iter().map(|(_, p)| p.target).collect();
            let stamp = self.write_clock.next();
            let a = match by_types.get(&types) {
                Some(&a) => a,
                None => {
                    let a = archetypes.len() as u32;
                    archetypes.push(Archetype::new(types.clone(), &self.registry, stamp));
                    by_types.insert(types, a);
                    a
                }
            };
            let arch = &mut archetypes[a as usize];
            let rows = snap.entities.len();
            for e in &snap.entities {
                locations[e.index() as usize] = Location {
                    archetype: a,
                    row: arch.entities.len() as u32,
                };
                arch.entities.push(*e);
            }
            for (position, (s, p)) in kept.iter().enumerate() {
                for (k, c) in arch.columns_of(position).enumerate() {
                    buf.clear();
                    p.column(k, rows, &snap.columns[*s], &mut buf);
                    arch.columns[c].get_mut().extend_from(rows, &buf, stamp);
                }
            }
        }

        let mut resources: Vec<Option<crate::world::ResourceCell>> =
            (0..self.registry.len()).map(|_| None).collect();
        for &(t, data) in &parsed.resources {
            let Some(p) = storable(t) else { continue };
            buf.clear();
            p.convert(data, &mut buf);
            let value = resource_value(&self.registry, p.target, &buf)?;
            resources[p.target.0 as usize] = Some(crate::world::ResourceCell::new(
                value,
                self.write_clock.next(),
            ));
        }
        // Types the snapshot does not know keep their current resource.
        let unknown: Vec<usize> = (0..self.registry.len())
            .filter(|&i| {
                let name = &self.registry.types[i].schema.name;
                !parsed.types.iter().any(|t| &t.name == name)
            })
            .collect();
        let time = self.time_id.0 as usize;
        if resources[time].is_none() && !(unknown.contains(&time) && self.resources[time].is_some())
        {
            return Err(bad("no Time resource"));
        }

        let mut events: Vec<RefCell<EventQueue>> = (0..self.registry.len())
            .map(|_| Default::default())
            .collect();
        for (t, current, pending) in &parsed.events {
            let Some(p) = &plans[*t] else { continue };
            let size = self.registry.info(p.target).layout.size();
            let queue = events[p.target.0 as usize].get_mut();
            let mut out = Vec::with_capacity(size);
            for (from, to) in [(current, &mut queue.current), (pending, &mut queue.pending)] {
                for value in from {
                    out.clear();
                    p.convert(value, &mut out);
                    to.push(&out);
                }
            }
        }

        let blocks = decode_blocks(
            &self.blocks,
            self.own_blocks,
            &parsed.blocks,
            Some(&mut report),
        )?;
        let reactive = self.saved_reactive(&parsed, Some(&mut report))?;
        let resume = resume_at(self, parsed.resume, Some(&mut report))?;
        let tags: Vec<(SchemaId, Vec<u64>)> = parsed
            .tags
            .into_iter()
            .filter_map(|(t, words)| storable(t).map(|p| (p.target, words)))
            .collect();

        // Nothing below fails.
        for i in unknown {
            resources[i] = self.resources[i].take();
        }
        self.commit(State {
            alloc: parsed.alloc,
            locations,
            archetypes,
            by_types,
            resources,
            events,
            names: parsed.names,
            tags,
            blocks,
            reactive,
            resume,
        });
        Ok(report)
    }

    fn commit(&mut self, state: State) {
        *self.entities.get_mut() = Entities {
            alloc: state.alloc,
            locations: state.locations,
        };
        self.archetypes = state.archetypes;
        self.archetype_by_types = state.by_types;
        self.rebuild_archetype_index();
        let had = std::mem::replace(&mut self.resources, state.resources);
        for ((info, had), has) in (self.registry.types.iter_mut().zip(had)).zip(&self.resources) {
            info.undone = has.is_none() && (info.undone || had.is_some());
        }
        self.events = state.events;
        self.by_name = og_core::sort::map(state.names.iter().map(|(e, n)| (n.clone(), *e)));
        self.names = og_core::sort::map(state.names);
        let mut removed = Vec::new();
        for (k, (b, action)) in self.blocks.iter_mut().zip(state.blocks).enumerate() {
            match action {
                BlockAction::Apply(decoded) => b.block.apply(decoded),
                BlockAction::Remove => {
                    b.block.apply(None);
                    removed.push(k);
                }
                BlockAction::Keep => {}
            }
        }
        for k in removed.into_iter().rev() {
            self.blocks.remove(k);
        }
        self.resume = state.resume;
        self.apply_reactive(state.reactive);
        self.tags.clear();
        for (id, words) in state.tags {
            self.tags.set_words(id, words);
        }
        self.rebuild_hierarchy();
        self.rebuild_persistent_index();
        self.structural += 1;
        self.restores += 1;
    }

    /// The snapshot's reactive block, decoded against this world.
    pub(super) fn saved_reactive(
        &self,
        parsed: &Parsed<'_>,
        report: Option<&mut MigrationReport>,
    ) -> Result<Option<crate::reactive::SavedReactive>> {
        parsed
            .blocks
            .iter()
            .find(|(n, ..)| *n == crate::reactive::BLOCK)
            .map(|(_, _, bytes)| self.decode_reactive(bytes, report))
            .transpose()
    }
}
