//! Binary snapshot decoding, validation helpers, and layout diffing.

use super::{
    MAGIC, MigrationReport, Parsed, Queue, SnapArchetype, SnapType, bad, decode_scope, field_type,
};
use crate::entity::Entity;
use crate::registry::Registry;
use crate::world::{MAX_NAME, World};
use og_core::bytes::ByteReader;
use og_core::handle::{HandleAllocator, RawHandle, SlotState};
use og_core::reflect::{FieldSchema, Schema};
use og_core::{Error, ErrorKind, Result, StateScope};

pub(super) fn not_registered(name: &str) -> Error {
    Error::new(
        ErrorKind::NotFound,
        format!("snapshot: type '{name}' is not registered in this world"),
    )
}

pub(super) fn other_layout(name: &str) -> Error {
    Error::new(
        ErrorKind::Schema,
        format!("snapshot: type '{name}' has a different layout in this world"),
    )
}

/// Whether `now` only adds fields to `saved`: every saved field is still
/// there, of the same type (an enum with the same variants), and there is
/// at least one more.
pub(crate) fn only_added(saved: &Schema, now: &Schema) -> bool {
    now.fields.len() > saved.fields.len()
        && saved.fields.iter().all(|s| {
            now.fields
                .iter()
                .find(|f| f.name == s.name)
                .is_some_and(|f| f.ty == s.ty && f.variants == s.variants)
        })
}

/// How a saved type's fields differ from this world's: ` (Game.coins
/// added; Game.gold removed; Game.speed f32 -> f64)`, empty when only the
/// metadata differs.
pub(crate) fn layout_difference(saved: &Schema, now: &Schema) -> String {
    let mut parts = Vec::new();
    let added: Vec<String> = now
        .fields
        .iter()
        .filter(|f| !saved.fields.iter().any(|s| s.name == f.name))
        .map(|f| format!("{}.{}", now.name, f.name))
        .collect();
    let removed: Vec<String> = saved
        .fields
        .iter()
        .filter(|s| !now.fields.iter().any(|f| f.name == s.name))
        .map(|s| format!("{}.{}", now.name, s.name))
        .collect();
    if !added.is_empty() {
        parts.push(format!("{} added", added.join(", ")));
    }
    if !removed.is_empty() {
        parts.push(format!("{} removed", removed.join(", ")));
    }
    for f in &now.fields {
        if let Some(s) = saved.fields.iter().find(|s| s.name == f.name) {
            if s.ty != f.ty {
                parts.push(format!(
                    "{}.{} {} -> {}",
                    now.name,
                    f.name,
                    s.ty.name(),
                    f.ty.name()
                ));
            } else if s.variants != f.variants {
                parts.push(format!("{}.{}'s variants changed", now.name, f.name));
            }
        }
    }
    if parts.is_empty() {
        let order = saved
            .fields
            .iter()
            .map(|f| &f.name)
            .ne(now.fields.iter().map(|f| &f.name));
        if order {
            parts.push(format!("{}'s fields are in another order", now.name));
        }
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(" ({})", parts.join("; "))
    }
}

/// The resources section: `u32 n, n × { u32 type, str bytes }`.
fn read_resources<'a>(
    r: &mut ByteReader<'a>,
    types: &[SnapType],
) -> Result<Vec<(usize, &'a [u8])>> {
    let resource_count = r.count(8)?;
    let mut resources: Vec<(usize, &[u8])> = Vec::with_capacity(resource_count);
    for _ in 0..resource_count {
        let t = r.length()?;
        if t >= types.len() {
            return Err(bad(format!("type index {t} out of range")));
        }
        let data = r.sized()?;
        if data.len() != types[t].size() {
            return Err(bad(format!(
                "resource '{}' is {} bytes, its layout {}",
                types[t].name,
                data.len(),
                types[t].size()
            )));
        }
        if resources.iter().any(|(u, _)| *u == t) {
            return Err(bad(format!("resource '{}' appears twice", types[t].name)));
        }
        resources.push((t, data));
    }
    Ok(resources)
}

/// The rest of a selection after its type table: the filter, the
/// archetypes (any entity ids, each once), the resources and the names.
fn parse_selection<'a>(mut r: ByteReader<'a>, types: Vec<SnapType>) -> Result<Parsed<'a>> {
    let type_at = |i: usize| -> Result<usize> {
        if i < types.len() {
            Ok(i)
        } else {
            Err(bad(format!("type index {i} out of range")))
        }
    };
    let k = r.count(4)?;
    let mut filter = Vec::with_capacity(k);
    for _ in 0..k {
        filter.push(type_at(r.length()?)?);
    }
    let arch_count = r.count(8)?;
    let mut seen = std::collections::BTreeSet::new();
    let mut ids = std::collections::BTreeSet::new();
    let mut archetypes = Vec::with_capacity(arch_count);
    for a in 0..arch_count {
        let k = r.count(4)?;
        let mut stored = Vec::with_capacity(k);
        for _ in 0..k {
            stored.push(type_at(r.length()?)?);
        }
        let mut sorted = stored.clone();
        og_core::sort::sort(&mut sorted);
        if sorted.windows(2).any(|w| w[0] == w[1]) {
            return Err(bad(format!("archetype {a} repeats a type")));
        }
        let rows = r.count(8)?;
        let mut entities = Vec::with_capacity(rows);
        for _ in 0..rows {
            let e = Entity(RawHandle::from_bits(r.u64()?));
            if e.to_bits() == 0 || !seen.insert(e.index()) {
                return Err(bad(format!("entity {e} appears twice, or is 0")));
            }
            ids.insert(e);
            entities.push(e);
        }
        let mut columns = Vec::with_capacity(k);
        for &t in &stored {
            let mut fields = Vec::with_capacity(types[t].sizes.len());
            for &size in &types[t].sizes {
                let len = rows
                    .checked_mul(size)
                    .ok_or_else(|| bad("column size overflows"))?;
                fields.push(r.take(len)?);
            }
            columns.push(fields);
        }
        archetypes.push(SnapArchetype {
            stored,
            entities,
            columns,
        });
    }
    let resources = read_resources(&mut r, &types)?;
    let n = r.count(12)?;
    let mut names: Vec<(Entity, String)> = Vec::with_capacity(n);
    let mut seen_names: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for _ in 0..n {
        let e = Entity(RawHandle::from_bits(r.u64()?));
        let name = r.str()?;
        if !ids.contains(&e) {
            return Err(bad(format!(
                "name '{name}' belongs to {e}, which is not selected"
            )));
        }
        if name.is_empty() || name.len() > MAX_NAME {
            return Err(bad(format!("an entity name of {} bytes", name.len())));
        }
        if names.last().is_some_and(|(last, _)| *last >= e) {
            return Err(bad("names are not in entity order, or an entity has two"));
        }
        if !seen_names.insert(name) {
            return Err(bad(format!("name '{name}' appears twice")));
        }
        names.push((e, name.to_owned()));
    }
    if !r.is_done() {
        return Err(bad(format!("{} trailing bytes", r.remaining())));
    }
    Ok(Parsed {
        types,
        alloc: HandleAllocator::default(),
        slot_count: 0,
        archetypes,
        resources,
        events: Vec::new(),
        names,
        tags: Vec::new(),
        blocks: Vec::new(),
        resume: None,
        selection: Some(filter),
    })
}

/// [`parse_any`] of a whole world's snapshot: a selection is refused.
pub(super) fn parse<'a>(registry: &Registry, bytes: &'a [u8]) -> Result<Parsed<'a>> {
    let parsed = parse_any(registry, bytes)?;
    if parsed.selection.is_some() {
        return Err(Error::new(
            ErrorKind::Invalid,
            "snapshot: a selection (World::snapshot_selection), not a whole world: restore it with World::restore_selection",
        ));
    }
    Ok(parsed)
}

/// The names of the types a snapshot's (or a selection's) type table
/// lists, in its order, without reading the rest: a host registers a type
/// it registers lazily before restoring a snapshot that holds it.
pub fn snapshot_type_names(bytes: &[u8]) -> Result<Vec<String>> {
    let mut r = ByteReader::new(bytes, "snapshot");
    if r.take(4)? != MAGIC {
        return Err(bad("not a world snapshot (magic)"));
    }
    let _ = r.read_build_identity()?;
    r.bool()?; // Whole world or selection; both carry the current type table.
    let n = r.count(12)?;
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(r.str()?.to_owned());
        r.u64()?;
        decode_scope(r.u8()?)?;
        {
            for _ in 0..r.count(12)? {
                r.sized()?;
                r.sized()?;
                for _ in 0..r.count(4)? {
                    r.sized()?;
                }
            }
        }
    }
    Ok(out)
}

/// Reads and validates a whole-world snapshot or a selection.
pub(crate) fn parse_any<'a>(_registry: &Registry, bytes: &'a [u8]) -> Result<Parsed<'a>> {
    let mut r = ByteReader::new(bytes, "snapshot");
    if r.take(4)? != MAGIC {
        return Err(bad("not a world snapshot (magic)"));
    }
    let _ = r.read_build_identity()?;
    let selection = r.bool()?;

    let type_count = r.count(12)?;
    let mut types: Vec<SnapType> = Vec::with_capacity(type_count);
    for _ in 0..type_count {
        let name = r.str()?.to_owned();
        let hash = r.u64()?;
        let scope = decode_scope(r.u8()?)?;
        let (schema, sizes) = {
            let n = r.count(12)?;
            let mut fields = Vec::with_capacity(n);
            for _ in 0..n {
                let fname = r.str()?;
                let tname = r.str()?;
                let ty = field_type(tname).ok_or_else(|| {
                    bad(format!("field '{name}.{fname}' has unknown type '{tname}'"))
                })?;
                let k = r.count(4)?;
                let mut variants = Vec::with_capacity(k);
                for _ in 0..k {
                    variants.push(r.str()?.to_owned());
                }
                let mut f = FieldSchema::new(fname, ty);
                f.variants = variants;
                fields.push(f);
            }
            let schema = Schema {
                name: name.clone(),
                doc: String::new(),
                fields,
            };
            if schema.layout_hash() != hash {
                return Err(bad(format!(
                    "the field table of '{name}' does not match its layout hash"
                )));
            }
            let sizes = schema.fields.iter().map(|f| f.ty.size()).collect();
            (schema, sizes)
        };
        if types.iter().any(|t| t.name == name) {
            return Err(bad(format!("type '{name}' appears twice")));
        }
        types.push(SnapType {
            name,
            hash,
            scope,
            schema,
            sizes,
        });
    }
    let type_count = types.len();
    let type_at = |i: usize| -> Result<usize> {
        if i < type_count {
            Ok(i)
        } else {
            Err(bad(format!("type index {i} out of range")))
        }
    };

    if selection {
        return parse_selection(r, types);
    }

    // Entity allocator.
    let slot_count = r.count(5)?;
    let mut slots = Vec::with_capacity(slot_count);
    for _ in 0..slot_count {
        let generation = r.length()? as u32;
        let alive = match r.u8()? {
            0 => false,
            1 => true,
            v => return Err(bad(format!("slot liveness byte {v}"))),
        };
        slots.push(SlotState { generation, alive });
    }
    let free_count = r.count(4)?;
    let mut free = Vec::with_capacity(free_count);
    for _ in 0..free_count {
        free.push(r.length()? as u32);
    }
    let alloc = HandleAllocator::from_parts(&slots, &free).map_err(|e| bad(e.reason()))?;

    // Archetypes, in creation order.
    let arch_count = r.count(8)?;
    if arch_count == 0 {
        return Err(bad("no archetypes (the empty archetype is always present)"));
    }
    let mut seen = vec![false; slot_count];
    let mut archetypes = Vec::with_capacity(arch_count);
    let mut placed = 0usize;
    for a in 0..arch_count {
        let k = r.count(4)?;
        let mut stored = Vec::with_capacity(k);
        for _ in 0..k {
            stored.push(type_at(r.length()?)?);
        }
        let mut sorted = stored.clone();
        og_core::sort::sort(&mut sorted);
        if sorted.windows(2).any(|w| w[0] == w[1]) {
            return Err(bad(format!("archetype {a} repeats a type")));
        }
        if (a == 0) != stored.is_empty() {
            return Err(bad("archetype 0 must be the empty archetype, and only it"));
        }
        let rows = r.count(8)?;
        let mut entities = Vec::with_capacity(rows);
        for _ in 0..rows {
            let e = Entity(RawHandle::from_bits(r.u64()?));
            if !alloc.is_alive(e.0) {
                return Err(bad(format!(
                    "archetype {a} holds entity {e}, which is not alive"
                )));
            }
            let s = &mut seen[e.index() as usize];
            if *s {
                return Err(bad(format!("entity {e} appears twice")));
            }
            *s = true;
            entities.push(e);
        }
        placed += rows;
        let mut columns = Vec::with_capacity(k);
        for &t in &stored {
            let mut fields = Vec::with_capacity(types[t].sizes.len());
            for &size in &types[t].sizes {
                let len = rows
                    .checked_mul(size)
                    .ok_or_else(|| bad("column size overflows"))?;
                fields.push(r.take(len)?);
            }
            columns.push(fields);
        }
        archetypes.push(SnapArchetype {
            stored,
            entities,
            columns,
        });
    }
    if placed != alloc.len() {
        return Err(bad(format!(
            "{} entities are alive but {placed} are stored",
            alloc.len()
        )));
    }

    let resources = read_resources(&mut r, &types)?;

    // Events.
    let queue_count = r.count(12)?;
    let mut events: Vec<Queue<'_>> = Vec::with_capacity(queue_count);
    for _ in 0..queue_count {
        let t = type_at(r.length()?)?;
        if events.iter().any(|(u, _, _)| *u == t) {
            return Err(bad(format!(
                "event queue '{}' appears twice",
                types[t].name
            )));
        }
        let size = types[t].size();
        let mut lists: [Vec<&[u8]>; 2] = [Vec::new(), Vec::new()];
        for list in &mut lists {
            let n = r.count(size)?;
            if size == 0 && n > 1 << 24 {
                return Err(bad(format!("{n} field-less events")));
            }
            for _ in 0..n {
                list.push(r.take(size)?);
            }
        }
        let [current, pending] = lists;
        events.push((t, current, pending));
    }

    // Entity names.
    let mut names: Vec<(Entity, String)> = Vec::new();
    {
        let n = r.count(12)?;
        names.reserve(n);
        let mut seen_names: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for _ in 0..n {
            let e = Entity(RawHandle::from_bits(r.u64()?));
            let name = r.str()?;
            if !alloc.is_alive(e.0) {
                return Err(bad(format!(
                    "name '{name}' belongs to {e}, which is not alive"
                )));
            }
            if name.is_empty() || name.len() > MAX_NAME {
                return Err(bad(format!("an entity name of {} bytes", name.len())));
            }
            if names.last().is_some_and(|(last, _)| *last >= e) {
                return Err(bad("names are not in entity order, or an entity has two"));
            }
            if !seen_names.insert(name) {
                return Err(bad(format!("name '{name}' appears twice")));
            }
            names.push((e, name.to_owned()));
        }
    }
    // Sparse ZST tag bitsets.
    let mut tags: Vec<(usize, Vec<u64>)> = Vec::new();
    {
        let n = r.count(8)?;
        for _ in 0..n {
            let t = type_at(r.length()?)?;
            let word_count = r.count(8)?;
            let mut words = Vec::with_capacity(word_count);
            for _ in 0..word_count {
                words.push(r.u64()?);
            }
            tags.push((t, words));
        }
    }
    let mut blocks: Vec<(&str, StateScope, &[u8])> = Vec::new();
    {
        let n = r.count(9)?;
        for _ in 0..n {
            let name = r.str()?;
            let scope = decode_scope(r.u8()?)?;
            if blocks.iter().any(|(b, ..)| *b == name) {
                return Err(bad(format!("state block '{name}' appears twice")));
            }
            blocks.push((name, scope, r.sized()?));
        }
    }
    let resume = r.str()?;
    let resume = (!resume.is_empty()).then_some(resume);
    if !r.is_done() {
        return Err(bad(format!("{} trailing bytes", r.remaining())));
    }
    Ok(Parsed {
        types,
        alloc,
        slot_count,
        archetypes,
        resources,
        events,
        names,
        tags,
        blocks,
        resume,
        selection: None,
    })
}

/// Where a restored world's next step starts: after the system that took
/// a mid-tick snapshot. `None` for a snapshot between ticks; refused for a
/// system this world does not schedule (dropped, with a warning, when
/// `report` is given: the restored world starts the next tick afresh).
pub(super) fn resume_at(
    world: &World,
    resume: Option<&str>,
    report: Option<&mut MigrationReport>,
) -> Result<Option<usize>> {
    let Some(name) = resume else {
        return Ok(None);
    };
    match world.systems.iter().position(|s| s.name == name) {
        Some(i) => Ok(Some(i + 1)),
        None => match report {
            Some(r) => {
                r.warnings.push(format!(
                    "the snapshot was taken inside system {name}, which this world does not schedule; it starts the next tick afresh"
                ));
                Ok(None)
            }
            None => Err(Error::new(
                ErrorKind::NotFound,
                format!(
                    "snapshot: it was taken inside system '{name}', which this world does not schedule, so the rest of that tick cannot run"
                ),
            )),
        },
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod parse_perf_tests {
    use crate::{World, WorldDesc};

    #[test]
    fn parse_4000_named_entities_and_timing() {
        let mut world = World::new(&WorldDesc::default()).expect("world");
        for i in 0..4000u32 {
            let e = world.spawn(()).expect("spawn");
            world.set_name(e, &format!("entity_{i:04}")).expect("name");
        }
        let snap = world.snapshot();
        let t0 = std::time::Instant::now();
        let mut restored = World::new(&WorldDesc::default()).expect("restored");
        restored.restore(&snap).expect("restore");
        let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
        eprintln!("BENCH ecs_restore_4000_named: {elapsed_ms:.2} ms");
        assert!(restored.find("entity_3999").is_some());
    }
}
